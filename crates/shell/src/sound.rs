//! What plays sound and where it goes: the outputs and the apps on them, read from
//! PipeWire through `pactl`, and the routes an app can be moved between. With a GoXLR
//! they are its channels, with the virtual channels theirs, and else the outputs.

use std::time::Duration;

use iced::futures::Stream;
use iced::futures::channel::mpsc::{UnboundedSender, unbounded};
use serde_json::Value;

/// The order the channels are shown in.
const CHANNELS: [&str; 4] = ["Game", "Chat", "Music", "System"];
/// The node names the virtual channels have, from the tau-channels package.
const VIRTUAL: &str = "tau.channel.";

/// An output: a real one, or a channel that passes on to one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sink {
    pub index: u32,
    pub name: String,
    pub description: String,
    pub volume: u8,
    pub muted: bool,
}

/// An app that plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Playing {
    pub index: u32,
    pub app: String,
    /// What it plays, like the song or the call.
    pub media: String,
    pub sink: u32,
    pub volume: u8,
    pub muted: bool,
    /// It is there but plays nothing right now.
    pub idle: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sound {
    pub sinks: Vec<Sink>,
    pub playing: Vec<Playing>,
}

/// What the apps are moved between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Routing {
    Goxlr,
    Channels,
    Outputs,
}

fn percent(value: &Value) -> u8 {
    // every channel of the stream has its own; the first stands for them
    value
        .as_object()
        .and_then(|channels| channels.values().next())
        .and_then(|channel| channel.get("value_percent"))
        .and_then(Value::as_str)
        .and_then(|text| text.trim_end_matches('%').trim().parse::<u32>().ok())
        .map_or(0, |percent| percent.min(150) as u8)
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// What `pactl -f json list sinks` says.
pub fn parse_sinks(json: &str) -> Vec<Sink> {
    let Ok(Value::Array(sinks)) = serde_json::from_str(json) else {
        return Vec::new();
    };
    sinks
        .iter()
        .filter_map(|sink| {
            Some(Sink {
                index: u32::try_from(sink.get("index")?.as_u64()?).ok()?,
                name: text(sink, "name"),
                description: text(sink, "description"),
                volume: percent(sink.get("volume")?),
                muted: sink.get("mute").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect()
}

/// What `pactl -f json list sink-inputs` says. Only what an app plays: the virtual
/// channels' own streams to the output are not an app.
pub fn parse_playing(json: &str) -> Vec<Playing> {
    let Ok(Value::Array(streams)) = serde_json::from_str(json) else {
        return Vec::new();
    };
    streams
        .iter()
        .filter_map(|stream| {
            let properties = stream.get("properties")?;
            if text(properties, "node.name").starts_with(VIRTUAL) {
                return None;
            }
            let app = [
                text(properties, "application.name"),
                text(properties, "application.process.binary"),
                text(properties, "node.name"),
            ]
            .into_iter()
            .find(|name| !name.is_empty())?;
            Some(Playing {
                index: u32::try_from(stream.get("index")?.as_u64()?).ok()?,
                app,
                media: text(properties, "media.name"),
                sink: u32::try_from(stream.get("sink")?.as_u64()?).ok()?,
                volume: percent(stream.get("volume")?),
                muted: stream.get("mute").and_then(Value::as_bool).unwrap_or(false),
                idle: stream.get("corked").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect()
}

/// Which channel a sink is, by the word for it in its name: `Game`, `Chat`, …
fn channel_of(sink: &Sink) -> Option<&'static str> {
    let words = format!("{} {}", sink.name, sink.description).to_lowercase();
    CHANNELS
        .into_iter()
        .find(|channel| words.contains(&channel.to_lowercase()))
}

fn is_goxlr(sink: &Sink) -> bool {
    format!("{} {}", sink.name, sink.description)
        .to_lowercase()
        .contains("goxlr")
}

fn is_virtual(sink: &Sink) -> bool {
    sink.name.starts_with(VIRTUAL)
}

/// Channels in their order, the first sink found for each.
fn in_order<'a>(sinks: impl Iterator<Item = &'a Sink> + Clone) -> Vec<&'a Sink> {
    CHANNELS
        .into_iter()
        .filter_map(|channel| sinks.clone().find(|sink| channel_of(sink) == Some(channel)))
        .collect()
}

impl Sound {
    /// The GoXLR's channels as outputs, where its utility made them.
    pub fn goxlr_channels(&self) -> Vec<&Sink> {
        in_order(self.sinks.iter().filter(|sink| is_goxlr(sink)))
    }

    /// The virtual channels, where tau-channels made them.
    pub fn channels(&self) -> Vec<&Sink> {
        in_order(self.sinks.iter().filter(|sink| is_virtual(sink)))
    }

    pub fn routing(&self) -> Routing {
        if !self.goxlr_channels().is_empty() {
            Routing::Goxlr
        } else if !self.channels().is_empty() {
            Routing::Channels
        } else {
            Routing::Outputs
        }
    }

    /// What an app can be put on, in order.
    pub fn routes(&self) -> Vec<&Sink> {
        match self.routing() {
            Routing::Goxlr => self.goxlr_channels(),
            Routing::Channels => self.channels(),
            Routing::Outputs => self
                .sinks
                .iter()
                .filter(|sink| !is_virtual(sink) && !is_goxlr(sink))
                .collect(),
        }
    }

    /// What the app's chip says: its channel, its output, or that it is on neither.
    pub fn route_label(&self, playing: &Playing) -> String {
        let Some(sink) = self.sinks.iter().find(|sink| sink.index == playing.sink) else {
            return "not routed".to_string();
        };
        match self.routing() {
            Routing::Goxlr | Routing::Channels => channel_of(sink)
                .filter(|_| self.routes().iter().any(|route| route.index == sink.index))
                .map_or_else(|| "not routed".to_string(), str::to_string),
            Routing::Outputs => sink.description.clone(),
        }
    }

    /// The route after the one the app is on, the first for one on none.
    pub fn next_route(&self, playing: &Playing) -> Option<&Sink> {
        let routes = self.routes();
        let at = routes.iter().position(|route| route.index == playing.sink);
        match at {
            Some(at) => routes.get((at + 1) % routes.len()).copied(),
            None => routes.first().copied(),
        }
    }
}

pub fn move_to(playing: u32, sink: &str) -> Vec<String> {
    vec!["move-sink-input".into(), playing.to_string(), sink.into()]
}

pub fn playing_volume(playing: u32, percent: u8) -> Vec<String> {
    vec![
        "set-sink-input-volume".into(),
        playing.to_string(),
        format!("{percent}%"),
    ]
}

pub fn playing_mute(playing: u32) -> Vec<String> {
    vec!["set-sink-input-mute".into(), playing.to_string(), "toggle".into()]
}

pub fn sink_volume(sink: &str, percent: u8) -> Vec<String> {
    vec!["set-sink-volume".into(), sink.into(), format!("{percent}%")]
}

pub fn sink_mute(sink: &str) -> Vec<String> {
    vec!["set-sink-mute".into(), sink.into(), "toggle".into()]
}

fn pactl(args: &[&str]) -> Option<String> {
    let output = std::process::Command::new("pactl")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Reads it now. Not from the thread that draws.
pub fn read() -> Option<Sound> {
    Some(Sound {
        sinks: parse_sinks(&pactl(&["-f", "json", "list", "sinks"])?),
        playing: parse_playing(&pactl(&["-f", "json", "list", "sink-inputs"])?),
    })
}

/// Whether a line of `pactl subscribe` is about an app or an output.
pub fn is_change(line: &str) -> bool {
    ["sink-input #", "sink #"].iter().any(|what| line.contains(what))
}

fn nudges(nudge: &std::sync::mpsc::Sender<()>) {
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
            if is_change(&line) && nudge.send(()).is_err() {
                break;
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn follow(to: &UnboundedSender<Sound>, nudged: &std::sync::mpsc::Receiver<()>) {
    let mut last = None;
    loop {
        let now = read().unwrap_or_default();
        if last.as_ref() != Some(&now) {
            if to.unbounded_send(now.clone()).is_err() {
                return;
            }
            last = Some(now);
        }
        let _ = nudged.recv_timeout(Duration::from_secs(2));
        // a burst of changes is one look
        while nudged.try_recv().is_ok() {}
    }
}

/// The sound as it changes, for as long as it is listened to.
pub fn watch() -> impl Stream<Item = Sound> {
    let (to, from) = unbounded();
    let (nudge, nudged) = std::sync::mpsc::channel();
    std::thread::spawn(move || nudges(&nudge));
    std::thread::spawn(move || follow(&to, &nudged));
    from
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(percent: u8) -> String {
        format!(
            r#"{{"front-left":{{"value":0,"value_percent":"{percent}%","db":"0 dB"}},"front-right":{{"value":0,"value_percent":"{percent}%","db":"0 dB"}}}}"#
        )
    }

    fn sinks(list: &[(u32, &str, &str)]) -> String {
        let items: Vec<String> = list
            .iter()
            .map(|(index, name, description)| {
                format!(
                    r#"{{"index":{index},"state":"RUNNING","name":"{name}","description":"{description}","mute":false,"volume":{}}}"#,
                    volume(80)
                )
            })
            .collect();
        format!("[{}]", items.join(","))
    }

    const PLAYING: &str = r#"[
      {"index":76,"sink":61,"corked":false,"mute":false,"volume":{"front-left":{"value_percent":"70%"}},
       "properties":{"application.name":"Spotify","media.name":"Veridis Quo","node.name":"spotify"}},
      {"index":80,"sink":62,"corked":true,"mute":true,"volume":{"mono":{"value_percent":"100%"}},
       "properties":{"application.process.binary":"firefox","node.name":"Firefox"}},
      {"index":90,"sink":61,"corked":false,"mute":false,"volume":{"front-left":{"value_percent":"100%"}},
       "properties":{"node.name":"tau.channel.game.out"}}
    ]"#;

    #[test]
    fn pactl_json_is_read() {
        let sinks = parse_sinks(&sinks(&[(
            61,
            "alsa_output.usb-arctis",
            "Arctis Nova Pro Wireless",
        )]));
        assert_eq!(sinks[0].description, "Arctis Nova Pro Wireless");
        assert_eq!(sinks[0].volume, 80);
        let playing = parse_playing(PLAYING);
        assert_eq!(playing.len(), 2, "a channel's own stream is no app");
        assert_eq!(
            (
                playing[0].app.as_str(),
                playing[0].media.as_str(),
                playing[0].volume
            ),
            ("Spotify", "Veridis Quo", 70)
        );
        assert_eq!(playing[1].app, "firefox");
        assert!(playing[1].idle && playing[1].muted);
        assert!(parse_sinks("not json").is_empty());
    }

    #[test]
    fn routes_are_the_goxlr_the_channels_or_the_outputs() {
        let outputs = Sound {
            sinks: parse_sinks(&sinks(&[
                (61, "alsa.arctis", "Arctis"),
                (62, "alsa.speakers", "Speakers"),
            ])),
            playing: parse_playing(PLAYING),
        };
        assert_eq!(outputs.routing(), Routing::Outputs);
        assert_eq!(outputs.route_label(&outputs.playing[0]), "Arctis");
        assert_eq!(
            outputs.next_route(&outputs.playing[0]).unwrap().name,
            "alsa.speakers"
        );
        assert_eq!(
            outputs.next_route(&outputs.playing[1]).unwrap().name,
            "alsa.arctis"
        );

        let channels = Sound {
            sinks: parse_sinks(&sinks(&[
                (61, "alsa.arctis", "Arctis"),
                (70, "tau.channel.system", "System"),
                (71, "tau.channel.music", "Music"),
                (72, "tau.channel.game", "Game"),
                (73, "tau.channel.chat", "Chat"),
            ])),
            playing: vec![],
        };
        assert_eq!(channels.routing(), Routing::Channels);
        let order: Vec<&str> = channels
            .routes()
            .iter()
            .map(|sink| sink.description.as_str())
            .collect();
        assert_eq!(order, ["Game", "Chat", "Music", "System"]);
        let mut spotify = parse_playing(PLAYING).remove(0);
        assert_eq!(
            channels.route_label(&spotify),
            "not routed",
            "on the output itself"
        );
        spotify.sink = 71;
        assert_eq!(channels.route_label(&spotify), "Music");
        assert_eq!(channels.next_route(&spotify).unwrap().description, "System");

        let goxlr = Sound {
            sinks: parse_sinks(&sinks(&[
                (70, "tau.channel.game", "Game"),
                (80, "alsa_output.goxlr.system", "GoXLR System"),
                (81, "alsa_output.goxlr.chat", "GoXLR Chat"),
            ])),
            playing: vec![],
        };
        assert_eq!(
            goxlr.routing(),
            Routing::Goxlr,
            "the GoXLR wins over the virtual channels"
        );
        assert_eq!(goxlr.routes().len(), 2);
    }

    #[test]
    fn commands_and_changes() {
        assert_eq!(
            move_to(76, "tau.channel.music"),
            ["move-sink-input", "76", "tau.channel.music"]
        );
        assert_eq!(playing_volume(76, 40), ["set-sink-input-volume", "76", "40%"]);
        assert_eq!(
            sink_volume("tau.channel.game", 90),
            ["set-sink-volume", "tau.channel.game", "90%"]
        );
        assert!(is_change("Event 'new' on sink-input #88"));
        assert!(is_change("Event 'change' on sink #61"));
        assert!(!is_change("Event 'change' on source #53"));
    }
}
