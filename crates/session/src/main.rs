// tau-session: what the login screen starts. Gets the user's config ready, then hands over
// to Hyprland.

use std::os::unix::process::CommandExt;
use std::path::Path;

use tau_config::{Paths, Settings};
use tau_theme::Theme;

fn text<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

/// Copies every file under `from` that `to` does not have yet.
fn copy_missing(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type()?.is_dir() {
            copy_missing(&source, &target)?;
        } else if !target.exists() {
            std::fs::create_dir_all(to)?;
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

/// Gives a new user the config files they own from then on, and renders the theme's
/// files. A file that is already there is the user's and stays as it is.
fn prepare(paths: &Paths) -> Result<(), String> {
    let skel = paths.data.join("skel");
    copy_missing(&skel, &paths.home).map_err(|err| format!("{}: {err}", skel.display()))?;

    let settings = Settings::load(&paths.settings()).map_err(text)?;
    let theme = Theme::find(&paths.theme_dirs(), &settings.theme).map_err(text)?;
    tau_theme::apply_to_home(&theme, &settings, paths).map_err(text)?;
    Ok(())
}

fn main() {
    let Some(paths) = Paths::from_env() else {
        eprintln!("tau-session: HOME is not set");
        std::process::exit(1)
    };
    // A broken theme or settings file must not keep anyone out of their session
    if let Err(err) = prepare(&paths) {
        eprintln!("tau-session: {err}");
    }
    let err = std::process::Command::new("start-hyprland")
        .args(std::env::args_os().skip(1))
        .exec();
    eprintln!("tau-session: start-hyprland: {err}");
    std::process::exit(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(name: &str) -> Paths {
        let root = std::env::temp_dir().join(format!("tau-session-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut paths = Paths::under(&root);
        // the repo is what the package ships
        paths.data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        paths
    }

    #[test]
    fn a_new_user_gets_a_config_and_colors() {
        let paths = paths("new");
        prepare(&paths).unwrap();
        let config = std::fs::read_to_string(paths.home.join(".config/hypr/hyprland.lua")).unwrap();
        assert!(config.contains("require(\"/usr/share/tau/hypr/init\")"));
        let terminal = std::fs::read_to_string(paths.home.join(".config/alacritty/alacritty.toml")).unwrap();
        assert!(terminal.contains("import = [\"~/.config/alacritty/tau.toml\"]"));
        assert!(paths.home.join(".config/alacritty/tau.toml").is_file());
        let colors = std::fs::read_to_string(paths.home.join(".config/hypr/tau/colors.lua")).unwrap();
        assert!(colors.contains("active_border = \"rgb("), "{colors}");
        assert!(!colors.contains("{{"));
        std::fs::remove_dir_all(paths.home.parent().unwrap()).unwrap();
    }

    #[test]
    fn an_edited_config_is_left_alone_and_a_broken_theme_is_reported() {
        let paths = paths("edited");
        let config = paths.home.join(".config/hypr/hyprland.lua");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(&config, "-- mine\n").unwrap();
        std::fs::create_dir_all(&paths.config).unwrap();
        std::fs::write(paths.settings(), "theme = \"nowhere\"\n").unwrap();

        let err = prepare(&paths).unwrap_err();
        assert!(err.contains("nowhere"), "{err}");
        assert_eq!(std::fs::read_to_string(&config).unwrap(), "-- mine\n");
        std::fs::remove_dir_all(paths.home.parent().unwrap()).unwrap();
    }
}
