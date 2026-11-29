//! What is behind the windows: the glows the login screen has, the bare page color, or a
//! picture out of the wallpaper folder. Which one, the desktop remembers.

use std::path::{Path, PathBuf};

use iced::futures::Stream;
use iced::futures::channel::mpsc::unbounded;
use iced::widget::image::Handle;
use serde_json::{Value, json};

/// What can be behind the windows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// The page color with two soft glows, drawn by the desktop itself.
    Glow,
    /// Only the page color.
    Plain,
    /// A picture.
    File(PathBuf),
    /// Whatever was picked in the wallpaper engine itself: a video, or a scene.
    Engine,
}

/// How a picture that has not the screen's shape fills it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scaling {
    /// All of the screen, with what does not fit cut off.
    #[default]
    Fill,
    /// All of the picture, with the page color beside it.
    Fit,
}

/// One entry of the wallpaper picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub source: Source,
    pub title: String,
}

/// What the desktop remembers about its wallpaper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub source: Source,
    pub scaling: Scaling,
}

impl Default for State {
    fn default() -> State {
        State {
            source: Source::Glow,
            scaling: Scaling::Fill,
        }
    }
}

impl State {
    /// `{"wallpaper": "glow" | "plain" | "/a/picture.jpg", "scaling": "fill" | "fit"}`.
    /// What is missing or not understood is the default.
    pub fn parse(text: &str) -> State {
        let all: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        State {
            source: match all["wallpaper"].as_str() {
                Some("plain") => Source::Plain,
                Some("engine") => Source::Engine,
                Some(path) if path.starts_with('/') => Source::File(PathBuf::from(path)),
                _ => Source::Glow,
            },
            scaling: match all["scaling"].as_str() {
                Some("fit") => Scaling::Fit,
                _ => Scaling::Fill,
            },
        }
    }

    pub fn to_json(&self) -> String {
        let wallpaper = match &self.source {
            Source::Glow => "glow".to_string(),
            Source::Plain => "plain".to_string(),
            Source::Engine => "engine".to_string(),
            Source::File(path) => path.display().to_string(),
        };
        let scaling = match self.scaling {
            Scaling::Fill => "fill",
            Scaling::Fit => "fit",
        };
        format!("{}\n", json!({ "wallpaper": wallpaper, "scaling": scaling }))
    }

    /// Where it is kept, in the desktop's state folder.
    pub fn file() -> Option<PathBuf> {
        tau_config::Paths::from_env().map(|paths| paths.state.join("wallpaper.json"))
    }

    pub fn load() -> State {
        State::file()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .map_or_else(State::default, |text| State::parse(&text))
    }

    /// Writes it down, apart from the drawing.
    pub fn save(&self) {
        let (Some(file), text) = (State::file(), self.to_json()) else {
            return;
        };
        std::thread::spawn(move || {
            if let Some(dir) = file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(file, text);
        });
    }
}

/// Whether the wallpaper engine is installed.
pub fn engine() -> bool {
    Path::new("/usr/bin/glint").exists()
}

/// Whether the desktop draws what is behind the windows itself. With the engine
/// installed, pictures and the engine's own wallpapers are the engine's to draw; the
/// glows and the bare page stay the desktop's.
pub fn drawn_here(state: &State, engine: bool) -> bool {
    !engine || matches!(state.source, Source::Glow | Source::Plain)
}

/// Makes the engine show what the state says, or stops it when the desktop draws itself.
/// Starts the engine's daemon if it does not run yet. Apart from the drawing.
pub fn tell_engine(state: &State) {
    let state = state.clone();
    std::thread::spawn(move || {
        use crate::run::{said, start};
        let runs = said("pgrep", &["-x", "glint"], 1000).is_some();
        if drawn_here(&state, true) {
            if runs {
                start("pkill", &["-x", "glint"]);
            }
            return;
        }
        if !runs {
            start("glint", &["--daemon"]);
            // it needs a moment before it listens
            std::thread::sleep(std::time::Duration::from_millis(1500));
        }
        if let Source::File(path) = &state.source {
            let scaling = match state.scaling {
                Scaling::Fill => "scaling=fill",
                Scaling::Fit => "scaling=fit",
            };
            start("glint", &["set", "*", &path.display().to_string(), scaling]);
        }
    });
}

/// The folder a person's own wallpapers are in.
pub fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Pictures/wallpapers")
}

/// A file's name as a title: without its ending, with spaces for `-` and `_`.
fn title(path: &Path) -> String {
    path.file_stem()
        .map(|name| name.to_string_lossy().replace(['-', '_'], " "))
        .unwrap_or_default()
}

/// Everything there is to pick: what the desktop draws itself, then the pictures in
/// `folder` by name. With the wallpaper engine installed, also whatever was picked in it.
pub fn items(folder: &Path) -> Vec<Item> {
    let mut items = vec![
        Item {
            source: Source::Glow,
            title: "Glow".to_string(),
        },
        Item {
            source: Source::Plain,
            title: "Plain".to_string(),
        },
    ];
    let mut pictures: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    pictures.retain(|path| {
        let ending = path
            .extension()
            .map(|ending| ending.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        path.is_file() && ["png", "jpg", "jpeg", "webp"].contains(&ending.as_str())
    });
    pictures.sort();
    items.extend(pictures.into_iter().map(|path| Item {
        title: title(&path),
        source: Source::File(path),
    }));
    items
}

/// The entry that stands for the wallpaper engine's own pick.
pub fn engine_item() -> Item {
    Item {
        source: Source::Engine,
        title: "From glint".to_string(),
    }
}

/// Reads a picture and makes it no larger than it has to be to cover `width` by
/// `height`. Takes its time with a large file: not from the thread that draws.
pub fn decode(path: &Path, width: u32, height: u32) -> Option<Handle> {
    let picture = image::open(path).ok()?;
    let (has_width, has_height) = (picture.width(), picture.height());
    if has_width == 0 || has_height == 0 {
        return None;
    }
    // as small as still covers the box, and never larger than it is
    let factor = (width as f32 / has_width as f32)
        .max(height as f32 / has_height as f32)
        .min(1.0);
    let picture = if factor < 1.0 {
        picture.resize(
            (has_width as f32 * factor).ceil() as u32,
            (has_height as f32 * factor).ceil() as u32,
            image::imageops::FilterType::Triangle,
        )
    } else {
        picture
    };
    let pixels = picture.into_rgba8();
    Some(Handle::from_rgba(
        pixels.width(),
        pixels.height(),
        pixels.into_raw(),
    ))
}

/// The size the picker's small pictures are made in.
pub const THUMB: (u32, u32) = (416, 256);

/// Small versions of those pictures, one after the other as each is read.
pub fn thumbs(paths: Vec<PathBuf>) -> impl Stream<Item = (PathBuf, Handle)> {
    let (to, from) = unbounded();
    std::thread::spawn(move || {
        for path in paths {
            if let Some(small) = decode(&path, THUMB.0, THUMB.1)
                && to.unbounded_send((path, small)).is_err()
            {
                return;
            }
        }
    });
    from
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_remembered_survives_being_written_down() {
        assert_eq!(State::parse(""), State::default());
        assert_eq!(
            State::parse("{\"wallpaper\": \"elsewhere.jpg\"}").source,
            Source::Glow
        );
        for state in [
            State::default(),
            State {
                source: Source::Plain,
                scaling: Scaling::Fit,
            },
            State {
                source: Source::Engine,
                scaling: Scaling::Fill,
            },
            State {
                source: Source::File(PathBuf::from("/home/luis/Pictures/wallpapers/lake.jpg")),
                scaling: Scaling::Fill,
            },
        ] {
            assert_eq!(State::parse(&state.to_json()), state);
        }
    }

    #[test]
    fn the_folder_s_pictures_come_after_what_the_desktop_draws() {
        let folder = std::env::temp_dir().join(format!("tau-shell-{}-walls", std::process::id()));
        std::fs::create_dir_all(folder.join("more")).unwrap();
        for name in ["night_sky.PNG", "lake-at-dawn.jpg", "notes.txt"] {
            std::fs::write(folder.join(name), b"x").unwrap();
        }
        let all = items(&folder);
        let titles: Vec<&str> = all.iter().map(|item| item.title.as_str()).collect();
        assert_eq!(titles, ["Glow", "Plain", "lake at dawn", "night sky"]);
        assert_eq!(all[2].source, Source::File(folder.join("lake-at-dawn.jpg")));
        // what is no picture cannot be read as one
        assert!(decode(&folder.join("lake-at-dawn.jpg"), 100, 100).is_none());
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(items(&folder).len(), 2);

        // without the engine the desktop draws everything; with it, only its own two
        let picture = State {
            source: Source::File(PathBuf::from("/a.jpg")),
            scaling: Scaling::Fill,
        };
        assert!(drawn_here(&picture, false));
        assert!(!drawn_here(&picture, true));
        assert!(drawn_here(&State::default(), true));
    }

    #[test]
    fn a_picture_is_made_small_enough_to_cover_and_no_smaller() {
        let folder = std::env::temp_dir().join(format!("tau-shell-{}-decode", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("wide.png");
        image::RgbaImage::from_pixel(800, 200, image::Rgba([10, 20, 30, 255]))
            .save(&file)
            .unwrap();
        let size = |handle: Handle| match handle {
            Handle::Rgba { width, height, .. } => (width, height),
            _ => (0, 0),
        };
        // the box is 100 by 100: the height decides, the width stays wider than the box
        assert_eq!(size(decode(&file, 100, 100).unwrap()), (400, 100));
        // a box larger than the picture leaves it as it is
        assert_eq!(size(decode(&file, 4000, 4000).unwrap()), (800, 200));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
