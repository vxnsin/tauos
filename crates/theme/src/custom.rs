//! A theme made from four colors someone picked, instead of a file someone wrote.

use serde::{Deserialize, Serialize};

use crate::{Color, Colors, Theme, Tones};

/// The colors that are picked by hand. Everything else a theme has follows from them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picks {
    /// Behind everything. Dark or light, the text turns out the other way.
    pub background: Color,
    /// Buttons, and what is chosen.
    pub primary: Color,
    /// The quieter color next to the primary one.
    pub secondary: Color,
    /// Highlights.
    pub accent: Color,
}

impl Default for Picks {
    /// The picks the default theme would be made from.
    fn default() -> Picks {
        Picks {
            background: Color::new(0x14, 0x12, 0x18),
            primary: Color::new(0xd0, 0xbc, 0xff),
            secondary: Color::new(0xcc, 0xc2, 0xdc),
            accent: Color::new(0xef, 0xb8, 0xc8),
        }
    }
}

impl Theme {
    /// The id a theme made from picks has, and the name of its file.
    pub const CUSTOM: &str = "custom";

    /// A whole theme around four picked colors.
    pub fn custom(picks: &Picks) -> Theme {
        let bg = picks.background;
        let light = bg.luminance() > 0.4;
        // text leans to the other end, with a breath of the primary color in it
        let text = if light {
            Color::BLACK.mix(picks.primary, 8).mix(bg, 8)
        } else {
            Color::WHITE.mix(picks.primary, 8).mix(bg, 6)
        };
        // signal colors that still read on a light background
        let signal = |color: Color| if light { color.darken(35) } else { color };
        let (danger, warn, ok) = (
            signal(Color::new(0xff, 0x6b, 0x9a)),
            signal(Color::new(0xf2, 0xc9, 0x7d)),
            signal(Color::new(0x6e, 0xe0, 0xb6)),
        );
        let colors = Colors {
            bg,
            surface: bg.mix(text, 5),
            surface2: bg.mix(text, 12),
            shadow: picks.primary.mix(bg, 55),
            primary: picks.primary,
            secondary: picks.secondary,
            accent: picks.accent,
            text,
            text_dim: text.mix(bg, 22),
            muted: text.mix(bg, 45),
            frame: bg.mix(text, 24),
            danger,
            warn,
            ok,
        };

        let blue = picks.primary;
        let normal = [
            bg.mix(text, 10),
            danger,
            ok,
            warn,
            blue,
            picks.accent,
            picks.secondary,
            colors.text_dim,
        ];
        let toward = if light { Color::BLACK } else { Color::WHITE };
        let mut ansi = [bg; 16];
        for (i, color) in normal.into_iter().enumerate() {
            ansi[i] = color;
            ansi[i + 8] = color.mix(toward, 18);
        }
        ansi[8] = bg.mix(text, 35);
        ansi[15] = text;

        Theme {
            id: Theme::CUSTOM.to_string(),
            name: "Your own".to_string(),
            description: "four colors you picked".to_string(),
            tones: Tones::derive(&colors),
            colors,
            ansi,
        }
    }

    /// The theme as a theme file, to be read back by [`Theme::from_json`].
    pub fn to_json(&self) -> String {
        let text = |text: &str| serde_json::to_string(text).unwrap_or_default();
        let group = |colors: Vec<(&str, Color)>| -> String {
            let lines: Vec<String> = colors
                .iter()
                .map(|(key, color)| format!("    \"{key}\": \"{color}\""))
                .collect();
            lines.join(",\n")
        };
        let ansi: Vec<String> = self.ansi.iter().map(|color| format!("    \"{color}\"")).collect();
        format!(
            "{{\n  \"name\": {},\n  \"description\": {},\n  \"colors\": {{\n{}\n  }},\n  \"tones\": {{\n{}\n  }},\n  \"ansi\": [\n{}\n  ]\n}}\n",
            text(&self.name),
            text(&self.description),
            group(self.colors.iter().collect()),
            group(self.tones.iter().collect()),
            ansi.join(",\n"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_from_picks_reads_well_dark_and_light() {
        let dark = Theme::custom(&Picks::default());
        assert_eq!(dark.id, "custom");
        assert_eq!(dark.colors.primary, Picks::default().primary);
        assert!(dark.colors.text.contrast(dark.colors.bg) > 10.0);
        assert!(dark.tones.on_primary.contrast(dark.tones.primary) > 4.5);

        let light = Theme::custom(&Picks {
            background: Color::new(0xf6, 0xf2, 0xfa),
            primary: Color::new(0x7a, 0x5a, 0xd0),
            ..Picks::default()
        });
        assert!(
            light.colors.text.luminance() < 0.1,
            "dark text on a light background"
        );
        assert!(light.colors.text.contrast(light.colors.bg) > 10.0);
        assert!(light.tones.text.contrast(light.tones.surface) > 10.0);
        assert!(light.tones.primary.contrast(light.tones.surface) > 3.0);
        assert!(light.tones.on_primary.contrast(light.tones.primary) > 4.5);
        assert!(light.tones.error.contrast(light.tones.surface) > 3.0);
    }

    #[test]
    fn a_theme_survives_being_written_as_a_file() {
        let theme = Theme::custom(&Picks {
            accent: Color::new(0x12, 0xab, 0xef),
            ..Picks::default()
        });
        assert_eq!(Theme::from_json("custom", &theme.to_json()).unwrap(), theme);

        // and so does a shipped one, with its own tones
        let nebula = Theme::from_json("nebula", include_str!("../../../themes/nebula.json")).unwrap();
        assert_eq!(Theme::from_json("nebula", &nebula.to_json()).unwrap(), nebula);
    }

    #[test]
    fn picks_are_four_hex_colors_in_a_file() {
        let picks: Picks = serde_json::from_str(
            r##"{"background":"#000000","primary":"#ff0000","secondary":"#00ff00","accent":"#0000ff"}"##,
        )
        .unwrap();
        assert_eq!(picks.primary, Color::new(255, 0, 0));
        assert!(serde_json::from_str::<Picks>(r##"{"background":"black"}"##).is_err());
    }
}
