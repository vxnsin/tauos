//! tau-bridge-battery: the batteries of headsets, mice and controllers, from what the
//! kernel reports and from the devices in `devices.toml`, asked directly over hidraw.

mod hidraw;
mod sysfs;
mod table;

use std::path::Path;

use tau_ipc::Peripheral;

pub use table::{Entry, Reading, Table};

pub struct Scan {
    pub peripherals: Vec<Peripheral>,
    pub problems: Vec<String>,
}

/// Everything found under `root`, `/` outside the tests.
pub fn scan(root: &Path, table: &Table) -> Scan {
    let (asked, problems) = hidraw::read_hidraw(root, table);
    Scan {
        peripherals: merge(asked, sysfs::read_power_supplies(root)),
        problems,
    }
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
    use tau_ipc::Battery;

    use super::*;

    fn peripheral(id: &str, name: &str, percent: u8) -> Peripheral {
        Peripheral {
            id: id.into(),
            name: name.into(),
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
