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

const GAMES: &[&str] = &["steam", "gamescope", "mangohud", "lib32-mangohud", "tauos-gaming"];

fn gpu(gpu: Gpu, games: bool) -> Vec<&'static str> {
    let (native, lib32): (&[&str], &[&str]) = match gpu {
        Gpu::Amd => (&["mesa", "vulkan-radeon"], &["lib32-mesa", "lib32-vulkan-radeon"]),
        Gpu::Intel => (
            &["mesa", "vulkan-intel", "intel-media-driver"],
            &["lib32-mesa", "lib32-vulkan-intel"],
        ),
        Gpu::Nvidia => (&["nvidia-open-dkms", "nvidia-utils"], &["lib32-nvidia-utils"]),
        // Vulkan drawn by the CPU. Without a Vulkan driver named here pacman picks one for
        // Steam by itself, and it picks NVIDIA's.
        Gpu::Generic => (&["mesa", "vulkan-swrast"], &["lib32-mesa", "lib32-vulkan-swrast"]),
    };
    // The 32-bit halves are only there for Steam and Proton
    let mut packages = native.to_vec();
    if games {
        packages.extend(lib32);
    }
    packages
}

/// Everything pacstrap installs for this plan, each package once, in a stable order.
pub fn packages(plan: &Plan) -> Vec<String> {
    let mut list: Vec<&str> = BASE.to_vec();
    list.push(&plan.kernel);
    // dkms builds the NVIDIA module against the kernel's headers
    let headers = format!("{}-headers", plan.kernel);
    if plan.gpu == Gpu::Nvidia {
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
    list.extend(gpu(plan.gpu, plan.games));
    if plan.games {
        list.extend(GAMES);
    }
    list.extend(plan.terminal.packages);
    if let Some(browser) = plan.browser {
        list.extend(browser.packages);
    }
    for program in &plan.programs {
        list.extend(program.packages);
    }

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
                    ..answers()
                },
                &system(),
                UUID,
            )
            .unwrap(),
        );
        assert!(has(&picked, "kitty") && has(&picked, "discord") && has(&picked, "spotify-launcher"));
        assert!(!has(&picked, "alacritty") && !has(&picked, "firefox"));
        assert!(has(&generic, "alacritty") && has(&generic, "firefox"));
        // the 32-bit halves are for Steam only
        assert!(
            !for_gpu(Gpu::Generic, false)
                .iter()
                .any(|package| package.starts_with("lib32-"))
        );
    }
}
