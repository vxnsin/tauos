//! Themes and colors: reads `themes/<id>.json`, fills in the tones a theme leaves out and
//! renders the templates other programs take their colors from.

mod apply;
mod color;
mod custom;
mod home;
mod template;
mod theme;

pub use apply::{ApplyError, apply};
pub use color::{Color, ParseColorError};
pub use custom::Picks;
pub use home::{apply_to_home, look, template_dirs};
pub use template::{TemplateError, render};
pub use theme::{Colors, Error, Theme, Tones, dirs};
