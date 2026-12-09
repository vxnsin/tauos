//! The Settings window: the pages on the left, the open one on the right. A change is
//! written to tau.toml at once, and the shell reads it again.

use std::path::PathBuf;

use iced::futures::Stream;
use iced::futures::channel::mpsc::unbounded;
use iced::widget::{Column, column, container, row, scrollable, text};
use iced::{Alignment, Fill, Subscription, Task};
use tau_config::{Batteries, BatteryBar, Paths, Settings};
use tau_ipc::{BatteryCall, BatteryEvent, Client, Endpoint, Peripheral, ShellCall, ShellEvent};
use tau_ui::widget::{choice_row, heading, hint, icon, switch, tabs, tag, title};
use tau_ui::{Element, Look, icon_size, size, style};

use crate::devices::{self, CRITICAL, Change, WARN};

pub struct App {
    pub look: Look,
    path: Option<PathBuf>,
    batteries: Batteries,
    peripherals: Vec<Peripheral>,
    /// The device whose own settings are unfolded.
    open: Option<String>,
    /// Why the last change could not be written.
    problem: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Change(Change),
    Open(String),
    /// The page that is already open.
    Devices,
    Peripherals(Vec<Peripheral>),
}

const fn percent(value: u8) -> &'static str {
    match value {
        3 => "3 %",
        5 => "5 %",
        8 => "8 %",
        10 => "10 %",
        15 => "15 %",
        20 => "20 %",
        25 => "25 %",
        30 => "30 %",
        40 => "40 %",
        _ => "",
    }
}

fn steps(values: &[u8]) -> Vec<(u8, &'static str, &'static str)> {
    values.iter().map(|value| (*value, "", percent(*value))).collect()
}

/// A row of the settings list: what it is, what it means, and what changes it.
fn setting<'a>(
    name: &'a str,
    about: &'a str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(
        row![
            column![text(name).size(size::NORMAL), hint(about)]
                .spacing(2)
                .width(Fill),
            control.into(),
        ]
        .spacing(16)
        .align_y(Alignment::Center),
    )
    .padding([12, 14])
    .width(Fill)
    .style(style::container::row)
    .into()
}

/// Follows the battery bridge: its list at once, then every change.
fn peripherals() -> impl Stream<Item = Vec<Peripheral>> {
    let (to, from) = unbounded();
    std::thread::spawn(move || {
        loop {
            if let Ok(mut bridge) = Client::<BatteryCall, BatteryEvent>::connect(Endpoint::Battery)
                && let Ok(list) = bridge.call::<Vec<Peripheral>>(BatteryCall::Peripherals)
            {
                if to.unbounded_send(list).is_err() {
                    return;
                }
                while let Ok(BatteryEvent::Changed(list)) = bridge.event() {
                    if to.unbounded_send(list).is_err() {
                        return;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
    });
    from
}

impl App {
    pub fn new() -> App {
        let paths = Paths::from_env();
        let settings = paths
            .as_ref()
            .and_then(|paths| Settings::load(&paths.settings()).ok())
            .unwrap_or_default();
        let look = paths
            .as_ref()
            .and_then(|paths| tau_theme::Theme::find(&paths.theme_dirs(), &settings.theme).ok())
            .map_or_else(Look::builtin, |theme| Look::of(&theme))
            .with_form(tau_ui::Form::named(settings.form.name()));
        App {
            look,
            path: paths.map(|paths| paths.settings()),
            batteries: settings.batteries,
            peripherals: Vec::new(),
            open: None,
            problem: None,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Change(change) => {
                devices::apply(&mut self.batteries, change);
                self.save();
            }
            Message::Open(id) => {
                self.open = (self.open.as_ref() != Some(&id)).then_some(id);
            }
            Message::Devices => {}
            Message::Peripherals(list) => self.peripherals = list,
        }
        Task::none()
    }

    fn save(&mut self) {
        let saved = match &self.path {
            Some(path) => Settings::set_batteries(path, &self.batteries).map_err(|err| err.to_string()),
            None => Err("HOME is not set, so there is no settings file".to_string()),
        };
        self.problem = saved.err();
        if self.problem.is_none() {
            // the shell reads the file again; without it running there is nobody to tell
            std::thread::spawn(|| {
                if let Ok(mut shell) = Client::<ShellCall, ShellEvent>::connect(Endpoint::Shell) {
                    let _ = shell.call::<()>(ShellCall::Reload);
                }
            });
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::run(peripherals).map(Message::Peripherals)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let nav = container(
            column![
                container(heading("Settings")).padding([0, 12]),
                choice_row(
                    true,
                    row![
                        icon("devices_other").size(icon_size::NORMAL),
                        text("Devices").size(size::NORMAL)
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::Devices),
            ]
            .spacing(14),
        )
        .width(230)
        .height(Fill)
        .padding([22, 10])
        .style(style::container::page);
        let page = scrollable(container(self.devices()).padding([26, 30]).width(Fill)).height(Fill);
        container(row![nav, page])
            .width(Fill)
            .height(Fill)
            .style(style::container::surface)
            .into()
    }

    fn devices(&self) -> Element<'_, Message> {
        let batteries = &self.batteries;
        let bars = [
            (BatteryBar::Always, "", "Always"),
            (BatteryBar::Low, "", "When low"),
            (BatteryBar::Never, "", "Never"),
        ];
        let common = column![
            setting(
                "Warn at",
                "A notification that goes away by itself",
                tabs(&steps(&WARN), batteries.warn, true, |warn| {
                    Message::Change(Change::Warn(warn))
                }),
            ),
            setting(
                "Critical at",
                "Stays until you close it",
                tabs(&steps(&CRITICAL), batteries.critical, true, |critical| {
                    Message::Change(Change::Critical(critical))
                }),
            ),
            switch(
                "Fully charged",
                None,
                "Tell me when a device or a spare battery is full",
                batteries.full,
                |on| Message::Change(Change::Full(on)),
            ),
            setting(
                "In the bar",
                "Next to network and sound",
                tabs(&bars, batteries.bar, true, |bar| Message::Change(Change::Bar(
                    bar
                ))),
            ),
        ]
        .spacing(4);

        let mut list = Column::new().spacing(4);
        let rows = devices::rows(&self.peripherals, batteries);
        if rows.is_empty() {
            list = list.push(hint(
                "Headsets, mice and controllers show up here once they are connected.",
            ));
        }
        for device in rows {
            list = list.push(self.device(device));
        }

        let mut page = column![
            title("Devices"),
            heading("Batteries"),
            common,
            heading("Each device"),
            list,
        ]
        .spacing(16);
        if let Some(problem) = &self.problem {
            page = page.push(text(problem.clone()).size(size::SMALL).style(style::text::error));
        }
        page.into()
    }

    fn device(&self, device: devices::Row) -> Element<'_, Message> {
        let batteries = &self.batteries;
        let id = device.id.clone();
        let open = self.open.as_ref() == Some(&id);
        let own = devices::has_own_limits(batteries, &id);
        let limits = batteries.limits(&id);
        let word = if limits.quiet {
            Some("Quiet")
        } else if own {
            Some("Own limits")
        } else {
            None
        };
        let face = row![
            icon(device.kind.icon())
                .size(icon_size::NORMAL)
                .style(style::text::dim),
            column![
                row![text(device.name.clone()).size(size::NORMAL)]
                    .push(word.map(tag))
                    .spacing(8)
                    .align_y(Alignment::Center),
                hint(
                    device
                        .level
                        .clone()
                        .unwrap_or_else(|| "Not connected".to_string())
                ),
            ]
            .spacing(2)
            .width(Fill),
            icon(if open { "expand_less" } else { "expand_more" }).style(style::text::dim),
        ]
        .spacing(14)
        .align_y(Alignment::Center);
        let header = choice_row(open, face).on_press(Message::Open(id.clone()));
        if !open {
            return header.into();
        }

        let mut more = Column::new().spacing(4);
        let own_id = id.clone();
        more = more.push(switch(
            "Own limits",
            None,
            "Warns at levels of its own instead of the ones above",
            own,
            move |on| Message::Change(Change::Own(own_id.clone(), on)),
        ));
        if own {
            let (warn_id, critical_id) = (id.clone(), id.clone());
            more = more
                .push(setting(
                    "Warn at",
                    "",
                    tabs(&steps(&WARN), limits.warn, true, move |warn| {
                        Message::Change(Change::DeviceWarn(warn_id.clone(), warn))
                    }),
                ))
                .push(setting(
                    "Critical at",
                    "",
                    tabs(&steps(&CRITICAL), limits.critical, true, move |critical| {
                        Message::Change(Change::DeviceCritical(critical_id.clone(), critical))
                    }),
                ));
        }
        let quiet_id = id;
        more = more.push(switch(
            "Quiet",
            None,
            "No notifications from it, and not in the bar",
            limits.quiet,
            move |quiet| Message::Change(Change::Quiet(quiet_id.clone(), quiet)),
        ));
        column![
            header,
            container(more).padding(iced::Padding::ZERO.left(36).top(4))
        ]
        .spacing(4)
        .into()
    }
}

/// Opens the window and stays until it is closed.
pub fn run() -> iced::Result {
    let settings = Paths::from_env()
        .and_then(|paths| Settings::load(&paths.settings()).ok())
        .unwrap_or_default();
    tau_ui::font::set(&settings.fonts.ui, &settings.fonts.mono, &settings.fonts.icons);
    iced::application(|| (App::new(), Task::none()), App::update, App::view)
        .title("Settings")
        .theme(|app: &App| app.look.clone())
        .subscription(App::subscription)
        .default_font(tau_ui::font::ui())
        .window_size((980.0, 700.0))
        .run()
}
