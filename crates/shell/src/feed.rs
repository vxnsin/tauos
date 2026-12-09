//! What the shell is told, as it happens: the time, the state of network, sound and
//! battery, and what `tau shell` asks for.

use std::time::Duration;

use chrono::{Local, Timelike};
use iced::futures::Stream;
use iced::futures::channel::mpsc::{UnboundedSender, unbounded};
use tau_ipc::{
    BatteryCall, BatteryEvent, Client, Connection, Discord, DiscordCall, DiscordEvent, Endpoint, GoxlrCall,
    GoxlrEvent, Mixer, Peripheral, ShellCall, ShellEvent,
};

/// How this machine reaches the network.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Network {
    #[default]
    None,
    Cable,
    /// Wi-Fi, with its signal from 0 to 100.
    Wifi(u8),
}

/// What the status pill shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Status {
    pub network: Network,
    /// The default output's volume from 0 to 1, and whether it is muted. None without one.
    pub volume: Option<(f32, bool)>,
    /// Whether the default microphone is muted. None without one.
    pub mic_muted: Option<bool>,
    /// The battery from 0 to 1, and whether it is charging. None on a machine without one.
    pub battery: Option<(f32, bool)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A new minute: the time and the date, as they are shown.
    Clock {
        time: String,
        date: String,
    },
    Status(Status),
    /// The headsets, mice and controllers with a battery, whenever one of them changes.
    Peripherals(Vec<Peripheral>),
    /// The GoXLR, or None while there is none or its utility does not run.
    Goxlr(Option<Mixer>),
    /// Discord's voice channel and the call that rings, as its bridge says.
    Discord(Discord),
    /// Something asked the shell to open, close or reload.
    Call(ShellCall),
}

/// Follows the battery bridge: its list at once, then every change. Without the bridge
/// the list is empty, and it is asked again a little later.
fn batteries(to: &UnboundedSender<Event>) {
    loop {
        if let Ok(mut bridge) = Client::<BatteryCall, BatteryEvent>::connect(Endpoint::Battery)
            && let Ok(list) = bridge.call::<Vec<Peripheral>>(BatteryCall::Peripherals)
        {
            if to.unbounded_send(Event::Peripherals(list)).is_err() {
                return;
            }
            while let Ok(BatteryEvent::Changed(list)) = bridge.event() {
                if to.unbounded_send(Event::Peripherals(list)).is_err() {
                    return;
                }
            }
            // what the bridge said last is no longer known to be true
            if to.unbounded_send(Event::Peripherals(Vec::new())).is_err() {
                return;
            }
        }
        std::thread::sleep(Duration::from_secs(10));
    }
}

/// Follows the GoXLR bridge the same way.
fn goxlr(to: &UnboundedSender<Event>) {
    loop {
        if let Ok(mut bridge) = Client::<GoxlrCall, GoxlrEvent>::connect(Endpoint::Goxlr)
            && let Ok(mixer) = bridge.call::<Option<Mixer>>(GoxlrCall::Mixer)
        {
            if to.unbounded_send(Event::Goxlr(mixer)).is_err() {
                return;
            }
            while let Ok(GoxlrEvent::Changed(mixer)) = bridge.event() {
                if to.unbounded_send(Event::Goxlr(mixer)).is_err() {
                    return;
                }
            }
            if to.unbounded_send(Event::Goxlr(None)).is_err() {
                return;
            }
        }
        std::thread::sleep(Duration::from_secs(10));
    }
}

/// Follows the Discord bridge the same way.
fn discord(to: &UnboundedSender<Event>) {
    loop {
        if let Ok(mut bridge) = Client::<DiscordCall, DiscordEvent>::connect(Endpoint::Discord)
            && let Ok(now) = bridge.call::<Discord>(DiscordCall::State)
        {
            if to.unbounded_send(Event::Discord(now)).is_err() {
                return;
            }
            while let Ok(DiscordEvent::Changed(now)) = bridge.event() {
                if to.unbounded_send(Event::Discord(now)).is_err() {
                    return;
                }
            }
            if to.unbounded_send(Event::Discord(Discord::default())).is_err() {
                return;
            }
        }
        std::thread::sleep(Duration::from_secs(10));
    }
}

fn clock(to: &UnboundedSender<Event>) {
    loop {
        let now = Local::now();
        let event = Event::Clock {
            time: now.format("%H:%M").to_string(),
            date: now.format("%a %-d %b").to_string(),
        };
        if to.unbounded_send(event).is_err() {
            return;
        }
        // until the minute turns, and a moment more so the new one is surely there
        std::thread::sleep(
            Duration::from_secs(u64::from(60 - now.second().min(59))) + Duration::from_millis(50),
        );
    }
}

/// What `wpctl get-volume` says: `Volume: 0.45` or `Volume: 0.45 [MUTED]`.
pub fn parse_volume(line: &str) -> Option<(f32, bool)> {
    let rest = line.trim().strip_prefix("Volume:")?.trim();
    let volume: f32 = rest.split_whitespace().next()?.parse().ok()?;
    Some((volume, rest.contains("[MUTED]")))
}

fn wpctl(node: &str) -> Option<(f32, bool)> {
    let output = std::process::Command::new("wpctl")
        .args(["get-volume", node])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| parse_volume(&String::from_utf8_lossy(&output.stdout)))
        .flatten()
}

/// The network from what the kernel says about each interface: a cable that is up wins,
/// then a wireless one that is up, with its signal from `/proc/net/wireless`.
pub fn network_in(root: &std::path::Path) -> Network {
    let read = |path: std::path::PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    let mut found = Network::None;
    let Ok(interfaces) = std::fs::read_dir(root.join("sys/class/net")) else {
        return found;
    };
    for interface in interfaces.flatten() {
        let (dir, name) = (
            interface.path(),
            interface.file_name().to_string_lossy().into_owned(),
        );
        if name == "lo" || read(dir.join("operstate")).trim() != "up" {
            continue;
        }
        if !dir.join("wireless").exists() {
            return Network::Cable;
        }
        // `wlan0: 0000   54.  -56.  ...`: the third field is the link quality out of 70
        let quality = read(root.join("proc/net/wireless"))
            .lines()
            .find(|line| line.trim_start().starts_with(&format!("{name}:")))
            .and_then(|line| {
                line.split_whitespace()
                    .nth(2)
                    .map(|q| q.trim_end_matches('.').to_string())
            })
            .and_then(|quality| quality.parse::<f32>().ok())
            .unwrap_or(70.0);
        found = Network::Wifi((quality / 70.0 * 100.0).clamp(0.0, 100.0) as u8);
    }
    found
}

/// The first battery under `/sys/class/power_supply`.
pub fn battery_in(root: &std::path::Path) -> Option<(f32, bool)> {
    let supplies = std::fs::read_dir(root.join("sys/class/power_supply")).ok()?;
    let read = |path: std::path::PathBuf| std::fs::read_to_string(path).unwrap_or_default();
    supplies.flatten().map(|supply| supply.path()).find_map(|dir| {
        (read(dir.join("type")).trim() == "Battery").then_some(())?;
        // a headset or a mouse is the battery bridge's, not the computer's
        (read(dir.join("scope")).trim() != "Device").then_some(())?;
        let level: f32 = read(dir.join("capacity")).trim().parse().ok()?;
        let state = read(dir.join("status"));
        Some((level / 100.0, matches!(state.trim(), "Charging" | "Full")))
    })
}

fn status() -> Status {
    let root = std::path::Path::new("/");
    Status {
        network: network_in(root),
        volume: wpctl("@DEFAULT_AUDIO_SINK@"),
        mic_muted: wpctl("@DEFAULT_AUDIO_SOURCE@").map(|(_, muted)| muted),
        battery: battery_in(root),
    }
}

/// Reports the status whenever it differs from the last one. It looks every few seconds,
/// and at once when `nudge` says the sound server changed something.
fn watch(to: &UnboundedSender<Event>, nudge: &std::sync::mpsc::Receiver<()>) {
    let mut last = None;
    loop {
        let now = status();
        if last != Some(now) {
            if to.unbounded_send(Event::Status(now)).is_err() {
                return;
            }
            last = Some(now);
        }
        let _ = nudge.recv_timeout(Duration::from_secs(3));
    }
}

/// Whether a line of `pactl subscribe` is about a volume: a change on an output, an input
/// or on which of them is the default.
pub fn is_sound_change(line: &str) -> bool {
    line.contains("'change'")
        && ["sink #", "source #", "server"]
            .iter()
            .any(|what| line.contains(what))
}

/// Listens to the sound server and nudges the watcher on every change, so that a volume
/// key shows at once and not at the next look.
fn sound(nudge: &std::sync::mpsc::Sender<()>) {
    use std::io::BufRead;
    let Ok(mut child) = std::process::Command::new("pactl")
        .arg("subscribe")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return;
    };
    if let Some(stdout) = child.stdout.take() {
        for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
            if is_sound_change(&line) && nudge.send(()).is_err() {
                break;
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Listens on the shell's socket and passes every call on. Each client has a thread of
/// its own; a call is answered at once, what it asks for happens when the shell gets to it.
fn calls(to: &UnboundedSender<Event>) {
    let Ok(socket) = Endpoint::Shell.socket() else {
        return;
    };
    let Ok(listener) = tau_ipc::listen(&socket) else {
        return;
    };
    for stream in listener.incoming().flatten() {
        let to = to.clone();
        std::thread::spawn(move || {
            let Ok(mut client) = Connection::<ShellCall, ShellEvent>::new(stream) else {
                return;
            };
            while let Ok(Some(call)) = client.next_call() {
                if to.unbounded_send(Event::Call(call.call)).is_err() {
                    return;
                }
                let _ = client.reply(call.id, Ok::<(), String>(()));
            }
        });
    }
}

/// Everything the shell is told, from now on.
pub fn feed() -> impl Stream<Item = Event> {
    let (to, from) = unbounded();
    let for_clock = to.clone();
    std::thread::spawn(move || clock(&for_clock));
    let for_calls = to.clone();
    std::thread::spawn(move || calls(&for_calls));
    let for_batteries = to.clone();
    std::thread::spawn(move || batteries(&for_batteries));
    let for_goxlr = to.clone();
    std::thread::spawn(move || goxlr(&for_goxlr));
    let for_discord = to.clone();
    std::thread::spawn(move || discord(&for_discord));
    let (nudge, nudged) = std::sync::mpsc::channel();
    std::thread::spawn(move || sound(&nudge));
    std::thread::spawn(move || watch(&to, &nudged));
    from
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_line_is_read_with_and_without_mute() {
        assert_eq!(parse_volume("Volume: 0.45\n"), Some((0.45, false)));
        assert_eq!(parse_volume("Volume: 1.00 [MUTED]"), Some((1.0, true)));
        assert_eq!(parse_volume("no such node"), None);
    }

    #[test]
    fn only_volume_changes_wake_the_watcher() {
        assert!(is_sound_change("Event 'change' on sink #52"));
        assert!(is_sound_change("Event 'change' on source #53"));
        assert!(is_sound_change("Event 'change' on server #4294967295"));
        assert!(!is_sound_change("Event 'new' on sink-input #88"));
        assert!(!is_sound_change("Event 'change' on client #70"));
    }

    #[test]
    fn network_and_battery_come_from_the_kernels_files() {
        let root = std::env::temp_dir().join(format!("tau-shell-{}-feed", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        assert_eq!(network_in(&root), Network::None);
        assert_eq!(battery_in(&root), None);

        write("sys/class/net/lo/operstate", "unknown\n");
        write("sys/class/net/wlan0/operstate", "up\n");
        write("sys/class/net/wlan0/wireless/x", "");
        write(
            "proc/net/wireless",
            "Inter-| sta-|   Quality\n face | tus | link level noise\n wlan0: 0000   35.  -75.  -256\n",
        );
        assert_eq!(network_in(&root), Network::Wifi(50));
        write("sys/class/net/enp3s0/operstate", "up\n");
        assert_eq!(network_in(&root), Network::Cable);

        write("sys/class/power_supply/AC/type", "Mains\n");
        write("sys/class/power_supply/hidpp_battery_0/type", "Battery\n");
        write("sys/class/power_supply/hidpp_battery_0/scope", "Device\n");
        write("sys/class/power_supply/hidpp_battery_0/capacity", "90\n");
        write("sys/class/power_supply/BAT0/type", "Battery\n");
        write("sys/class/power_supply/BAT0/capacity", "42\n");
        write("sys/class/power_supply/BAT0/status", "Discharging\n");
        assert_eq!(battery_in(&root), Some((0.42, false)));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
