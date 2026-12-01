use std::path::{Path, PathBuf};

use tau_ipc::{Battery, Kind, Peripheral};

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
            let ids = std::fs::canonicalize(dir.join("device"))
                .ok()
                .and_then(|path| hid_ids_in(&path));
            let id = ids
                .map(|(vendor, product)| format!("{vendor:04x}:{product:04x}"))
                .unwrap_or_else(|| kernel_name.clone());
            let model = [read(dir.join("manufacturer")), read(dir.join("model_name"))]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let hid_name = uevent_value(&read(dir.join("device/uevent")), "HID_NAME");
            let name = ids
                .and_then(|(vendor, product)| known_name(vendor, product))
                .map(str::to_string)
                .or((!model.is_empty()).then_some(model))
                .or(hid_name)
                .unwrap_or(kernel_name);
            Some(Peripheral {
                id,
                kind: Kind::guess(&name),
                name,
                batteries: vec![Battery {
                    label: None,
                    percent,
                    charging,
                }],
            })
        })
        .collect()
}

/// The Bluetooth addresses of the devices the kernel reports a battery for, lower case,
/// so the same device is not shown a second time from BlueZ.
pub fn addresses(root: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root.join("sys/class/power_supply")) else {
        return Vec::new();
    };
    entries
        .flatten()
        .flat_map(|entry| {
            let uevent = std::fs::read_to_string(entry.path().join("device/uevent"));
            let unique = uevent.ok().and_then(|text| uevent_value(&text, "HID_UNIQ"));
            [Some(entry.file_name().to_string_lossy().to_lowercase()), unique]
        })
        .flatten()
        .map(|text| text.to_lowercase())
        .collect()
}

fn uevent_value(uevent: &str, key: &str) -> Option<String> {
    uevent
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// Short names for controllers whose drivers name their battery after an address.
fn known_name(vendor: u16, product: u16) -> Option<&'static str> {
    Some(match (vendor, product) {
        (0x054c, 0x0ce6) => "DualSense",
        (0x054c, 0x0df2) => "DualSense Edge",
        (0x054c, 0x05c4 | 0x09cc | 0x0ba0) => "DualShock 4",
        (0x057e, 0x2009) => "Switch Pro Controller",
        (0x057e, 0x2006) => "Joy-Con (L)",
        (0x057e, 0x2007) => "Joy-Con (R)",
        (0x045e, 0x02e0 | 0x0b13) => "Xbox Wireless Controller",
        _ => return None,
    })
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
        // drivers link `device` to the HID device, whose folder holds the ids
        let hid = |name: &str, uevent: &str, supply: &str| {
            let folder = format!("sys/devices/virtual/bluetooth/{name}");
            write(&format!("{folder}/uevent"), uevent);
            std::os::unix::fs::symlink(root.join(folder), root.join(supply).join("device")).unwrap();
        };
        hid(
            "0005:054C:0CE6.0007",
            "HID_NAME=DualSense Wireless Controller\nHID_UNIQ=a0:5a:5e:11:22:33\n",
            &pad,
        );
        let other = format!("{supplies}/hid-e4:17:d8:00:00:01-battery");
        write(&format!("{other}/type"), "Battery\n");
        write(&format!("{other}/scope"), "Device\n");
        write(&format!("{other}/capacity"), "90\n");
        hid("0005:2DC8:3106.0003", "HID_NAME=8BitDo Pro 2\n", &other);

        let addresses = addresses(&root);
        assert!(addresses.iter().any(|known| known == "a0:5a:5e:11:22:33"));
        assert!(addresses.iter().any(|known| known.contains("e4:17:d8:00:00:01")));

        let mut found = read_power_supplies(&root);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(
            found,
            vec![
                Peripheral {
                    id: "2dc8:3106".into(),
                    name: "8BitDo Pro 2".into(),
                    kind: Kind::Controller,
                    batteries: vec![Battery {
                        label: None,
                        percent: 90,
                        charging: false
                    }],
                },
                Peripheral {
                    id: "054c:0ce6".into(),
                    name: "DualSense".into(),
                    kind: Kind::Controller,
                    batteries: vec![Battery {
                        label: None,
                        percent: 20,
                        charging: true
                    }],
                },
                Peripheral {
                    id: "hidpp_battery_0".into(),
                    name: "Logitech G502 X".into(),
                    kind: Kind::Mouse,
                    batteries: vec![Battery {
                        label: None,
                        percent: 64,
                        charging: false
                    }],
                },
            ]
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn uevent_values() {
        let uevent = "DRIVER=playstation\nHID_NAME=DualSense\nHID_UNIQ=\n";
        assert_eq!(uevent_value(uevent, "HID_NAME").as_deref(), Some("DualSense"));
        assert_eq!(uevent_value(uevent, "HID_UNIQ"), None);
        assert_eq!(uevent_value(uevent, "HID"), None);
    }
}
