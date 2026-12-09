//! Spotify, Discord and Steam in the theme: `tau apps`. Their files are templates that
//! `tau theme` renders while an app wears the theme; here each app is also told to use
//! them, which every one of them wants differently.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use tau_config::{AppThemes, Paths, Settings};
use tau_ipc::{Client, Endpoint};
use tau_theme::Theme;

type Result = std::result::Result<(), String>;

fn text<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

/// The apps that can wear the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Spotify,
    Discord,
    Steam,
}

impl App {
    pub const ALL: [App; 3] = [App::Spotify, App::Discord, App::Steam];

    pub fn name(self) -> &'static str {
        match self {
            App::Spotify => "spotify",
            App::Discord => "discord",
            App::Steam => "steam",
        }
    }

    pub fn named(name: &str) -> std::result::Result<App, String> {
        App::ALL
            .into_iter()
            .find(|app| app.name() == name)
            .ok_or_else(|| format!("no app \"{name}\", there is spotify, discord, steam"))
    }

    /// What it themes, and the package that brings its theme and its bridge.
    fn through(self) -> (&'static str, &'static str) {
        match self {
            App::Spotify => ("Spicetify", "tau-spotify"),
            App::Discord => ("Vesktop", "tau-discord"),
            App::Steam => ("Millennium", "tau-steam"),
        }
    }

    fn endpoint(self) -> Endpoint {
        match self {
            App::Spotify => Endpoint::Spotify,
            App::Discord => Endpoint::Discord,
            App::Steam => Endpoint::Steam,
        }
    }
}

/// `~/.config`, where the apps keep their settings.
fn config_home(paths: &Paths) -> PathBuf {
    paths
        .config
        .parent()
        .map_or_else(|| paths.home.join(".config"), Path::to_path_buf)
}

/// Whether the package with the app's theme is there, or the user has templates of
/// their own for it.
fn installed(paths: &Paths, app: App) -> bool {
    paths.app_theme_dirs(app.name()).iter().any(|dir| dir.is_dir())
}

/// Whether a program is on the PATH.
fn have(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(program).is_file()))
}

fn running(name: &str) -> bool {
    Command::new("pgrep")
        .args(["-x", name])
        .output()
        .is_ok_and(|output| output.status.success())
}

/// Runs a program and says what went wrong, with the last line it printed.
fn run(program: &str, args: &[&str]) -> Result {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|err| format!("{program}: {err}"))?;
    if output.status.success() {
        return Ok(());
    }
    let said =
        String::from_utf8_lossy(&output.stderr).into_owned() + &String::from_utf8_lossy(&output.stdout);
    let last = said
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");
    Err(format!("{program} {}: {}", args.join(" "), last.trim()))
}

fn read_json(path: &Path) -> std::result::Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
    serde_json::from_str(&text).map_err(|err| format!("{}: {err}", path.display()))
}

fn write_json(path: &Path, value: &Value) -> Result {
    let text = serde_json::to_string_pretty(value).map_err(text)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text + "\n").map_err(|err| format!("{}: {err}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|err| format!("{}: {err}", path.display()))
}

/// A list in a JSON object with one entry put in or taken out, the rest kept.
fn toggle_in_list(object: &mut Value, key: &str, entry: &str, on: bool) {
    if !object.is_object() {
        *object = json!({});
    }
    let list = object
        .as_object_mut()
        .map(|map| map.entry(key).or_insert_with(|| json!([])))
        .expect("an object");
    if !list.is_array() {
        *list = json!([]);
    }
    let items = list.as_array_mut().expect("a list");
    items.retain(|item| item.as_str() != Some(entry));
    if on {
        items.push(json!(entry));
    }
}

/// Sets a value at a path of keys in a JSON object, making the objects on the way.
fn set_in(object: &mut Value, keys: &[&str], value: Value) {
    let mut at = object;
    for key in keys {
        if !at.is_object() {
            *at = json!({});
        }
        at = at
            .as_object_mut()
            .expect("an object")
            .entry(*key)
            .or_insert(Value::Null);
    }
    *at = value;
}

/// Spotify through Spicetify. Its theme only takes when Spicetify patches Spotify again,
/// which Spotify needs to have run once for.
fn spotify(paths: &Paths, on: bool) -> Vec<String> {
    if !have("spicetify") {
        return vec!["spicetify is not installed".to_string()];
    }
    let mut notes = Vec::new();
    // the extension proves itself to the bridge with this
    let extensions = config_home(paths).join("spicetify/Extensions");
    match tau_config::secret(&paths.spotify_token()) {
        Ok(token) => {
            let written = std::fs::create_dir_all(&extensions).and_then(|()| {
                std::fs::write(
                    extensions.join("tau-token.js"),
                    format!("window.TAU_TOKEN = \"{token}\";\n"),
                )
            });
            if let Err(err) = written {
                notes.push(format!("the bridge's token: {err}"));
            }
        }
        Err(err) => notes.push(format!("the bridge's token: {err}")),
    }
    let steps: Vec<Vec<&str>> = if on {
        vec![
            vec![
                "config",
                "current_theme",
                "tau",
                "color_scheme",
                "tau",
                "inject_css",
                "1",
                "replace_colors",
                "1",
            ],
            vec!["config", "extensions", "tau-token.js"],
            vec!["config", "extensions", "tau.js"],
        ]
    } else {
        vec![vec!["config", "inject_css", "0", "replace_colors", "0"]]
    };
    for step in steps {
        if let Err(err) = run("spicetify", &step) {
            notes.push(err);
            return notes;
        }
    }
    // a first apply needs a backup, an apply after a Spotify update a fresh one
    let applied = run("spicetify", &["apply"])
        .or_else(|_| run("spicetify", &["backup", "apply"]))
        .or_else(|_| run("spicetify", &["restore", "backup", "apply"]));
    match applied {
        Ok(()) => notes.push(if on { "theme on" } else { "theme off" }.to_string()),
        Err(err) => {
            notes.push(err);
            notes.push("start Spotify once and log in, then run this again".to_string());
        }
    }
    notes
}

/// Discord through Vesktop, which reads its themes folder by itself and only needs the
/// theme in its list. It writes its settings back when it closes, so only while it is
/// closed.
fn discord(paths: &Paths, on: bool) -> Vec<String> {
    let file = config_home(paths).join("vesktop/settings/settings.json");
    if !file.exists() {
        return vec!["start Vesktop once and close it, then run this again".to_string()];
    }
    if running("vesktop") || running("Vesktop") {
        return vec![
            "Vesktop is running: close it and run this again, or pick tauOS in its Settings > Themes"
                .to_string(),
        ];
    }
    let mut settings = match read_json(&file) {
        Ok(settings) => settings,
        Err(err) => return vec![err],
    };
    toggle_in_list(&mut settings, "enabledThemes", "tau.theme.css", on);
    match write_json(&file, &settings) {
        Ok(()) => vec![if on { "theme on" } else { "theme off" }.to_string()],
        Err(err) => vec![err],
    }
}

/// Steam through Millennium, which takes its theme from its config while Steam is
/// closed, and from a steam:// link while it runs.
fn steam(paths: &Paths, on: bool) -> Vec<String> {
    let mut notes = Vec::new();
    // Millennium reads ~/.steam/steam, which may be a Steam somewhere else
    let ours = paths.home.join(".local/share/Steam");
    if let Ok(real) = std::fs::canonicalize(paths.home.join(".steam/steam"))
        && std::fs::canonicalize(&ours).ok().as_ref() != Some(&real)
    {
        let link = real.join("millennium/themes/tau");
        let target = ours.join("millennium/themes/tau");
        if !link.exists() {
            #[cfg(unix)]
            {
                let made = std::fs::create_dir_all(real.join("millennium/themes"))
                    .and_then(|()| std::os::unix::fs::symlink(&target, &link));
                if let Err(err) = made {
                    notes.push(format!("{}: {err}", link.display()));
                }
            }
        }
    }
    let theme = if on { "tau" } else { "default" };
    if running("steam") {
        match run(
            "steam",
            &[&format!("steam://millennium/settings/themes/enable/{theme}")],
        ) {
            Ok(()) => notes.push(format!("asked the running Steam for the {theme} theme")),
            Err(err) => notes.push(err),
        }
        return notes;
    }
    let file = config_home(paths).join("millennium/config.json");
    if !file.exists() {
        notes.push("start Steam once with Millennium and close it, then run this again".to_string());
        return notes;
    }
    let result = read_json(&file).and_then(|mut config| {
        set_in(&mut config, &["themes", "activeTheme"], json!(theme));
        write_json(&file, &config)
    });
    notes.push(match result {
        Ok(()) => format!("theme {}", if on { "on" } else { "off" }),
        Err(err) => err,
    });
    notes
}

fn tell(paths: &Paths, app: App, on: bool) -> Vec<String> {
    match app {
        App::Spotify => spotify(paths, on),
        App::Discord => discord(paths, on),
        App::Steam => steam(paths, on),
    }
}

/// After the theme or the form changed: every app that wears the theme takes the new
/// files. Vesktop sees them by itself; Spotify needs Spicetify again.
pub fn refresh(paths: &Paths, apps: &AppThemes, out: &mut impl Write) -> Result {
    for app in App::ALL.into_iter().filter(|app| apps.on(app.name())) {
        let notes = match app {
            App::Spotify => spotify(paths, true),
            App::Discord => Vec::new(),
            App::Steam if running("steam") => vec!["restart Steam for the new colors".to_string()],
            App::Steam => Vec::new(),
        };
        for note in notes {
            writeln!(out, "{}: {note}", app.name()).map_err(text)?;
        }
    }
    Ok(())
}

/// Every app, whether it wears the theme, whether its package is there and whether its
/// bridge runs.
pub fn list(paths: &Paths, out: &mut impl Write) -> Result {
    let settings = Settings::load(&paths.settings()).map_err(text)?;
    for app in App::ALL {
        let (through, package) = app.through();
        let theme = if settings.apps.on(app.name()) { "on" } else { "off" };
        let bridge = match Client::<(), ()>::connect(app.endpoint()) {
            Ok(_) => "bridge runs",
            Err(_) => "bridge not running",
        };
        let package = if installed(paths, app) {
            String::new()
        } else {
            format!(", {package} not installed")
        };
        writeln!(
            out,
            "{:<8} theme {theme:<3}  {through}, {bridge}{package}",
            app.name()
        )
        .map_err(text)?;
    }
    Ok(())
}

/// Puts the app in the theme or takes it out: the setting, the files and the app itself.
pub fn switch(paths: &Paths, app: App, on: bool, out: &mut impl Write) -> Result {
    if on && !installed(paths, app) {
        return Err(format!(
            "{} is not installed: pacman -S {}",
            app.through().1,
            app.through().1
        ));
    }
    Settings::set(&paths.settings(), &format!("apps.{}", app.name()), on).map_err(text)?;
    let settings = Settings::load(&paths.settings()).map_err(text)?;
    if on {
        let theme = Theme::find(&paths.theme_dirs(), &settings.theme).map_err(text)?;
        tau_theme::apply_to_home(&theme, &settings, paths).map_err(text)?;
    }
    for note in tell(paths, app, on) {
        writeln!(out, "{}: {note}", app.name()).map_err(text)?;
    }
    Ok(())
}

/// Whether what an app was told took.
fn took(notes: &[String]) -> bool {
    notes
        .iter()
        .any(|note| note == "theme on" || note.starts_with("asked the running"))
}

/// Sets up the apps that wear the theme but were not set up yet: the ones the installer
/// turned on, once each has run for the first time. Runs at every login and does nothing
/// for an app that is done; what is done is kept in the state folder.
pub fn sync(paths: &Paths, out: &mut impl Write) -> Result {
    let settings = Settings::load(&paths.settings()).map_err(text)?;
    let file = paths.state.join("app-themes-done");
    let mut done: Vec<String> = std::fs::read_to_string(&file)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    // an app turned off is set up again when it is turned on
    done.retain(|name| settings.apps.on(name.trim_end_matches("-plugin")));
    let has = |done: &[String], name: &str| done.iter().any(|each| each == name);
    for app in App::ALL {
        if !settings.apps.on(app.name()) || !installed(paths, app) {
            continue;
        }
        if !has(&done, app.name()) {
            let notes = tell(paths, app, true);
            if took(&notes) {
                done.push(app.name().to_string());
            }
            for note in notes {
                writeln!(out, "{}: {note}", app.name()).map_err(text)?;
            }
        }
        // the plugin is built once Vesktop has made its settings, and while it is closed
        let ready = config_home(paths).join("vesktop/settings/settings.json").exists()
            && !running("vesktop")
            && !running("Vesktop");
        if app == App::Discord && !has(&done, "discord-plugin") && ready {
            let mut said = Vec::new();
            let result = plugin(paths, &mut said);
            let said = String::from_utf8_lossy(&said).into_owned();
            write!(out, "{said}").map_err(text)?;
            match result {
                Ok(()) if said.contains("tauBridge is on") => done.push("discord-plugin".to_string()),
                Ok(()) => {}
                Err(err) => writeln!(out, "discord: {err}").map_err(text)?,
            }
        }
    }
    std::fs::create_dir_all(&paths.state).map_err(text)?;
    std::fs::write(&file, done.join("\n")).map_err(text)
}

/// Vencord with the tauBridge plugin, for Vesktop. Vesktop's own Vencord takes no plugins
/// from outside, so it is built from source once and Vesktop pointed at the build.
pub fn plugin(paths: &Paths, out: &mut impl Write) -> Result {
    for program in ["git", "pnpm"] {
        if !have(program) {
            return Err(format!("{program} is needed to build Vencord"));
        }
    }
    let plugin = paths.data.join("bridges/discord/vencord/tauBridge");
    if !plugin.is_dir() {
        return Err(format!("{} is missing: pacman -S tau-discord", plugin.display()));
    }
    let source = paths.home.join(".local/share/tau/vencord");
    let source_text = source.display().to_string();
    let say = |out: &mut dyn Write, line: &str| writeln!(out, "{line}").map_err(text);
    if source.join(".git").is_dir() {
        say(out, "updating Vencord")?;
        if let Err(err) = run("git", &["-C", &source_text, "pull", "--ff-only", "--quiet"]) {
            say(out, &format!("could not update, building what is there: {err}"))?;
        }
    } else {
        say(out, "getting Vencord")?;
        std::fs::create_dir_all(source.parent().unwrap_or(&source)).map_err(text)?;
        run(
            "git",
            &[
                "clone",
                "--depth",
                "1",
                "--quiet",
                "https://github.com/Vendicated/Vencord.git",
                &source_text,
            ],
        )?;
    }
    let target = source.join("src/userplugins/tauBridge");
    let _ = std::fs::remove_dir_all(&target);
    copy_dir(&plugin, &target).map_err(|err| format!("{}: {err}", target.display()))?;
    say(out, "building Vencord with tauBridge, about a minute")?;
    run(
        "pnpm",
        &["-C", &source_text, "install", "--frozen-lockfile", "--silent"],
    )?;
    run("pnpm", &["-C", &source_text, "build"])?;
    let dist = source.join("dist");
    if !dist.is_dir() {
        return Err("the build left no dist folder".to_string());
    }

    let vesktop = config_home(paths).join("vesktop");
    if !vesktop.join("settings/settings.json").exists() {
        return say(out, "built; start Vesktop once and close it, then run this again");
    }
    if running("vesktop") || running("Vesktop") {
        return say(out, "built; close Vesktop and run this again to switch it on");
    }
    let state = vesktop.join("state.json");
    let mut value = read_json(&state).unwrap_or_else(|_| json!({}));
    set_in(&mut value, &["vencordDir"], json!(dist.display().to_string()));
    write_json(&state, &value)?;
    let file = vesktop.join("settings/settings.json");
    let mut settings = read_json(&file)?;
    set_in(&mut settings, &["plugins", "TauBridge", "enabled"], json!(true));
    write_json(&file, &settings)?;
    say(out, "tauBridge is on; start Vesktop to load it")
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let path = entry?.path();
        let target = to.join(path.file_name().unwrap_or_default());
        if path.is_dir() {
            copy_dir(&path, &target)?;
        } else {
            std::fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_json_edits() {
        assert_eq!(App::named("steam").unwrap(), App::Steam);
        assert!(
            App::named("zune")
                .unwrap_err()
                .contains("spotify, discord, steam")
        );

        let mut settings = json!({"enabledThemes": ["other.css", "tau.theme.css"], "x": 1});
        toggle_in_list(&mut settings, "enabledThemes", "tau.theme.css", true);
        assert_eq!(settings["enabledThemes"], json!(["other.css", "tau.theme.css"]));
        toggle_in_list(&mut settings, "enabledThemes", "tau.theme.css", false);
        assert_eq!(settings["enabledThemes"], json!(["other.css"]));
        assert_eq!(settings["x"], 1);
        let mut empty = json!({});
        toggle_in_list(&mut empty, "enabledThemes", "tau.theme.css", true);
        assert_eq!(empty, json!({"enabledThemes": ["tau.theme.css"]}));

        let mut config = json!({"themes": {"activeTheme": "default", "other": true}});
        set_in(&mut config, &["themes", "activeTheme"], json!("tau"));
        assert_eq!(config, json!({"themes": {"activeTheme": "tau", "other": true}}));
        let mut fresh = json!({});
        set_in(&mut fresh, &["plugins", "TauBridge", "enabled"], json!(true));
        assert_eq!(fresh["plugins"]["TauBridge"]["enabled"], true);
    }

    #[test]
    fn switching_on_needs_the_package_and_keeps_the_setting_otherwise() {
        let root = std::env::temp_dir().join(format!("tau-cli-{}-apps", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::under(&root);
        let mut out = Vec::new();
        let err = switch(&paths, App::Discord, true, &mut out).unwrap_err();
        assert!(err.contains("tau-discord"), "{err}");
        assert!(!Settings::load(&paths.settings()).unwrap().apps.discord);

        // switching off works without the package, and without Vesktop ever having run
        switch(&paths, App::Discord, false, &mut out).unwrap();
        let said = String::from_utf8(out).unwrap();
        assert!(said.starts_with("discord: start Vesktop once"), "{said}");
        let _ = std::fs::remove_dir_all(root);
    }
}
