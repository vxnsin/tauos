// tau-bridge-goxlr: answers on $XDG_RUNTIME_DIR/tau/goxlr.sock with the GoXLR's faders,
// tells every client when one moves, and mutes them or sets a volume when asked.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tau_bridge_goxlr as goxlr;
use tau_ipc::{Connection, Endpoint, GoxlrCall, GoxlrEvent, Mixer, Sender};

/// How often the utility is asked while it answers, and while it does not.
const EVERY: Duration = Duration::from_millis(500);
const AWAY: Duration = Duration::from_secs(2);
/// A volume set here wins over what the utility says for this long: it may still answer
/// with the one before.
const HOLD: Duration = Duration::from_millis(600);
/// Volumes are saved to the profile once they have not changed for this long.
const SAVE_AFTER: Duration = Duration::from_secs(4);

#[derive(Default)]
struct State {
    mixer: Option<Mixer>,
    held: HashMap<String, (u8, Instant)>,
    save_at: Option<Instant>,
    clients: Vec<Sender<GoxlrEvent>>,
}

type Shared = Arc<Mutex<State>>;

fn lock(state: &Shared) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("tau-bridge-goxlr: {message}");
    std::process::exit(1)
}

/// Puts the volumes set a moment ago over what the utility said.
fn hold(mixer: &mut Mixer, held: &HashMap<String, (u8, Instant)>) {
    for (channel, (percent, until)) in held {
        if Instant::now() < *until {
            mixer.volumes.insert(channel.clone(), *percent);
            for fader in mixer.faders.iter_mut().filter(|fader| &fader.channel == channel) {
                fader.percent = *percent;
            }
        }
    }
}

/// Takes a new mixer and tells the clients if it is another than before.
fn take(state: &mut State, mut mixer: Option<Mixer>) {
    state.held.retain(|_, (_, until)| Instant::now() < *until);
    if let Some(mixer) = &mut mixer {
        hold(mixer, &state.held);
    }
    if state.mixer != mixer {
        state.mixer = mixer.clone();
        state
            .clients
            .retain(|client| client.event(GoxlrEvent::Changed(mixer.clone())).is_ok());
    }
}

fn watch(state: Shared) {
    let mut told = false;
    loop {
        let asked = goxlr::get("/api/get-devices");
        if let Err(err) = &asked
            && !told
        {
            eprintln!("tau-bridge-goxlr: the GoXLR Utility does not answer: {err}");
            told = true;
        }
        let answers = asked.is_ok();
        let save = {
            let mut state = lock(&state);
            take(&mut state, asked.ok().and_then(|status| goxlr::mixer(&status)));
            let serial = state.mixer.as_ref().map(|mixer| mixer.serial.clone());
            match (serial, state.save_at) {
                (Some(serial), Some(at)) if Instant::now() >= at => {
                    state.save_at = None;
                    Some(serial)
                }
                _ => None,
            }
        };
        if let Some(serial) = save
            && let Err(err) = goxlr::post("/api/command", &goxlr::save_profile(&serial))
        {
            eprintln!("tau-bridge-goxlr: saving the profile: {err}");
        }
        std::thread::sleep(if answers { EVERY } else { AWAY });
    }
}

/// Sends a command and says why it failed, if it did.
fn command(body: &serde_json::Value) -> Result<(), String> {
    let answer = goxlr::post("/api/command", body)?;
    goxlr::refused(&answer).map_or(Ok(()), Err)
}

fn call(state: &Shared, call: GoxlrCall) -> Result<serde_json::Value, String> {
    let serial = lock(state).mixer.as_ref().map(|mixer| mixer.serial.clone());
    match call {
        GoxlrCall::Mixer => serde_json::to_value(&lock(state).mixer).map_err(|err| err.to_string()),
        GoxlrCall::SetMute { fader, muted } => {
            let serial = serial.ok_or("no GoXLR")?;
            command(&goxlr::set_mute(&serial, &fader, muted))?;
            let mut state = lock(state);
            let mut mixer = state.mixer.clone();
            if let Some(found) = mixer
                .as_mut()
                .and_then(|mixer| mixer.faders.iter_mut().find(|found| found.name == fader))
            {
                found.muted = muted;
            }
            take(&mut state, mixer);
            Ok(serde_json::Value::Null)
        }
        GoxlrCall::SetVolume { channel, percent } => {
            let serial = serial.ok_or("no GoXLR")?;
            command(&goxlr::set_volume(&serial, &channel, percent))?;
            let mut state = lock(state);
            state
                .held
                .insert(channel, (percent.min(100), Instant::now() + HOLD));
            state.save_at = Some(Instant::now() + SAVE_AFTER);
            let mixer = state.mixer.clone();
            take(&mut state, mixer);
            Ok(serde_json::Value::Null)
        }
    }
}

fn main() {
    let socket = Endpoint::Goxlr.socket().unwrap_or_else(|err| fail(err));
    let listener = tau_ipc::listen(&socket).unwrap_or_else(|err| fail(err));
    let state: Shared = Arc::default();
    {
        let state = Arc::clone(&state);
        std::thread::spawn(move || watch(state));
    }
    for stream in listener.incoming() {
        let Ok(stream) = stream else { break };
        let Ok(mut connection) = Connection::<GoxlrCall, GoxlrEvent>::new(stream) else {
            continue;
        };
        lock(&state).clients.push(connection.sender());
        let state = Arc::clone(&state);
        std::thread::spawn(move || {
            while let Ok(Some(asked)) = connection.next_call() {
                let reply = call(&state, asked.call);
                if connection.reply(asked.id, reply).is_err() {
                    break;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tau_ipc::Fader;

    #[test]
    fn a_volume_set_here_wins_for_a_moment() {
        let mut mixer = Mixer {
            serial: "S1".into(),
            mini: true,
            faders: vec![Fader {
                name: "C".into(),
                channel: "Music".into(),
                percent: 30,
                muted: false,
            }],
            volumes: [("Music".to_string(), 30), ("System".to_string(), 40)].into(),
        };
        let mut held = HashMap::new();
        held.insert("System".to_string(), (70, Instant::now() + HOLD));
        held.insert("Music".to_string(), (90, Instant::now() - HOLD));
        hold(&mut mixer, &held);
        assert_eq!(mixer.volumes["System"], 70);
        assert_eq!(mixer.volumes["Music"], 30, "a hold that ran out");
        assert_eq!(mixer.faders[0].percent, 30);
    }
}
