//! The settings in `~/.config/tau/tau.toml` and where everything else lives.

mod paths;
mod settings;

pub use paths::Paths;
pub use settings::{
    Batteries, BatteryBar, DeviceBattery, Error, Fonts, Form, GameMode, Layout, Limits, Settings, Weather,
};
