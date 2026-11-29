use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// How windows are arranged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    /// Hyprland's tiling with workspaces.
    #[default]
    Tile,
    /// Every window floats on one endless plane.
    Canvas,
    /// Floating windows, a taskbar and a start menu.
    Desk,
}

impl Layout {
    pub const ALL: [Layout; 3] = [Layout::Tile, Layout::Canvas, Layout::Desk];

    pub fn name(self) -> &'static str {
        match self {
            Layout::Tile => "tile",
            Layout::Canvas => "canvas",
            Layout::Desk => "desk",
        }
    }

    pub fn from_name(name: &str) -> Option<Layout> {
        Layout::ALL.into_iter().find(|layout| layout.name() == name)
    }
}

/// Everything in `tau.toml`. A key the file leaves out has its default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    /// The id of a theme in a theme folder.
    pub theme: String,
    pub layout: Layout,
    /// Off makes every animation instant.
    pub animations: bool,
    /// The command Super+Return runs.
    pub terminal: String,
    pub fonts: Fonts,
    pub game_mode: GameMode,
    pub weather: Weather,
}

/// The weather on the dashboard. It comes from wttr.in, which sees the address the
/// machine asks from, so it is off until someone turns it on.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Weather {
    pub on: bool,
    /// Empty: the service guesses the place from the connection.
    pub city: String,
    /// Minutes between two askings.
    pub every: u32,
}

impl Default for Weather {
    fn default() -> Weather {
        Weather {
            on: false,
            city: String::new(),
            every: 15,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Fonts {
    pub ui: String,
    pub mono: String,
    pub icons: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct GameMode {
    /// Switch game mode on by itself while a game runs.
    pub auto: bool,
    /// Window classes that count as games besides Steam's and gamescope. `*` matches
    /// anything, `title:` matches the window title instead.
    pub classes: Vec<String>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            theme: "nebula".to_string(),
            layout: Layout::default(),
            animations: true,
            terminal: "alacritty".to_string(),
            fonts: Fonts::default(),
            game_mode: GameMode::default(),
            weather: Weather::default(),
        }
    }
}

impl Default for Fonts {
    fn default() -> Fonts {
        Fonts {
            ui: "Rubik".to_string(),
            mono: "JetBrains Mono".to_string(),
            icons: "Tau Symbols".to_string(),
        }
    }
}

impl Default for GameMode {
    fn default() -> GameMode {
        GameMode {
            auto: true,
            classes: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub enum Error {
    Io { path: PathBuf, source: std::io::Error },
    Parse { path: PathBuf, message: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Error::Parse { path, message } => write!(f, "{}: {message}", path.display()),
        }
    }
}

impl std::error::Error for Error {}

impl Settings {
    pub fn parse(text: &str) -> Result<Settings, toml::de::Error> {
        toml::from_str(text)
    }

    /// The settings from that file, the defaults when it is not there.
    pub fn load(path: &Path) -> Result<Settings, Error> {
        match std::fs::read_to_string(path) {
            Ok(text) => Settings::parse(&text).map_err(|err| Error::Parse {
                path: path.to_path_buf(),
                message: err.message().to_string(),
            }),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(source) => Err(Error::Io {
                path: path.to_path_buf(),
                source,
            }),
        }
    }

    /// Changes one key in the file and leaves the rest of it, comments included, as it is.
    /// `key` is dotted for a key in a table: `game-mode.auto`. The file is made if needed.
    pub fn set(path: &Path, key: &str, value: impl Into<toml_edit::Value>) -> Result<(), Error> {
        let io = |source| Error::Io {
            path: path.to_path_buf(),
            source,
        };
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(err) => return Err(io(err)),
        };
        let mut doc: toml_edit::DocumentMut =
            text.parse().map_err(|err: toml_edit::TomlError| Error::Parse {
                path: path.to_path_buf(),
                message: err.message().to_string(),
            })?;

        let mut parts: Vec<&str> = key.split('.').collect();
        let last = parts.pop().unwrap_or(key);
        let mut table = doc.as_table_mut();
        for part in parts {
            let item = table
                .entry(part)
                .or_insert(toml_edit::Item::Table(toml_edit::Table::new()));
            table = item.as_table_mut().ok_or_else(|| Error::Parse {
                path: path.to_path_buf(),
                message: format!("{part} is not a table"),
            })?;
        }
        let mut value: toml_edit::Value = value.into();
        // a comment after the old value stays where it is
        if let Some(old) = table.get(last).and_then(|item| item.as_value()) {
            *value.decor_mut() = old.decor().clone();
        }
        table[last] = toml_edit::Item::Value(value);

        // the result must still be settings: a wrong type is caught before it is written
        Settings::parse(&doc.to_string()).map_err(|err| Error::Parse {
            path: path.to_path_buf(),
            message: err.message().to_string(),
        })?;

        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, doc.to_string()).map_err(io)?;
        std::fs::rename(&tmp, path).map_err(io)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tau-config-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("tau.toml")
    }

    #[test]
    fn the_weather_is_off_until_it_is_turned_on() {
        let settings = Settings::parse("").unwrap();
        assert_eq!(
            settings.weather,
            Weather {
                on: false,
                city: String::new(),
                every: 15
            }
        );
        let path = temp("weather");
        Settings::set(&path, "weather.on", true).unwrap();
        Settings::set(&path, "weather.city", "Würzburg").unwrap();
        let settings = Settings::load(&path).unwrap();
        assert!(settings.weather.on);
        assert_eq!(settings.weather.city, "Würzburg");
        assert_eq!(settings.weather.every, 15);
    }

    #[test]
    fn an_empty_file_is_the_defaults() {
        let settings = Settings::parse("").unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(settings.theme, "nebula");
        assert_eq!(settings.layout, Layout::Tile);
        assert!(settings.game_mode.auto);
    }

    #[test]
    fn reads_what_is_there() {
        let settings = Settings::parse(
            "theme = \"sakura\"\nlayout = \"canvas\"\n\n[fonts]\nmono = \"Iosevka\"\n\n[game-mode]\nclasses = [\"*geforce*\"]\n",
        )
        .unwrap();
        assert_eq!(settings.theme, "sakura");
        assert_eq!(settings.layout, Layout::Canvas);
        assert_eq!(settings.fonts.mono, "Iosevka");
        assert_eq!(settings.fonts.ui, "Rubik");
        assert_eq!(settings.game_mode.classes, ["*geforce*"]);
        assert!(Settings::parse("layout = \"cube\"").is_err());
    }

    #[test]
    fn a_missing_file_is_the_defaults() {
        assert_eq!(Settings::load(&temp("missing")).unwrap(), Settings::default());
    }

    #[test]
    fn set_keeps_the_rest_of_the_file() {
        let path = temp("set");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "# mine\ntheme = \"ember\" # warm\n\n[fonts]\nui = \"Inter\"\n",
        )
        .unwrap();

        Settings::set(&path, "theme", "matcha").unwrap();
        Settings::set(&path, "game-mode.auto", false).unwrap();
        Settings::set(&path, "fonts.mono", "Iosevka").unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# mine\ntheme = \"matcha\" # warm\n"), "{text}");
        let settings = Settings::load(&path).unwrap();
        assert_eq!(settings.theme, "matcha");
        assert_eq!(settings.fonts.ui, "Inter");
        assert_eq!(settings.fonts.mono, "Iosevka");
        assert!(!settings.game_mode.auto);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn set_makes_the_file_and_refuses_a_wrong_type() {
        let path = temp("new");
        Settings::set(&path, "layout", "desk").unwrap();
        assert_eq!(Settings::load(&path).unwrap().layout, Layout::Desk);

        let err = Settings::set(&path, "animations", "yes").unwrap_err();
        assert!(matches!(err, Error::Parse { .. }), "{err}");
        // and the file is as it was
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "layout = \"desk\"\n");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
