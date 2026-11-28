//! The UI toolkit: the look every TauOS window shares, and the widgets built from it.
//!
//! A window uses [`Look`] as its iced theme. Colors come from the theme file, sizes from
//! [`radius`] and [`space`], fonts from [`font`]. Nothing outside this crate names a color.

pub mod font;
pub mod icon;
mod look;
pub mod style;
pub mod widget;

pub use look::{Look, radius, space};

/// An iced element drawn with the TauOS look.
pub type Element<'a, Message> = iced::Element<'a, Message, Look>;
