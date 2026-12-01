//! The pieces windows are built from. Each returns the iced widget, so a caller can still
//! set a width, an id or what a press does.

use iced::widget::text::LineHeight;
use iced::widget::{
    Button, Column, Container, Row, Svg, Text, TextInput, button, column, container, row, svg, text,
};
use iced::{Alignment, Length};

pub use crate::switch::toggle;
use crate::{Element, Look, control, font, icon_size, padding, radius, size, space, style};

/// An icon by its Material Symbols name, like `volume_up`. They are the filled ones.
pub fn icon<'a>(name: impl text::IntoFragment<'a>) -> Text<'a, Look> {
    text(name)
        .font(font::icons())
        .size(icon_size::NORMAL)
        .line_height(LineHeight::Relative(1.0))
        // the font makes the picture out of the letters of the name
        .shaping(text::Shaping::Advanced)
        .wrapping(text::Wrapping::None)
}

/// What a page is about. One per page.
pub fn title<'a>(content: impl text::IntoFragment<'a>) -> Text<'a, Look> {
    text(content).font(font::strong()).size(size::TITLE)
}

/// Names a group of things on a page.
pub fn heading<'a>(content: impl text::IntoFragment<'a>) -> Text<'a, Look> {
    text(content).font(font::strong()).size(size::MEDIUM)
}

/// Explains, in the dim color.
pub fn hint<'a>(content: impl text::IntoFragment<'a>) -> Text<'a, Look> {
    text(content).size(size::SMALL).style(style::text::dim)
}

/// A line to type in: a round field, as tall as the search field.
pub fn field<'a, Message: Clone + 'a>(placeholder: &str, value: &str) -> TextInput<'a, Message, Look> {
    // the text is 17 px, and the paddings make the field 54 px tall
    iced::widget::text_input(placeholder, value)
        .font(font::strong())
        .size(size::MEDIUM)
        .padding([16, 20])
}

/// A name above something, usually a field.
pub fn labeled<'a, Message: 'a>(
    label: &'a str,
    content: impl Into<Element<'a, Message>>,
) -> Column<'a, Message, Look> {
    column![
        container(text(label).size(size::SMALL).style(style::text::dim)).padding([0, 6]),
        content.into()
    ]
    .spacing(6)
}

/// A round button with words on it, 36 px tall. Plain unless a style says otherwise.
pub fn action<'a, Message: 'a>(label: impl text::IntoFragment<'a>) -> Button<'a, Message, Look> {
    button(
        container(text(label).font(font::strong()).size(14))
            .center_y(control::BUTTON)
            .padding([0, 14]),
    )
    .padding(0)
    .height(control::BUTTON)
}

/// A round button with one icon, 36 px across. `active` draws it "on".
pub fn icon_button<'a, Message: 'a>(name: &'a str, active: bool) -> Button<'a, Message, Look> {
    button(container(icon(name)).center(control::ICON_BUTTON))
        .padding(0)
        .width(control::ICON_BUTTON)
        .height(control::ICON_BUTTON)
        .style(style::button::icon(active))
}

/// The round container of the bar and of small groups: its children in a row, 34 px tall.
pub fn pill<'a, Message: 'a>(children: Row<'a, Message, Look>) -> Container<'a, Message, Look> {
    container(children.spacing(10).align_y(Alignment::Center))
        .center_y(control::PILL)
        .padding([0, 14])
        .style(style::container::pill)
}

/// One of several to pick from, as a card that shows whether it is the chosen one.
pub fn choice<'a, Message: 'a>(
    selected: bool,
    content: impl Into<Element<'a, Message>>,
) -> Button<'a, Message, Look> {
    button(content)
        .padding(padding::CARD)
        .width(Length::Fill)
        .style(style::button::choice(selected, radius::LARGE))
}

/// One of many to pick from, as a row of a list.
pub fn choice_row<'a, Message: 'a>(
    selected: bool,
    content: impl Into<Element<'a, Message>>,
) -> Button<'a, Message, Look> {
    button(container(content).center_y(Length::Fill))
        .padding([0, 14])
        .width(Length::Fill)
        .height(control::ROW)
        .style(style::button::choice(selected, radius::MEDIUM))
}

/// A word on a choice that says something about it, like "Recommended": a small chip.
pub fn tag<'a, Message: 'a>(word: impl text::IntoFragment<'a>) -> Container<'a, Message, Look> {
    container(text(word).size(size::TINY))
        .center_y(control::CHIP_COMPACT)
        .padding([0, 10])
        .style(style::container::chip)
}

/// A setting that is on or off, as a row of a settings list: what it is, what it means,
/// and the switch. `word` goes next to the title as a [`tag`].
pub fn switch<'a, Message: 'a>(
    title: &'a str,
    word: Option<&'a str>,
    explanation: &'a str,
    on: bool,
    toggled: impl Fn(bool) -> Message + 'a,
) -> Container<'a, Message, Look> {
    let heading = row![text(title).size(size::NORMAL)]
        .push(word.map(tag))
        .spacing(space::NORMAL)
        .align_y(Alignment::Center);
    container(
        row![
            column![heading, hint(explanation)]
                .spacing(space::TINY)
                .width(Length::Fill),
            toggle(on, Some(Box::new(toggled))),
        ]
        .spacing(14)
        .align_y(Alignment::Center),
    )
    .padding([12, 14])
    .width(Length::Fill)
    .style(style::container::row)
}

/// A rounded block on the surface, for things that belong together.
pub fn card<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Container<'a, Message, Look> {
    container(content)
        .padding(padding::CARD)
        .width(Length::Fill)
        .style(style::container::card)
}

/// A tile of the quick settings: an icon, what it switches and a line on its state.
/// Without `on_press` it is something this machine does not have.
pub fn tile<'a, Message: 'a>(
    name: &'a str,
    title: &'a str,
    state: impl text::IntoFragment<'a>,
    on: bool,
) -> Button<'a, Message, Look> {
    let quiet = move |look: &Look| text::Style {
        color: Some(if on {
            iced::Color {
                a: 0.75,
                ..look.on_primary
            }
        } else {
            look.dim
        }),
    };
    button(
        container(
            row![
                icon(name).size(22),
                column![
                    text(title).font(font::strong()).size(14),
                    text(state).size(size::TINY).style(quiet),
                ]
                .spacing(1),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .center_y(Length::Fill),
    )
    .padding(iced::Padding::ZERO.left(14).right(10))
    .width(Length::Fill)
    .height(control::ROW)
    .style(style::button::tile(on))
}

/// The thick slider: a round track that fills from the left, with an icon on the fill and
/// no thumb. It is `width` wide and shows `value` from 0 to 1. It never moves by itself:
/// `over` is told where on it the pointer is (0 to 1), `pressed` and `released` when the
/// button goes down and up, and the owner makes a value of that.
pub fn slider<'a, Message: Clone + 'a>(
    name: &'a str,
    value: f32,
    width: f32,
    over: impl Fn(f32) -> Message + 'a,
    pressed: Message,
    released: Message,
) -> Element<'a, Message> {
    let height = control::SLIDER;
    // even at nothing a round stub stays, under the icon
    let filled = (value.clamp(0.0, 1.0) * width).max(height);
    let round = |fill: fn(&Look) -> iced::Color| {
        move |look: &Look| container::Style {
            background: Some(fill(look).into()),
            border: iced::Border {
                radius: radius::FULL.into(),
                ..iced::Border::default()
            },
            ..container::Style::default()
        }
    };
    let track = container(
        container(
            container(icon(name).style(|look: &Look| text::Style {
                color: Some(look.on_primary),
            }))
            .center_y(height)
            .padding(iced::Padding::ZERO.left(14)),
        )
        .width(filled)
        .height(height)
        .style(round(|look| look.primary)),
    )
    .width(width)
    .height(height)
    .style(round(|look| look.high));

    iced::widget::mouse_area(track)
        .on_move(move |point| over((point.x / width).clamp(0.0, 1.0)))
        .on_press(pressed)
        .on_release(released.clone())
        // the button may come up outside, where nobody tells: leaving ends the drag too
        .on_exit(released)
        .into()
}

/// A thin slider for one volume among many: a line filled as far as `value`, in a row as
/// tall as a chip so it is easy to hit.
pub fn thin_slider<'a, Message: Clone + 'a>(
    value: f32,
    width: f32,
    over: impl Fn(f32) -> Message + 'a,
    pressed: Message,
    released: Message,
) -> Element<'a, Message> {
    let height = control::SLIDER_THIN;
    let filled = (value.clamp(0.0, 1.0) * width).max(height);
    let round = |fill: fn(&Look) -> iced::Color| {
        move |look: &Look| container::Style {
            background: Some(fill(look).into()),
            border: iced::Border {
                radius: radius::FULL.into(),
                ..iced::Border::default()
            },
            ..container::Style::default()
        }
    };
    let track = container(
        container(iced::widget::space())
            .width(filled)
            .height(height)
            .style(round(|look| look.primary)),
    )
    .width(width)
    .height(height)
    .style(round(|look| look.high));
    iced::widget::mouse_area(container(track).center_y(control::CHIP_COMPACT).width(width))
        .on_move(move |point| over((point.x / width).clamp(0.0, 1.0)))
        .on_press(pressed)
        .on_release(released.clone())
        .on_exit(released)
        .into()
}

/// The name of a menu, above its rows.
pub fn menu_title<'a, Message: 'a>(title: impl text::IntoFragment<'a>) -> Container<'a, Message, Look> {
    container(text(title).size(size::TINY).style(style::text::dim))
        .padding(iced::Padding::new(12.0).top(6).bottom(4))
}

/// A row of a menu: an icon and a label, 38 px tall. `danger` writes it in the error
/// color. Without `on_press` it is a row that cannot be used.
pub fn menu_row<'a, Message: 'a>(
    name: &'a str,
    label: impl text::IntoFragment<'a>,
    danger: bool,
) -> Button<'a, Message, Look> {
    let tint = if danger {
        style::text::error
    } else {
        style::text::dim
    };
    button(
        container(
            row![
                icon(name).size(icon_size::SMALL).style(tint),
                text(label).size(14)
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .center_y(Length::Fill),
    )
    .padding([0, 12])
    .width(Length::Fill)
    .height(38)
    .style(style::button::menu_row(danger))
}

/// The line between two groups of a menu's rows.
pub fn menu_separator<'a, Message: 'a>() -> Container<'a, Message, Look> {
    container(iced::widget::rule::horizontal(1))
        .center_y(9)
        .padding([0, 8])
}

/// The hue, from 0 to 360, that stands for a name: the same name always gets the same one.
pub fn hue_of(name: &str) -> u32 {
    name.encode_utf16()
        .fold(0u32, |hue, unit| (hue * 31 + u32::from(unit)) % 360)
}

fn hsl(hue: f32, saturation: f32, lightness: f32) -> iced::Color {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue / 60.0;
    let second = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    let lift = lightness - chroma / 2.0;
    iced::Color::from_rgb(r + lift, g + lift, b + lift)
}

/// What stands in for a program's icon: its first letter, white, on a color of its own, in
/// a rounded square `size` across.
pub fn app_tile<'a, Message: 'a>(name: &str, size: f32) -> Container<'a, Message, Look> {
    let letter: String = name
        .chars()
        .next()
        .map_or_else(|| "?".to_string(), |c| c.to_uppercase().collect());
    let fill = hsl(hue_of(name) as f32, 0.45, 0.45);
    container(
        text(letter)
            .font(font::bold())
            .size((size * 0.38).round())
            .color(iced::Color::WHITE),
    )
    .center(size)
    .style(move |_: &Look| container::Style {
        background: Some(fill.into()),
        border: iced::Border {
            radius: (size * 0.35).round().into(),
            ..iced::Border::default()
        },
        ..container::Style::default()
    })
}

fn hex(color: iced::Color) -> String {
    let [r, g, b, _] = color.into_rgba8();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The mark as SVG: a t with an orbit around it, whose back half runs behind the t and
/// whose front half crosses it, and a planet on it. `stroke` and `planet` are paints.
/// Lines are a little heavier than in `brand/mark.svg`, which is drawn large.
fn mark_svg(defs: &str, stroke: &str, planet: &str) -> String {
    format!(
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">{defs}"##,
            r##"<g fill="none" stroke="{s}" stroke-linecap="round">"##,
            r##"<path d="M43 273A213 72.5 0 0 1 469 273" stroke-width="22" opacity=".6" transform="rotate(-22 256 273)"/>"##,
            r##"<path d="M239 85V341Q239 410 324 397" stroke-width="64"/>"##,
            r##"<path d="M145 188H341" stroke-width="64"/>"##,
            r##"<path d="M469 273A213 72.5 0 0 1 43 273" stroke-width="22" opacity=".6" transform="rotate(-22 256 273)"/>"##,
            r##"</g><circle cx="432" cy="175" r="30" fill="{p}"/></svg>"##,
        ),
        defs = defs,
        s = stroke,
        p = planet,
    )
}

/// The TauOS mark in one color, for where it sits on a fill of its own.
pub fn mark_plain<'a>(color: iced::Color, size: f32) -> Svg<'a, Look> {
    let paint = hex(color);
    let image = mark_svg("", &paint, &paint);
    svg(svg::Handle::from_memory(image.into_bytes()))
        .width(size)
        .height(size)
}

/// The TauOS mark, drawn in the look's own colors.
pub fn mark<'a>(look: &Look, size: f32) -> Svg<'a, Look> {
    let defs = format!(
        concat!(
            r##"<defs><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="85" y1="85" x2="427" y2="427">"##,
            r##"<stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs>"##,
        ),
        hex(look.primary),
        hex(look.tertiary),
    );
    let image = mark_svg(&defs, "url(#g)", &hex(look.tertiary));
    svg(svg::Handle::from_memory(image.into_bytes()))
        .width(size)
        .height(size)
}

/// How many lines `content` takes when it wraps at `width`, set in `font` at `size`. For
/// surfaces whose size has to be known before anything is drawn.
pub fn lines(content: &str, width: f32, size: f32, font: iced::Font) -> usize {
    use iced::advanced::graphics::text::Paragraph;
    use iced::advanced::text::Paragraph as _;
    if content.is_empty() {
        return 0;
    }
    let line = 20.0;
    let paragraph = Paragraph::with_text(iced::advanced::Text {
        content,
        bounds: iced::Size::new(width, f32::INFINITY),
        size: size.into(),
        line_height: LineHeight::Absolute(line.into()),
        font,
        align_x: text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: text::Shaping::Basic,
        wrapping: text::Wrapping::Word,
    });
    ((paragraph.min_height() / line).round() as usize).max(1)
}

/// A row of tabs: icon and word each, the picked one in a pill. `segmented` is the small
/// kind without icons, for a choice inside a page.
pub fn tabs<'a, Message: Clone + 'a, Key: Copy + PartialEq + 'a>(
    entries: &[(Key, &'a str, &'a str)],
    current: Key,
    segmented: bool,
    selected: impl Fn(Key) -> Message,
) -> Container<'a, Message, Look> {
    let (inset, gap, height, side, letters) = if segmented {
        (3.0, 0.0, 28.0, 12.0, size::SMALL)
    } else {
        (4.0, 6.0, 34.0, 16.0, 14.0)
    };
    let entries = entries.iter().map(|(key, name, label)| {
        let mut face = Row::new().spacing(6).align_y(Alignment::Center);
        if !segmented && !name.is_empty() {
            face = face.push(icon(*name).size(icon_size::SMALL));
        }
        face = face.push(text(*label).size(letters));
        button(container(face).center_y(Length::Fill))
            .height(height)
            .padding([0.0, side])
            .style(style::button::tab(*key == current))
            .on_press(selected(*key))
            .into()
    });
    container(Row::with_children(entries).spacing(gap))
        .padding(inset)
        .style(if segmented {
            style::container::chip
        } else {
            style::container::pill
        })
}
