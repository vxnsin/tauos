//! The programs that can be started: read from the `.desktop` files the system and the
//! user have, and found by typing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A program as its desktop entry describes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct App {
    /// The file's name without `.desktop`. One id, one program: the user's file wins.
    pub id: String,
    pub name: String,
    /// What it is, like "Web Browser". Empty when the entry does not say.
    pub about: String,
    /// The command, without the placeholders for files and addresses.
    pub command: String,
    /// It has no window of its own and wants a terminal around it.
    pub terminal: bool,
    /// More words it can be found by: what kind of program it is, and its keywords.
    pub words: String,
    /// What it is filed under, in one short word like "games".
    pub category: &'static str,
    /// The class its windows have, when the entry says so.
    pub class: String,
}

/// The one short word for a list of categories: the first that is known.
fn category(listed: &str) -> &'static str {
    let known = [
        ("TerminalEmulator", "terminal"),
        ("WebBrowser", "internet"),
        ("Network", "internet"),
        ("InstantMessaging", "chat"),
        ("Chat", "chat"),
        ("Development", "development"),
        ("Audio", "audio"),
        ("Video", "video"),
        ("AudioVideo", "media"),
        ("Game", "games"),
        ("Graphics", "graphics"),
        ("Office", "office"),
        ("System", "system"),
        ("FileManager", "files"),
        ("Utility", "tools"),
    ];
    known
        .iter()
        .find(|(name, _)| listed.split(';').any(|each| each == *name))
        .map_or("app", |(_, word)| word)
}

/// Reads one desktop entry. `None` for what is not a program or should not be shown.
pub fn parse(id: &str, text: &str) -> Option<App> {
    let mut keys = BTreeMap::new();
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
        } else if in_entry
            && !line.starts_with('#')
            && let Some((key, value)) = line.split_once('=')
        {
            keys.entry(key.trim()).or_insert(value.trim());
        }
    }
    let is = |key: &str| keys.get(key).is_some_and(|value| *value == "true");
    if keys.get("Type") != Some(&"Application") || is("NoDisplay") || is("Hidden") {
        return None;
    }
    let command = command(keys.get("Exec")?);
    if command.is_empty() {
        return None;
    }
    Some(App {
        id: id.to_string(),
        name: keys.get("Name")?.to_string(),
        about: keys
            .get("GenericName")
            .or_else(|| keys.get("Comment"))
            .unwrap_or(&"")
            .to_string(),
        command,
        terminal: is("Terminal"),
        words: format!(
            "{} {}",
            keys.get("GenericName").unwrap_or(&""),
            keys.get("Keywords").unwrap_or(&"").replace(';', " ")
        )
        .trim()
        .to_string(),
        category: category(keys.get("Categories").unwrap_or(&"")),
        class: keys.get("StartupWMClass").unwrap_or(&"").to_string(),
    })
}

/// An `Exec` line as a command: `%f`, `%U` and the like stand for files nobody handed
/// over, so they go; `%%` is a percent sign.
fn command(exec: &str) -> String {
    let mut out = String::new();
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
        } else if chars.next() == Some('%') {
            out.push('%');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where desktop entries are, the user's own folder first.
pub fn dirs() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let mut dirs = Vec::new();
    match (var("XDG_DATA_HOME"), var("HOME")) {
        (Some(data), _) => dirs.push(PathBuf::from(data)),
        (None, Some(home)) => dirs.push(PathBuf::from(home).join(".local/share")),
        (None, None) => {}
    }
    match var("XDG_DATA_DIRS") {
        Some(list) => dirs.extend(std::env::split_paths(&list)),
        None => dirs.extend([PathBuf::from("/usr/local/share"), PathBuf::from("/usr/share")]),
    }
    dirs.into_iter().map(|dir| dir.join("applications")).collect()
}

/// Every program in `dirs`, by name. An id found in an earlier folder hides the same id
/// in a later one, also when the earlier file says the program is hidden.
pub fn list(dirs: &[PathBuf]) -> Vec<App> {
    let mut found: BTreeMap<String, Option<App>> = BTreeMap::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            let Some(id) = desktop_id(&path) else {
                continue;
            };
            if let std::collections::btree_map::Entry::Vacant(entry) = found.entry(id) {
                let app = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|text| parse(entry.key(), &text));
                entry.insert(app);
            }
        }
    }
    let mut apps: Vec<App> = found.into_values().flatten().collect();
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

fn desktop_id(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    name.strip_suffix(".desktop").map(str::to_string)
}

/// How well a program fits what was typed; `None` when it does not. A name that starts
/// with it is best, then a word in the name that does, then anywhere in the name, then in
/// what the program is.
fn fit(app: &App, typed: &str) -> Option<u8> {
    let name = app.name.to_lowercase();
    if name.starts_with(typed) {
        Some(0)
    } else if name
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.starts_with(typed))
    {
        Some(1)
    } else if name.contains(typed) {
        Some(2)
    } else if app.about.to_lowercase().contains(typed) || app.id.to_lowercase().contains(typed) {
        Some(3)
    } else {
        None
    }
}

/// The programs that fit what was typed, the best first. Nothing typed finds them all.
pub fn search<'a>(apps: &'a [App], typed: &str) -> Vec<&'a App> {
    let typed = typed.trim().to_lowercase();
    let mut found: Vec<(u8, &App)> = apps
        .iter()
        .filter_map(|app| fit(app, &typed).map(|fit| (fit, app)))
        .collect();
    // the list is by name already, and a stable sort keeps that within a rank
    found.sort_by_key(|(fit, _)| *fit);
    found.into_iter().map(|(_, app)| app).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIREFOX: &str = "[Desktop Entry]\nVersion=1.0\nName=Firefox\nName[de]=Feuerfuchs\nGenericName=Web Browser\nExec=/usr/lib/firefox/firefox %u\nType=Application\nTerminal=false\n\n[Desktop Action new-window]\nName=New Window\nExec=/usr/lib/firefox/firefox --new-window %u\n";

    #[test]
    fn an_entry_becomes_a_program() {
        let app = parse("firefox", FIREFOX).unwrap();
        assert_eq!(app.name, "Firefox");
        assert_eq!(app.about, "Web Browser");
        assert_eq!(app.command, "/usr/lib/firefox/firefox");
        assert!(!app.terminal);

        let htop = parse(
            "htop",
            "[Desktop Entry]\nType=Application\nName=Htop\nComment=Show System Processes\nExec=htop\nTerminal=true\n",
        )
        .unwrap();
        assert!(htop.terminal);
        assert_eq!(htop.about, "Show System Processes");
    }

    #[test]
    fn what_is_hidden_or_no_program_is_left_out() {
        let entry = |extra: &str| format!("[Desktop Entry]\nType=Application\nName=X\nExec=x\n{extra}\n");
        assert!(parse("x", &entry("")).is_some());
        assert!(parse("x", &entry("NoDisplay=true")).is_none());
        assert!(parse("x", &entry("Hidden=true")).is_none());
        assert!(
            parse(
                "x",
                "[Desktop Entry]\nType=Link\nName=X\nURL=https://example.org\n"
            )
            .is_none()
        );
        assert!(parse("x", "[Desktop Entry]\nType=Application\nName=X\n").is_none());
    }

    #[test]
    fn placeholders_leave_the_command() {
        assert_eq!(command("steam %U"), "steam");
        assert_eq!(
            command("env A=1 app --file %f --name %c"),
            "env A=1 app --file --name"
        );
        assert_eq!(command("printf 100%%"), "printf 100%");
    }

    #[test]
    fn the_users_folder_wins_and_the_list_is_by_name() {
        let root = std::env::temp_dir().join(format!("tau-shell-{}-apps", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (user, system) = (root.join("user"), root.join("system"));
        let write = |dir: &Path, name: &str, text: &str| {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(name), text).unwrap();
        };
        let entry = |name: &str, extra: &str| {
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec=x\n{extra}\n")
        };
        write(&system, "steam.desktop", &entry("Steam", ""));
        write(&system, "alacritty.desktop", &entry("Alacritty", ""));
        write(&system, "avahi.desktop", &entry("Avahi", ""));
        write(&system, "notes.txt", "not an entry");
        write(&user, "steam.desktop", &entry("Steam (mine)", ""));
        write(&user, "avahi.desktop", &entry("Avahi", "Hidden=true"));

        let names: Vec<String> = list(&[user, system, root.join("missing")])
            .into_iter()
            .map(|app| app.name)
            .collect();
        assert_eq!(names, ["Alacritty", "Steam (mine)"]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn typing_finds_the_best_fit_first() {
        let app = |name: &str, about: &str| App {
            id: name.to_lowercase(),
            name: name.to_string(),
            about: about.to_string(),
            command: "x".to_string(),
            terminal: false,
            ..App::default()
        };
        let apps = [
            app("Alacritty", "Terminal"),
            app("Files", "File Manager"),
            app("Firefox", "Web Browser"),
            app("Steam", "Games"),
            app("Tau Terminal", ""),
        ];
        let names = |typed: &str| -> Vec<&str> {
            search(&apps, typed)
                .into_iter()
                .map(|app| app.name.as_str())
                .collect()
        };
        assert_eq!(names("fi"), ["Files", "Firefox"]);
        assert_eq!(names("TER"), ["Tau Terminal", "Alacritty"]);
        assert_eq!(names("browser"), ["Firefox"]);
        assert_eq!(names("zzz"), Vec::<&str>::new());
        assert_eq!(names(" ").len(), 5);
    }
}
