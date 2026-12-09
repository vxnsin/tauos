// tau-bridge-discord: answers on $XDG_RUNTIME_DIR/tau/discord.sock with what the shell
// shows of Discord, and passes the launcher's calls on to the tauBridge plugin inside
// Vesktop, which connects to discord-plugin.sock next to it.
//
// Messages that mention one and calls that ring become notifications of the shell, with
// buttons to open the channel or to take or decline the call.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::Value;
use tau_bridge_discord::{self as discord, FromPlugin};
use tau_ipc::{Connection, Discord, DiscordCall, DiscordEvent, Endpoint, Sender};
use zbus::blocking::Connection as Bus;
use zbus::zvariant::Value as Variant;

const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";
/// How long the plugin has to answer.
const ANSWER: Duration = Duration::from_secs(5);

type Pending = Arc<Mutex<HashMap<u64, mpsc::Sender<Result<Value, String>>>>>;

/// What a click on one of our notifications does.
#[derive(Clone, Debug)]
enum Target {
    Call(String),
    Channel(String, Option<String>),
}

#[derive(Default)]
struct State {
    discord: Discord,
    /// The plugin's connection, while there is one, and its number.
    plugin: Option<(u64, Arc<Mutex<UnixStream>>)>,
    pending: Pending,
    clients: Vec<Sender<DiscordEvent>>,
    /// Our notifications, by the number the notification service gave them.
    shown: HashMap<u32, Target>,
    /// The notification of the call that rings, by its channel.
    ringing: HashMap<String, u32>,
}

type Shared = Arc<Mutex<State>>;

static NEXT: AtomicU64 = AtomicU64::new(1);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("tau-bridge-discord: {message}");
    std::process::exit(1)
}

fn tell_clients(state: &mut State) {
    let now = state.discord.clone();
    state
        .clients
        .retain(|client| client.event(DiscordEvent::Changed(now.clone())).is_ok());
}

/// Writes one line to the plugin.
fn send(state: &Shared, line: &str) -> Result<(), String> {
    let plugin = lock(state)
        .plugin
        .as_ref()
        .map(|(_, stream)| Arc::clone(stream))
        .ok_or("the tauBridge plugin is not connected: tau apps plugin, then start Vesktop")?;
    let mut stream = lock(&plugin);
    stream
        .write_all(format!("{line}\n").as_bytes())
        .map_err(|err| format!("the plugin: {err}"))
}

/// Tells the plugin and waits for its answer.
fn ask(state: &Shared, call: &DiscordCall) -> Result<Value, String> {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let Some(line) = discord::command(id, call) else {
        return Ok(Value::Null);
    };
    let (to, answer) = mpsc::channel();
    let pending = Arc::clone(&lock(state).pending);
    lock(&pending).insert(id, to);
    if let Err(err) = send(state, &line) {
        lock(&pending).remove(&id);
        return Err(err);
    }
    let result = answer
        .recv_timeout(ANSWER)
        .unwrap_or_else(|_| Err("Discord did not answer".to_string()));
    lock(&pending).remove(&id);
    result
}

fn call(state: &Shared, call: DiscordCall) -> Result<Value, String> {
    match call {
        DiscordCall::State => serde_json::to_value(&lock(state).discord).map_err(|err| err.to_string()),
        other => ask(state, &other),
    }
}

/// Shows a notification of the shell and says the number it got.
fn notify(
    bus: &Bus,
    title: &str,
    body: &str,
    actions: &[&str],
    critical: bool,
    replaces: u32,
) -> Option<u32> {
    let mut hints: HashMap<&str, Variant<'_>> = HashMap::new();
    hints.insert("urgency", Variant::U8(if critical { 2 } else { 1 }));
    hints.insert("desktop-entry", Variant::from("vesktop"));
    let reply = bus
        .call_method(
            Some(NOTIFICATIONS),
            NOTIFICATIONS_PATH,
            Some(NOTIFICATIONS),
            "Notify",
            &("Discord", replaces, "", title, body, actions, hints, -1i32),
        )
        .ok()?;
    reply.body().deserialize::<u32>().ok()
}

fn close_notification(bus: &Bus, id: u32) {
    let _ = bus.call_method(
        Some(NOTIFICATIONS),
        NOTIFICATIONS_PATH,
        Some(NOTIFICATIONS),
        "CloseNotification",
        &(id,),
    );
}

/// What a line of the plugin means for the notifications.
fn announce(state: &Shared, bus: Option<&Bus>, event: &FromPlugin) {
    let Some(bus) = bus else { return };
    match event {
        FromPlugin::Message(note) => {
            let (title, body) = note.words();
            if let Some(id) = notify(bus, &title, &body, &["default", "", "open", "Open"], false, 0) {
                lock(state).shown.insert(
                    id,
                    Target::Channel(note.channel_id.clone(), note.guild_id.clone()),
                );
            }
        }
        FromPlugin::Ringing(ringing) => {
            let title = if ringing.group {
                format!("{} calls the group", ringing.caller)
            } else {
                format!("{} calls", ringing.caller)
            };
            let actions = ["accept", "Accept", "decline", "Decline"];
            if let Some(id) = notify(bus, &title, "Discord", &actions, true, 0) {
                let mut state = lock(state);
                state.shown.insert(id, Target::Call(ringing.channel_id.clone()));
                state.ringing.insert(ringing.channel_id.clone(), id);
            }
        }
        FromPlugin::Ended {
            channel_id,
            caller,
            reason,
        } => {
            let shown = lock(state).ringing.remove(channel_id);
            if let Some(id) = shown {
                close_notification(bus, id);
                lock(state).shown.remove(&id);
            }
            if reason == "missed" {
                let _ = notify(
                    bus,
                    &format!("Missed call from {caller}"),
                    "Discord",
                    &[],
                    false,
                    0,
                );
            }
        }
        FromPlugin::Me { .. } | FromPlugin::Voice(_) | FromPlugin::Reply { .. } => {}
    }
}

/// One connection of the plugin, until it closes.
fn plugin(stream: UnixStream, state: Shared) {
    let Ok(writer) = stream.try_clone() else { return };
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    lock(&state).plugin = Some((number, Arc::new(Mutex::new(writer))));
    {
        let mut state = lock(&state);
        state.discord.connected = true;
        tell_clients(&mut state);
    }
    eprintln!("tau-bridge-discord: the plugin is connected");
    // what is going on right now, since the shell may have started after Discord
    let _ = send(&state, r#"{"cmd":"state"}"#);
    let bus = Bus::session().ok();
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        let Some(event) = discord::from_plugin(&line) else {
            continue;
        };
        if let FromPlugin::Reply { id, result } = &event {
            let pending = Arc::clone(&lock(&state).pending);
            if let Some(waiting) = lock(&pending).remove(id) {
                let _ = waiting.send(result.clone());
            }
            continue;
        }
        {
            let mut state = lock(&state);
            if discord::take(&mut state.discord, &event) {
                tell_clients(&mut state);
            }
        }
        announce(&state, bus.as_ref(), &event);
    }
    let mut state = lock(&state);
    if state.plugin.as_ref().map(|(now, _)| *now) == Some(number) {
        state.plugin = None;
        state.discord = Discord::default();
        tell_clients(&mut state);
        eprintln!("tau-bridge-discord: the plugin went away");
    }
}

/// Listens for clicks on our notifications' buttons and does what they stand for.
fn clicks(state: Shared) {
    let Ok(bus) = Bus::session() else { return };
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(NOTIFICATIONS)
        .and_then(|rule| rule.member("ActionInvoked"))
        .map(|rule| rule.build());
    let Ok(rule) = rule else { return };
    let Ok(messages) = zbus::blocking::MessageIterator::for_match_rule(rule, &bus, None) else {
        return;
    };
    for message in messages.flatten() {
        let Ok((id, action)) = message.body().deserialize::<(u32, String)>() else {
            continue;
        };
        let target = lock(&state).shown.get(&id).cloned();
        let line = match (target, action.as_str()) {
            (Some(Target::Call(channel)), "accept") => discord::command(0, &DiscordCall::Accept(channel)),
            (Some(Target::Call(channel)), "decline") => discord::command(0, &DiscordCall::Decline(channel)),
            (Some(Target::Channel(channel, guild)), _) => {
                Some(discord::open_channel(&channel, guild.as_deref()))
            }
            _ => None,
        };
        if let Some(line) = line {
            if let Err(err) = send(&state, &line) {
                eprintln!("tau-bridge-discord: {err}");
            }
            lock(&state).shown.remove(&id);
            focus_vesktop();
        }
    }
}

/// Brings Vesktop's window up, for what a click opened in it.
fn focus_vesktop() {
    let _ = std::process::Command::new("hyprctl")
        .args(["dispatch", "hl.dsp.focus({ window = \"class:vesktop\" })"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

fn main() {
    let socket = Endpoint::Discord.socket().unwrap_or_else(|err| fail(err));
    let plugin_socket = socket.with_file_name("discord-plugin.sock");
    let listener = tau_ipc::listen(&socket).unwrap_or_else(|err| fail(err));
    let plugins = tau_ipc::listen(&plugin_socket).unwrap_or_else(|err| fail(err));
    let state: Shared = Arc::default();
    {
        let state = Arc::clone(&state);
        std::thread::spawn(move || {
            for stream in plugins.incoming().flatten() {
                let state = Arc::clone(&state);
                std::thread::spawn(move || plugin(stream, state));
            }
        });
    }
    {
        let state = Arc::clone(&state);
        std::thread::spawn(move || clicks(state));
    }
    for stream in listener.incoming() {
        let Ok(stream) = stream else { break };
        let Ok(mut connection) = Connection::<DiscordCall, DiscordEvent>::new(stream) else {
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
