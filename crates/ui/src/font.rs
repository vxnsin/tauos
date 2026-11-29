//! The fonts. Set once when a program starts; a new font shows after a restart.

use std::sync::OnceLock;

use iced::Font;
use iced::font::{Family, Weight};

struct Names {
    ui: &'static str,
    mono: &'static str,
    icons: &'static str,
}

static NAMES: OnceLock<Names> = OnceLock::new();

fn names() -> &'static Names {
    NAMES.get_or_init(|| Names {
        ui: "Rubik",
        mono: "JetBrains Mono",
        icons: "Tau Symbols",
    })
}

/// Uses these font families from here on. Only the first call counts, and it must come
/// before anything is drawn.
pub fn set(ui: &str, mono: &str, icons: &str) {
    // iced wants names that live as long as the program
    let keep = |name: &str| -> &'static str { Box::leak(name.to_string().into_boxed_str()) };
    let _ = NAMES.set(Names {
        ui: keep(ui),
        mono: keep(mono),
        icons: keep(icons),
    });
}

fn named(name: &'static str, weight: Weight) -> Font {
    Font {
        family: Family::Name(name),
        weight,
        ..Font::DEFAULT
    }
}

/// Running text.
pub fn ui() -> Font {
    named(names().ui, Weight::Normal)
}

/// Titles and what is chosen.
pub fn strong() -> Font {
    named(names().ui, Weight::Medium)
}

/// The clock, and other figures that should carry weight.
pub fn semibold() -> Font {
    named(names().ui, Weight::Semibold)
}

/// The large clock.
pub fn light() -> Font {
    named(names().ui, Weight::Light)
}

pub fn bold() -> Font {
    named(names().ui, Weight::Bold)
}

/// Paths, commands, logs.
pub fn mono() -> Font {
    named(names().mono, Weight::Normal)
}

/// The icon font, see [`crate::icon`].
pub fn icons() -> Font {
    named(names().icons, Weight::Normal)
}
