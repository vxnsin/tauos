use std::fmt;
use std::path::Path;

use crate::catalog::{self, Program};
use crate::{Answers, Bootloader, Filesystem, Gpu, partition};

const GIB: u64 = 1024 * 1024 * 1024;
/// Smaller than this and a desktop with a few snapshots does not fit.
const MIN_DISK: u64 = 20 * GIB;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Firmware {
    Uefi,
    Bios,
}

/// What a disk is, as far as someone picking one cares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiskKind {
    /// No moving parts: an NVMe or SATA SSD.
    #[default]
    Ssd,
    HardDisk,
    /// Plugged in from outside: a stick, a card, a USB disk.
    Removable,
    /// The disk of a virtual machine, which is whatever the host makes of it.
    Virtual,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Disk {
    pub path: String,
    pub bytes: u64,
    pub model: String,
    pub kind: DiskKind,
    /// How many partitions are on it now. None means it is empty.
    pub partitions: u32,
}

/// The machine being installed on, as far as the plan depends on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct System {
    pub firmware: Firmware,
    pub disks: Vec<Disk>,
    /// Each kind once, never empty.
    pub gpus: Vec<Gpu>,
    pub cpu: Option<String>,
    pub memory_gib: Option<u64>,
    /// Plugged-in devices TauOS has something for.
    pub devices: Vec<tau_hardware::Device>,
}

impl System {
    pub fn detect() -> System {
        System::detect_in(Path::new("/"))
    }

    /// Reads `<root>/sys`. Split out so a made-up tree can stand in for a machine.
    pub fn detect_in(root: &Path) -> System {
        let sys = root.join("sys");
        let firmware = if sys.join("firmware/efi").is_dir() {
            Firmware::Uefi
        } else {
            Firmware::Bios
        };

        let read = |path: std::path::PathBuf| {
            std::fs::read_to_string(path)
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        let names = |dir: std::path::PathBuf| -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };

        // The disk the live system was started from must never be offered: archiso mounts
        // it at /run/archiso/bootmnt, as the disk itself or as one of its partitions.
        let started_from: Option<String> = std::fs::read_to_string(root.join("proc/mounts"))
            .unwrap_or_default()
            .lines()
            .filter_map(|line| {
                let mut fields = line.split(' ');
                let device = fields.next()?;
                (fields.next()? == "/run/archiso/bootmnt")
                    .then(|| device.trim_start_matches("/dev/").to_string())
            })
            .next();
        let is_started_from = |disk: &str| {
            started_from
                .as_deref()
                .is_some_and(|device| device == disk || sys.join("block").join(disk).join(device).is_dir())
        };

        // Whole disks only: no loop devices, ram disks, optical drives or device-mapper nodes
        let skip = ["loop", "ram", "zram", "sr", "dm-", "fd", "md"];
        let disks = names(sys.join("block"))
            .into_iter()
            .filter(|name| !skip.iter().any(|prefix| name.starts_with(prefix)))
            .filter(|name| !is_started_from(name))
            .filter_map(|name| {
                let disk = sys.join("block").join(&name);
                let sectors: u64 = read(disk.join("size")).parse().ok()?;
                let kind = if name.starts_with("vd") || name.starts_with("xvd") {
                    DiskKind::Virtual
                } else if read(disk.join("removable")) == "1" {
                    DiskKind::Removable
                } else if read(disk.join("queue/rotational")) == "1" {
                    DiskKind::HardDisk
                } else {
                    DiskKind::Ssd
                };
                // a partition is a folder in the disk's own that has a file named partition
                let partitions = names(disk.clone())
                    .iter()
                    .filter(|entry| disk.join(entry).join("partition").is_file())
                    .count() as u32;
                (sectors > 0).then(|| Disk {
                    path: format!("/dev/{name}"),
                    bytes: sectors * 512,
                    model: read(disk.join("device/model")),
                    kind,
                    partitions,
                })
            })
            .collect();

        let machine = tau_hardware::Machine::detect_in(root);
        System {
            firmware,
            disks,
            gpus: machine.gpus,
            cpu: machine.cpu,
            memory_gib: machine.memory_gib,
            devices: machine.devices,
        }
    }
}

/// The xkb layout that goes with a console keymap: `de-latin1` types `de`. Britain is the
/// one place where the two disagree on the name.
fn keyboard_of(keymap: &str) -> String {
    match keymap.split(['-', '_']).next().unwrap_or_default() {
        "uk" => "gb".to_string(),
        name => name.to_string(),
    }
}

/// Something in the answers that an install cannot go ahead with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    NoDisk,
    UnknownDisk {
        disk: String,
        there: Vec<String>,
    },
    DiskTooSmall {
        disk: String,
        gib: u64,
    },
    Hostname,
    User,
    Password,
    Passphrase,
    Locale,
    Keymap,
    Keyboard,
    Timezone,
    Kernel,
    KernelParams,
    Layout,
    Theme,
    Terminal,
    Browser,
    /// A program the catalog does not have.
    Program(String),
    /// Something that cannot be the name of a package.
    Package(String),
    /// A version the catalog does not have for that program.
    Version(String),
    /// A bootloader this machine cannot start with.
    Bootloader,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::NoDisk => write!(f, "no disk chosen"),
            Problem::UnknownDisk { disk, there } if there.is_empty() => {
                write!(f, "{disk} is not a disk here")
            }
            Problem::UnknownDisk { disk, there } => {
                write!(f, "{disk} is not a disk here, there is {}", there.join(", "))
            }
            Problem::DiskTooSmall { disk, gib } => write!(f, "{disk} has {gib} GiB, TauOS needs 20"),
            Problem::Hostname => write!(f, "hostname: letters, digits and - only, up to 63"),
            Problem::User => write!(
                f,
                "user: starts with a letter, then lowercase letters, digits, - and _, not root"
            ),
            Problem::Password => write!(f, "the password is empty"),
            Problem::Passphrase => write!(f, "the encryption passphrase is empty"),
            Problem::Locale => write!(f, "locale: like en_US.UTF-8"),
            Problem::Keymap => write!(f, "keymap: like us or de-latin1"),
            Problem::Keyboard => write!(f, "keyboard: an xkb layout like us or de"),
            Problem::Timezone => write!(f, "timezone: like Europe/Berlin"),
            Problem::Kernel => write!(f, "kernel: a package name starting with linux"),
            Problem::KernelParams => write!(f, "kernel-params: plain text on one line"),
            Problem::Layout => write!(f, "layout: TauOS has only canvas"),
            Problem::Theme => write!(f, "theme: a theme id like nebula"),
            Problem::Bootloader => write!(
                f,
                "bootloader: systemd-boot needs UEFI, and this machine starts the older way. Take limine or grub"
            ),
            Problem::Terminal => write!(f, "terminal: alacritty, kitty or ghostty"),
            Problem::Browser => write!(f, "browser: firefox, chromium, vivaldi, librewolf or none"),
            Problem::Program(id) => write!(f, "programs: there is no {id}"),
            Problem::Package(name) => write!(f, "packages: \"{name}\" is no package name"),
            Problem::Version(what) => write!(f, "versions: there is no {what}"),
        }
    }
}

/// Answers that passed every check, with everything worked out that the steps need.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub firmware: Firmware,
    pub disk: Disk,
    /// The FAT partition mounted at /boot.
    pub boot: String,
    /// The root partition itself, encrypted or not.
    pub root: String,
    /// What the root file system is made on: the partition, or the opened LUKS device.
    pub root_device: String,
    /// The partition UUID the installer gives the root partition, so the boot entry can
    /// name it before the partition exists.
    pub root_uuid: String,
    pub filesystem: Filesystem,
    pub bootloader: Bootloader,
    /// The colors the boot menu is drawn in: the picked theme's.
    pub tones: tau_theme::Tones,
    pub encryption: Option<String>,
    pub hostname: String,
    pub user: String,
    pub password: String,
    pub locale: String,
    pub keymap: String,
    /// The xkb layout the desktop types with.
    pub keyboard: String,
    pub timezone: String,
    pub gpus: Vec<Gpu>,
    pub kernel: String,
    pub kernel_params: String,
    pub autologin: bool,
    pub layout: String,
    /// `custom` when the colors were picked by hand.
    pub theme: String,
    /// The picked colors the theme `custom` is made from.
    pub colors: Option<tau_theme::Picks>,
    pub games: bool,
    pub terminal: &'static Program,
    pub browser: Option<&'static Program>,
    /// More programs, each once, in the order they were named.
    pub programs: Vec<&'static Program>,
    /// Packages picked by name, each once.
    pub packages: Vec<String>,
    /// The version of each picked program that has several.
    pub versions: std::collections::BTreeMap<&'static str, &'static catalog::Version>,
}

impl Plan {
    /// The apps that wear the TauOS theme, by their names in tau.toml's `[apps]`.
    pub fn app_themes(&self) -> Vec<&'static str> {
        catalog::THEMED
            .iter()
            .filter(|(id, _)| {
                self.versions
                    .get(id)
                    .is_some_and(|version| version.id == catalog::TAU_THEME)
            })
            .map(|(_, name)| *name)
            .collect()
    }

    /// Checks the answers against the machine. Every problem is reported, not only the first.
    pub fn new(answers: Answers, system: &System, root_uuid: &str) -> Result<Plan, Vec<Problem>> {
        let mut problems = Vec::new();
        let word = |s: &str, extra: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || extra.contains(c))
        };

        let disk = match system.disks.iter().find(|disk| disk.path == answers.disk) {
            _ if answers.disk.is_empty() => {
                problems.push(Problem::NoDisk);
                None
            }
            None => {
                let there = system.disks.iter().map(|disk| disk.path.clone()).collect();
                problems.push(Problem::UnknownDisk {
                    disk: answers.disk.clone(),
                    there,
                });
                None
            }
            Some(disk) if disk.bytes < MIN_DISK => {
                problems.push(Problem::DiskTooSmall {
                    disk: disk.path.clone(),
                    gib: disk.bytes / GIB,
                });
                None
            }
            Some(disk) => Some(disk.clone()),
        };

        let hostname = &answers.hostname;
        if !word(hostname, "-") || hostname.len() > 63 || hostname.starts_with('-') || hostname.ends_with('-')
        {
            problems.push(Problem::Hostname);
        }
        let user = &answers.user;
        if !word(user, "-_")
            || user.len() > 32
            || !user.starts_with(|c: char| c.is_ascii_lowercase())
            || user == "root"
        {
            problems.push(Problem::User);
        }
        if answers.password.is_empty() {
            problems.push(Problem::Password);
        }
        if answers.encryption.as_deref() == Some("") {
            problems.push(Problem::Passphrase);
        }

        // xx_XX.UTF-8, the only kind the installer generates
        let locale_ok = answers.locale.strip_suffix(".UTF-8").is_some_and(|name| {
            name.split_once('_').is_some_and(|(language, country)| {
                (2..=3).contains(&language.len())
                    && language.chars().all(|c| c.is_ascii_lowercase())
                    && country.len() == 2
                    && country.chars().all(|c| c.is_ascii_uppercase())
            })
        });
        if !locale_ok {
            problems.push(Problem::Locale);
        }
        if !word(&answers.keymap, "-_") {
            problems.push(Problem::Keymap);
        }
        // Derived from the keymap unless given; a bad keymap is reported once, as the keymap
        let keyboard = answers
            .keyboard
            .clone()
            .unwrap_or_else(|| keyboard_of(&answers.keymap));
        if answers.keyboard.is_some() && !word(&keyboard, "-_") {
            problems.push(Problem::Keyboard);
        }
        // A path under /usr/share/zoneinfo that cannot climb out of it
        let timezone = &answers.timezone;
        let timezone_ok = !timezone.is_empty()
            && timezone
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c))
            && !timezone.starts_with('/')
            && !timezone.ends_with('/')
            && !timezone.contains("//");
        if !timezone_ok {
            problems.push(Problem::Timezone);
        }
        if !word(&answers.kernel, "-") || !answers.kernel.starts_with("linux") {
            problems.push(Problem::Kernel);
        }
        // They end up on one line of the bootloader's config
        if !answers
            .kernel_params
            .chars()
            .all(|c| c.is_ascii_graphic() || c == ' ')
        {
            problems.push(Problem::KernelParams);
        }
        if answers.layout != "canvas" {
            problems.push(Problem::Layout);
        }
        if answers.bootloader == Bootloader::SystemdBoot && system.firmware == Firmware::Bios {
            problems.push(Problem::Bootloader);
        }
        if !word(&answers.theme, "-") {
            problems.push(Problem::Theme);
        }

        let terminal = catalog::terminal(&answers.terminal);
        if terminal.is_none() {
            problems.push(Problem::Terminal);
        }
        let browser = catalog::browser(&answers.browser);
        if browser.is_none() && answers.browser != catalog::NO_BROWSER {
            problems.push(Problem::Browser);
        }
        let mut programs: Vec<&'static Program> = Vec::new();
        for id in &answers.programs {
            match catalog::extra(id) {
                Some(program) if !programs.contains(&program) => programs.push(program),
                Some(_) => {}
                None => problems.push(Problem::Program(id.clone())),
            }
        }

        // What pacman accepts as a name. A leading - would be read as an option.
        let mut packages: Vec<String> = Vec::new();
        for name in &answers.packages {
            let ok = !name.is_empty()
                && !name.starts_with(['-', '.'])
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "@._+-".contains(c));
            if !ok {
                problems.push(Problem::Package(name.clone()));
            } else if !packages.contains(name) {
                packages.push(name.clone());
            }
        }

        let mut versions = std::collections::BTreeMap::new();
        for (id, wanted) in &answers.versions {
            let version =
                catalog::extra(id).and_then(|program| program.versions.iter().find(|v| v.id == *wanted));
            match (catalog::extra(id), version) {
                (Some(program), Some(version)) => {
                    // a version of a program that was not picked changes nothing
                    if programs.contains(&program) {
                        versions.insert(program.id, version);
                    }
                }
                _ => problems.push(Problem::Version(format!("{id} {wanted}"))),
            }
        }
        for program in &programs {
            if let Some(first) = program.versions.first() {
                versions.entry(program.id).or_insert(first);
            }
        }

        let (Some(disk), Some(terminal)) = (disk.filter(|_| problems.is_empty()), terminal) else {
            return Err(problems);
        };
        let root = partition(&disk.path, 2);
        Ok(Plan {
            firmware: system.firmware,
            boot: partition(&disk.path, 1),
            root_device: if answers.encryption.is_some() {
                "/dev/mapper/root".to_string()
            } else {
                root.clone()
            },
            root,
            root_uuid: root_uuid.to_string(),
            disk,
            filesystem: answers.filesystem,
            bootloader: answers.bootloader,
            tones: crate::boot::tones(&answers.theme, answers.colors.as_ref()),
            encryption: answers.encryption,
            hostname: answers.hostname,
            user: answers.user,
            password: answers.password,
            locale: answers.locale,
            keymap: answers.keymap,
            keyboard,
            timezone: answers.timezone,
            gpus: answers
                .gpu
                .map(|gpu| vec![gpu])
                .unwrap_or_else(|| system.gpus.clone()),
            kernel: answers.kernel,
            kernel_params: answers.kernel_params.trim().to_string(),
            autologin: answers.autologin,
            layout: answers.layout,
            theme: if answers.colors.is_some() {
                tau_theme::Theme::CUSTOM.to_string()
            } else {
                answers.theme
            },
            colors: answers.colors,
            games: answers.games,
            terminal,
            browser,
            programs,
            packages,
            versions,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const UUID: &str = "6f2b1c0e-8a4d-4e7b-9c31-5d2a7f0b9e44";

    pub fn system() -> System {
        System {
            firmware: Firmware::Uefi,
            disks: vec![
                Disk {
                    path: "/dev/nvme0n1".into(),
                    bytes: 1000 * GIB,
                    model: "Samsung SSD 990".into(),
                    ..Disk::default()
                },
                Disk {
                    path: "/dev/sda".into(),
                    bytes: 8 * GIB,
                    model: "USB stick".into(),
                    kind: DiskKind::Removable,
                    partitions: 1,
                },
            ],
            gpus: vec![Gpu::Amd],
            cpu: None,
            memory_gib: None,
            devices: Vec::new(),
        }
    }

    pub fn answers() -> Answers {
        Answers {
            disk: "/dev/nvme0n1".into(),
            user: "luis".into(),
            password: "secret".into(),
            timezone: "Europe/Berlin".into(),
            ..Answers::default()
        }
    }

    #[test]
    fn good_answers_make_a_plan() {
        let plan = Plan::new(answers(), &system(), UUID).unwrap();
        assert_eq!(plan.boot, "/dev/nvme0n1p1");
        assert_eq!(plan.root, "/dev/nvme0n1p2");
        assert_eq!(plan.root_device, "/dev/nvme0n1p2");
        assert_eq!(plan.gpus, [Gpu::Amd]);

        let encrypted = Answers {
            encryption: Some("pass phrase".into()),
            gpu: Some(Gpu::Nvidia),
            ..answers()
        };
        let plan = Plan::new(encrypted, &system(), UUID).unwrap();
        assert_eq!(plan.root_device, "/dev/mapper/root");
        // one named in the answers replaces what was found
        assert_eq!(plan.gpus, [Gpu::Nvidia]);
    }

    #[test]
    fn packages_by_name_must_be_names() {
        let picked = Answers {
            packages: vec![
                "htop".into(),
                "lib32-gamemode".into(),
                "htop".into(),
                "gtk+3".into(),
            ],
            ..answers()
        };
        let plan = Plan::new(picked, &system(), UUID).unwrap();
        assert_eq!(plan.packages, ["htop", "lib32-gamemode", "gtk+3"]);

        let bad = Answers {
            packages: vec!["--overwrite=*".into(), "Firefox".into(), "".into(), "a b".into()],
            ..answers()
        };
        let problems = Plan::new(bad, &system(), UUID).unwrap_err();
        assert_eq!(problems.len(), 4, "{problems:?}");
        assert!(
            problems
                .iter()
                .all(|problem| matches!(problem, Problem::Package(_)))
        );
    }

    #[test]
    fn every_problem_is_reported_at_once() {
        let bad = Answers {
            disk: "/dev/sdz".into(),
            hostname: "My PC".into(),
            user: "Root".into(),
            password: String::new(),
            encryption: Some(String::new()),
            locale: "german".into(),
            keymap: "de latin".into(),
            timezone: "../../etc/passwd".into(),
            kernel: "windows".into(),
            layout: "cube".into(),
            theme: "Nebula!".into(),
            ..Answers::default()
        };
        let problems = Plan::new(bad, &system(), UUID).unwrap_err();
        assert_eq!(problems.len(), 11, "{problems:?}");
        assert_eq!(
            problems[0].to_string(),
            "/dev/sdz is not a disk here, there is /dev/nvme0n1, /dev/sda"
        );
    }

    #[test]
    fn the_keyboard_follows_the_keymap_unless_given() {
        let keyboard = |keymap: &str, keyboard: Option<&str>| {
            let answers = Answers {
                keymap: keymap.into(),
                keyboard: keyboard.map(str::to_string),
                ..answers()
            };
            Plan::new(answers, &system(), UUID).map(|plan| plan.keyboard)
        };
        assert_eq!(keyboard("us", None).unwrap(), "us");
        assert_eq!(keyboard("de-latin1", None).unwrap(), "de");
        assert_eq!(keyboard("uk", None).unwrap(), "gb");
        assert_eq!(keyboard("us", Some("ch")).unwrap(), "ch");
        assert_eq!(keyboard("us", Some("c h")).unwrap_err(), [Problem::Keyboard]);
    }

    #[test]
    fn kernel_params_stay_on_one_line() {
        let with = |params: &str| {
            let answers = Answers {
                kernel_params: params.into(),
                ..answers()
            };
            Plan::new(answers, &system(), UUID).map(|plan| plan.kernel_params)
        };
        assert_eq!(
            with(" console=ttyS0 nomodeset ").unwrap(),
            "console=ttyS0 nomodeset"
        );
        assert_eq!(
            with("quiet\nprotocol: chainload").unwrap_err(),
            [Problem::KernelParams]
        );
    }

    #[test]
    fn disks_are_checked() {
        let small = Plan::new(
            Answers {
                disk: "/dev/sda".into(),
                ..answers()
            },
            &system(),
            UUID,
        )
        .unwrap_err();
        assert_eq!(
            small,
            [Problem::DiskTooSmall {
                disk: "/dev/sda".into(),
                gib: 8
            }]
        );
        let none = Plan::new(
            Answers {
                disk: String::new(),
                ..answers()
            },
            &system(),
            UUID,
        )
        .unwrap_err();
        assert_eq!(none, [Problem::NoDisk]);
    }

    #[test]
    fn names_at_the_edges() {
        let ok = |a: Answers| Plan::new(a, &system(), UUID).is_ok();
        assert!(ok(Answers {
            hostname: "a".into(),
            ..answers()
        }));
        assert!(ok(Answers {
            hostname: "tau-pc-2".into(),
            ..answers()
        }));
        assert!(!ok(Answers {
            hostname: "-tau".into(),
            ..answers()
        }));
        assert!(!ok(Answers {
            hostname: "a".repeat(64),
            ..answers()
        }));
        assert!(ok(Answers {
            user: "l_k-2".into(),
            ..answers()
        }));
        assert!(!ok(Answers {
            user: "2luis".into(),
            ..answers()
        }));
        assert!(!ok(Answers {
            user: "root".into(),
            ..answers()
        }));
        assert!(ok(Answers {
            timezone: "America/Argentina/Buenos_Aires".into(),
            ..answers()
        }));
        assert!(ok(Answers {
            timezone: "Etc/GMT+2".into(),
            ..answers()
        }));
        assert!(!ok(Answers {
            timezone: "/etc/passwd".into(),
            ..answers()
        }));
        assert!(ok(Answers {
            locale: "de_DE.UTF-8".into(),
            ..answers()
        }));
        assert!(!ok(Answers {
            locale: "de_DE".into(),
            ..answers()
        }));
        assert!(ok(Answers {
            kernel: "linux-tau".into(),
            ..answers()
        }));
    }

    #[test]
    fn detects_a_machine_from_sys() {
        let root = std::env::temp_dir().join(format!("tauos-install-{}-sys", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        std::fs::create_dir_all(root.join("sys/firmware/efi")).unwrap();
        write("sys/block/nvme0n1/size", "1953525168\n");
        write("sys/block/nvme0n1/device/model", "Samsung SSD 990 PRO 1TB  \n");
        write("sys/block/nvme0n1/queue/rotational", "0\n");
        write("sys/block/nvme0n1/nvme0n1p1/partition", "1\n");
        write("sys/block/nvme0n1/nvme0n1p2/partition", "2\n");
        write("sys/block/sda/size", "976773168\n");
        write("sys/block/sda/queue/rotational", "1\n");
        write("sys/block/sdd/size", "30000000\n");
        write("sys/block/sdd/removable", "1\n");
        write("sys/block/vda/size", "67108864\n");
        write("sys/block/vda/queue/rotational", "1\n");
        write("sys/block/loop0/size", "2048\n");
        write("sys/block/zram0/size", "16777216\n");
        write("sys/block/sdb/size", "0\n");
        // the stick the live system runs from, mounted by its first partition
        write("sys/block/sdc/size", "121077760\n");
        write("sys/block/sdc/sdc1/size", "2097152\n");
        write(
            "proc/mounts",
            "/dev/nvme0n1p2 /mnt btrfs rw 0 0\n/dev/sdc1 /run/archiso/bootmnt iso9660 ro 0 0\n",
        );
        write("sys/bus/pci/devices/0000:00:02.0/class", "0x030000\n");
        write("sys/bus/pci/devices/0000:00:02.0/vendor", "0x8086\n");
        write("sys/bus/pci/devices/0000:00:02.0/device", "0x9a49\n");
        write("sys/bus/pci/devices/0000:01:00.0/class", "0x030200\n");
        write("sys/bus/pci/devices/0000:01:00.0/vendor", "0x10de\n");
        write("sys/bus/pci/devices/0000:01:00.0/device", "0x25a2\n");
        write("sys/bus/pci/devices/0000:00:1f.3/class", "0x040300\n");
        write("sys/bus/pci/devices/0000:00:1f.3/vendor", "0x1002\n");

        let system = System::detect_in(&root);
        assert_eq!(system.firmware, Firmware::Uefi);
        assert_eq!(
            system.disks[0],
            Disk {
                path: "/dev/nvme0n1".into(),
                bytes: 1953525168 * 512,
                model: "Samsung SSD 990 PRO 1TB".into(),
                kind: DiskKind::Ssd,
                partitions: 2,
            }
        );
        let kinds: Vec<(&str, DiskKind, u32)> = system
            .disks
            .iter()
            .map(|disk| (disk.path.as_str(), disk.kind, disk.partitions))
            .collect();
        // the stick the live system runs from, sdc, is not among them
        assert_eq!(
            kinds,
            [
                ("/dev/nvme0n1", DiskKind::Ssd, 2),
                ("/dev/sda", DiskKind::HardDisk, 0),
                ("/dev/sdd", DiskKind::Removable, 0),
                ("/dev/vda", DiskKind::Virtual, 0),
            ]
        );
        // a laptop with both, and the AMD device is a sound card, not a GPU
        assert_eq!(system.gpus, [Gpu::Intel, Gpu::Nvidia]);
        std::fs::remove_dir_all(&root).unwrap();

        let empty = System::detect_in(&root);
        assert_eq!(empty.firmware, Firmware::Bios);
        assert!(empty.disks.is_empty());
    }
}
