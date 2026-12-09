//! The bar: the top edge of the frame. On the left the logo; in the exact middle the time
//! and the date; on the right the launcher, the canvas overview, the bell, the status
//! pill and power. No workspaces and no window list: windows are found in the overview.

use iced::widget::{button, container, row, space, stack, text};
use iced::{Alignment, Background, Border, Fill, Subscription, Task};
use tau_config::Layout;
use tau_ui::widget::{icon, icon_button, mark, pill};
use tau_ui::{Element, Look, control, font, frame, size, style};

use crate::devices;
use crate::feed::{self, Event, Network, Status};

/// How tall the bar is, which is also how much of the screen it keeps for itself.
pub const HEIGHT: f32 = frame::BAR;

pub struct Bar {
    pub look: Look,
    pub time: String,
    pub date: String,
    pub status: Status,
    /// The canvas layout is on, so its overview has a button.
    pub canvas: bool,
    /// The power menu is out, so its button is drawn "on".
    pub power_open: bool,
    /// The control center is out, so the status pill is drawn "on".
    pub control_open: bool,
    /// The notification history is out, so the bell is drawn "on".
    pub history_open: bool,
    /// How many notifications came unseen: the bell has a dot while there are any.
    pub missed: usize,
    /// The headsets, mice and controllers with a battery, as the bridge said last.
    pub peripherals: Vec<tau_ipc::Peripheral>,
    pub batteries: tau_config::Batteries,
    /// The GoXLR, while there is one and its utility runs.
    pub goxlr: Option<tau_ipc::Mixer>,
    /// Discord's voice channel and the call that rings, while its bridge runs.
    pub discord: tau_ipc::Discord,
}

#[derive(Clone, Debug)]
pub enum Message {
    Feed(Event),
    Launcher,
    /// The power button: whoever holds the bar opens or closes the menu.
    Power,
    /// The status pill: whoever holds the bar opens or closes the control center.
    Control,
    /// The bell: whoever holds the bar opens or closes the notification history.
    Bell,
    /// The logo or the clock: whoever holds the bar opens or closes the dashboard.
    Dashboard,
    /// The Discord pill: mute in the voice channel, or take the call that rings.
    Discord,
    /// A button whose part is not built yet.
    Nothing,
}

// The bar never asks the layer shell for anything after it is up
#[cfg(target_os = "linux")]
impl TryInto<iced_exwlshell::actions::ExWlShellCustomActionWithId> for Message {
    type Error = Message;

    fn try_into(self) -> Result<iced_exwlshell::actions::ExWlShellCustomActionWithId, Message> {
        Err(self)
    }
}

/// The settings as the file has them now.
pub fn settings() -> tau_config::Settings {
    tau_config::Paths::from_env()
        .and_then(|paths| tau_config::Settings::load(&paths.settings()).ok())
        .unwrap_or_default()
}

/// The look of the theme the settings name, or the built-in one.
pub fn look() -> Look {
    let Some(paths) = tau_config::Paths::from_env() else {
        return Look::builtin();
    };
    let settings = settings();
    tau_theme::Theme::find(&paths.theme_dirs(), &settings.theme)
        .map_or_else(|_| Look::builtin(), |theme| Look::of(&theme))
        .with_form(tau_ui::Form::named(settings.form.name()))
}

/// The icon for a volume from 0 to 1.
pub fn volume_icon(volume: f32, muted: bool) -> &'static str {
    if muted || volume < 0.005 {
        "volume_off"
    } else if volume < 0.34 {
        "volume_mute"
    } else if volume < 0.67 {
        "volume_down"
    } else {
        "volume_up"
    }
}

pub fn network_icon(network: Network) -> &'static str {
    match network {
        Network::None => "signal_disconnected",
        Network::Cable => "lan",
        Network::Wifi(strength) if strength >= 67 => "wifi",
        Network::Wifi(strength) if strength >= 34 => "wifi_2_bar",
        Network::Wifi(_) => "wifi_1_bar",
    }
}

/// The icon for a battery from 0 to 1: full from 95 percent, else one of seven steps.
pub fn battery_icon(level: f32, charging: bool) -> String {
    if charging {
        "battery_charging_full".to_string()
    } else if level >= 0.95 {
        "battery_full".to_string()
    } else {
        format!("battery_{}_bar", ((level * 7.0).floor() as i32).clamp(0, 6))
    }
}

impl Default for Bar {
    fn default() -> Bar {
        Bar::new()
    }
}

impl Bar {
    pub fn new() -> Bar {
        let settings = settings();
        Bar {
            look: look(),
            time: String::new(),
            date: String::new(),
            status: Status::default(),
            canvas: settings.layout == Layout::Canvas,
            power_open: false,
            control_open: false,
            history_open: false,
            missed: 0,
            peripherals: Vec::new(),
            batteries: settings.batteries,
            goxlr: None,
            discord: tau_ipc::Discord::default(),
        }
    }

    /// What a press on the Discord pill asks of the bridge: take the call that rings, or
    /// mute in the voice channel. Nothing while neither is there.
    pub fn discord_press(&self) -> Option<tau_ipc::DiscordCall> {
        match (&self.discord.ringing, &self.discord.voice) {
            (Some(ringing), _) => Some(tau_ipc::DiscordCall::Accept(ringing.channel_id.clone())),
            (None, Some(_)) => Some(tau_ipc::DiscordCall::ToggleMute),
            (None, None) => None,
        }
    }

    /// The pill for Discord: who calls, or the voice channel with the microphone.
    fn discord_pill(&self) -> Option<Element<'_, Message>> {
        let (name, label, alarm): (&str, String, bool) = match (&self.discord.ringing, &self.discord.voice) {
            (Some(ringing), _) => ("call", ringing.caller.clone(), true),
            (None, Some(voice)) => {
                let name = if self.discord.deafened {
                    "headset_off"
                } else if self.discord.muted {
                    "mic_off"
                } else {
                    "headset_mic"
                };
                (
                    name,
                    voice.channel.clone(),
                    self.discord.muted || self.discord.deafened,
                )
            }
            (None, None) => return None,
        };
        let label: String = if label.chars().count() > 18 {
            label.chars().take(17).chain(std::iter::once('…')).collect()
        } else {
            label
        };
        let ringing = self.discord.ringing.is_some();
        let content = row![
            icon(name).size(19).style(move |look: &Look| text::Style {
                color: Some(if ringing {
                    look.tertiary
                } else if alarm {
                    look.error
                } else {
                    look.dim
                }),
            }),
            text(label).size(size::SMALL),
        ];
        Some(
            button(pill(content).style(|_: &Look| container::Style::default()))
                .padding(0)
                .style(style::button::pill(ringing))
                .on_press(Message::Discord)
                .into(),
        )
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Feed(Event::Clock { time, date }) => {
                self.time = time;
                self.date = date;
            }
            Message::Feed(Event::Status(status)) => self.status = status,
            Message::Feed(Event::Peripherals(list)) => self.peripherals = list,
            Message::Feed(Event::Goxlr(mixer)) => self.goxlr = mixer,
            Message::Feed(Event::Discord(now)) => self.discord = now,
            Message::Discord => {
                if let Some(call) = self.discord_press() {
                    // apart from the drawing; a bridge that went away just misses it
                    std::thread::spawn(move || {
                        if let Ok(mut bridge) =
                            tau_ipc::Client::<tau_ipc::DiscordCall, tau_ipc::DiscordEvent>::connect(
                                tau_ipc::Endpoint::Discord,
                            )
                        {
                            let _ = bridge.call::<serde_json::Value>(call);
                        }
                    });
                }
            }
            // read the theme and the settings again; the other calls are for whoever holds
            // the bar, which opens and closes the parts
            Message::Feed(Event::Call(tau_ipc::ShellCall::Reload)) => {
                let settings = settings();
                self.look = look();
                self.canvas = settings.layout == Layout::Canvas;
                self.batteries = settings.batteries;
            }
            Message::Feed(Event::Call(_)) => {}
            Message::Launcher
            | Message::Power
            | Message::Control
            | Message::Bell
            | Message::Dashboard
            | Message::Nothing => {}
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::run(feed::feed).map(Message::Feed)
    }

    /// Network, volume, microphone and battery in one pill; red where something is off.
    fn status_pill(&self) -> Element<'_, Message> {
        let small = |name: String, alarm: bool| {
            icon(name).size(19).style(if alarm {
                style::text::error
            } else {
                style::text::dim
            })
        };
        let status = &self.status;
        let mut icons = row![small(network_icon(status.network).to_string(), false)];
        if let Some((volume, muted)) = status.volume {
            icons = icons.push(small(volume_icon(volume, muted).to_string(), muted));
        }
        if let Some(muted) = status.mic_muted {
            icons = icons.push(small(if muted { "mic_off" } else { "mic" }.to_string(), muted));
        }
        // a headset or a mouse that runs low, or every one if the settings say so
        for device in &self.peripherals {
            if let Some(state) = devices::in_bar(device, &self.batteries) {
                icons = icons.push(icon(devices::icon_of(device.kind)).size(19).style(match state {
                    devices::State::Critical => style::text::error,
                    devices::State::Low => style::text::warn,
                    devices::State::Fine | devices::State::Charging => style::text::dim,
                }));
            }
        }
        if let Some((level, charging)) = status.battery {
            icons = icons.push(small(battery_icon(level, charging), level < 0.15 && !charging));
        }
        button(pill(icons).style(|_: &Look| container::Style::default()))
            .padding(0)
            .style(style::button::pill(self.control_open))
            .on_press(Message::Control)
            .into()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let logo = button(container(mark(&self.look, 24.0)).center(38))
            .padding(0)
            .width(38)
            .height(38)
            .style(style::button::icon(false))
            .on_press(Message::Dashboard);

        let clock = button(
            pill(row![
                text(&self.time).font(font::semibold()).size(size::NORMAL),
                text(&self.date).size(size::SMALL).style(style::text::dim),
            ])
            .padding([0, 16])
            .style(|_: &Look| container::Style::default()),
        )
        .padding(0)
        .style(style::button::pill(false))
        .on_press(Message::Dashboard);

        let mut right = row![icon_button("search", false).on_press(Message::Launcher)]
            .spacing(6)
            .align_y(Alignment::Center);
        if self.canvas {
            right = right.push(icon_button("grid_view", false).on_press(Message::Nothing));
        }
        // the bell, with a dot on its corner while something came unseen
        let bell = icon_button("notifications", self.history_open).on_press(Message::Bell);
        let dot = (self.missed > 0).then(|| {
            container(
                container(space().width(12).height(12)).style(|look: &Look| container::Style {
                    background: Some(Background::Color(look.tertiary)),
                    border: Border {
                        radius: 6.0.into(),
                        width: 2.0,
                        color: look.surface,
                    },
                    ..container::Style::default()
                }),
            )
            .align_right(control::ICON_BUTTON)
            .padding(3.6)
        });
        right = right
            .push(stack![bell].push(dot))
            .push(space().width(4))
            .push(self.discord_pill())
            .push(self.status_pill())
            .push(
                button(
                    container(icon("power_settings_new").style(style::text::error))
                        .center(control::ICON_BUTTON),
                )
                .padding(0)
                .width(control::ICON_BUTTON)
                .height(control::ICON_BUTTON)
                .style(style::button::icon(self.power_open))
                .on_press(Message::Power),
            );

        // The sides in a row, the clock on top of it in the middle of the screen, whatever
        // the sides hold
        let sides = row![logo, space().width(Fill), right]
            .align_y(Alignment::Center)
            .padding([0, 14]);
        container(stack![
            container(sides).center_y(Fill),
            container(clock).center(Fill),
        ])
        .width(Fill)
        .height(HEIGHT)
        .style(style::container::surface)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icons_say_what_the_numbers_say() {
        assert_eq!(volume_icon(0.8, false), "volume_up");
        assert_eq!(volume_icon(0.5, false), "volume_down");
        assert_eq!(volume_icon(0.2, false), "volume_mute");
        assert_eq!(volume_icon(0.0, false), "volume_off");
        assert_eq!(volume_icon(0.8, true), "volume_off");

        assert_eq!(network_icon(Network::Cable), "lan");
        assert_eq!(network_icon(Network::Wifi(80)), "wifi");
        assert_eq!(network_icon(Network::Wifi(50)), "wifi_2_bar");
        assert_eq!(network_icon(Network::Wifi(10)), "wifi_1_bar");
        assert_eq!(network_icon(Network::None), "signal_disconnected");

        assert_eq!(battery_icon(0.97, false), "battery_full");
        assert_eq!(battery_icon(0.5, false), "battery_3_bar");
        assert_eq!(battery_icon(0.02, false), "battery_0_bar");
        assert_eq!(battery_icon(0.3, true), "battery_charging_full");
    }

    #[test]
    fn the_feed_ends_up_on_the_bar() {
        let mut bar = Bar::new();
        let _ = bar.update(Message::Feed(Event::Clock {
            time: "21:07".into(),
            date: "Sat 28 Nov".into(),
        }));
        let status = Status {
            network: Network::Wifi(40),
            volume: Some((0.6, false)),
            mic_muted: Some(true),
            battery: None,
        };
        let _ = bar.update(Message::Feed(Event::Status(status)));
        assert_eq!((bar.time.as_str(), bar.date.as_str()), ("21:07", "Sat 28 Nov"));
        assert_eq!(bar.status, status);
    }

    #[test]
    fn the_discord_pill_mutes_or_takes_the_call() {
        let mut bar = Bar::new();
        assert_eq!(bar.discord_press(), None, "no pill without a channel or a call");
        let _ = bar.update(Message::Feed(Event::Discord(tau_ipc::Discord {
            connected: true,
            voice: Some(tau_ipc::Voice {
                channel_id: "1".into(),
                channel: "General".into(),
                ..tau_ipc::Voice::default()
            }),
            ..tau_ipc::Discord::default()
        })));
        assert_eq!(bar.discord_press(), Some(tau_ipc::DiscordCall::ToggleMute));
        bar.discord.ringing = Some(tau_ipc::Ringing {
            channel_id: "2".into(),
            caller: "Ana".into(),
            ..tau_ipc::Ringing::default()
        });
        assert_eq!(
            bar.discord_press(),
            Some(tau_ipc::DiscordCall::Accept("2".into()))
        );
    }
}
