//! What the bar shows, as it changes: the time, and the state of network, sound and
//! battery.

use std::time::Duration;

use chrono::{Local, Timelike};
use iced::futures::Stream;
use iced::futures::channel::mpsc::{UnboundedSender, unbounded};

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

fn watch(to: &UnboundedSender<Event>) {
    let mut last = None;
    loop {
        let now = status();
        if last != Some(now) {
            if to.unbounded_send(Event::Status(now)).is_err() {
                return;
            }
            last = Some(now);
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Everything the bar is told, from now on.
pub fn feed() -> impl Stream<Item = Event> {
    let (to, from) = unbounded();
    let for_clock = to.clone();
    std::thread::spawn(move || clock(&for_clock));
    std::thread::spawn(move || watch(&to));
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
        write("sys/class/power_supply/BAT0/type", "Battery\n");
        write("sys/class/power_supply/BAT0/capacity", "42\n");
        write("sys/class/power_supply/BAT0/status", "Discharging\n");
        assert_eq!(battery_in(&root), Some((0.42, false)));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
