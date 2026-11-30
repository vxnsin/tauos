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
    /// More than one where a device has several, like a headset and the spare in its base.
    pub batteries: Vec<Battery>,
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
                batteries: vec![Battery {
                    label: None,
                    percent: 75,
                    charging: false
                }],
            }])),
            r#"{"changed":[{"id":"1038:12e0","name":"Arctis Nova Pro Wireless","batteries":[{"label":null,"percent":75,"charging":false}]}]}"#
        );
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
}
