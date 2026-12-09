use serde::{Deserialize, Serialize};
pub use tau_config::Layout;

/// The parts of the shell that open and close.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    Launcher,
    ControlCenter,
    Dashboard,
    Notifications,
    Overview,
    Hotkeys,
    PowerMenu,
}

impl Part {
    pub const ALL: [Part; 7] = [
        Part::Launcher,
        Part::ControlCenter,
        Part::Dashboard,
        Part::Notifications,
        Part::Overview,
        Part::Hotkeys,
        Part::PowerMenu,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Part::Launcher => "launcher",
            Part::ControlCenter => "control-center",
            Part::Dashboard => "dashboard",
            Part::Notifications => "notifications",
            Part::Overview => "overview",
            Part::Hotkeys => "hotkeys",
            Part::PowerMenu => "power-menu",
        }
    }

    pub fn from_name(name: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|part| part.name() == name)
    }
}

/// Calls the shell takes. All of them answer with nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShellCall {
    Toggle(Part),
    Open(Part),
    Close(Part),
    /// Read the theme and the settings again.
    Reload,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShellEvent {
    Opened(Part),
    Closed(Part),
}

/// Calls the canvas takes. Positions are canvas pixels; `monitor` names the screen whose
/// canvas is meant, without it the focused one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CanvasCall {
    /// Move the view by that much.
    Pan {
        dx: f64,
        dy: f64,
        monitor: Option<String>,
    },
    /// Put that point in the middle of the screen.
    LookAt {
        x: f64,
        y: f64,
        monitor: Option<String>,
    },
    /// Focus the window and bring it to the middle.
    Select {
        address: String,
    },
    /// Bring the window into the focused view, from another monitor too.
    Summon {
        address: String,
    },
    /// Put the window's top left corner there. `drop` ends a drag: only then may the
    /// window change monitors.
    MoveTo {
        address: String,
        x: f64,
        y: f64,
        monitor: Option<String>,
        drop: bool,
    },
    ResizeTo {
        address: String,
        width: f64,
        height: f64,
    },
    Fullscreen {
        address: String,
    },
    Close {
        address: String,
    },
    /// Back to where the canvas started.
    Home,
    /// Every window into a grid around the middle.
    Tidy,
}

/// Calls the daemon takes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DaemonCall {
    /// Answers with the theme's id.
    Theme,
    SetTheme(String),
    /// Answers with the layout.
    Layout,
    SetLayout(Layout),
    /// Answers with whether game mode is on.
    GameMode,
    SetGameMode(bool),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DaemonEvent {
    ThemeChanged(String),
    LayoutChanged(Layout),
    GameModeChanged(bool),
}

/// A headset, mouse, controller or anything else with a battery that is not the
/// computer's own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Peripheral {
    /// `vendor:product` in hex when known, else the kernel's name for it.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: Kind,
    /// More than one where a device has several, like a headset and the spare in its base.
    pub batteries: Vec<Battery>,
}

/// What sort of device it is, for the icon it gets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    #[default]
    Other,
    Mouse,
    Keyboard,
    Headset,
    Controller,
}

impl Kind {
    /// The Material Symbols icon it is shown with.
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Mouse => "mouse",
            Kind::Keyboard => "keyboard",
            Kind::Headset => "headphones",
            Kind::Controller => "sports_esports",
            Kind::Other => "devices_other",
        }
    }

    /// A guess from the name, for a device that says nothing else about itself.
    pub fn guess(name: &str) -> Kind {
        let name = name.to_lowercase();
        let any = |words: &[&str]| words.iter().any(|word| name.contains(word));
        if any(&[
            "controller",
            "dualsense",
            "dualshock",
            "joy-con",
            "gamepad",
            "8bitdo",
        ]) {
            Kind::Controller
        } else if any(&["keyboard", "keys"]) {
            Kind::Keyboard
        } else if any(&["mouse", "rival", "aerox", "prime", "g502", "mx master", "viper"]) {
            Kind::Mouse
        } else if any(&[
            "headset",
            "headphone",
            "arctis",
            "cloud",
            "wh-1000",
            "buds",
            "airpods",
        ]) {
            Kind::Headset
        } else {
            Kind::Other
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Battery {
    pub label: Option<String>,
    pub percent: u8,
    pub charging: bool,
}

/// Calls the battery bridge takes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BatteryCall {
    /// Answers with every peripheral that has a battery right now.
    Peripherals,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BatteryEvent {
    /// The whole list again, whenever a level, a charger or a device came or went.
    Changed(Vec<Peripheral>),
}

/// A GoXLR as its utility reports it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mixer {
    pub serial: String,
    /// A Mini, with no fader for System.
    pub mini: bool,
    /// A to D, in their order on the device.
    pub faders: Vec<Fader>,
    /// Every channel's volume from 0 to 100, by the utility's name like `System`.
    pub volumes: std::collections::BTreeMap<String, u8>,
}

/// One of the four faders. Where it stands is its channel's volume: software cannot move
/// it, only mute it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fader {
    /// `A` to `D`.
    pub name: String,
    /// The channel on it, like `Mic`, `Chat`, `Music` or `Game`.
    pub channel: String,
    pub percent: u8,
    pub muted: bool,
}

/// Calls the GoXLR bridge takes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GoxlrCall {
    /// Answers with the mixer, or nothing while there is none.
    Mixer,
    SetMute {
        fader: String,
        muted: bool,
    },
    /// For a channel without a fader, like `System` on a Mini.
    SetVolume {
        channel: String,
        percent: u8,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GoxlrEvent {
    Changed(Option<Mixer>),
}

/// What Spotify plays, as its client or MPRIS says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// A web address of the cover, or nothing.
    pub art: String,
    /// `spotify:track:…`, empty where MPRIS did not say.
    pub uri: String,
    /// Seconds.
    pub length: u32,
}

/// Spotify's player while Spotify runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playback {
    pub playing: bool,
    pub track: Option<Track>,
    pub shuffle: bool,
    pub repeat: Repeat,
    /// The track is in the liked songs. Only the Spicetify extension knows.
    pub liked: bool,
    /// The Spicetify extension is connected: search, queue and like work. Without it
    /// only what MPRIS offers does.
    pub client: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Repeat {
    #[default]
    Off,
    /// The whole album or playlist.
    Context,
    Track,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ItemKind {
    Track,
    Artist,
    Album,
    Playlist,
}

/// One search result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub kind: ItemKind,
    pub uri: String,
    pub title: String,
    /// The artist and album of a track, the owner of a playlist.
    pub subtitle: String,
    /// A web address of its picture, or nothing.
    #[serde(default)]
    pub image: String,
    /// Seconds, for a track.
    #[serde(default)]
    pub length: u32,
}

/// What Spotify's player can be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Control {
    PlayPause,
    Next,
    Previous,
    Shuffle,
    Repeat,
    Like,
}

/// Calls the Spotify bridge takes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpotifyCall {
    /// Answers with the player, or nothing while Spotify does not run.
    Playback,
    /// Answers with what Spotify's own search finds. Needs the Spicetify extension.
    Search(String),
    /// Play a track, album, artist or playlist, or put a track in the queue.
    Play {
        uri: String,
        queue: bool,
    },
    Control(Control),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpotifyEvent {
    Changed(Option<Playback>),
}

/// Someone in the voice channel.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub name: String,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub you: bool,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub deafened: bool,
    #[serde(default)]
    pub speaking: bool,
}

/// The voice channel or call one is in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Voice {
    pub channel_id: String,
    /// The channel's name, or the people of a call.
    pub channel: String,
    /// The server, empty for a call.
    pub guild: String,
    pub members: Vec<Member>,
}

/// A call that rings right now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ringing {
    pub channel_id: String,
    pub caller: String,
    pub avatar: String,
    pub group: bool,
}

/// What the shell shows of Discord.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discord {
    /// The Vencord plugin is connected.
    pub connected: bool,
    pub muted: bool,
    pub deafened: bool,
    pub voice: Option<Voice>,
    pub ringing: Option<Ringing>,
}

/// A direct message, a group or a friend nobody wrote to yet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contact {
    /// Empty for a group.
    #[serde(default)]
    pub user_id: String,
    /// None for a friend without a message yet.
    #[serde(default)]
    pub channel_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub group: bool,
    #[serde(default)]
    pub unread: bool,
    #[serde(default)]
    pub mentions: u32,
}

/// Calls the Discord bridge takes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DiscordCall {
    /// Answers with what the shell shows.
    State,
    /// Answers with the direct messages, newest first, then the friends.
    Contacts,
    OpenDm {
        user_id: String,
        channel_id: Option<String>,
    },
    Call {
        user_id: String,
        channel_id: Option<String>,
    },
    SendDm {
        user_id: String,
        channel_id: Option<String>,
        text: String,
    },
    /// Join the call that rings in that channel.
    Accept(String),
    Decline(String),
    ToggleMute,
    ToggleDeafen,
    LeaveVoice,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DiscordEvent {
    Changed(Discord),
}

/// An installed game of the Steam library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub app_id: u32,
    pub name: String,
    /// When it was played last, in seconds since 1970; 0 for never.
    pub last_played: u64,
}

/// Calls the Steam bridge takes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SteamCall {
    /// Answers with the installed games, the one played last first.
    Games,
    /// Starts a game through Steam.
    Play(u32),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SteamEvent {
    Changed(Vec<Game>),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json<T: Serialize>(value: &T) -> String {
        serde_json::to_string(value).unwrap()
    }

    #[test]
    fn calls_read_well_on_the_wire() {
        assert_eq!(
            json(&ShellCall::Toggle(Part::ControlCenter)),
            r#"{"toggle":"control-center"}"#
        );
        assert_eq!(json(&ShellCall::Reload), r#""reload""#);
        assert_eq!(
            json(&DaemonCall::SetLayout(Layout::Canvas)),
            r#"{"set-layout":"canvas"}"#
        );
        assert_eq!(
            json(&CanvasCall::Pan {
                dx: 960.0,
                dy: 0.0,
                monitor: None
            }),
            r#"{"pan":{"dx":960.0,"dy":0.0,"monitor":null}}"#
        );
        assert_eq!(
            json(&DaemonEvent::GameModeChanged(true)),
            r#"{"game-mode-changed":true}"#
        );
        assert_eq!(json(&BatteryCall::Peripherals), r#""peripherals""#);
        assert_eq!(
            json(&BatteryEvent::Changed(vec![Peripheral {
                id: "1038:12e0".into(),
                name: "Arctis Nova Pro Wireless".into(),
                kind: Kind::Headset,
                batteries: vec![Battery {
                    label: None,
                    percent: 75,
                    charging: false
                }],
            }])),
            r#"{"changed":[{"id":"1038:12e0","name":"Arctis Nova Pro Wireless","kind":"headset","batteries":[{"label":null,"percent":75,"charging":false}]}]}"#
        );
    }

    #[test]
    fn the_app_bridges_read_well_on_the_wire() {
        assert_eq!(json(&SpotifyCall::Search("lofi".into())), r#"{"search":"lofi"}"#);
        assert_eq!(
            json(&SpotifyCall::Control(Control::PlayPause)),
            r#"{"control":"play-pause"}"#
        );
        assert_eq!(
            json(&SpotifyCall::Play {
                uri: "spotify:track:1".into(),
                queue: true
            }),
            r#"{"play":{"uri":"spotify:track:1","queue":true}}"#
        );
        let item: Item = serde_json::from_str(
            r#"{"kind":"playlist","uri":"spotify:playlist:2","title":"Mix","subtitle":"you"}"#,
        )
        .unwrap();
        assert_eq!(
            (item.kind, item.length, item.image.as_str()),
            (ItemKind::Playlist, 0, "")
        );
        assert_eq!(json(&DiscordCall::ToggleMute), r#""toggle-mute""#);
        assert_eq!(json(&DiscordCall::Accept("42".into())), r#"{"accept":"42"}"#);
        assert_eq!(json(&SteamCall::Play(570)), r#"{"play":570}"#);
        let contact: Contact = serde_json::from_str(r#"{"name":"Ana","channel_id":"7"}"#).unwrap();
        assert_eq!(contact.channel_id.as_deref(), Some("7"));
        assert!(!contact.group);
    }

    #[test]
    fn names_match_the_wire() {
        for part in Part::ALL {
            assert_eq!(json(&part), format!("\"{}\"", part.name()));
            assert_eq!(Part::from_name(part.name()), Some(part));
        }
        for layout in Layout::ALL {
            assert_eq!(json(&layout), format!("\"{}\"", layout.name()));
            assert_eq!(Layout::from_name(layout.name()), Some(layout));
        }
        assert_eq!(Part::from_name("nope"), None);
    }

    #[test]
    fn kinds_from_names_and_an_old_bridge_without_one() {
        assert_eq!(Kind::guess("DualSense"), Kind::Controller);
        assert_eq!(Kind::guess("8BitDo Ultimate 2 Wireless"), Kind::Controller);
        assert_eq!(Kind::guess("MX Keys"), Kind::Keyboard);
        assert_eq!(Kind::guess("Rival 3 Wireless"), Kind::Mouse);
        assert_eq!(Kind::guess("Arctis Nova Pro Wireless"), Kind::Headset);
        assert_eq!(Kind::guess("HyperX Cloud II Wireless"), Kind::Headset);
        assert_eq!(Kind::guess("Pixel Watch"), Kind::Other);
        let old: Peripheral = serde_json::from_str(r#"{"id":"x","name":"y","batteries":[]}"#).unwrap();
        assert_eq!(old.kind, Kind::Other);
    }
}
