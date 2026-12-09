//! The UI toolkit: the look every TauOS window shares, and the widgets built from it.
//!
//! A window uses [`Look`] as its iced theme. Colors come from the theme file, sizes from
//! [`radius`] and [`space`], fonts from [`font`]. Nothing outside this crate names a color.

pub mod backdrop;
pub mod drawer;
pub mod fit;
pub mod font;
pub mod gauge;
pub mod icon;
mod look;
pub mod ride;
pub mod style;
mod switch;
pub mod time;
pub mod widget;

pub use look::mix;
pub use look::{DISABLED, HOVER, PRESS, SCRIM, TEXT_ON_ERROR_CONTAINER, TEXT_ON_OK};
pub use look::{Form, Look, control, frame, icon_size, motion, padding, radius, size, space};

/// An iced element drawn with the TauOS look.
pub type Element<'a, Message> = iced::Element<'a, Message, Look>;
