//! The Devices page without its window: what a change does to the battery settings, and
//! which devices the page lists.

use tau_config::{Batteries, BatteryBar};
use tau_ipc::{Kind, Peripheral};

/// The limits a warning can be picked from, and those for the critical one.
pub const WARN: [u8; 6] = [10, 15, 20, 25, 30, 40];
pub const CRITICAL: [u8; 5] = [3, 5, 8, 10, 15];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Warn(u8),
    Critical(u8),
    Full(bool),
    Bar(BatteryBar),
    /// A device gets limits of its own, starting from the ones it had, or goes back to
    /// the common ones.
    Own(String, bool),
    DeviceWarn(String, u8),
    DeviceCritical(String, u8),
    Quiet(String, bool),
}

pub fn apply(batteries: &mut Batteries, change: Change) {
    match change {
        Change::Warn(warn) => {
            batteries.warn = warn;
            batteries.critical = batteries.critical.min(warn);
        }
        Change::Critical(critical) => batteries.critical = critical.min(batteries.warn),
        Change::Full(on) => batteries.full = on,
        Change::Bar(bar) => batteries.bar = bar,
        Change::Own(id, on) => {
            let limits = batteries.limits(&id);
            let own = batteries.devices.entry(id.clone()).or_default();
            own.warn = on.then_some(limits.warn);
            own.critical = on.then_some(limits.critical);
            tidy(batteries, &id);
        }
        Change::DeviceWarn(id, warn) => {
            let own = batteries.devices.entry(id).or_default();
            own.warn = Some(warn);
            own.critical = own.critical.map(|critical| critical.min(warn));
        }
        Change::DeviceCritical(id, critical) => {
            let warn = batteries.limits(&id).warn;
            batteries.devices.entry(id).or_default().critical = Some(critical.min(warn));
        }
        Change::Quiet(id, quiet) => {
            batteries.devices.entry(id.clone()).or_default().quiet = quiet;
            tidy(batteries, &id);
        }
    }
}

/// A device with nothing of its own left is not kept in the file.
fn tidy(batteries: &mut Batteries, id: &str) {
    if batteries
        .devices
        .get(id)
        .is_some_and(|own| *own == Default::default())
    {
        batteries.devices.remove(id);
    }
}

pub fn has_own_limits(batteries: &Batteries, id: &str) -> bool {
    batteries
        .devices
        .get(id)
        .is_some_and(|own| own.warn.is_some() || own.critical.is_some())
}

/// A device on the page: one there now, or one the settings remember from before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// How full it is, like `73 %` or `Headset 37 % · Spare 100 %`. None while it is away.
    pub level: Option<String>,
}

pub fn rows(peripherals: &[Peripheral], batteries: &Batteries) -> Vec<Row> {
    let mut rows: Vec<Row> = peripherals
        .iter()
        .map(|device| Row {
            id: device.id.clone(),
            name: device.name.clone(),
            kind: device.kind,
            level: Some(
                device
                    .batteries
                    .iter()
                    .map(|battery| match &battery.label {
                        Some(label) => format!("{label} {} %", battery.percent),
                        None => format!("{} %", battery.percent),
                    })
                    .collect::<Vec<_>>()
                    .join(" · "),
            ),
        })
        .collect();
    for id in batteries.devices.keys() {
        if !rows.iter().any(|row| &row.id == id) {
            rows.push(Row {
                id: id.clone(),
                name: id.clone(),
                kind: Kind::Other,
                level: None,
            });
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use tau_ipc::Battery;

    use super::*;

    #[test]
    fn critical_stays_under_warn() {
        let mut batteries = Batteries::default();
        apply(&mut batteries, Change::Warn(10));
        assert_eq!((batteries.warn, batteries.critical), (10, 5));
        apply(&mut batteries, Change::Critical(15));
        assert_eq!(batteries.critical, 10);
        apply(&mut batteries, Change::Warn(3));
        assert_eq!(batteries.critical, 3);
        apply(&mut batteries, Change::Bar(BatteryBar::Never));
        apply(&mut batteries, Change::Full(false));
        assert!(!batteries.full && batteries.bar == BatteryBar::Never);
    }

    #[test]
    fn own_limits_start_from_the_common_ones_and_leave_no_trace() {
        let mut batteries = Batteries::default();
        apply(&mut batteries, Change::Own("1038:1872".into(), true));
        assert!(has_own_limits(&batteries, "1038:1872"));
        assert_eq!(batteries.limits("1038:1872").warn, 20);
        apply(&mut batteries, Change::DeviceWarn("1038:1872".into(), 30));
        apply(&mut batteries, Change::DeviceCritical("1038:1872".into(), 40));
        assert_eq!(batteries.limits("1038:1872").critical, 30);
        apply(&mut batteries, Change::Quiet("1038:1872".into(), true));
        apply(&mut batteries, Change::Own("1038:1872".into(), false));
        assert!(!has_own_limits(&batteries, "1038:1872"));
        assert!(batteries.limits("1038:1872").quiet, "quiet stays");
        apply(&mut batteries, Change::Quiet("1038:1872".into(), false));
        assert!(
            batteries.devices.is_empty(),
            "nothing of its own is nothing in the file"
        );
    }

    #[test]
    fn the_page_lists_devices_there_and_remembered() {
        let mut batteries = Batteries::default();
        apply(&mut batteries, Change::Quiet("bt:aa".into(), true));
        let nova = Peripheral {
            id: "1038:12e0".into(),
            name: "Arctis Nova Pro Wireless".into(),
            kind: Kind::Headset,
            batteries: vec![
                Battery {
                    label: Some("Headset".into()),
                    percent: 37,
                    charging: false,
                },
                Battery {
                    label: Some("Spare".into()),
                    percent: 100,
                    charging: false,
                },
            ],
        };
        let rows = rows(&[nova], &batteries);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].level.as_deref(), Some("Headset 37 % · Spare 100 %"));
        assert_eq!((rows[1].id.as_str(), rows[1].level.as_deref()), ("bt:aa", None));
    }
}
