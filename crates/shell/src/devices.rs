//! The batteries of headsets, mice and controllers: how full each one is against its
//! limits, the notifications a change calls for, and their rows in the control center.

use iced::widget::{Column, container, progress_bar, row, space, text};
use iced::{Alignment, Fill};
use tau_config::{Batteries, BatteryBar, Limits};
use tau_ipc::{Battery, Kind, Peripheral};
use tau_ui::widget::{hint, icon};
use tau_ui::{Element, Look, icon_size, size, style};

/// The label the battery bridge gives a battery charging in a headset's base.
const SPARE: &str = "Spare";

/// A row with a device's name and level, and one with the level of one of its batteries.
pub const ROW: f32 = 30.0;
pub const SUB_ROW: f32 = 24.0;
pub const GAP: f32 = 6.0;
/// The line that stands in for the rows when nothing has a battery.
pub const EMPTY: f32 = 40.0;

/// What a battery's level means against its device's limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Fine,
    Charging,
    Low,
    Critical,
}

pub fn is_spare(battery: &Battery) -> bool {
    battery.label.as_deref() == Some(SPARE)
}

/// The device's own battery, not a spare in its base.
pub fn own(peripheral: &Peripheral) -> Option<&Battery> {
    peripheral.batteries.iter().find(|battery| !is_spare(battery))
}

pub fn spare(peripheral: &Peripheral) -> Option<&Battery> {
    peripheral.batteries.iter().find(|battery| is_spare(battery))
}

pub fn state(battery: &Battery, limits: Limits) -> State {
    if battery.charging {
        State::Charging
    } else if battery.percent <= limits.critical {
        State::Critical
    } else if battery.percent <= limits.warn {
        State::Low
    } else {
        State::Fine
    }
}

/// The state of the device's own battery. A spare alone, with the headset off, is fine.
pub fn device_state(peripheral: &Peripheral, batteries: &Batteries) -> State {
    own(peripheral).map_or(State::Fine, |battery| {
        state(battery, batteries.limits(&peripheral.id))
    })
}

pub fn icon_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Mouse => "mouse",
        Kind::Keyboard => "keyboard",
        Kind::Headset => "headphones",
        Kind::Controller => "sports_esports",
        Kind::Other => "devices_other",
    }
}

/// Whether the bar shows the device, and in what state.
pub fn in_bar(peripheral: &Peripheral, batteries: &Batteries) -> Option<State> {
    if batteries.limits(&peripheral.id).quiet {
        return None;
    }
    let state = device_state(peripheral, batteries);
    match batteries.bar {
        BatteryBar::Never => None,
        BatteryBar::Always => Some(state),
        BatteryBar::Low => matches!(state, State::Low | State::Critical).then_some(state),
    }
}

/// A notification a battery calls for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alert {
    pub title: String,
    pub body: String,
    /// Stays until it is closed.
    pub critical: bool,
}

/// What changed between two readings that someone should hear about: a battery that went
/// below a limit, and one that became full. A device that comes already low counts as
/// one that went below.
pub fn alerts(before: &[Peripheral], now: &[Peripheral], batteries: &Batteries) -> Vec<Alert> {
    let mut alerts = Vec::new();
    for device in now {
        let limits = batteries.limits(&device.id);
        if limits.quiet {
            continue;
        }
        let old = before.iter().find(|old| old.id == device.id);
        if let Some(battery) = own(device) {
            let was = old.and_then(own);
            // a battery that was charging was not low a moment ago, whatever it says
            let was_at = was.map_or(u8::MAX, |was| if was.charging { u8::MAX } else { was.percent });
            let left = format!("{} % left.", battery.percent);
            if !battery.charging && battery.percent <= limits.critical && was_at > limits.critical {
                alerts.push(Alert {
                    title: format!("{} is almost empty", device.name),
                    body: format!("{left} It turns off soon."),
                    critical: true,
                });
            } else if !battery.charging && battery.percent <= limits.warn && was_at > limits.warn {
                alerts.push(Alert {
                    title: format!("{} is low", device.name),
                    body: left,
                    critical: false,
                });
            } else if batteries.full
                && battery.charging
                && battery.percent >= 100
                && was.is_some_and(|was| was.percent < 100)
            {
                alerts.push(Alert {
                    title: format!("{} is full", device.name),
                    body: "You can unplug it.".to_string(),
                    critical: false,
                });
            }
        }
        if batteries.full
            && spare(device).is_some_and(|spare| spare.percent >= 100)
            && old.and_then(spare).is_some_and(|was| was.percent < 100)
        {
            alerts.push(Alert {
                title: format!("The spare for {} is charged", device.name),
                body: "Swap it in when the headset runs low.".to_string(),
                critical: false,
            });
        }
    }
    alerts
}

/// Whether a device gets a row of its own above one row per battery.
fn labelled(device: &Peripheral) -> bool {
    device.batteries.len() > 1 || device.batteries.iter().any(|battery| battery.label.is_some())
}

/// How tall the rows of these devices are together.
pub fn height(peripherals: &[Peripheral]) -> f32 {
    if peripherals.is_empty() {
        return EMPTY;
    }
    let mut rows = 0;
    let mut total = 0.0;
    for device in peripherals {
        rows += 1;
        total += ROW;
        if labelled(device) {
            rows += device.batteries.len();
            total += SUB_ROW * device.batteries.len() as f32;
        }
    }
    total + GAP * (rows - 1) as f32
}

fn text_style(state: State) -> fn(&Look) -> iced::widget::text::Style {
    match state {
        State::Low => style::text::warn,
        State::Critical => style::text::error,
        State::Fine | State::Charging => style::text::dim,
    }
}

fn level<'a, Message: 'a>(battery: &Battery, state: State) -> Element<'a, Message> {
    let meter = progress_bar(0.0..=100.0, f32::from(battery.percent))
        .length(64)
        .girth(6)
        .style(move |look: &Look| {
            let mut bar = style::progress_bar::bar(look);
            bar.bar = match state {
                State::Fine => look.primary,
                State::Charging => look.ok,
                State::Low => look.warn,
                State::Critical => look.error,
            }
            .into();
            bar
        });
    row![
        meter,
        container(
            text(format!("{}%", battery.percent))
                .size(size::TINY)
                .style(text_style(state))
        )
        .align_right(44),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}

fn name<'a, Message: 'a>(words: String, charging: bool, sub: bool) -> Element<'a, Message> {
    let words = text(words).size(if sub { size::TINY } else { size::SMALL });
    let mut line = row![if sub { words.style(style::text::dim) } else { words }]
        .spacing(4)
        .align_y(Alignment::Center);
    if charging {
        line = line.push(icon("bolt").size(14).style(style::text::ok));
    }
    container(line).width(Fill).into()
}

/// One row per device, and one more per battery where a device has several.
pub fn rows<'a, Message: 'a>(peripherals: &[Peripheral], batteries: &Batteries) -> Element<'a, Message> {
    if peripherals.is_empty() {
        return container(hint("Headsets, mice and controllers show up here"))
            .center_y(EMPTY)
            .into();
    }
    let mut list = Column::new().spacing(GAP);
    for device in peripherals {
        let limits = batteries.limits(&device.id);
        let device_icon = |state: State| {
            icon(icon_of(device.kind))
                .size(icon_size::SMALL)
                .style(text_style(state))
        };
        if !labelled(device)
            && let Some(battery) = device.batteries.first()
        {
            let state = state(battery, limits);
            list = list.push(
                row![
                    device_icon(state),
                    name(device.name.clone(), battery.charging, false),
                    level(battery, state),
                ]
                .spacing(10)
                .height(ROW)
                .align_y(Alignment::Center),
            );
            continue;
        }
        list = list.push(
            row![
                device_icon(device_state(device, batteries)),
                name(device.name.clone(), false, false),
            ]
            .spacing(10)
            .height(ROW)
            .align_y(Alignment::Center),
        );
        for battery in &device.batteries {
            let state = if is_spare(battery) {
                // a spare charges until it is full, and is never low on its own
                if battery.percent < 100 {
                    State::Charging
                } else {
                    State::Fine
                }
            } else {
                state(battery, limits)
            };
            list = list.push(
                row![
                    space().width(icon_size::SMALL),
                    name(battery.label.clone().unwrap_or_default(), battery.charging, true),
                    level(battery, state),
                ]
                .spacing(10)
                .height(SUB_ROW)
                .align_y(Alignment::Center),
            );
        }
    }
    list.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battery(label: Option<&str>, percent: u8, charging: bool) -> Battery {
        Battery {
            label: label.map(str::to_string),
            percent,
            charging,
        }
    }

    fn device(id: &str, name: &str, batteries: Vec<Battery>) -> Peripheral {
        Peripheral {
            id: id.into(),
            name: name.into(),
            kind: Kind::guess(name),
            batteries,
        }
    }

    fn mouse(percent: u8, charging: bool) -> Peripheral {
        device(
            "1038:1872",
            "Rival 3 Wireless",
            vec![battery(None, percent, charging)],
        )
    }

    fn titles(alerts: Vec<Alert>) -> Vec<(String, bool)> {
        alerts
            .into_iter()
            .map(|alert| (alert.title, alert.critical))
            .collect()
    }

    #[test]
    fn a_limit_crossed_once_tells_once() {
        let batteries = Batteries::default();
        let low = |before, now| titles(alerts(&[mouse(before, false)], &[mouse(now, false)], &batteries));
        assert_eq!(low(25, 20), vec![("Rival 3 Wireless is low".to_string(), false)]);
        assert!(low(20, 18).is_empty(), "already low");
        assert_eq!(
            low(8, 5),
            vec![("Rival 3 Wireless is almost empty".to_string(), true)]
        );
        assert!(low(5, 4).is_empty());
        // straight from fine to critical is the critical one only
        assert_eq!(low(40, 3).len(), 1);
        assert!(alerts(&[], &[mouse(50, false)], &batteries).is_empty());
        assert_eq!(alerts(&[], &[mouse(10, false)], &batteries).len(), 1);
        // unplugged while low: it was charging, so now it is low again
        assert_eq!(
            alerts(&[mouse(15, true)], &[mouse(15, false)], &batteries).len(),
            1
        );
    }

    #[test]
    fn full_quiet_and_own_limits() {
        let mut batteries = Batteries::default();
        assert_eq!(
            titles(alerts(&[mouse(96, true)], &[mouse(100, true)], &batteries)),
            vec![("Rival 3 Wireless is full".to_string(), false)]
        );
        batteries.full = false;
        assert!(alerts(&[mouse(96, true)], &[mouse(100, true)], &batteries).is_empty());

        let mut batteries = Batteries::default();
        batteries.devices.insert(
            "1038:1872".into(),
            tau_config::DeviceBattery {
                warn: Some(40),
                ..Default::default()
            },
        );
        assert_eq!(
            alerts(&[mouse(45, false)], &[mouse(38, false)], &batteries).len(),
            1
        );
        batteries.devices.get_mut("1038:1872").unwrap().quiet = true;
        assert!(alerts(&[mouse(45, false)], &[mouse(3, false)], &batteries).is_empty());
        assert_eq!(in_bar(&mouse(3, false), &batteries), None);
    }

    #[test]
    fn the_spare_in_the_base() {
        let batteries = Batteries::default();
        let nova = |headset: u8, spare: u8| {
            device(
                "1038:12e0",
                "Arctis Nova Pro Wireless",
                vec![
                    battery(Some("Headset"), headset, false),
                    battery(Some(SPARE), spare, spare < 100),
                ],
            )
        };
        assert_eq!(
            titles(alerts(&[nova(60, 88)], &[nova(60, 100)], &batteries)),
            vec![(
                "The spare for Arctis Nova Pro Wireless is charged".to_string(),
                false
            )]
        );
        assert_eq!(own(&nova(60, 88)).unwrap().percent, 60);
        // the headset off: the base still knows the spare, and nothing is low
        let off = device(
            "1038:12e0",
            "Arctis Nova Pro Wireless",
            vec![battery(Some(SPARE), 50, true)],
        );
        assert_eq!(device_state(&off, &batteries), State::Fine);
        assert!(alerts(&[nova(60, 50)], std::slice::from_ref(&off), &batteries).is_empty());
        assert_eq!(height(&[off]), ROW + SUB_ROW + GAP);
        assert_eq!(
            height(&[nova(1, 1), mouse(5, false)]),
            2.0 * ROW + 2.0 * SUB_ROW + 3.0 * GAP
        );
        assert_eq!(height(&[]), EMPTY);
    }

    #[test]
    fn the_bar_shows_what_the_setting_says() {
        let mut batteries = Batteries::default();
        assert_eq!(in_bar(&mouse(50, false), &batteries), None);
        assert_eq!(in_bar(&mouse(15, false), &batteries), Some(State::Low));
        assert_eq!(in_bar(&mouse(4, false), &batteries), Some(State::Critical));
        assert_eq!(in_bar(&mouse(4, true), &batteries), None, "charging is not low");
        batteries.bar = BatteryBar::Always;
        assert_eq!(in_bar(&mouse(50, false), &batteries), Some(State::Fine));
        batteries.bar = BatteryBar::Never;
        assert_eq!(in_bar(&mouse(4, false), &batteries), None);
        assert_eq!(icon_of(Kind::Controller), "sports_esports");
    }
}
