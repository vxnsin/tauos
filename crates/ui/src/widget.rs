//! The pieces windows are built from. Each returns the iced widget, so a caller can still
//! set a width, an id or what a press does.

use iced::widget::text::LineHeight;
use iced::widget::{
    Button, Column, Container, Row, Svg, Text, TextInput, button, column, container, row, svg, text,
};
use iced::{Alignment, Length};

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
            // the toolkit's switch is twice as wide as tall; 26 gives the 52 of the track
            iced::widget::toggler(on).on_toggle(toggled).size(26),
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

/// The TauOS mark, drawn in the look's own colors.
pub fn mark<'a>(look: &Look, size: f32) -> Svg<'a, Look> {
    let hex = |c: iced::Color| {
        let [r, g, b, _] = c.into_rgba8();
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    let image = format!(
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">"##,
            r##"<defs><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="64" y1="64" x2="448" y2="448">"##,
            r##"<stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient></defs>"##,
            r##"<g fill="none" stroke="url(#g)" stroke-linecap="round">"##,
            r##"<path d="M256 64H344A104 104 0 0 1 448 168V344A104 104 0 0 1 344 448H168A104 104 0 0 1 64 344V168A104 104 0 0 1 168 64Z" stroke-width="30"/>"##,
            r##"<path d="M172 192H340" stroke-width="38"/>"##,
            r##"<path d="M256 192V296C256 326 276 342 310 338" stroke-width="38"/>"##,
            r##"</g></svg>"##,
        ),
        hex(look.primary),
        hex(look.tertiary),
    );
    svg(svg::Handle::from_memory(image.into_bytes()))
        .width(size)
        .height(size)
}
