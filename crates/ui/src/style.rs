//! How each kind of widget is drawn. A widget picks one of these functions with `.style`;
//! without one it gets the plain form.

use iced::{Border, Color};

use crate::look::mix;

fn border(color: Color, width: f32, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: radius.into(),
    }
}

/// `color`, see-through.
fn faded(color: Color, alpha: f32) -> Color {
    Color { a: alpha, ..color }
}

pub mod text {
    use iced::widget::text::{Catalog, Style, StyleFn};

    use crate::Look;

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(|_| Style::default())
        }

        fn style(&self, class: &StyleFn<'_, Look>) -> Style {
            class(self)
        }
    }

    /// What explains, next to what matters.
    pub fn dim(look: &Look) -> Style {
        Style {
            color: Some(look.dim),
        }
    }

    pub fn primary(look: &Look) -> Style {
        Style {
            color: Some(look.primary),
        }
    }

    pub fn error(look: &Look) -> Style {
        Style {
            color: Some(look.error),
        }
    }

    pub fn ok(look: &Look) -> Style {
        Style { color: Some(look.ok) }
    }
}

pub mod container {
    use iced::widget::container::{Catalog, Style, StyleFn};
    use iced::{Background, Color};

    use super::{border, mix};
    use crate::{Look, radius};

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(|_| Style::default())
        }

        fn style(&self, class: &StyleFn<'_, Look>) -> Style {
            class(self)
        }
    }

    fn filled(background: Color, text: Color, radius: f32) -> Style {
        Style {
            text_color: Some(text),
            background: Some(Background::Color(background)),
            border: border(Color::TRANSPARENT, 0.0, radius),
            ..Style::default()
        }
    }

    /// The window's own background.
    pub fn page(look: &Look) -> Style {
        filled(look.page, look.text, 0.0)
    }

    /// The frame around the screen: the bar is a piece of it.
    pub fn frame(look: &Look) -> Style {
        filled(look.page, look.text, 0.0)
    }

    /// The large rounded sheet a window's content sits on.
    pub fn sheet(look: &Look) -> Style {
        filled(look.surface, look.text, radius::LARGE)
    }

    /// A group of things that belong together.
    pub fn card(look: &Look) -> Style {
        filled(look.container, look.text, radius::MEDIUM)
    }

    /// A card on a card.
    pub fn raised(look: &Look) -> Style {
        filled(look.high, look.text, radius::MEDIUM)
    }

    /// A small round badge, like the number of a step.
    pub fn badge(look: &Look) -> Style {
        filled(look.high, look.dim, radius::FULL)
    }

    /// The badge of what is current or chosen.
    pub fn badge_primary(look: &Look) -> Style {
        filled(look.primary, look.on_primary, radius::FULL)
    }

    /// The badge of what is finished.
    pub fn badge_done(look: &Look) -> Style {
        filled(look.primary_container, look.on_primary_container, radius::FULL)
    }

    /// A word on a choice, like "Recommended".
    pub fn tag(look: &Look) -> Style {
        filled(look.primary_container, look.on_primary_container, radius::FULL)
    }

    /// Something that cannot be undone, said before it happens.
    pub fn warning(look: &Look) -> Style {
        filled(
            mix(look.container, look.error_container, 0.55),
            look.text,
            radius::MEDIUM,
        )
    }

    /// Good news.
    pub fn success(look: &Look) -> Style {
        filled(
            mix(look.container, look.ok_container, 0.55),
            look.text,
            radius::MEDIUM,
        )
    }
}

pub mod button {
    use iced::widget::button::{Catalog, Status, Style, StyleFn};
    use iced::{Background, Color, Shadow};

    use super::{border, faded, mix};
    use crate::{Look, radius};

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(tonal)
        }

        fn style(&self, class: &StyleFn<'_, Look>, status: Status) -> Style {
            class(self, status)
        }
    }

    /// A filled shape that lightens toward its text color under the pointer and fades
    /// when it cannot be pressed.
    fn filled(background: Color, text: Color, radius: f32, status: Status) -> Style {
        let (background, text) = match status {
            Status::Active => (background, text),
            Status::Hovered => (mix(background, text, 0.10), text),
            Status::Pressed => (mix(background, text, 0.18), text),
            Status::Disabled => (faded(background, 0.35), faded(text, 0.45)),
        };
        Style {
            background: Some(Background::Color(background)),
            text_color: text,
            border: border(Color::TRANSPARENT, 0.0, radius),
            shadow: Shadow::default(),
            snap: true,
        }
    }

    /// The one thing a page wants done.
    pub fn primary(look: &Look, status: Status) -> Style {
        filled(look.primary, look.on_primary, radius::FULL, status)
    }

    /// Everything else that can be pressed.
    pub fn tonal(look: &Look, status: Status) -> Style {
        filled(look.high, look.text, radius::FULL, status)
    }

    /// Erases or ends something.
    pub fn danger(look: &Look, status: Status) -> Style {
        filled(look.error, look.error_container, radius::FULL, status)
    }

    /// No shape until the pointer is on it.
    pub fn ghost(look: &Look, status: Status) -> Style {
        let background = match status {
            Status::Active | Status::Disabled => Color::TRANSPARENT,
            Status::Hovered => faded(look.text, 0.08),
            Status::Pressed => faded(look.text, 0.14),
        };
        Style {
            background: Some(Background::Color(background)),
            text_color: if status == Status::Disabled {
                faded(look.dim, 0.45)
            } else {
                look.dim
            },
            border: border(Color::TRANSPARENT, 0.0, radius::FULL),
            shadow: Shadow::default(),
            snap: true,
        }
    }

    /// One of several to pick from: a card, outlined and tinted when it is the one.
    pub fn choice(selected: bool) -> impl Fn(&Look, Status) -> Style {
        move |look, status| {
            let base = if selected {
                mix(look.container, look.primary, 0.14)
            } else {
                look.container
            };
            let mut style = filled(base, look.text, radius::MEDIUM, status);
            if selected {
                style.border = border(look.primary, 2.0, radius::MEDIUM);
            }
            style
        }
    }
}

pub mod text_input {
    use iced::Background;
    use iced::widget::text_input::{Catalog, Status, Style, StyleFn};

    use super::{border, faded};
    use crate::{Look, radius};

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(field)
        }

        fn style(&self, class: &StyleFn<'_, Look>, status: Status) -> Style {
            class(self, status)
        }
    }

    /// A filled field whose outline shows where the typing goes.
    pub fn field(look: &Look, status: Status) -> Style {
        on(look.container, look, status)
    }

    /// A field that sits on a card, one step brighter so it still shows.
    pub fn raised(look: &Look, status: Status) -> Style {
        on(look.high, look, status)
    }

    fn on(fill: iced::Color, look: &Look, status: Status) -> Style {
        let outline = match status {
            Status::Focused { .. } => border(look.primary, 2.0, radius::SMALL),
            Status::Hovered => border(look.outline, 1.0, radius::SMALL),
            Status::Active | Status::Disabled => border(fill, 1.0, radius::SMALL),
        };
        Style {
            background: Background::Color(fill),
            border: outline,
            icon: look.dim,
            placeholder: faded(look.dim, 0.6),
            value: if status == Status::Disabled {
                faded(look.text, 0.45)
            } else {
                look.text
            },
            selection: faded(look.primary, 0.35),
        }
    }
}

pub mod scrollable {
    use iced::widget::container;
    use iced::widget::scrollable::{AutoScroll, Catalog, Rail, Scroller, Status, Style, StyleFn};
    use iced::{Background, Color, Shadow};

    use super::{border, faded};
    use crate::{Look, radius};

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(thin)
        }

        fn style(&self, class: &StyleFn<'_, Look>, status: Status) -> Style {
            class(self, status)
        }
    }

    /// A thin scroller without a track; it gets brighter while it is used.
    pub fn thin(look: &Look, status: Status) -> Style {
        let strength = match status {
            Status::Active { .. } => 0.25,
            Status::Hovered { .. } => 0.45,
            Status::Dragged { .. } => 0.7,
        };
        let rail = Rail {
            background: None,
            border: border(Color::TRANSPARENT, 0.0, radius::FULL),
            scroller: Scroller {
                background: Background::Color(faded(look.dim, strength)),
                border: border(Color::TRANSPARENT, 0.0, radius::FULL),
            },
        };
        Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
            auto_scroll: AutoScroll {
                background: Background::Color(look.high),
                border: border(look.outline, 1.0, radius::FULL),
                shadow: Shadow::default(),
                icon: look.dim,
            },
        }
    }
}

pub mod toggler {
    use iced::widget::toggler::{Catalog, Status, Style, StyleFn};
    use iced::{Background, Color};

    use super::faded;
    use crate::Look;

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(switch)
        }

        fn style(&self, class: &StyleFn<'_, Look>, status: Status) -> Style {
            class(self, status)
        }
    }

    /// Filled in the primary color when on, an outline when off.
    pub fn switch(look: &Look, status: Status) -> Style {
        let (on, alpha) = match status {
            Status::Active { is_toggled } | Status::Hovered { is_toggled } => (is_toggled, 1.0),
            Status::Disabled { is_toggled } => (is_toggled, 0.4),
        };
        Style {
            background: Background::Color(faded(if on { look.primary } else { look.highest }, alpha)),
            background_border_width: if on { 0.0 } else { 2.0 },
            background_border_color: faded(look.outline, alpha),
            foreground: Background::Color(faded(if on { look.on_primary } else { look.dim }, alpha)),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            text_color: Some(look.text),
            border_radius: None,
            padding_ratio: 0.2,
        }
    }
}

pub mod progress_bar {
    use iced::widget::progress_bar::{Catalog, Style, StyleFn};
    use iced::{Background, Color};

    use super::border;
    use crate::{Look, radius};

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(bar)
        }

        fn style(&self, class: &StyleFn<'_, Look>) -> Style {
            class(self)
        }
    }

    pub fn bar(look: &Look) -> Style {
        Style {
            background: Background::Color(look.high),
            bar: Background::Color(look.primary),
            border: border(Color::TRANSPARENT, 0.0, radius::FULL),
        }
    }
}

pub mod rule {
    use iced::widget::rule::{Catalog, FillMode, Style, StyleFn};

    use crate::Look;

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(line)
        }

        fn style(&self, class: &StyleFn<'_, Look>) -> Style {
            class(self)
        }
    }

    pub fn line(look: &Look) -> Style {
        Style {
            color: look.outline,
            radius: 0.0.into(),
            fill_mode: FillMode::Full,
            snap: true,
        }
    }
}

pub mod svg {
    use iced::widget::svg::{Catalog, Status, Style, StyleFn};

    use crate::Look;

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(|_, _| Style::default())
        }

        fn style(&self, class: &StyleFn<'_, Look>, status: Status) -> Style {
            class(self, status)
        }
    }
}
