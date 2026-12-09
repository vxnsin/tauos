//! The rows each mode of the launcher shows for what is typed, and what Enter does on
//! each. Nothing here starts or asks anything: a row only says what would be done.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tau_ipc::Part;

use super::calc;
use super::fuzzy::fuzzy;
use crate::apps::App;
use crate::power::End;

/// The color a row's symbol has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Primary,
    Secondary,
    Tertiary,
    Dim,
    Warn,
    Error,
    Ok,
}

/// What stands at the start of a row.
#[derive(Clone, Debug, PartialEq)]
pub enum Lead {
    /// A program: its letter on its color, until icons are read.
    App(String),
    Symbol(&'static str, Tint),
}

/// What Enter does on a row.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    None,
    /// Start a program.
    Start {
        id: String,
        command: String,
        terminal: bool,
    },
    /// A program that runs: bring its window here. With Shift, start another one.
    Fetch {
        id: String,
        address: String,
        command: String,
        terminal: bool,
    },
    /// Put a text on the clipboard.
    Copy(String),
    /// Put another text into the field and stay open.
    Query(String),
    /// Open a part of the desktop.
    Part(Part),
    /// End the session or the machine. The first Enter only arms it.
    Power(End),
    Sleep,
    /// Run a command line in a terminal that stays open.
    Terminal(String),
    /// Open an address or a file with the program that is set for it.
    Open(String),
    /// Open a terminal in a folder.
    TerminalIn(PathBuf),
    /// Ask one of the app bridges for something.
    Bridge(super::bridges::Ask),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub lead: Lead,
    pub title: String,
    /// The places of the title's letters that matched what was typed.
    pub matched: Vec<usize>,
    pub description: String,
    /// One dim word at the right end.
    pub category: String,
    /// It only says something: it cannot be picked.
    pub info: bool,
    pub act: Act,
    /// What Shift+Enter does instead, when that is something else.
    pub shift: Option<Act>,
    /// What the footer says while the row is picked. Empty: the usual line.
    pub hint: &'static str,
}

impl Row {
    pub(super) fn new(lead: Lead, title: impl Into<String>, act: Act) -> Row {
        Row {
            lead,
            title: title.into(),
            matched: Vec::new(),
            description: String::new(),
            category: String::new(),
            info: false,
            act,
            shift: None,
            hint: "",
        }
    }

    /// A row that only says something.
    pub fn info(icon: &'static str, title: impl Into<String>, description: impl Into<String>) -> Row {
        Row {
            info: true,
            description: description.into(),
            ..Row::new(Lead::Symbol(icon, Tint::Dim), title, Act::None)
        }
    }

    pub(super) fn about(mut self, description: impl Into<String>) -> Row {
        self.description = description.into();
        self
    }

    pub(super) fn filed(mut self, category: impl Into<String>) -> Row {
        self.category = category.into();
        self
    }
}

/// A window that is open, as far as the launcher needs it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Open {
    pub address: String,
    pub class: String,
    pub title: String,
    /// 0 is the focused window, 1 the one before it, and so on.
    pub focus: i64,
}

/// The window of a program, if it runs: the one that was focused last.
fn window_of<'a>(app: &App, windows: &'a [Open]) -> Option<&'a Open> {
    let program = app
        .command
        .split_whitespace()
        .next()
        .and_then(|path| path.rsplit('/').next())
        .unwrap_or("");
    windows
        .iter()
        .filter(|window| {
            // a class like org.mozilla.firefox also counts by its last part
            let class = window.class.to_lowercase();
            let short = class.rsplit('.').next().unwrap_or(&class).to_string();
            [app.id.as_str(), app.class.as_str(), program]
                .iter()
                .filter(|name| !name.is_empty())
                .any(|name| {
                    let name = name.to_lowercase();
                    name == class || name == short
                })
        })
        .min_by_key(|window| window.focus)
}

/// Programs: the ones used most first, what runs before that; typed letters pick by name,
/// then by what kind of program it is.
pub fn apps(rest: &str, apps: &[App], usage: &HashMap<String, u32>, windows: &[Open]) -> Vec<Row> {
    let launches = |app: &App| usage.get(&app.id).copied().unwrap_or(0);
    let mut found: Vec<(f32, &App, Vec<usize>)> = if rest.is_empty() {
        let mut all: Vec<&App> = apps.iter().collect();
        all.sort_by_key(|app| std::cmp::Reverse(launches(app)));
        all.sort_by_key(|app| window_of(app, windows).is_none());
        all.into_iter().map(|app| (0.0, app, Vec::new())).collect()
    } else {
        let mut found: Vec<(f32, &App, Vec<usize>)> = apps
            .iter()
            .filter_map(|app| {
                let (score, matched) = match fuzzy(rest, &app.name) {
                    Some(fit) => fit,
                    None => (fuzzy(rest, &app.words)?.0 - 3.0, Vec::new()),
                };
                Some((score + (1.0 + launches(app) as f32).ln() * 0.6, app, matched))
            })
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        found
    };
    found
        .drain(..)
        .map(|(_, app, matched)| {
            let window = window_of(app, windows);
            let start = Act::Start {
                id: app.id.clone(),
                command: app.command.clone(),
                terminal: app.terminal,
            };
            let mut row = match window {
                Some(window) => Row {
                    shift: Some(start),
                    hint: "enter bring it here · shift+enter a new one",
                    ..Row::new(
                        Lead::App(app.name.clone()),
                        &app.name,
                        Act::Fetch {
                            id: app.id.clone(),
                            address: window.address.clone(),
                            command: app.command.clone(),
                            terminal: app.terminal,
                        },
                    )
                    .about(format!("running · {}", window.title))
                    .filed("running")
                },
                None => Row {
                    hint: "enter start",
                    ..Row::new(Lead::App(app.name.clone()), &app.name, start)
                        .about(&app.about)
                        .filed(app.category)
                },
            };
            row.matched = matched;
            row
        })
        .collect()
}

/// The calculator: one row, always.
pub fn calculator(rest: &str) -> Vec<Row> {
    let lead = Lead::Symbol("calculate", Tint::Primary);
    let signs = "+ − × ÷ ( ) % ^";
    vec![if rest.is_empty() {
        Row {
            info: true,
            ..Row::new(lead, "type a calculation", Act::None).about(signs)
        }
    } else {
        match calc::value(rest) {
            Some(value) => {
                let value = calc::shown(value);
                Row {
                    hint: "enter copies the result",
                    ..Row::new(lead, format!("{rest} = {value}"), Act::Copy(value))
                        .about("enter copies the result")
                }
            }
            None => Row {
                info: true,
                ..Row::new(lead, "not a calculation", Act::None).about(signs)
            },
        }
    }]
}

/// What the desktop itself can do, by name; and whatever is typed, run in a terminal.
pub fn commands(rest: &str) -> Vec<Row> {
    let built_in: [(&str, &str, Act); 8] = [
        ("wallpaper", "wallpaper", Act::Query("wall".to_string())),
        ("spotify", "music_note", Act::Query("sp ".to_string())),
        ("discord", "forum", Act::Query("dc ".to_string())),
        ("games", "sports_esports", Act::Query("game ".to_string())),
        ("dashboard", "dashboard", Act::Part(Part::Dashboard)),
        ("control center", "tune", Act::Part(Part::ControlCenter)),
        ("notifications", "notifications", Act::Part(Part::Notifications)),
        ("hotkeys", "keyboard_command_key", Act::Part(Part::Hotkeys)),
    ];
    let mut found: Vec<(f32, Row)> = built_in
        .into_iter()
        .filter_map(|(name, icon, act)| {
            let (score, matched) = fuzzy(rest, name)?;
            let mut row = Row::new(Lead::Symbol(icon, Tint::Primary), name, act).filed("TauOS");
            row.matched = matched;
            Some((score, row))
        })
        .collect();
    if !rest.is_empty() {
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    let mut rows: Vec<Row> = found.into_iter().map(|(_, row)| row).collect();
    if !rest.is_empty() {
        rows.push(
            Row::new(
                Lead::Symbol("terminal", Tint::Secondary),
                format!("run {rest} in a terminal"),
                Act::Terminal(rest.to_string()),
            )
            .filed("run"),
        );
    }
    rows
}

/// Ending the session or the machine.
pub fn power(rest: &str) -> Vec<Row> {
    let all: [(&str, &str, &str, Tint, Act); 4] = [
        (
            "logout",
            "End the session",
            "logout",
            Tint::Dim,
            Act::Power(End::LogOut),
        ),
        ("suspend", "Sleep", "bedtime", Tint::Tertiary, Act::Sleep),
        (
            "reboot",
            "Restart the computer",
            "restart_alt",
            Tint::Warn,
            Act::Power(End::Restart),
        ),
        (
            "shutdown",
            "Power off",
            "power_settings_new",
            Tint::Error,
            Act::Power(End::ShutDown),
        ),
    ];
    all.into_iter()
        .filter_map(|(name, about, icon, tint, act)| {
            let (_, matched) = fuzzy(rest, name)?;
            let mut row = Row::new(Lead::Symbol(icon, tint), name, act).about(about);
            row.matched = matched;
            Some(row)
        })
        .collect()
}

/// A place on the web to search: its key, its name, and its address with `%s` for the words.
pub const ENGINES: [(&str, &str, &str); 8] = [
    ("g", "Google", "https://www.google.com/search?q=%s"),
    ("ddg", "DuckDuckGo", "https://duckduckgo.com/?q=%s"),
    ("yt", "YouTube", "https://www.youtube.com/results?search_query=%s"),
    ("gh", "GitHub", "https://github.com/search?q=%s"),
    (
        "aw",
        "Arch Wiki",
        "https://wiki.archlinux.org/index.php?search=%s",
    ),
    ("aur", "AUR", "https://aur.archlinux.org/packages?K=%s"),
    ("w", "Wikipedia", "https://en.wikipedia.org/w/index.php?search=%s"),
    ("r", "Reddit", "https://www.reddit.com/search/?q=%s"),
];

/// Words as part of an address.
fn in_address(words: &str) -> String {
    words
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            b' ' => "+".to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

/// Searching the web: the engines when nothing is typed, else a row per engine.
pub fn web(rest: &str) -> Vec<Row> {
    let (first, words) = match rest.split_once(' ') {
        Some((first, words)) => (first, words.trim()),
        None => (rest, ""),
    };
    let named = ENGINES.iter().find(|(key, ..)| *key == first);
    let search = |(_, name, address): &(&str, &str, &str), words: &str| {
        let address = address.replace("%s", &in_address(words));
        Row::new(
            Lead::Symbol("travel_explore", Tint::Secondary),
            format!("{name}: {words}"),
            Act::Open(address.clone()),
        )
        .about(address)
    };
    match (named, words.is_empty()) {
        // the engine and words for it
        (Some(engine), false) => vec![search(engine, words)],
        // nothing yet, or only an engine's key: the list of engines
        _ if rest.is_empty() || (named.is_some() && words.is_empty()) => ENGINES
            .iter()
            .enumerate()
            .map(|(index, (key, name, _))| {
                let tint = if index == 0 { Tint::Primary } else { Tint::Dim };
                Row::new(
                    Lead::Symbol("search", tint),
                    *name,
                    Act::Query(format!("? {key} ")),
                )
                .about(format!("? {key} words"))
            })
            .collect(),
        // words without an engine: the first engine first, then the others
        _ => ENGINES.iter().map(|engine| search(engine, rest)).collect(),
    }
}

/// A machine from the ssh config.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Host {
    pub name: String,
    pub host: String,
    pub user: String,
    pub port: String,
}

/// The machines `~/.ssh/config` names. Patterns and included files are left out.
pub fn hosts(config: &str) -> Vec<Host> {
    let mut hosts: Vec<Host> = Vec::new();
    // the lines after a `Host` line with a pattern belong to no host here
    let mut open = false;
    for line in config.lines().map(str::trim) {
        let Some((key, value)) = line.split_once(|letter: char| letter.is_whitespace() || letter == '=')
        else {
            continue;
        };
        let value = value.trim().trim_start_matches('=').trim();
        match key.to_lowercase().as_str() {
            "host" => {
                let names: Vec<&str> = value
                    .split_whitespace()
                    .filter(|name| !name.contains(['*', '?', '!']))
                    .collect();
                open = !names.is_empty();
                hosts.extend(names.into_iter().map(|name| Host {
                    name: name.to_string(),
                    ..Host::default()
                }));
            }
            "match" => open = false,
            key if open => {
                if let Some(host) = hosts.last_mut() {
                    match key {
                        "hostname" => host.host = value.to_string(),
                        "user" => host.user = value.to_string(),
                        "port" => host.port = value.to_string(),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    hosts
}

/// The machines to connect to, by name; a name that is none of them can still be tried.
pub fn ssh(rest: &str, hosts: &[Host]) -> Vec<Row> {
    let mut found: Vec<(f32, Row)> = hosts
        .iter()
        .filter_map(|host| {
            let (score, matched) = fuzzy(rest, &host.name)?;
            let at = if host.host.is_empty() {
                &host.name
            } else {
                &host.host
            };
            let mut about = if host.user.is_empty() {
                at.clone()
            } else {
                format!("{}@{at}", host.user)
            };
            if !host.port.is_empty() {
                about.push_str(&format!(":{}", host.port));
            }
            let command = format!("ssh {}", host.name);
            let mut row = Row {
                shift: Some(Act::Copy(command.clone())),
                hint: "enter connects · shift+enter copies the command",
                ..Row::new(Lead::Symbol("dns", Tint::Ok), &host.name, Act::Terminal(command)).about(about)
            };
            row.matched = matched;
            Some((score, row))
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut rows: Vec<Row> = found.into_iter().map(|(_, row)| row).collect();
    let known = hosts.iter().any(|host| host.name == rest);
    // only what is plainly a machine's name: it goes onto a command line
    let plain = rest
        .chars()
        .all(|letter| letter.is_alphanumeric() || "@.-_:".contains(letter));
    if !rest.is_empty() && !known && plain {
        let command = format!("ssh {rest}");
        rows.push(Row {
            shift: Some(Act::Copy(command.clone())),
            ..Row::new(
                Lead::Symbol("dns", Tint::Dim),
                &command,
                Act::Terminal(command.clone()),
            )
        });
    }
    if rows.is_empty() {
        rows.push(Row::info(
            "dns",
            "no machines yet",
            "they come from ~/.ssh/config · type a name to connect",
        ));
    }
    rows
}

/// The folders a search for files does not go into.
pub const SKIPPED: [&str; 7] = [
    "node_modules",
    "target",
    "build",
    "dist",
    "__pycache__",
    "venv",
    ".venv",
];

/// What `find` is told to look for what is typed: the last word is in the name, the words
/// before it somewhere in the path. Hidden files and the folders of [`SKIPPED`] are left out.
pub fn find_args(root: &Path, rest: &str) -> Option<Vec<String>> {
    let mut words: Vec<&str> = rest.split_whitespace().collect();
    let name = words.pop()?;
    let mut args = vec![
        root.display().to_string(),
        "-mindepth".to_string(),
        "1".to_string(),
    ];
    // do not go into what is hidden or skipped, and do not list it
    args.extend(["(", "-name", ".*"].map(String::from));
    for skipped in SKIPPED {
        args.extend(["-o", "-name", skipped].map(String::from));
    }
    args.extend([")", "-prune", "-o"].map(String::from));
    for word in words {
        args.extend(["-ipath".to_string(), format!("*{word}*")]);
    }
    args.extend(["-iname".to_string(), format!("*{name}*"), "-print".to_string()]);
    Some(args)
}

/// The icon for a file, by what its name ends in.
fn file_icon(path: &Path, folder: bool) -> &'static str {
    if folder {
        return "folder";
    }
    let ending = path
        .extension()
        .map(|ending| ending.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ending.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" | "avif" => "image",
        "mp4" | "mkv" | "webm" | "mov" | "avi" => "movie",
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" => "audio_file",
        "pdf" => "picture_as_pdf",
        "zip" | "tar" | "gz" | "xz" | "zst" | "7z" | "rar" => "folder_zip",
        "rs" | "py" | "js" | "ts" | "c" | "h" | "cpp" | "go" | "lua" | "sh" | "toml" | "json" | "html"
        | "css" => "code",
        _ => "description",
    }
}

/// Files that were found (`true` with a folder), the best fit first. `finding` says a
/// search is still on its way.
pub fn files(rest: &str, found: &[(PathBuf, bool)], finding: bool, root: &Path) -> Vec<Row> {
    let Some(wanted) = rest.split_whitespace().last().map(str::to_lowercase) else {
        return vec![Row::info(
            "folder",
            "type a part of a file's name",
            "words before the last one have to be in its path",
        )];
    };
    let mut ranked: Vec<(i32, &(PathBuf, bool))> = found
        .iter()
        .map(|entry| {
            let (path, folder) = entry;
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let fit = if name == wanted {
                100
            } else if name.starts_with(&wanted) {
                50
            } else {
                20
            };
            let depth = path
                .strip_prefix(root)
                .map_or(0, |inside| inside.components().count()) as i32;
            (fit + if *folder { 5 } else { 0 } - 2 * depth, entry)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.0.cmp(&b.1.0)));
    let mut rows: Vec<Row> = ranked
        .into_iter()
        .take(60)
        .map(|(_, (path, folder))| {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let inside = path.parent().unwrap_or(root);
            let shown = match inside.strip_prefix(root) {
                Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
                Ok(rest) => format!("~/{}", rest.display()),
                Err(_) => inside.display().to_string(),
            };
            Row {
                shift: Some(Act::TerminalIn(if *folder {
                    path.clone()
                } else {
                    inside.to_path_buf()
                })),
                hint: "enter opens it · shift+enter a terminal there",
                ..Row::new(
                    Lead::Symbol(file_icon(path, *folder), Tint::Secondary),
                    name,
                    Act::Open(path.display().to_string()),
                )
                .about(shown)
            }
        })
        .collect();
    if rows.is_empty() {
        rows.push(if finding {
            Row::info("progress_activity", "searching …", "")
        } else {
            Row::info(
                "search_off",
                "nothing found",
                "try another word · tab switches the mode",
            )
        });
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, words: &str) -> App {
        App {
            id: name.to_lowercase(),
            name: name.to_string(),
            about: format!("{name} it is"),
            command: format!("/usr/bin/{}", name.to_lowercase()),
            words: words.to_string(),
            category: "tools",
            ..App::default()
        }
    }

    fn titles(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|row| row.title.as_str()).collect()
    }

    #[test]
    fn apps_come_by_use_and_what_runs_comes_first() {
        let all = [
            app("Files", "file manager"),
            app("Firefox", "web browser"),
            app("Steam", "games"),
        ];
        let usage: HashMap<String, u32> = [("steam".to_string(), 9), ("files".to_string(), 2)].into();
        let windows = [
            Open {
                address: "0xb".to_string(),
                class: "org.mozilla.Firefox".to_string(),
                title: "News".to_string(),
                focus: 1,
            },
            Open {
                address: "0xa".to_string(),
                class: "firefox".to_string(),
                title: "Mail".to_string(),
                focus: 0,
            },
        ];
        let rows = apps("", &all, &usage, &windows);
        assert_eq!(titles(&rows), ["Firefox", "Steam", "Files"]);
        assert_eq!(rows[0].description, "running · Mail");
        assert!(matches!(&rows[0].act, Act::Fetch { address, .. } if address == "0xa"));
        assert!(matches!(&rows[0].shift, Some(Act::Start { id, .. }) if id == "firefox"));
        assert_eq!(
            (rows[1].category.as_str(), rows[2].description.as_str()),
            ("tools", "Files it is")
        );

        // typed letters pick by name; a much used program wins a close call
        let rows = apps("fi", &all, &usage, &[]);
        assert_eq!(titles(&rows), ["Files", "Firefox"]);
        assert_eq!(rows[0].matched, [0, 1]);
        // and what a program is finds it when its name does not
        let rows = apps("browser", &all, &usage, &[]);
        assert_eq!(titles(&rows), ["Firefox"]);
        assert!(rows[0].matched.is_empty());
        assert!(apps("zzz", &all, &usage, &[]).is_empty());
    }

    #[test]
    fn the_calculator_always_has_its_one_row() {
        assert!(calculator("")[0].info);
        let row = &calculator("2 * 21")[0];
        assert_eq!(row.title, "2 * 21 = 42");
        assert_eq!(row.act, Act::Copy("42".to_string()));
        let wrong = &calculator("two")[0];
        assert_eq!((wrong.title.as_str(), wrong.info), ("not a calculation", true));
    }

    #[test]
    fn commands_are_found_by_name_and_anything_can_be_run() {
        assert_eq!(commands("").len(), 8);
        let rows = commands("dash");
        assert_eq!(titles(&rows), ["dashboard", "run dash in a terminal"]);
        assert_eq!(rows[0].act, Act::Part(Part::Dashboard));
        assert_eq!(rows[1].act, Act::Terminal("dash".to_string()));
        assert_eq!(commands("wall")[0].act, Act::Query("wall".to_string()));
        assert_eq!(titles(&power("")), ["logout", "suspend", "reboot", "shutdown"]);
        assert_eq!(power("re")[0].act, Act::Power(End::Restart));
    }

    #[test]
    fn the_web_is_searched_with_the_first_engine_or_the_named_one() {
        assert_eq!(web("").len(), ENGINES.len());
        assert_eq!(web("yt")[0].act, Act::Query("? g ".to_string()));
        let named = web("yt rust & iced");
        assert_eq!(named.len(), 1);
        assert_eq!(
            named[0].act,
            Act::Open("https://www.youtube.com/results?search_query=rust+%26+iced".to_string())
        );
        let any = web("tauos linux");
        assert_eq!(any.len(), ENGINES.len());
        assert_eq!(any[0].title, "Google: tauos linux");
    }

    #[test]
    fn machines_come_from_the_ssh_config() {
        let config = "Host *\n  ServerAliveInterval 60\n\nHost pi nas\n  HostName 192.168.1.20\n  User luis\n  Port 2222\nHost=web\n  HostName=example.org\nMatch host x\n  User nobody\n";
        let all = hosts(config);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].name, "pi");
        assert_eq!(
            all[1],
            Host {
                name: "nas".to_string(),
                host: "192.168.1.20".to_string(),
                user: "luis".to_string(),
                port: "2222".to_string(),
            }
        );
        assert_eq!((all[2].host.as_str(), all[2].user.as_str()), ("example.org", ""));

        let rows = ssh("na", &all);
        assert_eq!(titles(&rows), ["nas", "ssh na"]);
        assert_eq!(rows[0].description, "luis@192.168.1.20:2222");
        assert_eq!(rows[0].act, Act::Terminal("ssh nas".to_string()));
        assert_eq!(ssh("nas", &all).len(), 1, "a known name is not offered twice");
        assert!(
            ssh("a; rm -rf ~", &all).iter().all(|row| row.info),
            "nothing odd reaches a command line"
        );
        assert!(ssh("", &[])[0].info);
    }

    #[test]
    fn files_are_looked_for_by_name_and_ranked_by_fit() {
        let root = Path::new("/home/luis");
        let args = find_args(root, "notes txt").unwrap();
        assert_eq!(args[0], "/home/luis");
        assert!(args.windows(2).any(|pair| pair == ["-ipath", "*notes*"]));
        assert!(args.windows(2).any(|pair| pair == ["-iname", "*txt*"]));
        assert!(args.windows(2).any(|pair| pair == ["-name", "node_modules"]));
        assert_eq!(find_args(root, "  "), None);

        let found = [
            (root.join("a/b/c/todo.txt"), false),
            (root.join("todo"), true),
            (root.join("docs/todo-list.md"), false),
        ];
        let rows = files("todo", &found, false, root);
        assert_eq!(titles(&rows), ["todo", "todo-list.md", "todo.txt"]);
        assert_eq!(rows[0].lead, Lead::Symbol("folder", Tint::Secondary));
        assert_eq!(rows[1].description, "~/docs");
        assert_eq!(rows[2].shift, Some(Act::TerminalIn(root.join("a/b/c"))));
        assert!(files("", &found, false, root)[0].info);
        assert_eq!(files("x", &[], true, root)[0].title, "searching …");
        assert_eq!(files("x", &[], false, root)[0].title, "nothing found");
    }
}
