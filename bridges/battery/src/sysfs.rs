use std::path::{Path, PathBuf};

use tau_ipc::{Battery, Peripheral};

use crate::hidraw::hid_ids_in;

/// The batteries the kernel reports for devices (scope `Device`): Bluetooth headsets,
/// controllers, mice whose receiver it knows. The computer's own battery is the shell's.
pub fn read_power_supplies(root: &Path) -> Vec<Peripheral> {
    let Ok(entries) = std::fs::read_dir(root.join("sys/class/power_supply")) else {
        return Vec::new();
    };
    let read = |path: PathBuf| {
        std::fs::read_to_string(path)
            .unwrap_or_default()
            .trim()
            .to_string()
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let dir = entry.path();
            if read(dir.join("scope")) != "Device" || read(dir.join("type")) != "Battery" {
                return None;
            }
            let percent = read(dir.join("capacity"))
                .parse::<u8>()
                .ok()
                .or_else(|| level_percent(&read(dir.join("capacity_level"))))?
                .min(100);
            let charging = matches!(read(dir.join("status")).as_str(), "Charging" | "Full");
            let kernel_name = entry.file_name().to_string_lossy().into_owned();
            let id = std::fs::canonicalize(dir.join("device"))
                .ok()
                .and_then(|path| hid_ids_in(&path))
                .map(|(vendor, product)| format!("{vendor:04x}:{product:04x}"))
                .unwrap_or_else(|| kernel_name.clone());
            let name = [read(dir.join("manufacturer")), read(dir.join("model_name"))]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            Some(Peripheral {
                id,
                name: if name.is_empty() { kernel_name } else { name },
                batteries: vec![Battery {
                    label: None,
                    percent,
                    charging,
                }],
            })
        })
        .collect()
}

/// Devices that only say roughly how full they are.
fn level_percent(level: &str) -> Option<u8> {
    Some(match level {
        "Full" => 100,
        "High" => 80,
        "Normal" => 50,
        "Low" => 20,
        "Critical" => 5,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_device_batteries_with_their_names() {
        let root = std::env::temp_dir().join(format!("tau-battery-{}-sysfs", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        let supplies = "sys/class/power_supply";
        // the laptop's own, no scope: not ours
        write(&format!("{supplies}/BAT0/type"), "Battery\n");
        write(&format!("{supplies}/BAT0/capacity"), "42\n");
        write(&format!("{supplies}/AC/type"), "Mains\n");
        let mouse = format!("{supplies}/hidpp_battery_0");
        write(&format!("{mouse}/type"), "Battery\n");
        write(&format!("{mouse}/scope"), "Device\n");
        write(&format!("{mouse}/capacity"), "64\n");
        write(&format!("{mouse}/status"), "Discharging\n");
        write(&format!("{mouse}/manufacturer"), "Logitech\n");
        write(&format!("{mouse}/model_name"), "G502 X\n");
        let pad = format!("{supplies}/ps-controller-battery-aa:bb");
        write(&format!("{pad}/type"), "Battery\n");
        write(&format!("{pad}/scope"), "Device\n");
        write(&format!("{pad}/capacity_level"), "Low\n");
        write(&format!("{pad}/status"), "Charging\n");

        let mut found = read_power_supplies(&root);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(
            found,
            vec![
                Peripheral {
                    id: "hidpp_battery_0".into(),
                    name: "Logitech G502 X".into(),
                    batteries: vec![Battery {
                        label: None,
                        percent: 64,
                        charging: false
                    }],
                },
                Peripheral {
                    id: "ps-controller-battery-aa:bb".into(),
                    name: "ps-controller-battery-aa:bb".into(),
                    batteries: vec![Battery {
                        label: None,
                        percent: 20,
                        charging: true
                    }],
                },
            ]
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
