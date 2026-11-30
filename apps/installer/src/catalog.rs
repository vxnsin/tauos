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
                "vlc",
                "VLC",
                "Videos, DVDs and streams, with a menu for everything.",
                &["vlc"],
            ),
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
            program("thunderbird", "Thunderbird", "E-mail.", &["thunderbird"]),
            program(
                "obsidian",
                "Obsidian",
                "Notes that link to each other.",
                &["obsidian"],
            ),
            program(
                "okular",
                "Okular",
                "Reads PDFs and lets you mark them up.",
                &["okular"],
            ),
            program(
                "keepassxc",
                "KeePassXC",
                "Passwords in one encrypted file.",
                &["keepassxc"],
            ),
        ],
    },
    Group {
        name: "Creating",
        programs: &[
            program("gimp", "GIMP", "Image editing.", &["gimp"]),
            program(
                "krita",
                "Krita",
                "Painting and drawing with a tablet.",
                &["krita"],
            ),
            program(
                "inkscape",
                "Inkscape",
                "Vector graphics: logos, icons, posters.",
                &["inkscape"],
            ),
            program(
                "blender",
                "Blender",
                "3D models, animation and rendering.",
                &["blender"],
            ),
            program("kdenlive", "Kdenlive", "Cuts videos.", &["kdenlive"]),
            program("audacity", "Audacity", "Records and cuts sound.", &["audacity"]),
            program(
                "handbrake",
                "HandBrake",
                "Makes videos smaller or turns them into another format.",
                &["handbrake"],
            ),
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
        id: "streaming",
        name: "Streaming",
        about: "OBS, Kdenlive, Easy Effects for the microphone, Discord.",
        programs: &["obs", "kdenlive", "easyeffects", "discord", "handbrake"],
        games: false,
    },
    Profile {
        id: "coding",
        name: "Coding",
        about: "Zed and Code, Git, Rust, Node.js and Java.",
        programs: &["zed", "code", "git", "rust", "node", "java"],
        games: false,
    },
    Profile {
        id: "creating",
        name: "Art and design",
        about: "GIMP, Krita, Inkscape and Blender.",
        programs: &["gimp", "krita", "inkscape", "blender"],
        games: false,
    },
    Profile {
        id: "office",
        name: "Office and school",
        about: "LibreOffice, Thunderbird, Obsidian, Okular, KeePassXC.",
        programs: &["libreoffice", "thunderbird", "obsidian", "okular", "keepassxc"],
        games: false,
    },
    Profile {
        id: "media",
        name: "Music and films",
        about: "Spotify, mpv and VLC, Easy Effects.",
        programs: &["spotify", "mpv", "vlc", "easyeffects"],
        games: false,
    },
];

/// Catalog programs whose name, id or line matches what was typed, as in a store.
pub fn matching(query: &str) -> Vec<&'static Program> {
    let query = query.trim().to_lowercase();
    GROUPS
        .iter()
        .flat_map(|group| group.programs)
        .filter(|program| {
            !query.is_empty()
                && (program.name.to_lowercase().contains(&query)
                    || program.id.contains(&query)
                    || program.about.to_lowercase().contains(&query)
                    || program.packages.iter().any(|package| package.contains(&query)))
        })
        .collect()
}

/// Whether a catalog program brings this package, so a search result for it is not
/// shown twice.
pub fn in_catalog(package: &str) -> bool {
    GROUPS
        .iter()
        .flat_map(|group| group.programs)
        .any(|program| program.packages.contains(&package))
}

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
        let names: Vec<&str> = matching("VIDEO").iter().map(|program| program.id).collect();
        assert!(names.contains(&"kdenlive") && names.contains(&"mpv"), "{names:?}");
        assert!(matching("   ").is_empty());
        assert!(in_catalog("obs-studio") && !in_catalog("htop"));
        assert_eq!(TERMINALS.iter().filter(|program| program.recommended).count(), 1);
        assert_eq!(BROWSERS.iter().filter(|program| program.recommended).count(), 1);
    }
}
