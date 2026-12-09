//! How each kind of widget is drawn. A widget picks one of these functions with `.style`;
//! without one it gets the plain form.
//!
//! Two rules run through all of them. Something clickable takes on a wash of its label's
//! color under the pointer and a stronger one when pressed; cards, pills, chips and rows
//! change their fill under the pointer instead and show the wash only when pressed.

use iced::{Border, Color};

use crate::look::mix;

/// The shapes of the soft form.
pub mod soft {
    use iced::gradient::Linear;
    use iced::{Background, Color, Gradient, Radians, Shadow, Vector};

    use crate::Look;
    use crate::look::mix;

    /// The light falls from the top left, so ramps run to the bottom right.
    const ANGLE: f32 = std::f32::consts::FRAC_PI_4 * 3.0;

    fn ramp(from: Color, to: Color) -> Background {
        Background::Gradient(Gradient::Linear(
            Linear::new(Radians(ANGLE)).add_stop(0.0, from).add_stop(1.0, to),
        ))
    }

    /// What stands out of the base: a touch brighter than it. Plain, not a ramp: the GPU
    /// renderer draws no shadow under a ramp.
    pub fn face(look: &Look, fill: Color) -> Background {
        let lit = if look.is_light() { 0.35 } else { 0.035 };
        Background::Color(mix(fill, Color::WHITE, lit))
    }

    /// The edge the light catches, all around a face.
    pub fn rim(look: &Look, fill: Color, radius: f32) -> iced::Border {
        let lit = if look.is_light() { 0.8 } else { 0.09 };
        iced::Border {
            color: mix(fill, Color::WHITE, lit),
            width: 1.0,
            radius: radius.into(),
        }
    }

    /// A curved face with no shadow under it: brighter at the top left, darker at the
    /// bottom right.
    pub fn convex(look: &Look, fill: Color) -> Background {
        let (lit, shade) = if look.is_light() {
            (0.55, 0.05)
        } else {
            (0.07, 0.16)
        };
        ramp(mix(fill, Color::WHITE, lit), mix(fill, Color::BLACK, shade))
    }

    /// A hollow: darker where the light is blocked, at the top left.
    pub fn concave(look: &Look, fill: Color) -> Background {
        let (shade, lit) = if look.is_light() {
            (0.1, 0.35)
        } else {
            (0.24, 0.02)
        };
        ramp(mix(fill, Color::BLACK, shade), mix(fill, Color::WHITE, lit))
    }

    /// What something `depth` px above the base throws to the bottom right.
    pub fn shadow(look: &Look, depth: f32) -> Shadow {
        let color = if look.is_light() {
            Color {
                a: 0.4,
                ..mix(look.ground(), Color::BLACK, 0.45)
            }
        } else {
            Color::from_rgba(0.0, 0.0, 0.0, 0.6)
        };
        Shadow {
            color,
            offset: Vector::new(depth * 0.7, depth),
            blur_radius: depth * 2.4,
        }
    }

    /// How high things stand.
    pub const CARD: f32 = 6.0;
    pub const ROW: f32 = 4.0;
    pub const BUTTON: f32 = 4.0;
    pub const PANEL: f32 = 10.0;
}

fn border(color: Color, width: f32, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: radius.into(),
    }
}

/// `color`, see-through.
fn faded(color: Color, alpha: f32) -> Color {
    Color {
        a: color.a * alpha,
        ..color
    }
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

    /// Labels and second lines.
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

    pub fn warn(look: &Look) -> Style {
        Style {
            color: Some(look.warn),
        }
    }
}

pub mod container {
    use iced::widget::container::{Catalog, Style, StyleFn};
    use iced::{Background, Color};

    use super::{border, mix, soft};
    use crate::{Form, Look, TEXT_ON_ERROR_CONTAINER, radius};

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

    /// Soft: standing `depth` above the base. Flat: filled with `flat`.
    fn lifted(look: &Look, flat: Color, text: Color, radius: f32, depth: f32) -> Style {
        match look.form {
            Form::Soft => Style {
                text_color: Some(text),
                background: Some(soft::face(look, look.ground())),
                border: soft::rim(look, look.ground(), radius),
                shadow: soft::shadow(look, depth),
                ..Style::default()
            },
            Form::Flat => filled(flat, text, radius),
        }
    }

    /// Soft: sunk into the base. Flat: filled with `flat`.
    fn sunk(look: &Look, flat: Color, text: Color, radius: f32) -> Style {
        match look.form {
            Form::Soft => Style {
                text_color: Some(text),
                background: Some(soft::concave(look, look.ground())),
                border: border(Color::TRANSPARENT, 0.0, radius),
                ..Style::default()
            },
            Form::Flat => filled(flat, text, radius),
        }
    }

    /// The darkest: behind everything.
    pub fn page(look: &Look) -> Style {
        match look.form {
            Form::Soft => filled(look.ground(), look.text, 0.0),
            Form::Flat => filled(look.page, look.text, 0.0),
        }
    }

    /// The frame around the screen, the bar, drawers, windows.
    pub fn surface(look: &Look) -> Style {
        filled(look.ground(), look.text, 0.0)
    }

    /// The surface with the corners of the hole in the frame: what a window's content sits
    /// on when the window draws a frame of its own. Soft, it is a panel standing on the page.
    pub fn hole(look: &Look) -> Style {
        lifted(look, look.surface, look.text, radius::HOLE, soft::PANEL)
    }

    /// A drawer's body, where it is free of the frame.
    pub fn drawer(look: &Look) -> Style {
        filled(look.ground(), look.text, radius::DRAWER)
    }

    /// A rounded block on the surface.
    pub fn card(look: &Look) -> Style {
        lifted(look, look.container, look.text, radius::LARGE, soft::CARD)
    }

    /// A row of a list.
    pub fn row(look: &Look) -> Style {
        lifted(look, look.container, look.text, radius::MEDIUM, soft::ROW)
    }

    /// The round container of the bar and of small groups.
    pub fn pill(look: &Look) -> Style {
        lifted(look, look.container, look.text, radius::FULL, soft::ROW)
    }

    /// A small label that says something about a choice.
    pub fn chip(look: &Look) -> Style {
        sunk(look, look.high, look.dim, radius::FULL)
    }

    /// A round mark at rest, like the number of a step.
    pub fn mark(look: &Look) -> Style {
        sunk(look, look.high, look.dim, radius::FULL)
    }

    /// A round band around what is current, like the step a list of steps is at.
    pub fn current(look: &Look) -> Style {
        sunk(look, look.secondary_container, look.text, radius::FULL)
    }

    /// The round mark of what is current.
    pub fn mark_current(look: &Look) -> Style {
        match look.form {
            Form::Soft => Style {
                background: Some(soft::face(look, look.primary)),
                shadow: soft::shadow(look, 3.0),
                ..filled(look.primary, look.on_primary, radius::FULL)
            },
            Form::Flat => filled(look.primary, look.on_primary, radius::FULL),
        }
    }

    /// The round mark of what is done.
    pub fn mark_done(look: &Look) -> Style {
        match look.form {
            Form::Soft => sunk(look, look.secondary_container, look.primary, radius::FULL),
            Form::Flat => filled(look.secondary_container, look.text, radius::FULL),
        }
    }

    /// Something that cannot be undone, said before it happens.
    pub fn danger(look: &Look) -> Style {
        filled(look.error_container, TEXT_ON_ERROR_CONTAINER, radius::LARGE)
    }

    /// Good news.
    pub fn success(look: &Look) -> Style {
        filled(
            mix(look.container, look.ok_container, 0.6),
            look.text,
            radius::LARGE,
        )
    }
}

pub mod button {
    use iced::widget::button::{Catalog, Status, Style, StyleFn};
    use iced::{Background, Color, Shadow};

    use super::{border, faded, mix, soft};
    use crate::{DISABLED, Form, HOVER, Look, PRESS, TEXT_ON_ERROR_CONTAINER, TEXT_ON_OK, radius};

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(plain)
        }

        fn style(&self, class: &StyleFn<'_, Look>, status: Status) -> Style {
            class(self, status)
        }
    }

    fn shape(background: Color, text: Color, radius: f32) -> Style {
        Style {
            background: Some(Background::Color(background)),
            text_color: text,
            border: border(Color::TRANSPARENT, 0.0, radius),
            shadow: Shadow::default(),
            snap: true,
        }
    }

    /// A fill that takes on a wash of its label's color under the pointer and when pressed.
    fn washed(fill: Color, label: Color, radius: f32, status: Status) -> Style {
        match status {
            Status::Active => shape(fill, label, radius),
            Status::Hovered => shape(over(fill, label, HOVER), label, radius),
            Status::Pressed => shape(over(fill, label, PRESS), label, radius),
            Status::Disabled => shape(faded(fill, DISABLED), faded(label, DISABLED), radius),
        }
    }

    /// `wash` laid over `fill` at that strength. A fill that is not there stays see-through
    /// and only shows the wash.
    fn over(fill: Color, wash: Color, strength: f32) -> Color {
        if fill.a == 0.0 {
            faded(wash, strength)
        } else {
            mix(fill, Color { a: fill.a, ..wash }, strength)
        }
    }

    /// Soft: a face standing `depth` out of the base, higher under the pointer, sunk in
    /// while pressed.
    fn pushed(look: &Look, fill: Color, label: Color, radius: f32, depth: f32, status: Status) -> Style {
        let mut style = shape(fill, label, radius);
        match status {
            Status::Active => {
                style.background = Some(soft::face(look, fill));
                style.border = soft::rim(look, fill, radius);
                style.shadow = soft::shadow(look, depth);
            }
            Status::Hovered => {
                let lit = over(fill, label, HOVER / 2.0);
                style.background = Some(soft::face(look, lit));
                style.border = soft::rim(look, lit, radius);
                style.shadow = soft::shadow(look, depth * 1.5);
            }
            Status::Pressed => style.background = Some(soft::concave(look, fill)),
            Status::Disabled => {
                style.background = Some(Background::Color(faded(fill, DISABLED)));
                style.text_color = faded(label, DISABLED);
            }
        }
        style
    }

    /// Washed when flat, pushed when soft.
    fn press(look: &Look, fill: Color, label: Color, status: Status) -> Style {
        match look.form {
            Form::Soft => pushed(look, fill, label, radius::FULL, soft::BUTTON, status),
            Form::Flat => washed(fill, label, radius::FULL, status),
        }
    }

    /// Sunk into the base: the soft way of being on or picked.
    fn hollow(look: &Look, label: Color, radius: f32) -> Style {
        Style {
            background: Some(soft::concave(look, look.ground())),
            ..shape(look.ground(), label, radius)
        }
    }

    /// The one thing a page wants done.
    pub fn filled(look: &Look, status: Status) -> Style {
        press(look, look.primary, look.on_primary, status)
    }

    pub fn tonal(look: &Look, status: Status) -> Style {
        match look.form {
            Form::Soft => press(look, look.ground(), look.primary, status),
            Form::Flat => press(look, look.secondary_container, look.text, status),
        }
    }

    /// Everything else that can be pressed.
    pub fn plain(look: &Look, status: Status) -> Style {
        match look.form {
            Form::Soft => press(look, look.ground(), look.text, status),
            Form::Flat => press(look, look.high, look.text, status),
        }
    }

    /// Words alone, in the accent color.
    pub fn text(look: &Look, status: Status) -> Style {
        washed(Color::TRANSPARENT, look.primary, radius::FULL, status)
    }

    pub fn ok(look: &Look, status: Status) -> Style {
        press(look, look.ok, TEXT_ON_OK, status)
    }

    /// Erases or ends something.
    pub fn danger(look: &Look, status: Status) -> Style {
        press(look, look.error_container, TEXT_ON_ERROR_CONTAINER, status)
    }

    /// A round button with one icon. `active` draws it "on".
    pub fn icon(active: bool) -> impl Fn(&Look, Status) -> Style {
        move |look, status| {
            let hovered = matches!(status, Status::Hovered | Status::Pressed);
            if look.form == Form::Soft && status != Status::Disabled {
                if active || status == Status::Pressed {
                    return hollow(look, if active { look.primary } else { look.text }, radius::FULL);
                }
                if hovered {
                    return pushed(look, look.ground(), look.text, radius::FULL, soft::BUTTON, status);
                }
                return shape(Color::TRANSPARENT, look.dim, radius::FULL);
            }
            let fill = if active {
                look.secondary_container
            } else if hovered {
                look.high
            } else {
                Color::TRANSPARENT
            };
            let label = if active {
                look.primary
            } else if hovered {
                look.text
            } else {
                look.dim
            };
            let wash = match status {
                Status::Hovered => HOVER,
                Status::Pressed => PRESS,
                Status::Active | Status::Disabled => 0.0,
            };
            let mut style = shape(over(fill, look.text, wash), label, radius::FULL);
            if status == Status::Disabled {
                style.text_color = faded(label, DISABLED);
            }
            style
        }
    }

    /// A pill that can be clicked: its fill changes under the pointer, the wash only shows
    /// when pressed. `active` draws it "on".
    pub fn pill(active: bool) -> impl Fn(&Look, Status) -> Style {
        move |look, status| {
            if look.form == Form::Soft {
                if active || status == Status::Pressed {
                    return hollow(look, look.text, radius::FULL);
                }
                return pushed(look, look.ground(), look.text, radius::FULL, soft::ROW, status);
            }
            let fill = match status {
                Status::Hovered | Status::Pressed => look.high,
                _ if active => look.high,
                _ => look.container,
            };
            let wash = if status == Status::Pressed { PRESS } else { 0.0 };
            shape(over(fill, look.text, wash), look.text, radius::FULL)
        }
    }

    /// An entry of a row of tabs: the picked one is a pill in the accent's container, the
    /// others are only their words.
    pub fn tab(picked: bool) -> impl Fn(&Look, Status) -> Style {
        move |look, status| {
            if picked {
                return match look.form {
                    Form::Soft => hollow(look, look.primary, radius::FULL),
                    Form::Flat => shape(look.primary_container, look.on_primary_container, radius::FULL),
                };
            }
            let label = match status {
                Status::Hovered | Status::Pressed => look.text,
                _ => look.dim,
            };
            shape(Color::TRANSPARENT, label, radius::FULL)
        }
    }

    /// A tile of the quick settings: a rounded block when off, squarer and filled in the
    /// accent when on.
    pub fn tile(on: bool) -> impl Fn(&Look, Status) -> Style {
        move |look, status| {
            let (fill, label, corner) = if on {
                (look.primary, look.on_primary, radius::NORMAL)
            } else if look.form == Form::Soft {
                (look.ground(), look.text, radius::LARGE)
            } else {
                (look.high, look.text, radius::LARGE)
            };
            if look.form == Form::Soft {
                return pushed(look, fill, label, corner, soft::CARD, status);
            }
            let wash = match status {
                Status::Hovered => HOVER,
                Status::Pressed => PRESS,
                Status::Active | Status::Disabled => 0.0,
            };
            let mut style = shape(over(fill, label, wash), label, corner);
            if status == Status::Disabled {
                style.background = Some(Background::Color(faded(fill, DISABLED)));
                style.text_color = faded(label, DISABLED);
            }
            style
        }
    }

    /// A row of a menu: nothing behind it until the pointer is on it. `danger` writes it
    /// in the error color.
    pub fn menu_row(danger: bool) -> impl Fn(&Look, Status) -> Style {
        move |look, status| {
            let label = if danger { look.error } else { look.text };
            match status {
                Status::Hovered | Status::Pressed if look.form == Form::Soft => {
                    hollow(look, label, radius::NORMAL)
                }
                Status::Hovered | Status::Pressed => shape(look.highest, label, radius::NORMAL),
                Status::Active => shape(Color::TRANSPARENT, label, radius::NORMAL),
                Status::Disabled => shape(Color::TRANSPARENT, faded(label, 0.45), radius::NORMAL),
            }
        }
    }

    /// One of several to pick from, as a card or a row with corners of `radius`: the
    /// picked one is filled like a selected list row. Soft, it is sunk in and ringed in
    /// the accent.
    pub fn choice(selected: bool, radius: f32) -> impl Fn(&Look, Status) -> Style {
        move |look, status| {
            if look.form == Form::Soft {
                if selected {
                    let mut style = hollow(look, look.text, radius);
                    style.border = border(faded(look.primary, 0.55), 1.5, radius);
                    return style;
                }
                return pushed(look, look.ground(), look.text, radius, soft::CARD, status);
            }
            let fill = match status {
                _ if selected => look.secondary_container,
                Status::Hovered | Status::Pressed => look.high,
                Status::Active | Status::Disabled => look.container,
            };
            let wash = if status == Status::Pressed { PRESS } else { 0.0 };
            let mut style = shape(over(fill, look.text, wash), look.text, radius);
            if status == Status::Disabled {
                style.background = Some(Background::Color(faded(fill, DISABLED)));
                style.text_color = faded(look.text, DISABLED);
            }
            style
        }
    }
}

pub mod text_input {
    use iced::widget::text_input::{Catalog, Status, Style, StyleFn};
    use iced::{Background, Color};

    use super::{border, faded, soft};
    use crate::{DISABLED, Form, Look, radius};

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(field)
        }

        fn style(&self, class: &StyleFn<'_, Look>, status: Status) -> Style {
            class(self, status)
        }
    }

    /// The round field: it looks the same at rest, under the pointer and while typed in.
    pub fn field(look: &Look, status: Status) -> Style {
        on(look.container, look, status)
    }

    /// A field that sits on a card, one step brighter so it still shows.
    pub fn raised(look: &Look, status: Status) -> Style {
        on(look.high, look, status)
    }

    fn on(fill: Color, look: &Look, status: Status) -> Style {
        let strength = if status == Status::Disabled { DISABLED } else { 1.0 };
        let background = match look.form {
            Form::Soft if status != Status::Disabled => soft::concave(look, look.ground()),
            Form::Soft => Background::Color(faded(look.ground(), strength)),
            Form::Flat => Background::Color(faded(fill, strength)),
        };
        Style {
            background,
            border: border(Color::TRANSPARENT, 0.0, radius::FULL),
            icon: look.dim,
            placeholder: faded(look.dim, 0.7 * strength),
            value: faded(look.text, strength),
            selection: look.primary_container,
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
    use crate::{DISABLED, Look};

    impl Catalog for Look {
        type Class<'a> = StyleFn<'a, Look>;

        fn default<'a>() -> StyleFn<'a, Look> {
            Box::new(switch)
        }

        fn style(&self, class: &StyleFn<'_, Look>, status: Status) -> Style {
            class(self, status)
        }
    }

    /// Off: a track with an outline and a small thumb in the outline's color. On: filled
    /// in the accent, the thumb in what goes on it.
    pub fn switch(look: &Look, status: Status) -> Style {
        let (on, alpha) = match status {
            Status::Active { is_toggled } | Status::Hovered { is_toggled } => (is_toggled, 1.0),
            Status::Disabled { is_toggled } => (is_toggled, DISABLED),
        };
        Style {
            background: Background::Color(faded(if on { look.primary } else { look.high }, alpha)),
            background_border_width: 2.0,
            background_border_color: faded(if on { look.primary } else { look.outline }, alpha),
            foreground: Background::Color(faded(if on { look.on_primary } else { look.outline }, alpha)),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            text_color: Some(look.text),
            border_radius: None,
            padding_ratio: if on { 0.125 } else { 0.25 },
        }
    }
}

pub mod progress_bar {
    use iced::widget::progress_bar::{Catalog, Style, StyleFn};
    use iced::{Background, Color};

    use super::{border, soft};
    use crate::{Form, Look, radius};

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
        let (background, bar) = match look.form {
            Form::Soft => (
                soft::concave(look, look.ground()),
                soft::convex(look, look.primary),
            ),
            Form::Flat => (Background::Color(look.high), Background::Color(look.primary)),
        };
        Style {
            background,
            bar,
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
