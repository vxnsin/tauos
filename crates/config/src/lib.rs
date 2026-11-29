//! The settings in `~/.config/tau/tau.toml` and where everything else lives.

mod paths;
mod settings;

pub use paths::Paths;
pub use settings::{Error, Fonts, GameMode, Layout, Settings, Weather};
