// tau-bridge-spotify: answers on $XDG_RUNTIME_DIR/tau/spotify.sock with what Spotify
// plays, searches and plays what the launcher asks for and passes on the player's buttons.
//
// The Spicetify extension (tau.js) connects to a WebSocket on 127.0.0.1 and does the
// searching and playing inside Spotify. Without it, MPRIS still gives what plays and
// takes the buttons.

use std::collections::HashMap;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::Value;
use tau_bridge_spotify::{self as spotify, FromClient, Mpris, Request};
use tau_ipc::{Connection, Control, Endpoint, Playback, Sender, SpotifyCall, SpotifyEvent};
use tungstenite::Message;
use zbus::blocking::Connection as Bus;
use zbus::zvariant::{OwnedValue, Value as Variant};

const BUS_NAME: &str = "org.mpris.MediaPlayer2.spotify";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
/// How often MPRIS is asked while the extension is not there.
const EVERY: Duration = Duration::from_millis(1500);
/// How long the extension has for an answer, and for its hello.
const ANSWER: Duration = Duration::from_secs(8);
const HELLO: Duration = Duration::from_secs(5);
/// How long a read on the extension's socket waits before the outbox gets a turn.
const TURN: Duration = Duration::from_millis(80);

type Pending = Arc<Mutex<HashMap<u64, mpsc::Sender<Result<Value, String>>>>>;

/// The extension, while it is connected.
#[derive(Clone)]
struct Link {
    number: u64,
    out: mpsc::Sender<String>,
    pending: Pending,
}

#[derive(Default)]
struct State {
    playback: Option<Playback>,
    link: Option<Link>,
    clients: Vec<Sender<SpotifyEvent>>,
}

type Shared = Arc<Mutex<State>>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("tau-bridge-spotify: {message}");
    std::process::exit(1)
}

static NEXT: AtomicU64 = AtomicU64::new(1);

/// Takes what plays now and tells the clients if it is something else.
fn take(state: &mut State, playback: Option<Playback>) {
    if state.playback != playback {
        state.playback = playback.clone();
        state
            .clients
            .retain(|client| client.event(SpotifyEvent::Changed(playback.clone())).is_ok());
    }
}

/// Asks the extension and waits for its answer.
fn ask(state: &Shared, request: &Request) -> Result<Value, String> {
    let link = lock(state)
        .link
        .clone()
        .ok_or("the Spicetify extension is not connected: tau apps on spotify, then start Spotify")?;
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let (to, answer) = mpsc::channel();
    lock(&link.pending).insert(id, to);
    if link.out.send(spotify::request(id, request)).is_err() {
        lock(&link.pending).remove(&id);
        return Err("the extension went away".to_string());
    }
    let result = answer
        .recv_timeout(ANSWER)
        .unwrap_or_else(|_| Err("Spotify did not answer".to_string()));
    lock(&link.pending).remove(&id);
    result
}

fn property(bus: &Bus, interface: &str, name: &str) -> Option<OwnedValue> {
    bus.call_method(
        Some(BUS_NAME),
        PATH,
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &(interface, name),
    )
    .ok()?
    .body()
    .deserialize()
    .ok()
}

fn words(value: &Variant<'_>) -> String {
    match value {
        Variant::Str(text) => text.to_string(),
        Variant::ObjectPath(path) => path.to_string(),
        Variant::Array(list) => list
            .iter()
            .filter_map(|each| match each {
                Variant::Str(text) => Some(text.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(", "),
        Variant::Value(inner) => words(inner),
        _ => String::new(),
    }
}

fn number(value: &Variant<'_>) -> i64 {
    match value {
        Variant::I64(n) => *n,
        Variant::U64(n) => i64::try_from(*n).unwrap_or(0),
        Variant::I32(n) => i64::from(*n),
        Variant::U32(n) => i64::from(*n),
        Variant::Value(inner) => number(inner),
        _ => 0,
    }
}

/// What Spotify's MPRIS says, or None while Spotify is not on the bus.
fn mpris(bus: &Bus) -> Option<Mpris> {
    let status = property(bus, PLAYER, "PlaybackStatus")?;
    let mut said = Mpris {
        status: words(&status),
        shuffle: property(bus, PLAYER, "Shuffle").is_some_and(|value| matches!(*value, Variant::Bool(true))),
        loop_status: property(bus, PLAYER, "LoopStatus").map_or_else(String::new, |value| words(&value)),
        ..Mpris::default()
    };
    if let Some(metadata) = property(bus, PLAYER, "Metadata")
        && let Variant::Dict(fields) = &*metadata
    {
        for (key, value) in fields.iter() {
            match words(key).as_str() {
                "xesam:title" => said.title = words(value),
                "xesam:artist" => said.artist = words(value),
                "xesam:album" => said.album = words(value),
                "mpris:artUrl" => said.art = words(value),
                "mpris:trackid" => said.track_id = words(value),
                "mpris:length" => said.length = number(value),
                _ => {}
            }
        }
    }
    Some(said)
}

/// Follows MPRIS while the extension is not connected; it says what plays itself.
fn watch(state: Shared) {
    let mut bus = None;
    loop {
        if lock(&state).link.is_none() {
            if bus.is_none() {
                bus = Bus::session().ok();
            }
            let playback = bus
                .as_ref()
                .and_then(mpris)
                .map(|said| spotify::playback_of(&said));
            let mut state = lock(&state);
            // the extension may have come while MPRIS was asked
            if state.link.is_none() {
                take(&mut state, playback);
            }
        }
        std::thread::sleep(EVERY);
    }
}

/// The player's buttons over MPRIS, for when the extension is not there.
fn mpris_control(control: Control, playback: Option<&Playback>) -> Result<(), String> {
    let bus = Bus::session().map_err(|err| err.to_string())?;
    let call = |method: &str| {
        bus.call_method(Some(BUS_NAME), PATH, Some(PLAYER), method, &())
            .map(|_| ())
            .map_err(|err| err.to_string())
    };
    let set = |name: &str, value: Variant<'_>| {
        bus.call_method(
            Some(BUS_NAME),
            PATH,
            Some("org.freedesktop.DBus.Properties"),
            "Set",
            &(PLAYER, name, value),
        )
        .map(|_| ())
        .map_err(|err| err.to_string())
    };
    match control {
        Control::PlayPause => call("PlayPause"),
        Control::Next => call("Next"),
        Control::Previous => call("Previous"),
        Control::Shuffle => set("Shuffle", Variant::from(!playback.is_some_and(|now| now.shuffle))),
        Control::Repeat => set(
            "LoopStatus",
            Variant::from(spotify::next_loop(
                playback.map(|now| now.repeat).unwrap_or_default(),
            )),
        ),
        Control::Like => Err("liking needs the Spicetify extension".to_string()),
    }
}

fn call(state: &Shared, call: SpotifyCall) -> Result<Value, String> {
    let linked = lock(state).link.is_some();
    match call {
        SpotifyCall::Playback => serde_json::to_value(&lock(state).playback).map_err(|err| err.to_string()),
        SpotifyCall::Search(query) => {
            if query.trim().is_empty() {
                return Ok(Value::Array(Vec::new()));
            }
            let found = ask(state, &Request::Search(query))?;
            serde_json::to_value(spotify::items(&found)).map_err(|err| err.to_string())
        }
        SpotifyCall::Play { uri, queue } if linked => {
            ask(state, &Request::Play { uri, queue }).map(|_| Value::Null)
        }
        SpotifyCall::Play { queue: true, .. } => Err("the queue needs the Spicetify extension".to_string()),
        SpotifyCall::Play { uri, queue: false } => {
            let bus = Bus::session().map_err(|err| err.to_string())?;
            bus.call_method(Some(BUS_NAME), PATH, Some(PLAYER), "OpenUri", &(uri.as_str(),))
                .map(|_| Value::Null)
                .map_err(|_| "Spotify is not running".to_string())
        }
        SpotifyCall::Control(control) if linked => {
            ask(state, &Request::Control(control)).map(|_| Value::Null)
        }
        SpotifyCall::Control(control) => {
            let playback = lock(state).playback.clone();
            mpris_control(control, playback.as_ref()).map(|()| Value::Null)
        }
    }
}

/// Waits for the extension's hello and checks its token.
fn hello(socket: &mut tungstenite::WebSocket<TcpStream>, token: &str) -> bool {
    let until = Instant::now() + HELLO;
    while Instant::now() < until {
        match socket.read() {
            Ok(Message::Text(text)) => {
                return matches!(spotify::from_client(&text), Some(FromClient::Hello { token: said }) if said == token);
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(err))
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return false,
        }
    }
    false
}

/// One connection of the extension, from its hello until it closes.
fn client(stream: TcpStream, state: Shared, token: Arc<String>) {
    // whoever does not even finish the handshake in time is dropped
    if stream.set_read_timeout(Some(HELLO)).is_err() {
        return;
    }
    let Ok(mut socket) = tungstenite::accept(stream) else {
        return;
    };
    if socket.get_ref().set_read_timeout(Some(TURN)).is_err() || !hello(&mut socket, &token) {
        let _ = socket.close(None);
        return;
    }
    let (out, outbox): (mpsc::Sender<String>, Receiver<String>) = mpsc::channel();
    let link = Link {
        number: NEXT.fetch_add(1, Ordering::Relaxed),
        out,
        pending: Pending::default(),
    };
    // a newer connection replaces an older one, which then finds itself gone
    lock(&state).link = Some(link.clone());
    eprintln!("tau-bridge-spotify: the extension is connected");
    loop {
        match socket.read() {
            Ok(Message::Text(text)) => match spotify::from_client(&text) {
                Some(FromClient::Reply { id, result }) => {
                    if let Some(waiting) = lock(&link.pending).remove(&id) {
                        let _ = waiting.send(result);
                    }
                }
                Some(FromClient::Playback(playback)) => take(&mut lock(&state), Some(playback)),
                Some(FromClient::Hello { .. }) | None => {}
            },
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(tungstenite::Error::Io(err))
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => break,
        }
        if lock(&state).link.as_ref().map(|now| now.number) != Some(link.number) {
            break;
        }
        while let Ok(line) = outbox.try_recv() {
            if socket.send(Message::text(line)).is_err() {
                break;
            }
        }
    }
    let mut state = lock(&state);
    if state.link.as_ref().map(|now| now.number) == Some(link.number) {
        state.link = None;
        eprintln!("tau-bridge-spotify: the extension went away");
        // what plays is MPRIS's to say again
        take(&mut state, None);
    }
    for (_, waiting) in lock(&link.pending).drain() {
        let _ = waiting.send(Err("the extension went away".to_string()));
    }
}

/// Writes the token where the extension reads it: tau-token.js next to tau.js.
fn give_token(token: &str) {
    let Some(paths) = tau_config::Paths::from_env() else {
        return;
    };
    let config = paths
        .config
        .parent()
        .map_or_else(|| paths.home.join(".config"), std::path::Path::to_path_buf);
    let extensions = config.join("spicetify/Extensions");
    if extensions.is_dir() {
        let line = format!("window.TAU_TOKEN = \"{token}\";\n");
        let file = extensions.join("tau-token.js");
        if std::fs::read_to_string(&file).ok().as_deref() != Some(line.as_str())
            && let Err(err) = std::fs::write(&file, line)
        {
            eprintln!("tau-bridge-spotify: {}: {err}", file.display());
        }
    }
}

fn main() {
    let paths = tau_config::Paths::from_env().unwrap_or_else(|| fail("HOME is not set"));
    let token = Arc::new(tau_config::secret(&paths.spotify_token()).unwrap_or_else(|err| fail(err)));
    give_token(&token);
    let socket = Endpoint::Spotify.socket().unwrap_or_else(|err| fail(err));
    let listener = tau_ipc::listen(&socket).unwrap_or_else(|err| fail(err));
    let state: Shared = Arc::default();

    let web = TcpListener::bind(("127.0.0.1", spotify::PORT))
        .unwrap_or_else(|err| fail(format!("port {}: {err}", spotify::PORT)));
    {
        let (state, token) = (Arc::clone(&state), Arc::clone(&token));
        std::thread::spawn(move || {
            for stream in web.incoming().flatten() {
                let (state, token) = (Arc::clone(&state), Arc::clone(&token));
                std::thread::spawn(move || client(stream, state, token));
            }
        });
    }
    {
        let state = Arc::clone(&state);
        std::thread::spawn(move || watch(state));
    }

    for stream in listener.incoming() {
        let Ok(stream) = stream else { break };
        let Ok(mut connection) = Connection::<SpotifyCall, SpotifyEvent>::new(stream) else {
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
