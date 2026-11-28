use crate::{Filesystem, Gpu, Plan};

const BASE: &[&str] = &[
    "base",
    "mkinitcpio",
    "linux-firmware",
    // both: the initramfs loads the one that fits the CPU
    "amd-ucode",
    "intel-ucode",
    "limine",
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
    "ttf-material-symbols-variable",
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
        Gpu::Generic => (&["mesa"], &["lib32-mesa"]),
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

    let mut seen = std::collections::BTreeSet::new();
    list.into_iter()
        .filter(|name| seen.insert(*name))
        .map(str::to_string)
        .collect()
}
