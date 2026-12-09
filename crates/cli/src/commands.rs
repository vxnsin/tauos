use std::io::Write;

use tau_config::{AppThemes, Form, Layout, Paths, Settings};
use tau_ipc::{
    CanvasCall, Client, DaemonCall, DaemonEvent, Endpoint, Error as IpcError, Part, ShellCall, ShellEvent,
};
use tau_theme::Theme;

type Result = std::result::Result<(), String>;

fn text<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

pub fn theme_show(paths: &Paths, out: &mut impl Write) -> Result {
    let settings = Settings::load(&paths.settings()).map_err(text)?;
    let theme = Theme::find(&paths.theme_dirs(), &settings.theme).map_err(text)?;
    writeln!(out, "{}  {}", theme.id, theme.description).map_err(text)
}

pub fn theme_list(paths: &Paths, out: &mut impl Write) -> Result {
    let settings = Settings::load(&paths.settings()).map_err(text)?;
    let dirs = paths.theme_dirs();
    for id in Theme::list(&dirs) {
        let mark = if id == settings.theme { '*' } else { ' ' };
        // a broken theme still shows up, with what is wrong with it
        let description = match Theme::find(&dirs, &id) {
            Ok(theme) => theme.description,
            Err(err) => format!("broken: {err}"),
        };
        writeln!(out, "{mark} {id:<12} {description}").map_err(text)?;
    }
    Ok(())
}

pub fn theme_set(paths: &Paths, id: &str, out: &mut impl Write) -> Result {
    let dirs = paths.theme_dirs();
    let theme =
        Theme::find(&dirs, id).map_err(|err| format!("{err}\nthemes: {}", Theme::list(&dirs).join(", ")))?;
    let settings = Settings::load(&paths.settings()).map_err(text)?;

    // The files first: when a template is broken the setting stays what it was
    let written = tau_theme::apply_to_home(&theme, &settings, paths).map_err(text)?;
    Settings::set(&paths.settings(), "theme", id).map_err(text)?;

    tell_daemon(DaemonCall::SetTheme(id.to_string()))?;
    tell_shell(ShellCall::Reload, true)?;
    writeln!(out, "theme {id}, {} files written", written.len()).map_err(text)?;
    crate::apps::refresh(paths, &settings.apps, out)
}

pub fn form_show(paths: &Paths, out: &mut impl Write) -> Result {
    let settings = Settings::load(&paths.settings()).map_err(text)?;
    writeln!(out, "{}", settings.form.name()).map_err(text)
}

pub fn form_set(paths: &Paths, name: &str, out: &mut impl Write) -> Result {
    let form = Form::from_name(name).ok_or_else(|| {
        let all: Vec<&str> = Form::ALL.iter().map(|form| form.name()).collect();
        format!("no form \"{name}\", there is {}", all.join(", "))
    })?;
    Settings::set(&paths.settings(), "form", form.name()).map_err(text)?;
    tell_shell(ShellCall::Reload, true)?;
    writeln!(out, "form {}", form.name()).map_err(text)?;
    // the apps that wear the theme draw their panels in the form too
    let settings = Settings::load(&paths.settings()).map_err(text)?;
    if AppThemes::NAMES.iter().any(|app| settings.apps.on(app)) {
        let theme = Theme::find(&paths.theme_dirs(), &settings.theme).map_err(text)?;
        tau_theme::apply_to_home(&theme, &settings, paths).map_err(text)?;
        crate::apps::refresh(paths, &settings.apps, out)?;
    }
    Ok(())
}

pub fn layout_show(paths: &Paths, out: &mut impl Write) -> Result {
    let settings = Settings::load(&paths.settings()).map_err(text)?;
    writeln!(out, "{}", settings.layout.name()).map_err(text)
}

pub fn layout_set(paths: &Paths, name: &str, out: &mut impl Write) -> Result {
    // the infinite canvas is the one layout TauOS runs
    let layout = Layout::from_name(name)
        .filter(|layout| *layout == Layout::Canvas)
        .ok_or_else(|| format!("no layout \"{name}\", TauOS has only canvas"))?;
    Settings::set(&paths.settings(), "layout", layout.name()).map_err(text)?;
    tell_daemon(DaemonCall::SetLayout(layout))?;
    writeln!(out, "layout {}", layout.name()).map_err(text)
}

pub fn shell(verb: &str, part: Option<&str>) -> Result {
    let named = || {
        let name = part.unwrap_or_default();
        Part::from_name(name).ok_or_else(|| {
            let all: Vec<&str> = Part::ALL.iter().map(|part| part.name()).collect();
            format!("no part \"{name}\", there is {}", all.join(", "))
        })
    };
    let call = match verb {
        "toggle" => ShellCall::Toggle(named()?),
        "open" => ShellCall::Open(named()?),
        "close" => ShellCall::Close(named()?),
        _ => ShellCall::Reload,
    };
    tell_shell(call, false)
}

pub fn canvas(call: CanvasCall) -> Result {
    let mut client = Client::<CanvasCall, ()>::connect(Endpoint::Canvas).map_err(|err| match err {
        IpcError::NotRunning(_) => {
            "the canvas is not running, switch to it with: tau layout canvas".to_string()
        }
        other => text(other),
    })?;
    client.call::<()>(call).map_err(text)
}

pub fn game_mode(state: Option<&str>, out: &mut impl Write) -> Result {
    let mut client = Client::<DaemonCall, DaemonEvent>::connect(Endpoint::Daemon).map_err(text)?;
    let call = match state {
        None => {
            let on: bool = client.call(DaemonCall::GameMode).map_err(text)?;
            return writeln!(out, "{}", if on { "on" } else { "off" }).map_err(text);
        }
        Some("on") => DaemonCall::SetGameMode(true),
        Some("off") => DaemonCall::SetGameMode(false),
        Some(other) => return Err(format!("game mode is on or off, not \"{other}\"")),
    };
    client.call::<()>(call).map_err(text)
}

/// The GPUs, and the driver packages they need that are not installed. With `install`
/// pacman fetches those; tau-hardware.service does that at every boot.
pub fn hardware(install: bool, out: &mut impl Write) -> Result {
    let machine = tau_hardware::Machine::detect();
    let names: Vec<&str> = machine.gpus.iter().map(|gpu| gpu.name()).collect();
    writeln!(out, "graphics: {}", names.join(", ")).map_err(text)?;
    if let Some(handheld) = machine.handheld {
        writeln!(out, "device: {}", handheld.name()).map_err(text)?;
    }

    // Steam is what the 32-bit halves are there for
    let games = !pacman(&["-Qq", "steam"]).is_empty();
    let kernels = pacman(&["-Qq", "linux", "linux-lts", "linux-zen", "linux-hardened"]);
    let wanted = tau_hardware::wanted(&machine.gpus, games, &kernels);
    let mut args = vec!["-T"];
    args.extend(wanted.iter().map(String::as_str));
    // -T names what is not installed and nothing else
    let missing = pacman(&args);
    if missing.is_empty() {
        return writeln!(out, "drivers: all there").map_err(text);
    }
    writeln!(out, "missing: {}", missing.join(" ")).map_err(text)?;
    if !install {
        return Ok(());
    }
    let status = std::process::Command::new("pacman")
        .args(["-S", "--needed", "--noconfirm"])
        .args(&missing)
        .status()
        .map_err(|err| format!("pacman: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("pacman could not install {}", missing.join(" ")))
    }
}

/// The names pacman prints, one per line. What it says on stderr, like a package that is
/// not installed, is no error here.
fn pacman(args: &[&str]) -> Vec<String> {
    std::process::Command::new("pacman")
        .args(args)
        .output()
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

// A setting is written to the file either way; the running desktop is only told when it runs.
fn tell_daemon(call: DaemonCall) -> Result {
    match Client::<DaemonCall, DaemonEvent>::connect(Endpoint::Daemon) {
        Ok(mut client) => client.call::<()>(call).map_err(text),
        Err(IpcError::NotRunning(_) | IpcError::NoRuntimeDir) => Ok(()),
        Err(err) => Err(text(err)),
    }
}

fn tell_shell(call: ShellCall, quiet_when_off: bool) -> Result {
    match Client::<ShellCall, ShellEvent>::connect(Endpoint::Shell) {
        Ok(mut client) => client.call::<()>(call).map_err(text),
        Err(IpcError::NotRunning(_) | IpcError::NoRuntimeDir) if quiet_when_off => Ok(()),
        Err(err) => Err(text(err)),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    // A home and a /usr/share/tau of its own, with the repo's themes and templates in it
    fn setup(name: &str) -> (PathBuf, Paths) {
        let root = std::env::temp_dir().join(format!("tau-cli-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::under(&root);
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        copy(&repo.join("themes"), &paths.data.join("themes"));
        copy(&repo.join("templates"), &paths.data.join("templates"));
        (root, paths)
    }

    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let path = entry.unwrap().path();
            let target = to.join(path.file_name().unwrap());
            if path.is_dir() {
                copy(&path, &target)
            } else {
                std::fs::copy(&path, &target).map(|_| ()).unwrap()
            }
        }
    }

    fn run(f: impl FnOnce(&mut Vec<u8>) -> Result) -> std::result::Result<String, String> {
        let mut out = Vec::new();
        f(&mut out).map(|()| String::from_utf8(out).unwrap())
    }

    #[test]
    fn theme_set_writes_the_setting_and_the_files() {
        let (root, paths) = setup("theme");
        assert_eq!(
            run(|out| theme_show(&paths, out)).unwrap(),
            "nebula  violet and pink, the default\n"
        );

        let said = run(|out| theme_set(&paths, "sakura", out)).unwrap();
        assert_eq!(said, "theme sakura, 5 files written\n");
        assert_eq!(Settings::load(&paths.settings()).unwrap().theme, "sakura");

        let sakura = Theme::find(&paths.theme_dirs(), "sakura").unwrap();
        let alacritty = std::fs::read_to_string(paths.home.join(".config/alacritty/tau.toml")).unwrap();
        assert!(
            alacritty.contains(&format!("background = \"{}\"", sakura.tones.surface)),
            "{alacritty}"
        );
        assert!(alacritty.contains("family = \"JetBrains Mono\""));
        let hypr = std::fs::read_to_string(paths.home.join(".config/hypr/tau/colors.lua")).unwrap();
        assert!(
            hypr.contains(&format!("rgb({})", &sakura.tones.primary.to_string()[1..])),
            "{hypr}"
        );

        let list = run(|out| theme_list(&paths, out)).unwrap();
        assert!(list.contains("* sakura"), "{list}");
        assert!(list.contains("  nebula"), "{list}");
        assert_eq!(list.lines().count(), 7);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_app_that_wears_the_theme_gets_its_files_with_the_theme_and_the_form() {
        let (root, paths) = setup("apps");
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        copy(&repo.join("app-themes"), &paths.data.join("app-themes"));
        Settings::set(&paths.settings(), "apps.discord", true).unwrap();

        run(|out| theme_set(&paths, "sakura", out)).unwrap();
        let css = paths.home.join(".config/vesktop/themes/tau.theme.css");
        let sakura = Theme::find(&paths.theme_dirs(), "sakura").unwrap();
        let text = std::fs::read_to_string(&css).unwrap();
        assert!(text.contains(&sakura.tones.primary.to_string()), "{text}");
        assert!(text.contains("(soft)"));
        assert!(!paths.home.join(".config/spicetify").exists(), "spotify is off");

        run(|out| form_set(&paths, "flat", out)).unwrap();
        assert!(std::fs::read_to_string(&css).unwrap().contains("(flat)"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_unknown_theme_changes_nothing_and_names_the_others() {
        let (root, paths) = setup("unknown");
        let err = run(|out| theme_set(&paths, "nope", out)).unwrap_err();
        assert!(err.contains("no theme \"nope\""), "{err}");
        assert!(err.contains("themes: ember, lagoon"), "{err}");
        assert!(!paths.settings().exists());
        assert!(!paths.home.join(".config/alacritty").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_users_own_theme_and_template_win() {
        let (root, paths) = setup("own");
        let mine = std::fs::read_to_string(paths.data.join("themes/mono.json"))
            .unwrap()
            .replace("Mono", "Mine");
        std::fs::create_dir_all(paths.config.join("themes")).unwrap();
        std::fs::write(paths.config.join("themes/mine.json"), mine).unwrap();
        std::fs::create_dir_all(paths.config.join("templates/.config/alacritty")).unwrap();
        std::fs::write(
            paths.config.join("templates/.config/alacritty/tau.toml"),
            "# {{name}}\n",
        )
        .unwrap();

        run(|out| theme_set(&paths, "mine", out)).unwrap();
        let alacritty = std::fs::read_to_string(paths.home.join(".config/alacritty/tau.toml")).unwrap();
        assert_eq!(alacritty, "# Mine\n");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn layouts() {
        let (root, paths) = setup("layout");
        assert_eq!(run(|out| layout_show(&paths, out)).unwrap(), "canvas\n");
        assert_eq!(
            run(|out| layout_set(&paths, "canvas", out)).unwrap(),
            "layout canvas\n"
        );
        assert_eq!(run(|out| layout_show(&paths, out)).unwrap(), "canvas\n");
        let err = run(|out| layout_set(&paths, "cube", out)).unwrap_err();
        assert_eq!(err, "no layout \"cube\", TauOS has only canvas");
        let err = run(|out| layout_set(&paths, "tile", out)).unwrap_err();
        assert_eq!(err, "no layout \"tile\", TauOS has only canvas");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn shell_calls_name_the_parts_and_say_when_nothing_runs() {
        let err = shell("toggle", Some("lunch")).unwrap_err();
        assert!(
            err.starts_with("no part \"lunch\", there is launcher, control-center"),
            "{err}"
        );
    }
}
