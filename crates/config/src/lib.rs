//! The settings in `~/.config/tau/tau.toml` and where everything else lives.

mod paths;
mod secret;
mod settings;

pub use paths::Paths;
pub use secret::secret;
pub use settings::{
    AppThemes, Batteries, BatteryBar, DeviceBattery, Error, Fonts, Form, GameMode, Layout, Limits, Settings,
    Weather,
};
