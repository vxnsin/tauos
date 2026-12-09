// tau-bridge-steam: answers on $XDG_RUNTIME_DIR/tau/steam.sock with the installed games
// of the Steam library, tells every client when that changes, and starts a game when asked.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tau_ipc::{Connection, Endpoint, Game, Sender, SteamCall, SteamEvent};

/// How often the library folders are read again. Reading a few manifests is cheap.
const EVERY: Duration = Duration::from_secs(20);

#[derive(Default)]
struct State {
    games: Vec<Game>,
    clients: Vec<Sender<SteamEvent>>,
}

type Shared = Arc<Mutex<State>>;

fn lock(state: &Shared) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("tau-bridge-steam: {message}");
    std::process::exit(1)
}

fn watch(state: Shared, home: PathBuf) {
    loop {
        let games = tau_bridge_steam::games(&home);
        {
            let mut state = lock(&state);
            if state.games != games {
                state.games = games.clone();
                state
                    .clients
                    .retain(|client| client.event(SteamEvent::Changed(games.clone())).is_ok());
            }
        }
        std::thread::sleep(EVERY);
    }
}

fn play(app_id: u32) -> Result<serde_json::Value, String> {
    let (program, args) = tau_bridge_steam::play_command(app_id);
    let mut child = std::process::Command::new(&program)
        .args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|err| format!("{program}: {err}"))?;
    // the steam command hands the link to the running client and ends
    std::thread::spawn(move || child.wait());
    Ok(serde_json::Value::Null)
}

fn main() {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| fail("HOME is not set")));
    let socket = Endpoint::Steam.socket().unwrap_or_else(|err| fail(err));
    let listener = tau_ipc::listen(&socket).unwrap_or_else(|err| fail(err));
    let state: Shared = Arc::default();
    lock(&state).games = tau_bridge_steam::games(&home);
    {
        let state = Arc::clone(&state);
        std::thread::spawn(move || watch(state, home));
    }
    for stream in listener.incoming() {
        let Ok(stream) = stream else { break };
        let Ok(mut connection) = Connection::<SteamCall, SteamEvent>::new(stream) else {
            continue;
        };
        lock(&state).clients.push(connection.sender());
        let state = Arc::clone(&state);
        std::thread::spawn(move || {
            while let Ok(Some(asked)) = connection.next_call() {
                let reply = match asked.call {
                    SteamCall::Games => {
                        serde_json::to_value(&lock(&state).games).map_err(|err| err.to_string())
                    }
                    SteamCall::Play(app_id) => play(app_id),
                };
                if connection.reply(asked.id, reply).is_err() {
                    break;
                }
            }
        });
    }
}
