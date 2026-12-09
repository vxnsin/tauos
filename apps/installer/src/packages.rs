use crate::{Bootloader, Filesystem, Gpu, Plan};

const BASE: &[&str] = &[
    "base",
    "mkinitcpio",
    "linux-firmware",
    // both: the initramfs loads the one that fits the CPU
    "amd-ucode",
    "intel-ucode",
    "efibootmgr",
    "dosfstools",
    "networkmanager",
    "bluez",
    "bluez-utils",
    "pipewire",
    "pipewire-pulse",
    "pipewire-alsa",
    "wireplumber",
    "upower",
    "power-profiles-daemon",
    "polkit",
    "sudo",
    "zram-generator",
    "fish",
];

const DESKTOP: &[&str] = &[
    "hyprland",
    "xdg-desktop-portal-hyprland",
    "xorg-xwayland",
    "greetd",
    "tau-desktop",
    "tau-apps",
    "noto-fonts",
    "noto-fonts-emoji",
    "ttf-jetbrains-mono",
    "ttf-tau-symbols",
];

const GAMES: &[&str] = &[
    "steam",
    "gamescope",
    "mangohud",
    "lib32-mangohud",
    "gamemode",
    "lib32-gamemode",
    "tauos-gaming",
];

/// Everything pacstrap installs for this plan, each package once, in a stable order.
pub fn packages(plan: &Plan) -> Vec<String> {
    let mut list: Vec<&str> = BASE.to_vec();
    list.push(&plan.kernel);
    // dkms builds the NVIDIA module against the kernel's headers
    let headers = format!("{}-headers", plan.kernel);
    if tau_hardware::needs_headers(&plan.gpus) {
        list.push(&headers);
    }
    match plan.bootloader {
        Bootloader::Limine => list.push("limine"),
        Bootloader::Grub => list.push("grub"),
        // comes with systemd
        Bootloader::SystemdBoot => {}
    }
    match plan.filesystem {
        Filesystem::Btrfs => list.extend(["btrfs-progs", "snapper", "snap-pac"]),
        Filesystem::Ext4 => list.push("e2fsprogs"),
    }
    if plan.encryption.is_some() {
        list.push("cryptsetup");
    }
    list.extend(DESKTOP);
    list.extend(tau_hardware::drivers(&plan.gpus, plan.games));
    if plan.games {
        list.extend(GAMES);
    }
    // glint draws moving wallpapers on AMD cards; on NVIDIA it does not run yet
    if plan.gpus.contains(&Gpu::Amd) && !plan.gpus.contains(&Gpu::Nvidia) {
        list.push("glint");
    }
    list.extend(plan.terminal.packages);
    if let Some(browser) = plan.browser {
        list.extend(browser.packages);
    }
    for program in &plan.programs {
        match plan.versions.get(program.id) {
            Some(version) => list.extend(version.packages),
            None => list.extend(program.packages),
        }
    }
    list.extend(plan.packages.iter().map(String::as_str));

    let mut seen = std::collections::BTreeSet::new();
    list.into_iter()
        .filter(|name| seen.insert(*name))
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Answers;
    use crate::plan::tests::{UUID, answers, system};

    fn for_gpu(gpu: Gpu, games: bool) -> Vec<String> {
        let answers = Answers {
            gpu: Some(gpu),
            games,
            ..answers()
        };
        packages(&Plan::new(answers, &system(), UUID).unwrap())
    }

    #[test]
    fn every_gpu_names_its_vulkan_driver_so_pacman_does_not_pick_one() {
        let has = |list: &[String], name: &str| list.iter().any(|package| package == name);

        let generic = for_gpu(Gpu::Generic, true);
        assert!(has(&generic, "vulkan-swrast") && has(&generic, "lib32-vulkan-swrast"));
        for gpu in [Gpu::Generic, Gpu::Amd, Gpu::Intel] {
            let list = for_gpu(gpu, true);
            assert!(!list.iter().any(|package| package.contains("nvidia")), "{gpu:?}");
            assert!(
                list.iter().any(|package| package.starts_with("lib32-vulkan-")),
                "{gpu:?}"
            );
        }
        assert!(has(&for_gpu(Gpu::Nvidia, true), "lib32-nvidia-utils"));
        // what was picked comes along, and only that
        let picked = packages(
            &Plan::new(
                Answers {
                    terminal: "kitty".into(),
                    browser: "none".into(),
                    programs: vec!["discord".into(), "spotify".into(), "discord".into()],
                    packages: vec!["htop".into()],
                    ..answers()
                },
                &system(),
                UUID,
            )
            .unwrap(),
        );
        assert!(has(&picked, "kitty") && has(&picked, "discord") && has(&picked, "spotify-launcher"));
        assert!(has(&picked, "htop"));
        assert!(!has(&picked, "alacritty") && !has(&picked, "firefox"));
        assert!(has(&generic, "alacritty") && has(&generic, "firefox"));
        // the 32-bit halves are for Steam only
        assert!(
            !for_gpu(Gpu::Generic, false)
                .iter()
                .any(|package| package.starts_with("lib32-"))
        );
    }

    #[test]
    fn versions_glint_and_their_packages() {
        let has = |list: &[String], name: &str| list.iter().any(|package| package == name);
        let coding = |versions: &[(&str, &str)]| {
            packages(
                &Plan::new(
                    Answers {
                        programs: vec!["java".into(), "node".into()],
                        versions: versions
                            .iter()
                            .map(|(a, b)| (a.to_string(), b.to_string()))
                            .collect(),
                        ..answers()
                    },
                    &system(),
                    UUID,
                )
                .unwrap(),
            )
        };
        // without a version the first one, the long-term one
        let first = coding(&[]);
        assert!(has(&first, "jdk25-openjdk") && has(&first, "nodejs-lts-krypton"));
        let picked = coding(&[("java", "17"), ("node", "26")]);
        assert!(has(&picked, "jdk17-openjdk") && has(&picked, "nodejs"));
        assert!(!has(&picked, "jdk25-openjdk") && !has(&picked, "nodejs-lts-krypton"));
        let wrong = Plan::new(
            Answers {
                programs: vec!["java".into()],
                versions: [("java".to_string(), "99".to_string())].into(),
                ..answers()
            },
            &system(),
            UUID,
        );
        assert!(wrong.is_err());

        // the TauOS theme of an app is there only when picked
        let themed = |versions: &[(&str, &str)]| {
            packages(
                &Plan::new(
                    Answers {
                        programs: vec!["spotify".into(), "vesktop".into(), "millennium".into()],
                        versions: versions
                            .iter()
                            .map(|(a, b)| (a.to_string(), b.to_string()))
                            .collect(),
                        ..answers()
                    },
                    &system(),
                    UUID,
                )
                .unwrap(),
            )
        };
        let plain = themed(&[]);
        assert!(has(&plain, "spotify-launcher") && has(&plain, "vesktop") && has(&plain, "millennium"));
        assert!(
            !plain
                .iter()
                .any(|package| ["tau-spotify", "tau-discord", "tau-steam"].contains(&package.as_str()))
        );
        let tau = themed(&[("spotify", "tau"), ("vesktop", "tau"), ("millennium", "tau")]);
        assert!(has(&tau, "tau-spotify") && has(&tau, "tau-discord") && has(&tau, "tau-steam"));

        // an AMD card gets moving wallpapers, NVIDIA does not yet
        assert!(has(&for_gpu(Gpu::Amd, true), "glint"));
        assert!(!has(&for_gpu(Gpu::Nvidia, true), "glint"));
    }
}
