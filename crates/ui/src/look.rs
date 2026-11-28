use iced::Color;
use iced::theme::{Base, Mode, Palette, Style};
use tau_theme::Theme;

/// Corner radii. `FULL` rounds a shape into a pill.
pub mod radius {
    pub const SMALL: f32 = 10.0;
    pub const MEDIUM: f32 = 16.0;
    pub const LARGE: f32 = 28.0;
    pub const FULL: f32 = 999.0;
}

/// Distances between things, and paddings.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 16.0;
    pub const L: f32 = 24.0;
    pub const XL: f32 = 40.0;
}

/// The colors a window draws with: one theme's tones, ready for iced.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The theme's id, like `nebula`.
    pub id: String,
    /// Behind everything.
    pub page: Color,
    pub surface: Color,
    pub container: Color,
    pub high: Color,
    pub highest: Color,
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,
    pub secondary: Color,
    pub secondary_container: Color,
    pub tertiary: Color,
    pub text: Color,
    pub dim: Color,
    pub outline: Color,
    pub ok: Color,
    pub ok_container: Color,
    pub error: Color,
    pub error_container: Color,
}

fn color(c: tau_theme::Color) -> Color {
    Color::from_rgb8(c.r, c.g, c.b)
}

/// `a` with `amount` of `b` mixed in, 0 to 1.
pub(crate) fn mix(a: Color, b: Color, amount: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * amount,
        g: a.g + (b.g - a.g) * amount,
        b: a.b + (b.b - a.b) * amount,
        a: a.a + (b.a - a.a) * amount,
    }
}

impl Look {
    pub fn of(theme: &Theme) -> Look {
        let t = &theme.tones;
        Look {
            id: theme.id.clone(),
            page: color(t.page),
            surface: color(t.surface),
            container: color(t.container),
            high: color(t.high),
            highest: color(t.highest),
            primary: color(t.primary),
            on_primary: color(t.on_primary),
            primary_container: color(t.primary_container),
            on_primary_container: color(t.on_primary_container),
            secondary: color(t.secondary),
            secondary_container: color(t.secondary_container),
            tertiary: color(t.tertiary),
            text: color(t.text),
            dim: color(t.dim),
            outline: color(t.outline),
            ok: color(t.ok),
            ok_container: color(t.ok_container),
            error: color(t.error),
            error_container: color(t.error_container),
        }
    }

    /// The default theme, compiled in. A window still has its colors when no theme file
    /// can be read.
    pub fn builtin() -> Look {
        let theme = Theme::from_json("nebula", include_str!("../../../themes/nebula.json"))
            .expect("the built-in theme is valid");
        Look::of(&theme)
    }
}

impl Base for Look {
    fn default(_preference: Mode) -> Look {
        Look::builtin()
    }

    fn mode(&self) -> Mode {
        // by the surface, not by a flag: a theme is light when it looks light
        let s = self.surface;
        if 0.2126 * s.r + 0.7152 * s.g + 0.0722 * s.b > 0.5 {
            Mode::Light
        } else {
            Mode::Dark
        }
    }

    fn base(&self) -> Style {
        Style {
            background_color: self.page,
            text_color: self.text,
        }
    }

    fn palette(&self) -> Option<Palette> {
        Some(Palette {
            background: self.surface,
            text: self.text,
            primary: self.primary,
            success: self.ok,
            warning: self.tertiary,
            danger: self.error,
        })
    }

    fn name(&self) -> &str {
        &self.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builtin_look_has_the_default_themes_colors() {
        let look = Look::builtin();
        assert_eq!(look.id, "nebula");
        assert_eq!(look.primary, Color::from_rgb8(0xd0, 0xbc, 0xff));
        assert_eq!(look.mode(), Mode::Dark);
        assert_eq!(look.base().background_color, look.page);
    }

    #[test]
    fn mixing_goes_from_one_color_to_the_other() {
        let (a, b) = (Color::BLACK, Color::WHITE);
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
        assert_eq!(mix(a, b, 0.5).r, 0.5);
    }
}
