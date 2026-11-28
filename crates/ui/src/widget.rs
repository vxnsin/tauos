//! The pieces windows are built from. Each returns the iced widget, so a caller can still
//! set a width, an id or what a press does.

use iced::widget::text::LineHeight;
use iced::widget::{
    Button, Column, Container, Svg, Text, TextInput, button, column, container, row, svg, text,
};
use iced::{Alignment, Length};

use crate::{Element, Look, font, space, style};

/// One glyph from [`crate::icon`].
pub fn icon<'a>(glyph: char) -> Text<'a, Look> {
    text(glyph)
        .font(font::icons())
        .size(22)
        .line_height(LineHeight::Relative(1.0))
}

/// What a page is about. One per page.
pub fn title<'a>(content: impl text::IntoFragment<'a>) -> Text<'a, Look> {
    text(content).font(font::strong()).size(30)
}

/// Names a group of things on a page.
pub fn heading<'a>(content: impl text::IntoFragment<'a>) -> Text<'a, Look> {
    text(content).font(font::strong()).size(16)
}

/// Explains, in the dim color.
pub fn hint<'a>(content: impl text::IntoFragment<'a>) -> Text<'a, Look> {
    text(content).size(14).style(style::text::dim)
}

/// A line to type in.
pub fn field<'a, Message: Clone + 'a>(placeholder: &str, value: &str) -> TextInput<'a, Message, Look> {
    iced::widget::text_input(placeholder, value)
        .padding([12, 14])
        .size(15)
}

/// A name above something, usually a field.
pub fn labeled<'a, Message: 'a>(
    label: &'a str,
    content: impl Into<Element<'a, Message>>,
) -> Column<'a, Message, Look> {
    column![text(label).size(13).style(style::text::dim), content.into()].spacing(space::S - 2.0)
}

/// A button with words on it. Tonal unless a style says otherwise.
pub fn action<'a, Message: 'a>(label: impl text::IntoFragment<'a>) -> Button<'a, Message, Look> {
    button(text(label).font(font::strong()).size(15)).padding([11, 22])
}

/// One of several to pick from, as a card that shows whether it is the chosen one.
pub fn choice<'a, Message: 'a>(
    selected: bool,
    content: impl Into<Element<'a, Message>>,
) -> Button<'a, Message, Look> {
    button(content)
        .padding([14, 16])
        .width(Length::Fill)
        .style(style::button::choice(selected))
}

/// A word on a choice that says something about it, like "Recommended".
pub fn tag<'a, Message: 'a>(word: impl text::IntoFragment<'a>) -> Container<'a, Message, Look> {
    container(text(word).font(font::strong()).size(11))
        .padding([3, 9])
        .style(style::container::tag)
}

/// A setting that is on or off: what it is, what it means, and the switch. `word` goes
/// next to the title as a [`tag`].
pub fn switch<'a, Message: 'a>(
    title: &'a str,
    word: Option<&'a str>,
    explanation: &'a str,
    on: bool,
    toggled: impl Fn(bool) -> Message + 'a,
) -> Container<'a, Message, Look> {
    let heading = row![text(title).size(15)]
        .push(word.map(tag))
        .spacing(space::S)
        .align_y(Alignment::Center);
    card(
        row![
            column![heading, hint(explanation)].spacing(3).width(Length::Fill),
            iced::widget::toggler(on).on_toggle(toggled).size(26),
        ]
        .spacing(space::M)
        .align_y(Alignment::Center),
    )
}

/// A group of things that belong together.
pub fn card<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Container<'a, Message, Look> {
    container(content)
        .padding([14, 16])
        .width(Length::Fill)
        .style(style::container::card)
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
