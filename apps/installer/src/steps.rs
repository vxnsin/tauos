use std::fmt;

use crate::packages::packages;
use crate::{Bootloader, Filesystem, Firmware, Gpu, Plan, boot};

/// Where the new system is put together.
const TARGET: &str = "/mnt";

/// btrfs subvolumes and where they are mounted. Logs, caches and homes are kept out of
/// the root snapshots.
const SUBVOLUMES: &[(&str, &str)] = &[
    ("@", "/"),
    ("@home", "/home"),
    ("@root", "/root"),
    ("@srv", "/srv"),
    ("@cache", "/var/cache"),
    ("@tmp", "/var/tmp"),
    ("@log", "/var/log"),
];
const BTRFS_OPTIONS: &str = "compress=zstd:3,noatime";

/// Where an installed system gets the TauOS packages from.
pub const REPOSITORY: &str = "https://github.com/vxnsin/tauos/releases/download/repo";

/// pacman.conf of the installed system: Arch's repositories, multilib for Steam, and ours.
fn pacman_conf() -> String {
    format!(
        "[options]\nHoldPkg = pacman glibc\nArchitecture = auto\nColor\nCheckSpace\nParallelDownloads = 5\n\
         SigLevel = Required DatabaseOptional\nLocalFileSigLevel = Optional\n\n\
         [core]\nInclude = /etc/pacman.d/mirrorlist\n\n\
         [extra]\nInclude = /etc/pacman.d/mirrorlist\n\n\
         [multilib]\nInclude = /etc/pacman.d/mirrorlist\n\n\
         [tauos]\nSigLevel = Optional TrustAll\nServer = {REPOSITORY}\n"
    )
}

/// The desktop's settings as the install picked them. The apps that wear the TauOS theme
/// get it at the first login, when the session renders the theme.
fn tau_toml(plan: &Plan) -> String {
    let mut out = format!(
        "theme = \"{}\"\nlayout = \"{}\"\nterminal = \"{}\"\n",
        plan.theme, plan.layout, plan.terminal.id
    );
    let apps = plan.app_themes();
    if !apps.is_empty() {
        out.push_str("\n[apps]\n");
        for app in apps {
            out.push_str(&format!("{app} = true\n"));
        }
    }
    out
}

/// greetd shows the login screen in cage, a compositor that holds one window and nothing
/// else, with the keyboard the install chose. With autologin the first session after a
/// boot starts by itself; after a logout the login screen is there.
fn greetd_conf(plan: &Plan) -> String {
    let mut conf = format!(
        "[terminal]\nvt = 1\n\n[default_session]\n\
         command = \"env XKB_DEFAULT_LAYOUT={} cage -s -- tau-greeter\"\nuser = \"greeter\"\n",
        plan.keyboard
    );
    if plan.autologin {
        conf.push_str(&format!(
            "\n[initial_session]\ncommand = \"tau-session\"\nuser = \"{}\"\n",
            plan.user
        ));
    }
    conf
}

/// Who the login screen logs in, what runs then, and the colors it is drawn in.
fn greeter_json(plan: &Plan) -> String {
    format!(
        "{{\n  \"user\": \"{}\",\n  \"command\": [\"tau-session\"],\n  \"theme\": \"{}\"\n}}\n",
        plan.user, plan.theme
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub program: String,
    pub args: Vec<String>,
    /// Fed to the program instead of being put on its command line, where every process
    /// on the machine could read it.
    pub stdin: Option<String>,
}

impl fmt::Display for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.program)?;
        for arg in &self.args {
            let plain = !arg.is_empty()
                && arg
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "/-_=.,:+@%".contains(c));
            if plain {
                write!(f, " {arg}")?
            } else {
                write!(f, " '{}'", arg.replace('\'', "'\\''"))?
            }
        }
        // what goes in on stdin is a password or a passphrase: never shown
        if self.stdin.is_some() {
            write!(f, " <<< ***")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Run(Command),
    /// Runs the command and writes what it prints to that file.
    RunInto(Command, String),
    Write {
        path: String,
        content: String,
        mode: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub title: &'static str,
    pub actions: Vec<Action>,
}

fn run<const N: usize>(program: &str, args: [&str; N]) -> Action {
    Action::Run(Command {
        program: program.to_string(),
        args: args.iter().map(|arg| arg.to_string()).collect(),
        stdin: None,
    })
}

fn run_with_stdin<const N: usize>(program: &str, args: [&str; N], stdin: String) -> Action {
    Action::Run(Command {
        program: program.to_string(),
        args: args.iter().map(|arg| arg.to_string()).collect(),
        stdin: Some(stdin),
    })
}

fn chroot<const N: usize>(args: [&str; N]) -> Action {
    let mut all = vec![TARGET.to_string()];
    all.extend(args.iter().map(|arg| arg.to_string()));
    Action::Run(Command {
        program: "arch-chroot".to_string(),
        args: all,
        stdin: None,
    })
}

/// A picture written to `path` in the new system. Its bytes go in as base64 through the
/// command's input.
fn picture(path: &str, bytes: &[u8]) -> Action {
    let target = format!("{TARGET}{path}");
    let folder = target.rsplit_once('/').map_or("/", |(folder, _)| folder);
    run_with_stdin(
        "sh",
        ["-c", &format!("mkdir -p {folder} && base64 -d > {target}")],
        boot::base64(bytes),
    )
}

fn write(path: &str, content: impl Into<String>) -> Action {
    Action::Write {
        path: format!("{TARGET}{path}"),
        content: content.into(),
        mode: 0o644,
    }
}

/// The kernel command line of the boot entry.
fn cmdline(plan: &Plan) -> String {
    let mut parts = Vec::new();
    if plan.encryption.is_some() {
        parts.push(format!("cryptdevice=PARTUUID={}:root", plan.root_uuid));
        parts.push("root=/dev/mapper/root".to_string());
    } else {
        parts.push(format!("root=PARTUUID={}", plan.root_uuid));
    }
    parts.push("rw".to_string());
    if plan.filesystem == Filesystem::Btrfs {
        parts.push("rootflags=subvol=@".to_string());
    }
    if plan.gpus.contains(&Gpu::Nvidia) {
        parts.push("nvidia-drm.modeset=1".to_string());
    }
    if !plan.kernel_params.is_empty() {
        parts.push(plan.kernel_params.clone());
    }
    parts.push("quiet".to_string());
    parts.join(" ")
}

/// Everything an install does, in order.
pub fn steps(plan: &Plan) -> Vec<Step> {
    let disk = plan.disk.path.as_str();
    let (boot, root, device) = (plan.boot.as_str(), plan.root.as_str(), plan.root_device.as_str());
    let btrfs = plan.filesystem == Filesystem::Btrfs;
    let mut steps = Vec::new();

    // Partition 1 is /boot (FAT, so the bootloader can read the kernel), 2 is the root.
    // A BIOS machine also gets a small partition 3 the bootloader's second stage lives in.
    let root_guid = format!("2:{}", plan.root_uuid);
    let mut partition = vec![run("sgdisk", ["--zap-all", disk])];
    partition.push(match plan.firmware {
        Firmware::Uefi => run(
            "sgdisk",
            [
                "-n",
                "1:0:+2G",
                "-t",
                "1:ef00",
                "-c",
                "1:tauos-boot",
                "-n",
                "2:0:0",
                "-t",
                "2:8304",
                "-c",
                "2:tauos-root",
                "-u",
                &root_guid,
                disk,
            ],
        ),
        Firmware::Bios => run(
            "sgdisk",
            [
                "-n",
                "3:0:+1M",
                "-t",
                "3:ef02",
                "-c",
                "3:tauos-bios",
                "-n",
                "1:0:+2G",
                "-t",
                "1:8300",
                "-c",
                "1:tauos-boot",
                "-n",
                "2:0:0",
                "-t",
                "2:8304",
                "-c",
                "2:tauos-root",
                "-u",
                &root_guid,
                disk,
            ],
        ),
    });
    partition.push(run("partprobe", [disk]));
    partition.push(run("udevadm", ["settle"]));
    steps.push(Step {
        title: "Partitioning the disk",
        actions: partition,
    });

    if let Some(passphrase) = &plan.encryption {
        steps.push(Step {
            title: "Encrypting",
            actions: vec![
                run_with_stdin(
                    "cryptsetup",
                    [
                        "luksFormat",
                        "--type",
                        "luks2",
                        "--batch-mode",
                        "--key-file",
                        "-",
                        root,
                    ],
                    passphrase.clone(),
                ),
                run_with_stdin(
                    "cryptsetup",
                    ["open", "--key-file", "-", root, "root"],
                    passphrase.clone(),
                ),
            ],
        });
    }

    let mut format = vec![run("mkfs.fat", ["-F", "32", "-n", "TAUBOOT", boot])];
    format.push(if btrfs {
        run("mkfs.btrfs", ["-f", "-L", "tauos", device])
    } else {
        run("mkfs.ext4", ["-F", "-L", "tauos", device])
    });
    steps.push(Step {
        title: "Formatting",
        actions: format,
    });

    let mut mount = Vec::new();
    if btrfs {
        mount.push(run("mount", [device, TARGET]));
        for (subvolume, _) in SUBVOLUMES {
            mount.push(run(
                "btrfs",
                ["subvolume", "create", &format!("{TARGET}/{subvolume}")],
            ));
        }
        mount.push(run("umount", [TARGET]));
        for (subvolume, at) in SUBVOLUMES {
            let options = format!("subvol={subvolume},{BTRFS_OPTIONS}");
            let at = format!("{TARGET}{}", at.trim_end_matches('/'));
            mount.push(run("mount", ["--mkdir", "-o", &options, device, &at]));
        }
    } else {
        mount.push(run("mount", [device, TARGET]));
    }
    mount.push(run("mount", ["--mkdir", boot, &format!("{TARGET}/boot")]));
    steps.push(Step {
        title: "Mounting",
        actions: mount,
    });

    let mut pacstrap = vec!["-K".to_string(), TARGET.to_string()];
    pacstrap.extend(packages(plan));
    steps.push(Step {
        title: "Installing packages",
        actions: vec![
            // pacman checks signatures against the keyring of the system it runs on, and a
            // live system starts without one
            run("pacman-key", ["--init"]),
            run("pacman-key", ["--populate"]),
            Action::Run(Command {
                program: "pacstrap".to_string(),
                args: pacstrap,
                stdin: None,
            }),
            Action::RunInto(
                Command {
                    program: "genfstab".to_string(),
                    args: vec!["-U".to_string(), TARGET.to_string()],
                    stdin: None,
                },
                format!("{TARGET}/etc/fstab"),
            ),
        ],
    });

    // en_US is always generated: programs fall back to it
    let mut locales = String::from("en_US.UTF-8 UTF-8\n");
    if plan.locale != "en_US.UTF-8" {
        locales.push_str(&format!("{} UTF-8\n", plan.locale));
    }
    steps.push(Step {
        title: "Setting up the system",
        actions: vec![
            write("/etc/hostname", format!("{}\n", plan.hostname)),
            write("/etc/locale.gen", locales),
            write("/etc/locale.conf", format!("LANG={}\n", plan.locale)),
            // XKBLAYOUT is where systemd keeps the desktop's layout; hypr/init.lua reads it
            write(
                "/etc/vconsole.conf",
                format!("KEYMAP={}\nXKBLAYOUT={}\n", plan.keymap, plan.keyboard),
            ),
            write("/etc/pacman.conf", pacman_conf()),
            write(
                "/etc/systemd/zram-generator.conf",
                "[zram0]\nzram-size = min(ram, 8192)\ncompression-algorithm = zstd\n",
            ),
            chroot([
                "ln",
                "-sf",
                &format!("/usr/share/zoneinfo/{}", plan.timezone),
                "/etc/localtime",
            ]),
            chroot(["hwclock", "--systohc"]),
            chroot(["locale-gen"]),
        ],
    });

    let docker = plan.programs.iter().any(|program| program.id == "docker");
    // gamemode's group may change the CPU's governor without asking for a password, and
    // docker's may use containers without sudo
    let mut groups = vec!["wheel"];
    if plan.games {
        groups.push("gamemode");
    }
    if docker {
        groups.push("docker");
    }
    let groups = groups.join(",");
    steps.push(Step {
        title: "Creating the user",
        actions: vec![
            chroot(["useradd", "-m", "-G", &groups, "-s", "/usr/bin/fish", &plan.user]),
            Action::Run(Command {
                program: "arch-chroot".to_string(),
                args: vec![TARGET.to_string(), "chpasswd".to_string()],
                stdin: Some(format!("{}:{}\n", plan.user, plan.password)),
            }),
            // root has no password: sudo is the way in
            chroot(["passwd", "-l", "root"]),
            Action::Write {
                path: format!("{TARGET}/etc/sudoers.d/wheel"),
                content: "%wheel ALL=(ALL:ALL) ALL\n".to_string(),
                mode: 0o440,
            },
        ],
    });

    if plan.encryption.is_some() {
        steps.push(Step {
            title: "Building the initramfs",
            actions: vec![
                // the stock hooks plus encrypt, which asks for the passphrase at boot
                write(
                    "/etc/mkinitcpio.conf.d/tauos.conf",
                    "HOOKS=(base udev autodetect microcode modconf kms keyboard keymap consolefont block encrypt filesystems fsck)\n",
                ),
                chroot(["mkinitcpio", "-P"]),
            ],
        });
    }

    let kernel_line = cmdline(plan);
    let bootloader = match plan.bootloader {
        Bootloader::Limine => {
            let mut actions = vec![
                write(
                    "/boot/limine.conf",
                    boot::limine_conf(&plan.tones, &plan.kernel, &kernel_line),
                ),
                picture(boot::LIMINE_WALLPAPER, &boot::limine_wallpaper(&plan.tones)),
            ];
            match plan.firmware {
                Firmware::Uefi => {
                    let efi = format!("{TARGET}/usr/share/limine/BOOTX64.EFI");
                    actions.push(run(
                        "install",
                        ["-D", &efi, &format!("{TARGET}/boot/EFI/limine/BOOTX64.EFI")],
                    ));
                    // also where firmware looks without being told, for machines that forget their boot entries
                    actions.push(run(
                        "install",
                        ["-D", &efi, &format!("{TARGET}/boot/EFI/BOOT/BOOTX64.EFI")],
                    ));
                    actions.push(run(
                        "efibootmgr",
                        [
                            "--create",
                            "--disk",
                            disk,
                            "--part",
                            "1",
                            "--label",
                            "TauOS",
                            "--loader",
                            "\\EFI\\limine\\BOOTX64.EFI",
                            "--unicode",
                        ],
                    ));
                }
                Firmware::Bios => {
                    actions.push(run(
                        "install",
                        [
                            "-D",
                            &format!("{TARGET}/usr/share/limine/limine-bios.sys"),
                            &format!("{TARGET}/boot/limine/limine-bios.sys"),
                        ],
                    ));
                    actions.push(chroot(["limine", "bios-install", disk, "3"]));
                }
            }
            actions
        }
        Bootloader::Grub => {
            let theme = boot::GRUB_THEME;
            let mut actions = vec![match plan.firmware {
                Firmware::Uefi => chroot([
                    "grub-install",
                    "--target=x86_64-efi",
                    "--efi-directory=/boot",
                    "--boot-directory=/boot",
                    "--bootloader-id=TauOS",
                ]),
                Firmware::Bios => {
                    chroot(["grub-install", "--target=i386-pc", "--boot-directory=/boot", disk])
                }
            }];
            if plan.firmware == Firmware::Uefi {
                // also where firmware looks without being told, for machines that forget their boot entries
                actions.push(chroot([
                    "grub-install",
                    "--target=x86_64-efi",
                    "--efi-directory=/boot",
                    "--boot-directory=/boot",
                    "--removable",
                ]));
            }
            actions.push(write(
                &format!("{theme}/theme.txt"),
                boot::grub_theme(&plan.tones),
            ));
            for (name, bytes) in boot::grub_pictures(&plan.tones) {
                actions.push(picture(&format!("{theme}/{name}"), &bytes));
            }
            for (file, name, size, from) in boot::GRUB_FONTS {
                actions.push(chroot([
                    "grub-mkfont",
                    "-s",
                    size,
                    "-n",
                    name,
                    "-o",
                    &format!("{theme}/{file}"),
                    from,
                ]));
            }
            actions.push(write("/etc/default/grub", boot::grub_default(&kernel_line)));
            actions.push(write(
                "/boot/grub/grub.cfg",
                boot::grub_cfg(&plan.kernel, &kernel_line),
            ));
            actions
        }
        // its menu is plain text: there is nothing to color
        Bootloader::SystemdBoot => vec![
            chroot(["bootctl", "install", "--esp-path=/boot"]),
            write("/boot/loader/loader.conf", boot::loader_conf()),
            write(
                "/boot/loader/entries/tauos.conf",
                boot::loader_entry(&plan.kernel, &kernel_line),
            ),
        ],
    };
    steps.push(Step {
        title: "Installing the bootloader",
        actions: bootloader,
    });

    let mut services = vec![
        "systemctl",
        "enable",
        "NetworkManager",
        "bluetooth",
        "greetd",
        "tau-hardware",
    ];
    if btrfs {
        services.extend(["snapper-timeline.timer", "snapper-cleanup.timer"]);
    }
    if docker {
        services.push("docker.service");
    }
    let mut enable = vec![TARGET.to_string()];
    enable.extend(services.iter().map(|s| s.to_string()));
    let home = format!("/home/{}", plan.user);
    let mut desktop = vec![
        Action::Run(Command {
            program: "arch-chroot".to_string(),
            args: enable,
            stdin: None,
        }),
        write("/etc/greetd/config.toml", greetd_conf(plan)),
        write("/etc/tau/greeter.json", greeter_json(plan)),
        write(&format!("{home}/.config/tau/tau.toml"), tau_toml(plan)),
    ];
    // colors picked by hand become a theme of the user's own, next to the shipped ones,
    // and once more where the login screen, which cannot read a home folder, finds it
    if let Some(picks) = &plan.colors {
        desktop.push(write(
            &format!("/etc/tau/themes/{}.json", tau_theme::Theme::CUSTOM),
            tau_theme::Theme::custom(picks).to_json(),
        ));
        desktop.push(write(
            &format!("{home}/.config/tau/themes/{}.json", tau_theme::Theme::CUSTOM),
            tau_theme::Theme::custom(picks).to_json(),
        ));
    }
    desktop.push(chroot([
        "chown",
        "-R",
        &format!("{0}:{0}", plan.user),
        &format!("{home}/.config"),
    ]));
    steps.push(Step {
        title: "Setting up the desktop",
        actions: desktop,
    });
    if btrfs {
        steps.push(Step {
            title: "Taking the first snapshot",
            actions: vec![
                chroot(["snapper", "--no-dbus", "-c", "root", "create-config", "/"]),
                chroot([
                    "snapper",
                    "--no-dbus",
                    "-c",
                    "root",
                    "create",
                    "-d",
                    "fresh install",
                ]),
            ],
        });
    }

    // The keyring pacstrap made for the new system has an agent of its own, which runs on
    // the live system with its files in the target, and has to go before the target can.
    // Even then the target may stay busy for a moment (seen in the VM), so the unmount is
    // tried a few times.
    let keyring = format!("{TARGET}/etc/pacman.d/gnupg");
    let unmount = format!("for try in 1 2 3 4 5; do umount -R {TARGET} && exit 0; sleep 2; done; exit 1");
    let mut finish = vec![
        run("gpgconf", ["--homedir", &keyring, "--kill", "all"]),
        run("sync", [] as [&str; 0]),
        run("sh", ["-c", &unmount]),
    ];
    if plan.encryption.is_some() {
        finish.push(run("cryptsetup", ["close", "root"]));
    }
    steps.push(Step {
        title: "Finishing",
        actions: finish,
    });

    steps
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::{UUID, answers, system};
    use crate::{Answers, System};

    fn lines(plan: &Plan) -> Vec<String> {
        steps(plan)
            .iter()
            .flat_map(|step| &step.actions)
            .map(|action| match action {
                Action::Run(command) => command.to_string(),
                Action::RunInto(command, path) => format!("{command} > {path}"),
                Action::Write { path, mode, .. } => format!("write {path} {mode:o}"),
            })
            .collect()
    }

    fn plan(answers: Answers, system: &System) -> Plan {
        Plan::new(answers, system, UUID).unwrap()
    }

    #[test]
    fn a_default_install_on_uefi() {
        let plan = plan(answers(), &system());
        let lines = lines(&plan);
        let expected = [
            "sgdisk --zap-all /dev/nvme0n1",
            "sgdisk -n 1:0:+2G -t 1:ef00 -c 1:tauos-boot -n 2:0:0 -t 2:8304 -c 2:tauos-root -u 2:6f2b1c0e-8a4d-4e7b-9c31-5d2a7f0b9e44 /dev/nvme0n1",
            "partprobe /dev/nvme0n1",
            "udevadm settle",
            "mkfs.fat -F 32 -n TAUBOOT /dev/nvme0n1p1",
            "mkfs.btrfs -f -L tauos /dev/nvme0n1p2",
            "mount /dev/nvme0n1p2 /mnt",
            "btrfs subvolume create /mnt/@",
        ];
        assert_eq!(&lines[..expected.len()], expected);
        assert!(
            lines.contains(
                &"mount --mkdir -o subvol=@,compress=zstd:3,noatime /dev/nvme0n1p2 /mnt".to_string()
            )
        );
        assert!(lines.contains(
            &"mount --mkdir -o subvol=@log,compress=zstd:3,noatime /dev/nvme0n1p2 /mnt/var/log".to_string()
        ));
        let at = |line: &str| lines.iter().position(|l| l.starts_with(line)).unwrap();
        assert!(at("pacman-key --init") < at("pacman-key --populate"));
        assert!(at("pacman-key --populate") < at("pacstrap -K /mnt base"));
        assert!(lines.contains(&"genfstab -U /mnt > /mnt/etc/fstab".to_string()));
        assert!(lines.contains(
            &"arch-chroot /mnt ln -sf /usr/share/zoneinfo/Europe/Berlin /etc/localtime".to_string()
        ));
        assert!(lines.contains(&"write /mnt/etc/sudoers.d/wheel 440".to_string()));
        assert!(lines.contains(&"efibootmgr --create --disk /dev/nvme0n1 --part 1 --label TauOS --loader '\\EFI\\limine\\BOOTX64.EFI' --unicode".to_string()));
        assert!(
            at("write /mnt/boot/limine.conf")
                < at(
                    "sh -c 'mkdir -p /mnt/boot/limine && base64 -d > /mnt/boot/limine/wallpaper.png' <<< ***"
                )
        );
        assert!(
            lines.contains(
                &"arch-chroot /mnt snapper --no-dbus -c root create -d 'fresh install'".to_string()
            )
        );
        assert!(lines.last().unwrap().contains("umount -R /mnt && exit 0"));
        assert!(lines.contains(&"gpgconf --homedir /mnt/etc/pacman.d/gnupg --kill all".to_string()));
        assert!(
            !lines
                .iter()
                .any(|line| line.contains("cryptsetup") || line.contains("mkinitcpio -P"))
        );
    }

    #[test]
    fn nothing_is_mounted_before_it_is_formatted_or_installed_before_it_is_mounted() {
        for answers in [
            answers(),
            Answers {
                filesystem: Filesystem::Ext4,
                encryption: Some("x".into()),
                ..answers()
            },
        ] {
            let lines = lines(&plan(answers, &system()));
            let at = |needle: &str| {
                lines
                    .iter()
                    .position(|line| line.starts_with(needle))
                    .expect(needle)
            };
            assert!(at("sgdisk --zap-all") < at("mkfs.fat"));
            assert!(at("mkfs.") < at("mount "));
            assert!(at("mount --mkdir /dev/nvme0n1p1 /mnt/boot") < at("pacstrap"));
            assert!(at("pacstrap") < at("genfstab"));
            assert!(at("genfstab") < at("arch-chroot"));
            assert!(at("write /mnt/boot/limine.conf") < at("gpgconf --homedir /mnt"));
            assert!(at("gpgconf --homedir /mnt") < at("sh -c 'for try"));
        }
    }

    #[test]
    fn passwords_never_show() {
        let secret = Answers {
            password: "hunter2".into(),
            encryption: Some("open sesame".into()),
            ..answers()
        };
        let plan = plan(secret, &system());
        let lines = lines(&plan);
        assert!(
            !lines
                .iter()
                .any(|line| line.contains("hunter2") || line.contains("open sesame"))
        );
        assert!(lines.contains(&"arch-chroot /mnt chpasswd <<< ***".to_string()));
        assert!(
            lines.contains(
                &"cryptsetup luksFormat --type luks2 --batch-mode --key-file - /dev/nvme0n1p2 <<< ***"
                    .to_string()
            )
        );
        // but they do reach the programs
        let stdin: Vec<String> = steps(&plan)
            .iter()
            .flat_map(|step| &step.actions)
            .filter_map(|action| match action {
                // pictures go in the same way, and are no secret
                Action::Run(command) if command.program != "sh" => command.stdin.clone(),
                _ => None,
            })
            .collect();
        assert_eq!(stdin, ["open sesame", "open sesame", "luis:hunter2\n"]);
    }

    #[test]
    fn encryption_changes_the_device_the_hooks_and_the_boot_entry() {
        let plan = plan(
            Answers {
                encryption: Some("x".into()),
                ..answers()
            },
            &system(),
        );
        let lines = lines(&plan);
        assert!(lines.contains(&"mkfs.btrfs -f -L tauos /dev/mapper/root".to_string()));
        assert!(lines.contains(&"write /mnt/etc/mkinitcpio.conf.d/tauos.conf 644".to_string()));
        assert!(lines.contains(&"arch-chroot /mnt mkinitcpio -P".to_string()));
        assert_eq!(lines.last().unwrap(), "cryptsetup close root");
        assert_eq!(
            cmdline(&plan),
            "cryptdevice=PARTUUID=6f2b1c0e-8a4d-4e7b-9c31-5d2a7f0b9e44:root root=/dev/mapper/root rw rootflags=subvol=@ quiet"
        );
    }

    fn written(plan: &Plan, path: &str) -> String {
        steps(plan)
            .iter()
            .flat_map(|step| &step.actions)
            .find_map(|action| match action {
                Action::Write {
                    path: at, content, ..
                } if at == path => Some(content.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{path} is not written"))
    }

    #[test]
    fn the_installed_system_knows_its_repositories_and_keyboard() {
        let german = Answers {
            keymap: "de-latin1".into(),
            ..answers()
        };
        let plan = plan(german, &system());
        let pacman = written(&plan, "/mnt/etc/pacman.conf");
        for section in ["[core]", "[extra]", "[multilib]", "[tauos]"] {
            assert!(pacman.contains(section), "{section} is missing");
        }
        assert!(pacman.ends_with(&format!("Server = {REPOSITORY}\n")));
        assert_eq!(
            written(&plan, "/mnt/etc/vconsole.conf"),
            "KEYMAP=de-latin1\nXKBLAYOUT=de\n"
        );
    }

    #[test]
    fn the_login() {
        let asked = written(&plan(answers(), &system()), "/mnt/etc/greetd/config.toml");
        assert!(asked.contains("command = \"env XKB_DEFAULT_LAYOUT=us cage -s -- tau-greeter\""));
        assert!(!asked.contains("initial_session"));
        let who = written(&plan(answers(), &system()), "/mnt/etc/tau/greeter.json");
        assert_eq!(
            who,
            "{\n  \"user\": \"luis\",\n  \"command\": [\"tau-session\"],\n  \"theme\": \"nebula\"\n}\n"
        );

        let auto = Answers {
            autologin: true,
            ..answers()
        };
        let straight_in = written(&plan(auto, &system()), "/mnt/etc/greetd/config.toml");
        assert!(straight_in.ends_with("[initial_session]\ncommand = \"tau-session\"\nuser = \"luis\"\n"));
    }

    #[test]
    fn the_boot_entry() {
        let plan = plan(
            Answers {
                kernel: "linux-tau".into(),
                kernel_params: "console=ttyS0".into(),
                gpu: Some(Gpu::Nvidia),
                filesystem: Filesystem::Ext4,
                ..answers()
            },
            &system(),
        );
        let entry = steps(&plan)
            .into_iter()
            .flat_map(|step| step.actions)
            .find_map(|action| match action {
                Action::Write { path, content, .. } if path == "/mnt/boot/limine.conf" => Some(content),
                _ => None,
            })
            .unwrap();
        assert!(entry.starts_with("timeout: 3\ninterface_branding: TauOS\n"));
        assert!(entry.ends_with(
            "\n\n/TauOS\n    protocol: linux\n    path: boot():/vmlinuz-linux-tau\n    cmdline: root=PARTUUID=6f2b1c0e-8a4d-4e7b-9c31-5d2a7f0b9e44 rw nvidia-drm.modeset=1 console=ttyS0 quiet\n    module_path: boot():/initramfs-linux-tau.img\n"
        ));
    }

    #[test]
    fn each_bootloader_is_installed_its_own_way() {
        let with = |bootloader: Bootloader, system: &System| {
            lines(&plan(
                Answers {
                    bootloader,
                    ..answers()
                },
                system,
            ))
        };
        let bios = System {
            firmware: Firmware::Bios,
            ..system()
        };

        let grub = with(Bootloader::Grub, &system());
        let at = |line: &str| {
            grub.iter()
                .position(|l| l.starts_with(line))
                .unwrap_or_else(|| panic!("{line} is missing"))
        };
        assert!(grub.contains(&"arch-chroot /mnt grub-install --target=x86_64-efi --efi-directory=/boot --boot-directory=/boot --bootloader-id=TauOS".to_string()));
        assert!(grub.iter().any(|line| line.ends_with("--removable")));
        for name in ["select_w", "select_c", "select_e", "background", "mark"] {
            let line = format!(
                "sh -c 'mkdir -p /mnt/boot/grub/themes/tauos && base64 -d > /mnt/boot/grub/themes/tauos/{name}.png' <<< ***"
            );
            assert!(grub.contains(&line), "{line}");
        }
        assert!(grub.contains(&"arch-chroot /mnt grub-mkfont -s 34 -n 'TauOS Title' -o /boot/grub/themes/tauos/title.pf2 /usr/share/fonts/TTF/Rubik-Regular.ttf".to_string()));
        assert!(at("write /mnt/boot/grub/grub.cfg") > at("arch-chroot /mnt grub-mkfont"));
        assert!(!grub.iter().any(|line| line.contains("limine")));
        let old = with(Bootloader::Grub, &bios);
        assert!(old.contains(
            &"arch-chroot /mnt grub-install --target=i386-pc --boot-directory=/boot /dev/nvme0n1".to_string()
        ));
        assert!(!old.iter().any(|line| line.contains("--removable")));

        let plain = with(Bootloader::SystemdBoot, &system());
        assert!(plain.contains(&"arch-chroot /mnt bootctl install --esp-path=/boot".to_string()));
        assert!(
            plain
                .iter()
                .any(|line| line.starts_with("write /mnt/boot/loader/entries/tauos.conf"))
        );
        assert!(
            !plain
                .iter()
                .any(|line| line.contains("limine") || line.contains("grub"))
        );
        // it cannot start a machine that has no UEFI
        let refused = Plan::new(
            Answers {
                bootloader: Bootloader::SystemdBoot,
                ..answers()
            },
            &bios,
            UUID,
        );
        assert_eq!(refused.unwrap_err(), [crate::Problem::Bootloader]);
    }

    #[test]
    fn bios_and_ext4() {
        let bios = System {
            firmware: Firmware::Bios,
            ..system()
        };
        let lines = lines(&plan(
            Answers {
                disk: "/dev/nvme0n1".into(),
                filesystem: Filesystem::Ext4,
                ..answers()
            },
            &bios,
        ));
        assert!(lines[1].starts_with("sgdisk -n 3:0:+1M -t 3:ef02"));
        assert!(lines.contains(&"mkfs.ext4 -F -L tauos /dev/nvme0n1p2".to_string()));
        assert!(lines.contains(&"arch-chroot /mnt limine bios-install /dev/nvme0n1 3".to_string()));
        assert!(
            !lines
                .iter()
                .any(|line| line.contains("btrfs") || line.contains("snapper"))
        );
        assert!(!lines.iter().any(|line| line.starts_with("efibootmgr")));
    }

    #[test]
    fn picked_colors_become_a_theme_of_the_users_own() {
        let written = |answers: Answers| -> Vec<(String, String)> {
            steps(&plan(answers, &system()))
                .into_iter()
                .flat_map(|step| step.actions)
                .filter_map(|action| match action {
                    Action::Write { path, content, .. } => Some((path, content)),
                    _ => None,
                })
                .collect()
        };
        let find = |files: &[(String, String)], end: &str| {
            files
                .iter()
                .find(|(path, _)| path.ends_with(end))
                .map(|(_, content)| content.clone())
        };

        let plain = written(answers());
        assert!(find(&plain, "tau.toml").unwrap().contains("theme = \"nebula\""));
        assert!(!find(&plain, "tau.toml").unwrap().contains("[apps]"));

        // an app with the TauOS theme is on in the settings, ready for the first login
        let themed = written(Answers {
            programs: vec!["spotify".into(), "vesktop".into()],
            versions: [("spotify".to_string(), "tau".to_string())].into(),
            ..answers()
        });
        let settings = find(&themed, "tau.toml").unwrap();
        assert!(settings.ends_with("\n[apps]\nspotify = true\n"), "{settings}");
        let read: tau_config::Settings = toml::from_str(&settings).unwrap();
        assert!(read.apps.spotify && !read.apps.discord);
        assert_eq!(find(&plain, "themes/custom.json"), None);

        let picks = tau_theme::Picks {
            primary: "#12abef".parse().unwrap(),
            ..tau_theme::Picks::default()
        };
        let own = written(Answers {
            colors: Some(picks),
            ..answers()
        });
        assert!(find(&own, "tau.toml").unwrap().contains("theme = \"custom\""));
        let file = find(&own, "/mnt/home/luis/.config/tau/themes/custom.json").unwrap();
        let theme = tau_theme::Theme::from_json("custom", &file).unwrap();
        assert_eq!(theme.colors.primary, picks.primary);
    }

    #[test]
    fn packages_follow_the_choices() {
        let names = |answers: Answers| packages(&plan(answers, &system()));
        let default = names(answers());
        for package in [
            "base",
            "linux",
            "btrfs-progs",
            "snapper",
            "hyprland",
            "tau-desktop",
            "vulkan-radeon",
            "lib32-vulkan-radeon",
            "steam",
        ] {
            assert!(default.contains(&package.to_string()), "{package}");
        }
        assert!(!default.contains(&"cryptsetup".to_string()));
        let mut sorted = default.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), default.len(), "a package is listed twice");

        let lean = names(Answers {
            games: false,
            gpu: Some(Gpu::Nvidia),
            filesystem: Filesystem::Ext4,
            encryption: Some("x".into()),
            kernel: "linux-tau".into(),
            ..answers()
        });
        for package in [
            "linux-tau",
            "linux-tau-headers",
            "nvidia-open-dkms",
            "e2fsprogs",
            "cryptsetup",
        ] {
            assert!(lean.contains(&package.to_string()), "{package}");
        }
        assert!(
            !lean
                .iter()
                .any(|p| p == "steam" || p.starts_with("lib32-") || p == "snapper")
        );
    }
}
