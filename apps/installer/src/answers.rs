use serde::{Deserialize, Serialize};

/// What the person installing chose. Read from a TOML file or filled in by a front end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct Answers {
    /// The whole disk to install on, like `/dev/nvme0n1`. Everything on it is erased.
    pub disk: String,
    pub filesystem: Filesystem,
    /// What starts the system: `limine`, `grub` or `systemd-boot`.
    pub bootloader: Bootloader,
    /// Encrypts the root partition with this passphrase.
    pub encryption: Option<String>,
    pub hostname: String,
    pub user: String,
    pub password: String,
    /// Like `en_US.UTF-8`.
    pub locale: String,
    /// A console keymap, like `us` or `de-latin1`.
    pub keymap: String,
    /// The keyboard layout in the desktop, like `de`. Without one it follows the keymap.
    pub keyboard: Option<String>,
    /// Like `Europe/Berlin`.
    pub timezone: String,
    /// Without one the installer looks at the hardware.
    pub gpu: Option<Gpu>,
    pub kernel: String,
    /// More kernel parameters, like `console=ttyS0` for a machine without a screen.
    pub kernel_params: String,
    /// Logs the user in without asking for the password.
    pub autologin: bool,
    /// How windows are arranged. TauOS has one way: `canvas`.
    pub layout: String,
    pub theme: String,
    /// Four colors picked by hand. With them the theme is one made from them, whatever
    /// `theme` says.
    pub colors: Option<tau_theme::Picks>,
    pub games: bool,
    /// What Super+Return opens: `alacritty`, `kitty` or `ghostty`.
    pub terminal: String,
    /// `firefox`, `chromium`, `vivaldi`, `librewolf`, or `none`.
    pub browser: String,
    /// More programs, by the ids the catalog has for them, like `discord`.
    pub programs: Vec<String>,
    /// Packages from the repositories by their own names, found in the installer's search.
    pub packages: Vec<String>,
    /// The version of a program that has several, like `java = "21"`. Without one the
    /// catalog's first.
    pub versions: std::collections::BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Filesystem {
    #[default]
    Btrfs,
    Ext4,
}

/// The program the firmware starts, which shows the boot menu and starts the kernel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Bootloader {
    #[default]
    Limine,
    Grub,
    /// Only on machines that start with UEFI. Its menu is plain text.
    SystemdBoot,
}

pub use tau_hardware::Gpu;

impl Default for Answers {
    fn default() -> Answers {
        Answers {
            disk: String::new(),
            filesystem: Filesystem::Btrfs,
            bootloader: Bootloader::Limine,
            encryption: None,
            hostname: "tauos".to_string(),
            user: String::new(),
            password: String::new(),
            locale: "en_US.UTF-8".to_string(),
            keymap: "us".to_string(),
            keyboard: None,
            timezone: "UTC".to_string(),
            gpu: None,
            kernel: "linux".to_string(),
            kernel_params: String::new(),
            autologin: false,
            layout: "canvas".to_string(),
            theme: "nebula".to_string(),
            colors: None,
            games: true,
            terminal: "alacritty".to_string(),
            browser: "firefox".to_string(),
            programs: Vec::new(),
            packages: Vec::new(),
            versions: std::collections::BTreeMap::new(),
        }
    }
}
