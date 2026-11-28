use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::Color;

// One list per group of colors: the struct, the same fields optional for reading a file,
// and the key each field has in theme files and templates.
macro_rules! color_group {
    ($(#[$meta:meta])* $name:ident, $raw:ident { $($field:ident => $key:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name {
            $(pub $field: Color,)+
        }

        #[derive(Default, Deserialize)]
        struct $raw {
            $(#[serde(default, rename = $key)] $field: Option<Color>,)+
        }

        impl $name {
            /// The keys in the order theme files list them.
            pub const KEYS: &'static [&'static str] = &[$($key),+];

            pub fn get(&self, key: &str) -> Option<Color> {
                match key {
                    $($key => Some(self.$field),)+
                    _ => None,
                }
            }

            pub fn iter(&self) -> impl Iterator<Item = (&'static str, Color)> {
                [$(($key, self.$field)),+].into_iter()
            }
        }
    };
}

color_group! {
    /// The plain palette: what terminals, editors and other apps are colored with.
    Colors, RawColors {
        bg => "bg",
        surface => "surface",
        surface2 => "surface2",
        shadow => "shadow",
        primary => "primary",
        secondary => "secondary",
        accent => "accent",
        text => "text",
        text_dim => "textDim",
        muted => "muted",
        frame => "frame",
        danger => "danger",
        warn => "warn",
        ok => "ok",
    }
}

color_group! {
    /// The Material You tones the desktop draws with.
    Tones, RawTones {
        surface => "surface",
        container => "container",
        high => "high",
        highest => "highest",
        primary => "primary",
        on_primary => "onPrimary",
        primary_container => "primaryContainer",
        on_primary_container => "onPrimaryContainer",
        secondary => "secondary",
        secondary_container => "secondaryContainer",
        tertiary => "tertiary",
        text => "text",
        dim => "dim",
        outline => "outline",
        page => "page",
        ok => "ok",
        ok_container => "okContainer",
        error => "error",
        error_container => "errorContainer",
    }
}

impl Tones {
    /// Tones made from the plain palette, for themes that bring none or only some.
    pub fn derive(c: &Colors) -> Tones {
        let surface = c.bg.mix(c.primary, 4);
        // On a light background everything turns around: surfaces step darker, and the
        // colors that carry text or fill a button have to be the dark ones.
        if c.bg.luminance() > 0.4 {
            return Tones {
                surface,
                container: surface.darken(4),
                high: surface.darken(8),
                highest: surface.darken(12),
                primary: c.primary.darken(30),
                on_primary: c.primary.lighten(92),
                primary_container: c.primary.lighten(70),
                on_primary_container: c.primary.darken(70),
                secondary: c.secondary.darken(30),
                secondary_container: c.secondary.mix(c.bg, 72),
                tertiary: c.accent.darken(35),
                text: c.text,
                dim: c.text_dim,
                outline: c.frame.mix(c.bg, 30),
                page: c.bg.darken(7),
                ok: c.ok.darken(30),
                ok_container: c.ok.lighten(75),
                error: c.danger.darken(30),
                error_container: c.danger.lighten(75),
            };
        }
        Tones {
            surface,
            container: surface.lighten(5),
            high: surface.lighten(11),
            highest: surface.lighten(16),
            primary: c.primary.lighten(40),
            on_primary: c.primary.darken(70),
            primary_container: c.primary.darken(50),
            on_primary_container: c.primary.lighten(80),
            secondary: c.secondary,
            secondary_container: c.secondary.mix(c.bg, 72),
            tertiary: c.accent.lighten(30),
            text: c.text,
            dim: c.text_dim,
            outline: c.frame.mix(c.bg, 30),
            page: c.bg.darken(30),
            ok: c.ok,
            ok_container: c.ok.darken(70),
            error: c.danger.lighten(35),
            error_container: c.danger.darken(50),
        }
    }
}

/// A color theme, complete: every tone is there, the file's own or a derived one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    /// The file name without `.json`, what `tau theme set` takes.
    pub id: String,
    pub name: String,
    pub description: String,
    pub colors: Colors,
    pub tones: Tones,
    /// The terminal's sixteen colors: black to white, then the bright ones.
    pub ansi: [Color; 16],
}

#[derive(Deserialize)]
struct RawTheme {
    name: Option<String>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    colors: RawColors,
    #[serde(default)]
    tones: RawTones,
    #[serde(default)]
    ansi: Vec<Color>,
}

#[derive(Debug)]
pub enum Error {
    /// No theme of that name in any theme folder.
    NotFound {
        id: String,
        dirs: Vec<PathBuf>,
    },
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    Parse {
        id: String,
        source: serde_json::Error,
    },
    /// `colors` lacks a key; every one of them is needed.
    MissingColor {
        id: String,
        key: &'static str,
    },
    /// `ansi` must hold exactly sixteen colors.
    Ansi {
        id: String,
        found: usize,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotFound { id, dirs } => {
                write!(f, "no theme \"{id}\" in")?;
                for dir in dirs {
                    write!(f, " {}", dir.display())?;
                }
                Ok(())
            }
            Error::Read { path, source } => write!(f, "cannot read {}: {source}", path.display()),
            Error::Parse { id, source } => write!(f, "theme \"{id}\": {source}"),
            Error::MissingColor { id, key } => write!(f, "theme \"{id}\" has no colors.{key}"),
            Error::Ansi { id, found } => write!(f, "theme \"{id}\": ansi needs 16 colors, found {found}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Read { source, .. } => Some(source),
            Error::Parse { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Where themes are looked for, the user's own first so they can replace a shipped one.
pub fn dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    if let Some(config) = config {
        dirs.push(config.join("tau/themes"));
    }
    dirs.push(PathBuf::from("/usr/share/tau/themes"));
    dirs
}

impl Theme {
    pub fn from_json(id: &str, json: &str) -> Result<Theme, Error> {
        let raw: RawTheme = serde_json::from_str(json).map_err(|source| Error::Parse {
            id: id.to_string(),
            source,
        })?;

        macro_rules! required {
            ($($field:ident => $key:literal),+ $(,)?) => {
                Colors {
                    $($field: raw.colors.$field.ok_or(Error::MissingColor { id: id.to_string(), key: $key })?,)+
                }
            };
        }
        let colors = required! {
            bg => "bg", surface => "surface", surface2 => "surface2", shadow => "shadow",
            primary => "primary", secondary => "secondary", accent => "accent", text => "text",
            text_dim => "textDim", muted => "muted", frame => "frame", danger => "danger",
            warn => "warn", ok => "ok",
        };

        let derived = Tones::derive(&colors);
        macro_rules! own_or_derived {
            ($($field:ident),+ $(,)?) => {
                Tones { $($field: raw.tones.$field.unwrap_or(derived.$field),)+ }
            };
        }
        let tones = own_or_derived! {
            surface, container, high, highest, primary, on_primary, primary_container,
            on_primary_container, secondary, secondary_container, tertiary, text, dim, outline,
            page, ok, ok_container, error, error_container,
        };

        let found = raw.ansi.len();
        let ansi: [Color; 16] = raw.ansi.try_into().map_err(|_| Error::Ansi {
            id: id.to_string(),
            found,
        })?;

        Ok(Theme {
            id: id.to_string(),
            name: raw.name.unwrap_or_else(|| id.to_string()),
            description: raw.description,
            colors,
            tones,
            ansi,
        })
    }

    /// Reads `<dir>/<id>.json`.
    pub fn load(dir: &Path, id: &str) -> Result<Theme, Error> {
        let path = dir.join(format!("{id}.json"));
        let json = std::fs::read_to_string(&path).map_err(|source| Error::Read { path, source })?;
        Theme::from_json(id, &json)
    }

    /// The theme of that name from the first folder in `dirs` that has it.
    pub fn find(dirs: &[PathBuf], id: &str) -> Result<Theme, Error> {
        match dirs.iter().find(|dir| dir.join(format!("{id}.json")).is_file()) {
            Some(dir) => Theme::load(dir, id),
            None => Err(Error::NotFound {
                id: id.to_string(),
                dirs: dirs.to_vec(),
            }),
        }
    }

    /// The ids of every theme in `dirs`, sorted, each once.
    pub fn list(dirs: &[PathBuf]) -> Vec<String> {
        let mut ids: Vec<String> = dirs
            .iter()
            .filter_map(|dir| std::fs::read_dir(dir).ok())
            .flatten()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .filter_map(|path| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }

    /// Everything a template can name: `id`, `name`, `description`, `colors.<key>`,
    /// `tones.<key>` and `ansi.0` to `ansi.15`.
    pub fn palette(&self) -> BTreeMap<String, String> {
        let mut palette = BTreeMap::new();
        palette.insert("id".to_string(), self.id.clone());
        palette.insert("name".to_string(), self.name.clone());
        palette.insert("description".to_string(), self.description.clone());
        for (key, color) in self.colors.iter() {
            palette.insert(format!("colors.{key}"), color.to_string());
        }
        for (key, color) in self.tones.iter() {
            palette.insert(format!("tones.{key}"), color.to_string());
        }
        for (i, color) in self.ansi.iter().enumerate() {
            palette.insert(format!("ansi.{i}"), color.to_string());
        }
        palette
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes")
    }

    const MINIMAL: &str = r##"{
        "colors": {
            "bg": "#000000", "surface": "#111111", "surface2": "#222222", "shadow": "#333333",
            "primary": "#6464c8", "secondary": "#8080a0", "accent": "#c864c8", "text": "#eeeeee",
            "textDim": "#bbbbbb", "muted": "#888888", "frame": "#646464", "danger": "#ff0000",
            "warn": "#ffaa00", "ok": "#00ff00"
        },
        "ansi": ["#000000","#111111","#222222","#333333","#444444","#555555","#666666","#777777",
                 "#888888","#999999","#aaaaaa","#bbbbbb","#cccccc","#dddddd","#eeeeee","#ffffff"]
    }"##;

    #[test]
    fn every_shipped_theme_loads() {
        let dirs = [shipped()];
        let ids = Theme::list(&dirs);
        assert_eq!(
            ids,
            [
                "ember",
                "lagoon",
                "matcha",
                "mono",
                "nebula",
                "periwinkle",
                "sakura"
            ]
        );
        for id in ids {
            let theme = Theme::find(&dirs, &id).unwrap();
            assert_eq!(theme.id, id);
            assert!(!theme.name.is_empty());
        }
    }

    #[test]
    fn shipped_themes_are_readable() {
        let dirs = [shipped()];
        for id in Theme::list(&dirs) {
            let t = Theme::find(&dirs, &id).unwrap().tones;
            for (what, fg, bg, min) in [
                ("text on surface", t.text, t.surface, 7.0),
                ("text on highest", t.text, t.highest, 7.0),
                ("dim on container", t.dim, t.container, 4.5),
                ("onPrimary on primary", t.on_primary, t.primary, 4.5),
                (
                    "onPrimaryContainer on primaryContainer",
                    t.on_primary_container,
                    t.primary_container,
                    4.5,
                ),
                ("primary on surface", t.primary, t.surface, 4.5),
                ("error on surface", t.error, t.surface, 4.5),
            ] {
                let ratio = fg.contrast(bg);
                assert!(ratio >= min, "{id}: {what} is {ratio:.1}, wants {min}");
            }
        }
    }

    #[test]
    fn missing_tones_are_derived() {
        let theme = Theme::from_json("minimal", MINIMAL).unwrap();
        assert_eq!(theme.name, "minimal");
        assert_eq!(theme.tones, Tones::derive(&theme.colors));
        // bg with 4 % of primary: 100 * 0.04 = 4, 200 * 0.04 = 8
        assert_eq!(theme.tones.surface, Color::new(4, 4, 8));
        assert_eq!(theme.tones.text, theme.colors.text);
        assert_eq!(theme.tones.on_primary, Color::new(30, 30, 60));
    }

    #[test]
    fn a_themes_own_tones_win() {
        let json = MINIMAL.replacen("\"ansi\"", "\"tones\": { \"primary\": \"#123456\" }, \"ansi\"", 1);
        let theme = Theme::from_json("minimal", &json).unwrap();
        assert_eq!(theme.tones.primary, "#123456".parse().unwrap());
        assert_eq!(theme.tones.surface, Tones::derive(&theme.colors).surface);
    }

    #[test]
    fn errors_say_what_is_wrong() {
        let no_text = MINIMAL.replace("\"text\": \"#eeeeee\",", "");
        let err = Theme::from_json("broken", &no_text).unwrap_err();
        assert_eq!(err.to_string(), "theme \"broken\" has no colors.text");

        let short = MINIMAL.replace("\"#000000\",\"#111111\",", "");
        let err = Theme::from_json("broken", &short).unwrap_err();
        assert_eq!(
            err.to_string(),
            "theme \"broken\": ansi needs 16 colors, found 14"
        );

        let bad = MINIMAL.replace("#6464c8", "blue");
        let err = Theme::from_json("broken", &bad).unwrap_err().to_string();
        assert!(err.contains("\"blue\" is not a color"), "{err}");

        let err = Theme::find(&[shipped()], "nope").unwrap_err();
        assert!(matches!(err, Error::NotFound { .. }));
    }

    #[test]
    fn the_palette_names_everything() {
        let palette = Theme::find(&[shipped()], "nebula").unwrap().palette();
        assert_eq!(palette["id"], "nebula");
        assert_eq!(palette["name"], "Nebula");
        assert_eq!(palette["colors.textDim"], "#cac4d0");
        assert_eq!(palette["tones.onPrimaryContainer"], "#eaddff");
        assert_eq!(palette["ansi.15"], "#e1e4ff");
        assert_eq!(palette.len(), 3 + Colors::KEYS.len() + Tones::KEYS.len() + 16);
    }
}
