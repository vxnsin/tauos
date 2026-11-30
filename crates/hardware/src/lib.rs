//! What the machine is and which driver packages it needs. The installer asks once, the
//! system asks again at every boot, so a new graphics card gets its driver by itself.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Gpu {
    Amd,
    Intel,
    /// Turing (GTX 16, RTX 20) and newer: NVIDIA's open kernel module.
    Nvidia,
    /// Maxwell, Pascal and Volta. NVIDIA's current driver has left them, Mesa's nouveau
    /// and NVK drive them.
    NvidiaLegacy,
    /// A virtual machine, or nothing that needs a driver of its own.
    Generic,
}

/// Handhelds that need more than their graphics driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Handheld {
    SteamDeckLcd,
    SteamDeckOled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    /// Each kind once, never empty: `Generic` when there is nothing else.
    pub gpus: Vec<Gpu>,
    pub handheld: Option<Handheld>,
    /// The processor as it names itself, like `AMD Ryzen 7 7800X3D 8-Core Processor`.
    pub cpu: Option<String>,
    pub memory_gib: Option<u64>,
    /// Plugged-in devices TauOS has something for, each once.
    pub devices: Vec<Device>,
}

/// A device TauOS knows by its USB id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Device {
    GoXlr,
    GoXlrMini,
    ArctisNovaProWireless,
}

const DEVICES: &[(u16, u16, Device)] = &[
    (0x1220, 0x8fe0, Device::GoXlr),
    (0x1220, 0x8fe4, Device::GoXlrMini),
    (0x1038, 0x12e0, Device::ArctisNovaProWireless),
    (0x1038, 0x12e5, Device::ArctisNovaProWireless),
];

impl Device {
    pub fn name(self) -> &'static str {
        match self {
            Device::GoXlr => "GoXLR",
            Device::GoXlrMini => "GoXLR Mini",
            Device::ArctisNovaProWireless => "Arctis Nova Pro Wireless",
        }
    }

    pub fn is_goxlr(self) -> bool {
        matches!(self, Device::GoXlr | Device::GoXlrMini)
    }
}

const AMD: u16 = 0x1002;
const INTEL: u16 = 0x8086;
const NVIDIA: u16 = 0x10de;
/// TU102, the first Turing chip; every NVIDIA GPU since has a higher device id.
const FIRST_TURING: u16 = 0x1e00;

impl Machine {
    pub fn detect() -> Machine {
        Machine::detect_in(Path::new("/"))
    }

    /// Reads `<root>/sys`. Split out so a made-up tree can stand in for a machine.
    pub fn detect_in(root: &Path) -> Machine {
        let sys = root.join("sys");
        let read = |path: PathBuf| {
            std::fs::read_to_string(path)
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        let hex = |text: String| u16::from_str_radix(text.trim_start_matches("0x"), 16).ok();

        // PCI class 0x03 is a display controller
        let pci = sys.join("bus/pci/devices");
        let mut found: Vec<(u16, u16)> = std::fs::read_dir(&pci)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|device| read(device.join("class")).starts_with("0x03"))
            .filter_map(|device| {
                Some((
                    hex(read(device.join("vendor")))?,
                    hex(read(device.join("device")))?,
                ))
            })
            .collect();
        found.sort();

        let handheld = match (
            read(sys.join("class/dmi/id/sys_vendor")).as_str(),
            read(sys.join("class/dmi/id/product_name")).as_str(),
        ) {
            ("Valve", "Jupiter") => Some(Handheld::SteamDeckLcd),
            ("Valve", "Galileo") => Some(Handheld::SteamDeckOled),
            _ => None,
        };

        let cpu = read(root.join("proc/cpuinfo"))
            .lines()
            .find_map(|line| line.strip_prefix("model name"))
            .and_then(|rest| rest.split_once(':'))
            .map(|(_, name)| name.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|name| !name.is_empty());
        let memory_gib = read(root.join("proc/meminfo"))
            .lines()
            .find_map(|line| line.strip_prefix("MemTotal:"))
            .and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
            // a little under the size on the box, as the firmware keeps some
            .map(|kib| (kib + 512 * 1024) / (1024 * 1024));

        let usb = sys.join("bus/usb/devices");
        let mut devices: Vec<Device> = std::fs::read_dir(&usb)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let vendor = hex(read(entry.path().join("idVendor")))?;
                let product = hex(read(entry.path().join("idProduct")))?;
                DEVICES
                    .iter()
                    .find(|(v, p, _)| *v == vendor && *p == product)
                    .map(|(_, _, device)| *device)
            })
            .collect();
        devices.sort_by_key(|device| device.name());
        devices.dedup();

        Machine {
            gpus: gpus_of(&found),
            handheld,
            cpu,
            memory_gib,
            devices,
        }
    }
}

/// `(vendor, device)` pairs to the kinds of GPU, each once.
pub fn gpus_of(devices: &[(u16, u16)]) -> Vec<Gpu> {
    let mut gpus: Vec<Gpu> = devices
        .iter()
        .filter_map(|&(vendor, device)| match vendor {
            AMD => Some(Gpu::Amd),
            INTEL => Some(Gpu::Intel),
            NVIDIA if device >= FIRST_TURING => Some(Gpu::Nvidia),
            NVIDIA => Some(Gpu::NvidiaLegacy),
            _ => None,
        })
        .collect();
    gpus.sort();
    gpus.dedup();
    if gpus.is_empty() {
        gpus.push(Gpu::Generic);
    }
    gpus
}

/// Whether the driver is built against the kernel, so the kernel's headers must be there.
pub fn needs_headers(gpus: &[Gpu]) -> bool {
    gpus.contains(&Gpu::Nvidia)
}

/// The packages these GPUs need, each once. `games` adds the 32-bit halves Steam and
/// Proton use.
pub fn drivers(gpus: &[Gpu], games: bool) -> Vec<&'static str> {
    let mut list: Vec<&'static str> = Vec::new();
    for gpu in gpus {
        let (native, lib32): (&[&str], &[&str]) = match gpu {
            Gpu::Amd => (&["mesa", "vulkan-radeon"], &["lib32-mesa", "lib32-vulkan-radeon"]),
            Gpu::Intel => (
                &["mesa", "vulkan-intel", "intel-media-driver"],
                &["lib32-mesa", "lib32-vulkan-intel"],
            ),
            Gpu::Nvidia => (&["nvidia-open-dkms", "nvidia-utils"], &["lib32-nvidia-utils"]),
            Gpu::NvidiaLegacy => (
                &["mesa", "vulkan-nouveau"],
                &["lib32-mesa", "lib32-vulkan-nouveau"],
            ),
            // Vulkan drawn by the CPU. Without a Vulkan driver named here pacman picks one
            // for Steam by itself, and it picks NVIDIA's.
            Gpu::Generic => (&["mesa", "vulkan-swrast"], &["lib32-mesa", "lib32-vulkan-swrast"]),
        };
        list.extend(native);
        if games {
            list.extend(lib32);
        }
    }
    // a laptop that draws on the small GPU and hands games to the NVIDIA one: prime-run
    if gpus.contains(&Gpu::Nvidia) && (gpus.contains(&Gpu::Intel) || gpus.contains(&Gpu::Amd)) {
        list.push("nvidia-prime");
    }
    let mut seen = std::collections::BTreeSet::new();
    list.retain(|name| seen.insert(*name));
    list
}

/// Every package the machine should have: the drivers, and for a driver built against the
/// kernel the headers of each installed kernel.
pub fn wanted(gpus: &[Gpu], games: bool, kernels: &[String]) -> Vec<String> {
    let mut list: Vec<String> = drivers(gpus, games).into_iter().map(str::to_string).collect();
    if needs_headers(gpus) {
        list.extend(kernels.iter().map(|kernel| format!("{kernel}-headers")));
    }
    list
}

impl Gpu {
    pub fn name(self) -> &'static str {
        match self {
            Gpu::Amd => "AMD",
            Gpu::Intel => "Intel",
            Gpu::Nvidia => "NVIDIA",
            Gpu::NvidiaLegacy => "NVIDIA (older, nouveau)",
            Gpu::Generic => "no own driver",
        }
    }
}

impl Handheld {
    pub fn name(self) -> &'static str {
        match self {
            Handheld::SteamDeckLcd => "Steam Deck (LCD)",
            Handheld::SteamDeckOled => "Steam Deck (OLED)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpus_are_sorted_out_by_vendor_and_generation() {
        assert_eq!(gpus_of(&[]), vec![Gpu::Generic]);
        assert_eq!(gpus_of(&[(0x1af4, 0x1050)]), vec![Gpu::Generic]);
        // RTX 4070 and GTX 1060
        assert_eq!(gpus_of(&[(NVIDIA, 0x2786)]), vec![Gpu::Nvidia]);
        assert_eq!(gpus_of(&[(NVIDIA, 0x1c03)]), vec![Gpu::NvidiaLegacy]);
        // GTX 1650, Turing without RTX
        assert_eq!(gpus_of(&[(NVIDIA, 0x1f82)]), vec![Gpu::Nvidia]);
        // a laptop: Intel inside, NVIDIA for games
        assert_eq!(
            gpus_of(&[(INTEL, 0x9a49), (NVIDIA, 0x25a2)]),
            vec![Gpu::Intel, Gpu::Nvidia]
        );
        assert_eq!(gpus_of(&[(AMD, 0x73bf), (AMD, 0x164e)]), vec![Gpu::Amd]);
    }

    #[test]
    fn drivers_follow_the_gpus() {
        let has = |list: &[&str], name: &str| list.contains(&name);

        let generic = drivers(&[Gpu::Generic], true);
        assert!(has(&generic, "vulkan-swrast") && has(&generic, "lib32-vulkan-swrast"));
        for gpu in [Gpu::Generic, Gpu::Amd, Gpu::Intel, Gpu::NvidiaLegacy] {
            let list = drivers(&[gpu], true);
            assert!(!list.iter().any(|name| name.starts_with("nvidia")), "{gpu:?}");
            assert!(
                list.iter().any(|name| name.starts_with("lib32-vulkan-")),
                "{gpu:?}"
            );
        }
        assert!(has(&drivers(&[Gpu::Nvidia], true), "lib32-nvidia-utils"));
        // the 32-bit halves are for Steam only
        assert!(
            !drivers(&[Gpu::Amd], false)
                .iter()
                .any(|name| name.starts_with("lib32-"))
        );

        let laptop = drivers(&[Gpu::Intel, Gpu::Nvidia], true);
        assert!(has(&laptop, "vulkan-intel") && has(&laptop, "nvidia-open-dkms"));
        assert!(has(&laptop, "nvidia-prime"));
        assert!(!has(&drivers(&[Gpu::Nvidia], true), "nvidia-prime"));
        assert_eq!(laptop.iter().filter(|name| **name == "lib32-mesa").count(), 1);

        assert!(needs_headers(&[Gpu::Intel, Gpu::Nvidia]));
        assert!(!needs_headers(&[Gpu::NvidiaLegacy]));
    }

    #[test]
    fn the_nvidia_module_wants_the_headers_of_every_kernel() {
        let kernels = ["linux".to_string(), "linux-zen".to_string()];
        let nvidia = wanted(&[Gpu::Nvidia], false, &kernels);
        assert!(nvidia.contains(&"linux-headers".to_string()));
        assert!(nvidia.contains(&"linux-zen-headers".to_string()));
        let amd = wanted(&[Gpu::Amd], false, &kernels);
        assert!(!amd.iter().any(|name| name.ends_with("-headers")));
    }

    #[test]
    fn a_steam_deck_is_known_by_its_firmware() {
        let root = std::env::temp_dir().join(format!("tau-hardware-{}-deck", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("sys/class/dmi/id/sys_vendor", "Valve\n");
        write("sys/class/dmi/id/product_name", "Galileo\n");
        write("sys/bus/pci/devices/pci-04-00.0/class", "0x030000\n");
        write("sys/bus/pci/devices/pci-04-00.0/vendor", "0x1002\n");
        write("sys/bus/pci/devices/pci-04-00.0/device", "0x1435\n");
        // the sound card next to it is no display controller
        write("sys/bus/pci/devices/pci-04-00.1/class", "0x040300\n");
        write("sys/bus/pci/devices/pci-04-00.1/vendor", "0x1002\n");
        write("sys/bus/pci/devices/pci-04-00.1/device", "0x1640\n");

        write(
            "proc/cpuinfo",
            "processor	: 0
model name	: AMD Custom APU   0932
",
        );
        write(
            "proc/meminfo",
            "MemTotal:       15964112 kB
MemFree: 1 kB
",
        );
        write(
            "sys/bus/usb/devices/1-2/idVendor",
            "1220
",
        );
        write(
            "sys/bus/usb/devices/1-2/idProduct",
            "8fe4
",
        );
        write(
            "sys/bus/usb/devices/1-3/idVendor",
            "1038
",
        );
        write(
            "sys/bus/usb/devices/1-3/idProduct",
            "12e0
",
        );
        write(
            "sys/bus/usb/devices/1-4/idVendor",
            "046d
",
        );
        write(
            "sys/bus/usb/devices/1-4/idProduct",
            "c52b
",
        );

        assert_eq!(
            Machine::detect_in(&root),
            Machine {
                gpus: vec![Gpu::Amd],
                handheld: Some(Handheld::SteamDeckOled),
                cpu: Some("AMD Custom APU 0932".into()),
                memory_gib: Some(15),
                devices: vec![Device::ArctisNovaProWireless, Device::GoXlrMini],
            }
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
