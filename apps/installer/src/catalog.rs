//! What can be picked to come with the system: a terminal, a browser, and programs on top.

/// A program to pick, and the packages that bring it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Program {
    /// What a plan file names it by.
    pub id: &'static str,
    pub name: &'static str,
    /// One line for someone who has never heard of it.
    pub about: &'static str,
    pub packages: &'static [&'static str],
    /// The one to take without a reason for another.
    pub recommended: bool,
}

const fn program(
    id: &'static str,
    name: &'static str,
    about: &'static str,
    packages: &'static [&'static str],
) -> Program {
    Program {
        id,
        name,
        about,
        packages,
        recommended: false,
    }
}

const fn recommended(program: Program) -> Program {
    Program {
        recommended: true,
        ..program
    }
}

/// The terminal Super+Return opens. Each id is also the command, and each gets its colors
/// from the theme.
pub const TERMINALS: &[Program] = &[
    recommended(program(
        "alacritty",
        "Alacritty",
        "Small and fast. Does one thing.",
        &["alacritty"],
    )),
    program(
        "kitty",
        "kitty",
        "Tabs, splits, pictures in the terminal.",
        &["kitty"],
    ),
    program(
        "ghostty",
        "Ghostty",
        "Tabs and splits, feels like a normal app.",
        &["ghostty"],
    ),
];

/// The id that stands for no browser.
pub const NO_BROWSER: &str = "none";

pub const BROWSERS: &[Program] = &[
    recommended(program(
        "firefox",
        "Firefox",
        "Independent, with the most add-ons.",
        &["firefox"],
    )),
    program(
        "chromium",
        "Chromium",
        "What Chrome is built from, without Google's parts.",
        &["chromium"],
    ),
    program(
        "vivaldi",
        "Vivaldi",
        "Chromium with everything adjustable.",
        &["vivaldi"],
    ),
    program(
        "librewolf",
        "LibreWolf",
        "Firefox set up for privacy.",
        &["librewolf"],
    ),
];

/// Programs on top, any number of them, in the groups the page shows them in.
pub struct Group {
    pub name: &'static str,
    pub programs: &'static [Program],
}

pub const GROUPS: &[Group] = &[
    Group {
        name: "Games",
        programs: &[
            program(
                "heroic",
                "Heroic",
                "Games from Epic, GOG and Amazon, run through Proton or Wine.",
                &["heroic-games-launcher"],
            ),
            program(
                "lutris",
                "Lutris",
                "Games from GOG, Epic, Battle.net and old discs.",
                &["lutris"],
            ),
            program(
                "prismlauncher",
                "Prism Launcher",
                "Minecraft, with mods and several installs.",
                &["prismlauncher"],
            ),
            program(
                "millennium",
                "Millennium",
                "Themes and plugins for Steam. After Steam's first start, run once: millennium-link",
                &["millennium"],
            ),
            program(
                "lact",
                "LACT",
                "Fan curves, power limits and clocks of the graphics card.",
                &["lact"],
            ),
        ],
    },
    Group {
        name: "Windows games",
        programs: &[
            program(
                "proton-ge",
                "Proton-GE",
                "Proton with fixes and video codecs Valve's lacks. Pick it per game in Steam.",
                &["proton-ge-custom"],
            ),
            program(
                "protontricks",
                "Protontricks",
                "Adds what a single Steam game is missing to its Proton prefix.",
                &["protontricks"],
            ),
            program(
                "wine",
                "Wine",
                "Windows programs outside Steam, with winetricks.",
                &["wine", "winetricks"],
            ),
        ],
    },
    Group {
        name: "Talk",
        programs: &[
            program("discord", "Discord", "Voice and chat.", &["discord"]),
            program(
                "vesktop",
                "Vesktop",
                "Discord with themes and plugins, and screen sharing with sound.",
                &["vesktop"],
            ),
            program("telegram", "Telegram", "Messenger.", &["telegram-desktop"]),
            program("signal", "Signal", "Messenger, encrypted.", &["signal-desktop"]),
        ],
    },
    Group {
        name: "Music and video",
        programs: &[
            program(
                "spotify",
                "Spotify",
                "Music. It downloads itself at its first start.",
                &["spotify-launcher"],
            ),
            program(
                "spicetify",
                "Spicetify",
                "Themes and extensions for Spotify. After Spotify's first start, run once: spicetify backup apply",
                &["spotify-launcher", "spicetify-cli"],
            ),
            program("mpv", "mpv", "Plays every video file.", &["mpv"]),
            program(
                "obs",
                "OBS Studio",
                "Records and streams the screen.",
                &["obs-studio"],
            ),
            program(
                "easyeffects",
                "Easy Effects",
                "Equalizer and noise removal for speakers and the microphone.",
                &["easyeffects"],
            ),
        ],
    },
    Group {
        name: "Wallpapers",
        programs: &[program(
            "glint",
            "Moving wallpapers",
            "glint: videos and Wallpaper Engine scenes from the Steam Workshop behind the windows. Needs a real graphics card; without it you still pick pictures.",
            &["glint"],
        )],
    },
    Group {
        name: "Devices",
        programs: &[
            program(
                "goxlr",
                "GoXLR Utility",
                "Runs a GoXLR or GoXLR Mini: faders, routing, lights, profiles. Starts with the desktop.",
                &["goxlr-utility"],
            ),
            program(
                "openrgb",
                "OpenRGB",
                "The lights of keyboards, mice, fans and memory.",
                &["openrgb"],
            ),
            program(
                "piper",
                "Piper",
                "Buttons, speed and lights of gaming mice.",
                &["piper"],
            ),
        ],
    },
    Group {
        name: "Work",
        programs: &[
            program(
                "libreoffice",
                "LibreOffice",
                "Documents, tables, slides.",
                &["libreoffice-fresh"],
            ),
            program("gimp", "GIMP", "Image editing.", &["gimp"]),
            program("thunderbird", "Thunderbird", "E-mail.", &["thunderbird"]),
        ],
    },
    Group {
        name: "Coding",
        programs: &[
            program("zed", "Zed", "A fast editor, written in Rust.", &["zed"]),
            program("code", "Code", "The open build of VS Code.", &["code"]),
            program(
                "intellij",
                "IntelliJ IDEA",
                "JetBrains' IDE for Java and Kotlin, the open edition.",
                &["intellij-idea-oss"],
            ),
            program(
                "pycharm",
                "PyCharm",
                "JetBrains' IDE for Python.",
                &["pycharm-community-edition"],
            ),
            program("neovim", "Neovim", "The editor in the terminal.", &["neovim"]),
            program(
                "git",
                "Git",
                "Git and gh, the GitHub command.",
                &["git", "github-cli"],
            ),
            program(
                "rust",
                "Rust",
                "rustup, which installs Rust and cargo.",
                &["rustup"],
            ),
            program(
                "node",
                "Node.js",
                "JavaScript outside the browser, with npm.",
                &["nodejs", "npm"],
            ),
            program("java", "Java", "The current OpenJDK.", &["jdk-openjdk"]),
        ],
    },
];

/// A whole set of programs picked at once, for what the computer is mostly for.
pub struct Profile {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    /// Ids of programs in the groups.
    pub programs: &'static [&'static str],
    /// Turns Steam and the 32-bit drivers on with it.
    pub games: bool,
}

pub const PROFILES: &[Profile] = &[
    Profile {
        id: "gaming",
        name: "Gaming",
        about: "Steam, Heroic and Lutris, Proton-GE, Discord and OBS.",
        programs: &["heroic", "lutris", "proton-ge", "protontricks", "discord", "obs"],
        games: true,
    },
    Profile {
        id: "coding",
        name: "Coding",
        about: "Zed and Code, Git, Rust, Node.js and Java.",
        programs: &["zed", "code", "git", "rust", "node", "java"],
        games: false,
    },
];

pub fn profile(id: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|profile| profile.id == id)
}

pub fn terminal(id: &str) -> Option<&'static Program> {
    TERMINALS.iter().find(|program| program.id == id)
}

pub fn browser(id: &str) -> Option<&'static Program> {
    BROWSERS.iter().find(|program| program.id == id)
}

/// A program from any of the groups.
pub fn extra(id: &str) -> Option<&'static Program> {
    GROUPS
        .iter()
        .flat_map(|group| group.programs)
        .find(|program| program.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_is_there_once_and_fits_a_plan_file() {
        let all: Vec<&Program> = TERMINALS
            .iter()
            .chain(BROWSERS)
            .chain(GROUPS.iter().flat_map(|group| group.programs))
            .collect();
        for program in &all {
            assert!(
                program
                    .id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "{}",
                program.id
            );
            assert!(!program.packages.is_empty(), "{}", program.id);
            assert_eq!(
                all.iter().filter(|other| other.id == program.id).count(),
                1,
                "{}",
                program.id
            );
        }
        for profile in PROFILES {
            for id in profile.programs {
                assert!(extra(id).is_some(), "{} names {id}", profile.id);
            }
        }
        assert!(browser(NO_BROWSER).is_none());
        assert_eq!(TERMINALS.iter().filter(|program| program.recommended).count(), 1);
        assert_eq!(BROWSERS.iter().filter(|program| program.recommended).count(), 1);
    }
}
