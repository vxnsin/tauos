use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An opaque sRGB color, written `#rrggbb` in theme files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const BLACK: Color = Color::new(0, 0, 0);
    pub const WHITE: Color = Color::new(255, 255, 255);

    pub const fn new(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b }
    }

    /// This color with `percent` of `other` mixed in. More than 100 counts as 100.
    pub fn mix(self, other: Color, percent: u8) -> Color {
        let p = u32::from(percent.min(100));
        let channel = |a: u8, b: u8| ((u32::from(a) * (100 - p) + u32::from(b) * p + 50) / 100) as u8;
        Color::new(
            channel(self.r, other.r),
            channel(self.g, other.g),
            channel(self.b, other.b),
        )
    }

    pub fn lighten(self, percent: u8) -> Color {
        self.mix(Color::WHITE, percent)
    }

    pub fn darken(self, percent: u8) -> Color {
        self.mix(Color::BLACK, percent)
    }

    /// Relative luminance as WCAG defines it: 0 is black, 1 is white.
    pub fn luminance(self) -> f32 {
        let linear = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// WCAG contrast ratio against `other`, from 1 (the same) to 21 (black on white).
    pub fn contrast(self, other: Color) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// A string that is not `#rrggbb`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseColorError(pub String);

impl fmt::Display for ParseColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\" is not a color, expected #rrggbb", self.0)
    }
}

impl std::error::Error for ParseColorError {}

impl FromStr for Color {
    type Err = ParseColorError;

    fn from_str(s: &str) -> Result<Color, ParseColorError> {
        let bad = || ParseColorError(s.to_string());
        let hex = s.strip_prefix('#').ok_or_else(bad)?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| bad());
        Ok(Color::new(channel(0)?, channel(2)?, channel(4)?))
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Color, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints() {
        let c: Color = "#D0bcFF".parse().unwrap();
        assert_eq!(c, Color::new(0xd0, 0xbc, 0xff));
        assert_eq!(c.to_string(), "#d0bcff");
    }

    #[test]
    fn rejects_what_is_not_rrggbb() {
        for s in ["d0bcff", "#d0bcf", "#d0bcffaa", "#d0bcfg", "", "#+1+2+3"] {
            assert!(s.parse::<Color>().is_err(), "{s}");
        }
    }

    #[test]
    fn mixes_per_channel_with_rounding() {
        let a = Color::new(0, 100, 200);
        assert_eq!(a.mix(Color::WHITE, 0), a);
        assert_eq!(a.mix(Color::WHITE, 100), Color::WHITE);
        // 0*0.6 + 255*0.4 = 102, 100*0.6 + 102 = 162, 200*0.6 + 102 = 222
        assert_eq!(a.mix(Color::WHITE, 40), Color::new(102, 162, 222));
        // 5 * 0.5 = 2.5 rounds up
        assert_eq!(Color::new(5, 5, 5).darken(50), Color::new(3, 3, 3));
        assert_eq!(a.mix(Color::WHITE, 250), Color::WHITE);
    }

    #[test]
    fn contrast_runs_from_one_to_twentyone() {
        assert!((Color::BLACK.contrast(Color::WHITE) - 21.0).abs() < 0.01);
        assert!((Color::WHITE.contrast(Color::WHITE) - 1.0).abs() < 0.01);
        assert_eq!(
            Color::BLACK.contrast(Color::WHITE),
            Color::WHITE.contrast(Color::BLACK)
        );
    }
}
