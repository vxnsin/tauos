//! tau-bridge-battery: the batteries of headsets, mice and controllers, from what the
//! kernel reports and from the devices in `devices.toml`, asked directly over hidraw.

pub mod bluez;
mod hidraw;
mod sysfs;
mod table;

use std::path::Path;

use tau_ipc::{Battery, Kind, Peripheral};

pub use table::{Entry, Reading, Table};

pub struct Scan {
    pub peripherals: Vec<Peripheral>,
    pub problems: Vec<String>,
}

/// A device BlueZ knows the battery of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bluetooth {
    pub address: String,
    pub name: String,
    pub kind: Kind,
    pub percent: u8,
}

/// Everything found under `root`, `/` outside the tests, and the devices from BlueZ.
pub fn scan(root: &Path, table: &Table, bluetooth: Vec<Bluetooth>) -> Scan {
    let (asked, problems) = hidraw::read_hidraw(root, table);
    let mut kernel = sysfs::read_power_supplies(root);
    kernel.extend(only_new(bluetooth, &sysfs::addresses(root)));
    Scan {
        peripherals: merge(asked, kernel),
        problems,
    }
}

/// The Bluetooth devices the kernel does not report itself. BlueZ has no word on charging.
fn only_new(bluetooth: Vec<Bluetooth>, known: &[String]) -> Vec<Peripheral> {
    bluetooth
        .into_iter()
        .filter_map(|device| {
            let address = device.address.to_lowercase();
            if known.iter().any(|name| name.contains(&address)) {
                return None;
            }
            Some(Peripheral {
                id: format!("bt:{address}"),
                name: device.name,
                kind: device.kind,
                batteries: vec![Battery {
                    label: None,
                    percent: device.percent,
                    charging: false,
                }],
            })
        })
        .collect()
}

/// A device asked directly knows more than the kernel's view of the same one.
fn merge(asked: Vec<Peripheral>, kernel: Vec<Peripheral>) -> Vec<Peripheral> {
    let mut all = asked;
    for peripheral in kernel {
        if !all.iter().any(|known| known.id == peripheral.id) {
            all.push(peripheral);
        }
    }
    all.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bluetooth_device_the_kernel_reports_is_not_shown_twice() {
        let device = |address: &str, name: &str| Bluetooth {
            address: address.into(),
            name: name.into(),
            kind: Kind::Headset,
            percent: 40,
        };
        let known = vec!["ps-controller-battery-a0:5a:5e:11:22:33".to_string()];
        let found = only_new(
            vec![
                device("A0:5A:5E:11:22:33", "DualSense Wireless Controller"),
                device("38:18:4C:AA:BB:CC", "WH-1000XM5"),
            ],
            &known,
        );
        assert_eq!(
            found,
            vec![Peripheral {
                id: "bt:38:18:4c:aa:bb:cc".into(),
                name: "WH-1000XM5".into(),
                kind: Kind::Headset,
                batteries: vec![Battery {
                    label: None,
                    percent: 40,
                    charging: false,
                }],
            }]
        );
    }

    fn peripheral(id: &str, name: &str, percent: u8) -> Peripheral {
        Peripheral {
            id: id.into(),
            name: name.into(),
            kind: Kind::Other,
            batteries: vec![Battery {
                label: None,
                percent,
                charging: false,
            }],
        }
    }

    #[test]
    fn the_asked_device_wins_and_the_list_is_sorted() {
        let merged = merge(
            vec![peripheral("1038:12e0", "Arctis Nova Pro Wireless", 75)],
            vec![
                peripheral("1038:12e0", "SteelSeries Arctis", 70),
                peripheral("046d:c099", "Logitech G502 X", 64),
            ],
        );
        assert_eq!(
            merged,
            vec![
                peripheral("1038:12e0", "Arctis Nova Pro Wireless", 75),
                peripheral("046d:c099", "Logitech G502 X", 64),
            ]
        );
    }
}
