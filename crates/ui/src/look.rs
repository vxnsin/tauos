use iced::Color;
use iced::theme::{Base, Mode, Palette, Style};
use tau_theme::Theme;

/// Text sizes.
pub mod size {
    pub const TINY: f32 = 12.0;
    pub const SMALL: f32 = 13.0;
    pub const NORMAL: f32 = 15.0;
    pub const MEDIUM: f32 = 17.0;
    pub const LARGE: f32 = 22.0;
    pub const TITLE: f32 = 30.0;
    pub const DISPLAY: f32 = 44.0;
    /// The lock screen's clock.
    pub const CLOCK: f32 = 210.0;
}

/// Icon sizes.
pub mod icon_size {
    pub const SMALL: f32 = 18.0;
    pub const NORMAL: f32 = 21.0;
    pub const LARGE: f32 = 24.0;
    pub const HUGE: f32 = 54.0;
}

/// Corner radii. Pills, buttons, chips and tracks are not here: they are always half
/// their height, which `FULL` stands for.
pub mod radius {
    pub const SMALL: f32 = 10.0;
    pub const NORMAL: f32 = 14.0;
    /// Rows of a list.
    pub const MEDIUM: f32 = 18.0;
    /// Cards.
    pub const LARGE: f32 = 22.0;
    /// A drawer's free corners.
    pub const DRAWER: f32 = 28.0;
    /// The corners of the hole the desktop shows through, and of where a drawer joins the frame.
    pub const HOLE: f32 = 26.0;
    pub const FILLET: f32 = 26.0;
    pub const FULL: f32 = 999.0;
}

/// Distances between things.
pub mod space {
    pub const TINY: f32 = 2.0;
    pub const SMALL: f32 = 4.0;
    pub const NORMAL: f32 = 8.0;
    pub const MEDIUM: f32 = 12.0;
    pub const LARGE: f32 = 16.0;
    pub const HUGE: f32 = 24.0;
}

/// Room inside things.
pub mod padding {
    pub const SMALL: f32 = 8.0;
    pub const NORMAL: f32 = 12.0;
    pub const CARD: f32 = 16.0;
    pub const DRAWER: f32 = 18.0;
}

/// The frame around each screen. The bar is its top edge.
pub mod frame {
    pub const BAR: f32 = 52.0;
    pub const BORDER: f32 = 10.0;
}

/// How tall or wide the controls are.
pub mod control {
    /// Pills in the bar.
    pub const PILL: f32 = 34.0;
    pub const ICON_BUTTON: f32 = 36.0;
    pub const BUTTON: f32 = 36.0;
    pub const BUTTON_COMPACT: f32 = 30.0;
    pub const CHIP: f32 = 32.0;
    pub const CHIP_COMPACT: f32 = 24.0;
    /// The search field, and every other line to type in.
    pub const FIELD: f32 = 54.0;
    pub const SLIDER: f32 = 48.0;
    pub const SLIDER_THIN: f32 = 10.0;
    pub const SWITCH_WIDTH: f32 = 52.0;
    pub const SWITCH_HEIGHT: f32 = 32.0;
    pub const APP_ICON: f32 = 40.0;
    /// A row of a settings list is at least this tall.
    pub const ROW: f32 = 56.0;
}

/// How long things take, in milliseconds, and the curves they follow. A curve is the two
/// control points of a cubic bezier from (0, 0) to (1, 1).
pub mod motion {
    /// Hover, the colors of a control.
    pub const SMALL: u64 = 250;
    /// Content fading in, a tab switching.
    pub const MEDIUM: u64 = 400;
    /// Switches, buttons, chips, with [`SPRING`].
    pub const SPRINGY: u64 = 450;
    pub const DRAWER_IN: u64 = 550;
    pub const DRAWER_OUT: u64 = 450;
    /// A change of theme fading over.
    pub const COLOR: u64 = 600;

    /// Fast start, soft end: what arrives.
    pub const DECELERATE: [f32; 4] = [0.05, 0.7, 0.1, 1.0];
    /// Slow start, fast end: what leaves for good.
    pub const ACCELERATE: [f32; 4] = [0.3, 0.0, 0.8, 0.15];
    pub const STANDARD: [f32; 4] = [0.2, 0.0, 0.0, 1.0];
    /// A little overshoot, for small things.
    pub const SPRING: [f32; 4] = [0.34, 1.5, 0.64, 1.0];
}

/// How surfaces are shaped, apart from their colors. Every theme comes in each form.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    /// Neumorphism: one soft base color; cards and buttons rise out of it with a shadow,
    /// fields and what is picked sink into it.
    #[default]
    Soft,
    /// Plain fills, a step brighter for each layer.
    Flat,
}

impl Form {
    /// By the name the settings give it; anything else is the default.
    pub fn named(name: &str) -> Form {
        match name {
            "flat" => Form::Flat,
            _ => Form::Soft,
        }
    }
}

/// The colors a window draws with: one theme's tones, ready for iced.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The theme's id, like `nebula`.
    pub id: String,
    pub form: Form,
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
    pub warn: Color,
}

/// Text on the ok color, and on the error container: the same in every theme.
pub const TEXT_ON_OK: Color = Color::from_rgb8(0x0b, 0x28, 0x14);
pub const TEXT_ON_ERROR_CONTAINER: Color = Color::from_rgb8(0xff, 0xda, 0xd6);
/// In a game: what see-through pills over the picture are filled with.
pub const SCRIM: Color = Color::from_rgba8(8, 8, 12, 0.55);

/// How much of its label's color a control takes on under the pointer, and when pressed.
pub const HOVER: f32 = 0.08;
pub const PRESS: f32 = 0.12;
/// How see-through a control is that cannot be used.
pub const DISABLED: f32 = 0.38;

fn color(c: tau_theme::Color) -> Color {
    Color::from_rgb8(c.r, c.g, c.b)
}

/// `a` with `amount` of `b` mixed in, 0 to 1.
pub fn mix(a: Color, b: Color, amount: f32) -> Color {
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
            form: Form::default(),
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
            warn: color(theme.colors.warn),
        }
    }

    pub fn with_form(self, form: Form) -> Look {
        Look { form, ..self }
    }

    /// What everything sits on. Soft surfaces need a base light enough for a shadow to
    /// show beneath them.
    pub fn ground(&self) -> Color {
        match self.form {
            Form::Soft => mix(self.container, self.high, 0.4),
            Form::Flat => self.surface,
        }
    }

    pub fn is_light(&self) -> bool {
        let s = self.surface;
        0.2126 * s.r + 0.7152 * s.g + 0.0722 * s.b > 0.5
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
        if self.is_light() { Mode::Light } else { Mode::Dark }
    }

    fn base(&self) -> Style {
        Style {
            background_color: match self.form {
                Form::Soft => self.ground(),
                Form::Flat => self.page,
            },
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
        assert_eq!(look.form, Form::Soft);
        assert_eq!(Base::base(&look).background_color, look.ground());
        let flat = look.with_form(Form::Flat);
        assert_eq!(Base::base(&flat).background_color, flat.page);
    }

    #[test]
    fn mixing_goes_from_one_color_to_the_other() {
        let (a, b) = (Color::BLACK, Color::WHITE);
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
        assert_eq!(mix(a, b, 0.5).r, 0.5);
    }
}
