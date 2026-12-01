//! The control center: quick settings in a drawer out of the right edge. Tiles that switch
//! things, the volume and the brightness, and on a tab of their own the batteries of
//! headsets, mice and controllers.

use std::path::Path;
use std::time::{Duration, Instant};

use iced::widget::{Row, column, container, row, text};
use iced::{Alignment, Fill};
use tau_config::Batteries;
use tau_ipc::{Client, DaemonCall, DaemonEvent, Endpoint, GoxlrCall, GoxlrEvent, Mixer, Peripheral};
use tau_ui::drawer::{Edge, Shape, Slide, drawer};
use tau_ui::widget::{card, icon_button, slider, tabs, tile};
use tau_ui::{Element, control, padding, size, style};

use crate::bar::{network_icon, volume_icon};
use crate::devices;
use crate::feed::{Network, Status};
use crate::goxlr;
use crate::run::said;

/// How wide what is in the drawer is.
const WIDTH: f32 = 394.0;
/// How far below the hole's top corner the drawer starts.
pub const OFFSET: f32 = 70.0;
/// The row of tabs, and the room between it and the tab's page.
const TABS: f32 = 42.0;
const UNDER_TABS: f32 = 14.0;
/// The card's heading above the batteries, and the room under it.
const HEADING: f32 = 18.0;
const UNDER_HEADING: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Quick,
    Devices,
}

/// Which of the two sliders the pointer has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    Volume,
    Brightness,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Tab(Tab),
    Wifi,
    Bluetooth,
    GameMode,
    Mic,
    /// The pointer is over a slider, this far along it.
    Over(Slider, f32),
    Grab(Slider),
    Release,
    /// The mute button of a GoXLR fader, by its name `A` to `D`.
    FaderMute(String),
    /// What the other programs said about this machine.
    Facts(Facts),
}

/// What only other programs know, and take a moment to say.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    /// Whether the Wi-Fi radio is on. None on a machine without Wi-Fi or NetworkManager.
    pub wifi: Option<bool>,
    /// Whether Bluetooth is on. None without an adapter or its service.
    pub bluetooth: Option<bool>,
    /// None while the daemon that knows does not answer.
    pub game_mode: Option<bool>,
}

impl Facts {
    /// Asks them. Not from the thread that draws: each may take up to its time limit.
    pub fn read() -> Facts {
        Facts {
            wifi: said("nmcli", &["radio", "wifi"], LIMIT).map(|state| state.trim() == "enabled"),
            // without its service bluetoothctl waits for good, so it gets told when to stop
            bluetooth: said("bluetoothctl", &["--timeout", "1", "show"], LIMIT)
                .and_then(|text| parse_bluetooth(&text)),
            game_mode: daemon().and_then(|mut daemon| daemon.call(DaemonCall::GameMode).ok()),
        }
    }
}

/// How long a program that is asked something may take, in milliseconds.
const LIMIT: u64 = 1500;

pub struct ControlCenter {
    /// What the bar's feed last said about network and sound.
    pub status: Status,
    wifi: Option<bool>,
    bluetooth: Option<bool>,
    game_mode: Option<bool>,
    /// The screen's brightness from 0 to 1. None without a backlight.
    brightness: Option<f32>,
    /// Where the pointer last was on each slider, and which one it holds.
    over: [f32; 2],
    held: Option<Slider>,
    /// Off for a made-up control center, which must not touch the machine it is shown on.
    real: bool,
    pub tab: Tab,
    peripherals: Vec<Peripheral>,
    goxlr: Option<Mixer>,
    /// When a volume last went to the GoXLR: a slider moves faster than it should be told.
    batteries: Batteries,
    sent: Option<Instant>,
}

/// The brightness of the first backlight under `root` (`/sys/class/backlight`), 0 to 1.
pub fn backlight_in(root: &Path) -> Option<f32> {
    let mut lights: Vec<_> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .collect();
    lights.sort();
    lights.into_iter().find_map(|light| {
        let number = |file: &str| -> Option<f32> {
            std::fs::read_to_string(light.join(file))
                .ok()?
                .trim()
                .parse()
                .ok()
        };
        let (now, max) = (number("brightness")?, number("max_brightness")?);
        (max > 0.0).then(|| (now / max).clamp(0.0, 1.0))
    })
}

/// What `bluetoothctl show` says about the adapter's power.
pub fn parse_bluetooth(text: &str) -> Option<bool> {
    text.lines()
        .find_map(|line| line.trim().strip_prefix("Powered:"))
        .map(|state| state.trim() == "yes")
}

fn daemon() -> Option<Client<DaemonCall, DaemonEvent>> {
    Client::connect(Endpoint::Daemon).ok()
}

impl ControlCenter {
    /// For this machine, with what is known of it so far. It asks nothing that takes
    /// time: newer [`Facts`] are read apart and arrive as a message.
    pub fn open(status: Status, facts: Facts) -> ControlCenter {
        ControlCenter {
            status,
            wifi: facts.wifi,
            bluetooth: facts.bluetooth,
            game_mode: facts.game_mode,
            brightness: backlight_in(Path::new("/sys/class/backlight")),
            over: [0.0; 2],
            held: None,
            real: true,
            tab: Tab::default(),
            peripherals: Vec::new(),
            goxlr: None,
            sent: None,
            batteries: Batteries::default(),
        }
    }

    /// With the devices that have a battery, and the limits they are measured against.
    pub fn with_devices(mut self, peripherals: Vec<Peripheral>, batteries: Batteries) -> ControlCenter {
        self.peripherals = peripherals;
        self.batteries = batteries;
        self
    }

    /// Takes the bridge's newest list.
    pub fn follow_devices(&mut self, peripherals: Vec<Peripheral>) {
        self.peripherals = peripherals;
    }

    /// With the GoXLR, while there is one.
    pub fn with_goxlr(mut self, mixer: Option<Mixer>) -> ControlCenter {
        self.goxlr = mixer;
        self
    }

    /// Takes what the GoXLR bridge says now. Not while the volume is held: the hand is
    /// ahead of the utility.
    pub fn follow_goxlr(&mut self, mixer: Option<Mixer>) {
        if self.held != Some(Slider::Volume) {
            self.goxlr = mixer;
        }
    }

    /// Tells the GoXLR bridge, apart from the drawing.
    fn tell_goxlr(&self, call: GoxlrCall) {
        if self.real {
            std::thread::spawn(move || {
                if let Ok(mut bridge) = Client::<GoxlrCall, GoxlrEvent>::connect(Endpoint::Goxlr) {
                    let _ = bridge.call::<()>(call);
                }
            });
        }
    }

    /// The System channel's volume, where a GoXLR has one: it takes the volume slider.
    fn system(&self) -> Option<u8> {
        self.goxlr.as_ref()?.volumes.get("System").copied()
    }

    fn toggle_fader(&mut self, name: &str) {
        let Some(fader) = self
            .goxlr
            .as_mut()
            .and_then(|mixer| mixer.faders.iter_mut().find(|fader| fader.name == name))
        else {
            return;
        };
        fader.muted = !fader.muted;
        let call = GoxlrCall::SetMute {
            fader: fader.name.clone(),
            muted: fader.muted,
        };
        self.tell_goxlr(call);
    }

    /// A made-up one, for pictures and tests: it shows what it is given and runs nothing.
    pub fn made_up(
        status: Status,
        wifi: Option<bool>,
        bluetooth: Option<bool>,
        game_mode: Option<bool>,
        brightness: Option<f32>,
    ) -> ControlCenter {
        ControlCenter {
            status,
            wifi,
            bluetooth,
            game_mode,
            brightness,
            over: [0.0; 2],
            held: None,
            real: false,
            tab: Tab::default(),
            peripherals: Vec::new(),
            goxlr: None,
            sent: None,
            batteries: Batteries::default(),
        }
    }

    /// Takes what the bar's feed says now. Not while a slider is held: the hand is ahead
    /// of what the sound server reports back.
    pub fn follow(&mut self, status: Status) {
        if self.held.is_none() {
            self.status = status;
        }
    }

    fn run(&self, program: &str, args: &[&str]) {
        if self.real {
            crate::run::start(program, args);
        }
    }

    /// The drawer it lives in: as tall as what this machine has to show on the open tab.
    pub fn shape(&self) -> Shape {
        let page = match self.tab {
            Tab::Quick => {
                let tiles = 3.0 * control::ROW + 2.0 * 8.0;
                let mut height = tiles + 12.0 + control::SLIDER + 16.0 + control::ICON_BUTTON;
                if self.brightness.is_some() {
                    height += 12.0 + control::SLIDER;
                }
                if let Some(mixer) = self.goxlr.as_ref().filter(|mixer| !mixer.faders.is_empty()) {
                    height += 12.0 + goxlr::height(mixer);
                }
                height
            }
            Tab::Devices => {
                2.0 * padding::CARD + HEADING + UNDER_HEADING + devices::height(&self.peripherals)
            }
        };
        let height = TABS + UNDER_TABS + page;
        Shape::new(
            Edge::Right,
            height + 2.0 * padding::DRAWER,
            WIDTH + 2.0 * padding::DRAWER,
        )
    }

    fn set(&mut self, slider: Slider, value: f32) {
        match slider {
            Slider::Volume if self.system().is_some() => {
                let percent = (value * 100.0).round().clamp(0.0, 100.0) as u8;
                if let Some(mixer) = &mut self.goxlr {
                    mixer.volumes.insert("System".to_string(), percent);
                }
                // at most every 60 ms; the last one goes when the slider is let go
                if self
                    .sent
                    .is_none_or(|sent| sent.elapsed() >= Duration::from_millis(60))
                {
                    self.sent = Some(Instant::now());
                    self.tell_goxlr(GoxlrCall::SetVolume {
                        channel: "System".to_string(),
                        percent,
                    });
                }
            }
            Slider::Volume => {
                let muted = self.status.volume.is_some_and(|(_, muted)| muted);
                self.status.volume = Some((value, muted));
                let volume = format!("{value:.2}");
                self.run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &volume]);
            }
            Slider::Brightness => {
                // never all the way dark: a black screen cannot be turned up again
                let value = value.max(0.01);
                self.brightness = Some(value);
                let percent = format!("{}%", (value * 100.0).round() as u32);
                self.run("brightnessctl", &["-q", "-c", "backlight", "set", &percent]);
            }
        }
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::Tab(tab) => self.tab = tab,
            Message::Wifi => {
                if let Some(on) = self.wifi {
                    self.run("nmcli", &["radio", "wifi", if on { "off" } else { "on" }]);
                    self.wifi = Some(!on);
                }
            }
            Message::Bluetooth => {
                if let Some(on) = self.bluetooth {
                    self.run("bluetoothctl", &["power", if on { "off" } else { "on" }]);
                    self.bluetooth = Some(!on);
                }
            }
            Message::GameMode => {
                let Some(on) = self.game_mode else {
                    return;
                };
                if self.real {
                    // the daemon is told apart from the drawing; the tile shows the wish
                    std::thread::spawn(move || {
                        if let Some(mut daemon) = daemon() {
                            let _ = daemon.call::<()>(DaemonCall::SetGameMode(!on));
                        }
                    });
                }
                self.game_mode = Some(!on);
            }
            // with a GoXLR the microphone is the one on its fader
            Message::Mic if self.goxlr.as_ref().and_then(goxlr::mic).is_some() => {
                let name = self
                    .goxlr
                    .as_ref()
                    .and_then(goxlr::mic)
                    .map(|fader| fader.name.clone());
                if let Some(name) = name {
                    self.toggle_fader(&name);
                }
            }
            Message::FaderMute(name) => self.toggle_fader(&name),
            Message::Mic => {
                if let Some(muted) = self.status.mic_muted {
                    self.run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"]);
                    self.status.mic_muted = Some(!muted);
                }
            }
            Message::Over(slider, at) => {
                self.over[slider as usize] = at;
                if self.held == Some(slider) {
                    self.set(slider, at);
                }
            }
            Message::Grab(slider) => {
                self.held = Some(slider);
                self.set(slider, self.over[slider as usize]);
            }
            Message::Release => {
                if self.held == Some(Slider::Volume)
                    && let Some(percent) = self.system()
                {
                    self.tell_goxlr(GoxlrCall::SetVolume {
                        channel: "System".to_string(),
                        percent,
                    });
                }
                self.held = None;
            }
            Message::Facts(facts) => {
                self.wifi = facts.wifi;
                self.bluetooth = facts.bluetooth;
                self.game_mode = facts.game_mode;
            }
        }
    }

    /// The control center, as far out of the edge as `slide` is.
    pub fn view(&self, slide: &Slide) -> Element<'_, Message> {
        let entries = [
            (Tab::Quick, "tune", "Quick"),
            (Tab::Devices, "battery_5_bar", "Devices"),
        ];
        let page = match self.tab {
            Tab::Quick => self.quick(),
            Tab::Devices => card(
                column![
                    container(text("Batteries").size(size::TINY).style(style::text::dim)).height(HEADING),
                    devices::rows(&self.peripherals, &self.batteries),
                ]
                .spacing(UNDER_HEADING),
            )
            .into(),
        };
        let pane = column![
            container(tabs(&entries, self.tab, false, Message::Tab)).center_x(Fill),
            page,
        ]
        .spacing(UNDER_TABS);
        drawer(self.shape().sliding(slide), pane)
    }

    fn quick(&self) -> Element<'_, Message> {
        let status = &self.status;
        let online = status.network != Network::None;
        let network = match (status.network, self.wifi) {
            (Network::Cable, _) => ("lan", "cable".to_string()),
            (Network::Wifi(strength), _) => (network_icon(status.network), format!("Wi-Fi · {strength}%")),
            (Network::None, Some(false)) => ("wifi_off", "Wi-Fi off".to_string()),
            (Network::None, _) => ("signal_wifi_bad", "not connected".to_string()),
        };
        let here = |state: Option<bool>, on: &'static str, off: &'static str| match state {
            Some(true) => on,
            Some(false) => off,
            None => "not here",
        };
        let mic = match self.goxlr.as_ref().and_then(goxlr::mic) {
            Some(fader) => Some(fader.muted),
            None => status.mic_muted,
        };
        let (bluetooth, game) = (self.bluetooth, self.game_mode);
        let bluetooth_icon = if bluetooth == Some(true) {
            "bluetooth"
        } else {
            "bluetooth_disabled"
        };
        let mic_icon = if mic == Some(true) { "mic_off" } else { "mic" };

        let tiles = column![
            row![
                tile(network.0, "Network", network.1, online)
                    .on_press_maybe(self.wifi.map(|_| Message::Wifi)),
                tile(
                    bluetooth_icon,
                    "Bluetooth",
                    here(bluetooth, "on", "off"),
                    bluetooth == Some(true)
                )
                .on_press_maybe(bluetooth.map(|_| Message::Bluetooth)),
            ]
            .spacing(8),
            row![
                // notifications are not built yet, so there is nothing to silence
                tile("do_not_disturb_on", "Silent", "not here", false),
                tile(
                    "sports_esports",
                    "Game mode",
                    here(game, "on", "off"),
                    game == Some(true)
                )
                .on_press_maybe(game.map(|_| Message::GameMode)),
            ]
            .spacing(8),
            row![
                tile("coffee", "Stay awake", "not here", false),
                tile(mic_icon, "Mic mute", here(mic, "muted", "off"), mic == Some(true))
                    .on_press_maybe(mic.map(|_| Message::Mic)),
            ]
            .spacing(8),
        ]
        .spacing(8);

        let (volume, muted) = match self.system() {
            Some(percent) => (f32::from(percent) / 100.0, false),
            None => status.volume.unwrap_or((0.0, false)),
        };
        let mut pane = column![
            tiles,
            row![
                slider(
                    volume_icon(volume, muted),
                    volume,
                    WIDTH - control::ICON_BUTTON - 4.0,
                    |at| Message::Over(Slider::Volume, at),
                    Message::Grab(Slider::Volume),
                    Message::Release
                ),
                // the list of outputs is not built yet
                icon_button("chevron_right", false),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        ]
        .spacing(12);
        if let Some(mixer) = self.goxlr.as_ref().filter(|mixer| !mixer.faders.is_empty()) {
            pane = pane.push(goxlr::card(mixer, Message::FaderMute));
        }
        if let Some(brightness) = self.brightness {
            let name = if brightness < 0.35 {
                "brightness_low"
            } else if brightness < 0.7 {
                "brightness_medium"
            } else {
                "light_mode"
            };
            pane = pane.push(slider(
                name,
                brightness,
                WIDTH,
                |at| Message::Over(Slider::Brightness, at),
                Message::Grab(Slider::Brightness),
                Message::Release,
            ));
        }
        // lock, wallpapers, keyboard, performance, settings: none of them is built yet
        let apps = ["lock", "wallpaper", "keyboard", "monitoring", "settings"]
            .into_iter()
            .map(|name| container(icon_button(name, false)).center_x(Fill).into());
        pane.push(container(Row::with_children(apps).spacing(8)).padding(iced::Padding::ZERO.top(4)))
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status() -> Status {
        Status {
            network: Network::Cable,
            volume: Some((0.5, false)),
            mic_muted: Some(false),
            battery: None,
        }
    }

    #[test]
    fn what_the_tools_print_is_read() {
        let root = std::env::temp_dir().join(format!("tau-shell-{}-light", std::process::id()));
        let light = root.join("intel_backlight");
        std::fs::create_dir_all(&light).unwrap();
        assert_eq!(backlight_in(&root), None, "a backlight that says nothing");
        std::fs::write(light.join("brightness"), "300\n").unwrap();
        std::fs::write(light.join("max_brightness"), "960\n").unwrap();
        assert_eq!(backlight_in(&root), Some(0.3125));
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(backlight_in(&root), None, "no backlight at all");
        assert_eq!(
            parse_bluetooth("Controller AA:BB\n\tPowered: yes\n\tPairable: no\n"),
            Some(true)
        );
        assert_eq!(parse_bluetooth("Controller AA:BB\n\tPowered: no\n"), Some(false));
        assert_eq!(parse_bluetooth("No default controller available\n"), None);
    }

    #[test]
    fn a_slider_follows_the_pointer_only_while_it_is_held() {
        let mut center = ControlCenter::made_up(status(), None, None, None, None);
        center.update(Message::Over(Slider::Volume, 0.8));
        assert_eq!(
            center.status.volume,
            Some((0.5, false)),
            "passing over changes nothing"
        );
        center.update(Message::Grab(Slider::Volume));
        assert_eq!(
            center.status.volume,
            Some((0.8, false)),
            "a press takes the place it was made at"
        );
        center.update(Message::Over(Slider::Volume, 0.3));
        assert_eq!(center.status.volume, Some((0.3, false)));
        center.update(Message::Release);
        center.update(Message::Over(Slider::Volume, 0.9));
        assert_eq!(center.status.volume, Some((0.3, false)));
    }

    #[test]
    fn the_drawer_grows_with_a_backlight_and_only_what_is_there_switches() {
        let mut center = ControlCenter::made_up(status(), None, None, None, None);
        let without = center.shape().along;
        center.brightness = Some(0.5);
        assert_eq!(center.shape().along, without + 60.0);
        assert_eq!(center.shape().across, 430.0);

        // the devices tab is as tall as its rows, whatever the quick one needs
        center.update(Message::Tab(Tab::Devices));
        let empty = center.shape().along;
        let mouse = Peripheral {
            id: "1038:1872".into(),
            name: "Rival 3 Wireless".into(),
            kind: tau_ipc::Kind::Mouse,
            batteries: vec![tau_ipc::Battery {
                label: None,
                percent: 73,
                charging: false,
            }],
        };
        center.follow_devices(vec![mouse.clone(), mouse]);
        assert_eq!(
            center.shape().along,
            empty - devices::EMPTY + 2.0 * devices::ROW + devices::GAP
        );

        center.update(Message::Wifi);
        center.update(Message::Bluetooth);
        center.update(Message::GameMode);
        assert_eq!(
            (center.wifi, center.bluetooth, center.game_mode),
            (None, None, None)
        );

        let mut center = ControlCenter::made_up(status(), Some(true), Some(false), Some(false), None);
        center.update(Message::Wifi);
        center.update(Message::Bluetooth);
        center.update(Message::GameMode);
        center.update(Message::Mic);
        assert_eq!(
            (center.wifi, center.bluetooth, center.game_mode),
            (Some(false), Some(true), Some(true))
        );
        assert_eq!(center.status.mic_muted, Some(true));
    }

    #[test]
    fn with_a_goxlr_its_faders_take_the_mic_and_the_volume_takes_system() {
        let fader = |name: &str, channel: &str| tau_ipc::Fader {
            name: name.into(),
            channel: channel.into(),
            percent: 50,
            muted: false,
        };
        let mixer = Mixer {
            serial: "S1".into(),
            mini: true,
            faders: vec![fader("A", "Mic"), fader("B", "Chat")],
            volumes: [("System".to_string(), 40)].into(),
        };
        let center = ControlCenter::made_up(status(), None, None, None, None);
        let without = center.shape().along;
        let mut center = center.with_goxlr(Some(mixer.clone()));
        assert_eq!(center.shape().along, without + 12.0 + goxlr::height(&mixer));

        center.update(Message::Mic);
        let faders = &center.goxlr.as_ref().unwrap().faders;
        assert!(
            faders[0].muted && !faders[1].muted,
            "the mic tile mutes the mic fader"
        );
        assert_eq!(
            center.status.mic_muted,
            Some(false),
            "not the computer's microphone"
        );
        center.update(Message::FaderMute("B".into()));
        assert!(center.goxlr.as_ref().unwrap().faders[1].muted);

        center.update(Message::Over(Slider::Volume, 0.7));
        center.update(Message::Grab(Slider::Volume));
        assert_eq!(center.system(), Some(70));
        assert_eq!(
            center.status.volume,
            Some((0.5, false)),
            "the computer's own stays"
        );
        // what the bridge says while the slider is held does not pull it back
        center.follow_goxlr(Some(mixer.clone()));
        assert_eq!(center.system(), Some(70));
        center.update(Message::Release);
        center.follow_goxlr(Some(mixer));
        assert_eq!(center.system(), Some(40));
    }
}
