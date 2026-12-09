use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The folders the desktop reads and writes, following the XDG base directories.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    pub home: PathBuf,
    /// `~/.config/tau`: the settings, the user's own themes and templates.
    pub config: PathBuf,
    /// `~/.local/state/tau`: what the desktop remembers, like the canvas cameras.
    pub state: PathBuf,
    /// `/usr/share/tau`: what the package ships.
    pub data: PathBuf,
}

impl Paths {
    /// From `HOME` and the `XDG_*` variables. `None` without a home.
    pub fn from_env() -> Option<Paths> {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        let mut paths = Paths::new(
            home,
            std::env::var_os("XDG_CONFIG_HOME"),
            std::env::var_os("XDG_STATE_HOME"),
        );
        // For running from a checkout, before anything is installed: TAU_DATA_DIR=.
        if let Some(data) = std::env::var_os("TAU_DATA_DIR") {
            paths.data = PathBuf::from(data);
        }
        Some(paths)
    }

    fn new(home: PathBuf, config_home: Option<OsString>, state_home: Option<OsString>) -> Paths {
        // XDG: a variable that is empty or not absolute counts as not set
        let absolute = |value: Option<OsString>| value.map(PathBuf::from).filter(|path| path.is_absolute());
        let config = absolute(config_home).unwrap_or_else(|| home.join(".config"));
        let state = absolute(state_home).unwrap_or_else(|| home.join(".local/state"));
        Paths {
            config: config.join("tau"),
            state: state.join("tau"),
            data: PathBuf::from("/usr/share/tau"),
            home,
        }
    }

    /// Everything under one folder, for tests and for trying things without touching a home.
    pub fn under(root: &Path) -> Paths {
        Paths {
            home: root.join("home"),
            config: root.join("home/.config/tau"),
            state: root.join("home/.local/state/tau"),
            data: root.join("usr/share/tau"),
        }
    }

    pub fn settings(&self) -> PathBuf {
        self.config.join("tau.toml")
    }

    /// The user's own first, so a theme or template of the same name replaces a shipped one.
    pub fn theme_dirs(&self) -> Vec<PathBuf> {
        vec![self.config.join("themes"), self.data.join("themes")]
    }

    pub fn template_dirs(&self) -> Vec<PathBuf> {
        vec![self.config.join("templates"), self.data.join("templates")]
    }

    /// What the Spotify bridge and the extension inside Spotify prove themselves with.
    pub fn spotify_token(&self) -> PathBuf {
        self.state.join("spotify-bridge.token")
    }

    /// The templates of an app's own theme, like Spotify's. They mirror the home folder
    /// as the other templates do, and are only rendered while the app wears the theme.
    pub fn app_theme_dirs(&self, app: &str) -> Vec<PathBuf> {
        vec![
            self.config.join("app-themes").join(app),
            self.data.join("app-themes").join(app),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_under_home() {
        let paths = Paths::new("/home/tau".into(), None, None);
        assert_eq!(paths.config, Path::new("/home/tau/.config/tau"));
        assert_eq!(paths.state, Path::new("/home/tau/.local/state/tau"));
        assert_eq!(paths.settings(), Path::new("/home/tau/.config/tau/tau.toml"));
        assert_eq!(paths.theme_dirs()[1], Path::new("/usr/share/tau/themes"));
    }

    #[test]
    fn xdg_variables_win_when_absolute() {
        let paths = Paths::new("/home/tau".into(), Some("/cfg".into()), Some("relative".into()));
        assert_eq!(paths.config, Path::new("/cfg/tau"));
        assert_eq!(paths.state, Path::new("/home/tau/.local/state/tau"));
        let paths = Paths::new("/home/tau".into(), Some("".into()), None);
        assert_eq!(paths.config, Path::new("/home/tau/.config/tau"));
    }
}
