//! Every widget once, in each form and theme. F switches the form, T the theme.
//!     cargo run -p tau-ui --example gallery

use iced::widget::{column, container, progress_bar, row, text};
use iced::{Element, Length, Subscription, keyboard};
use tau_theme::Theme;
use tau_ui::widget::{action, card, choice, field, heading, hint, switch, tabs, tag, title};
use tau_ui::{Form, Look, padding, space, style};

const THEMES: [(&str, &str); 3] = [
    ("nebula", include_str!("../../../themes/nebula.json")),
    ("lagoon", include_str!("../../../themes/lagoon.json")),
    ("mono", include_str!("../../../themes/mono.json")),
];

struct Gallery {
    flat: bool,
    theme: usize,
    picked: usize,
    on: bool,
    tab: u8,
    typed: String,
}

#[derive(Clone, Debug)]
enum Message {
    Form,
    Theme,
    Pick(usize),
    Switch(bool),
    Tab(u8),
    Type(String),
}

impl Gallery {
    /// GALLERY=flat,1 starts flat with the second theme.
    fn new() -> Gallery {
        let start = std::env::var("GALLERY").unwrap_or_default();
        Gallery {
            flat: start.contains("flat"),
            theme: start.chars().filter_map(|c| c.to_digit(10)).next().unwrap_or(0) as usize % THEMES.len(),
            picked: 0,
            on: start.contains("on"),
            tab: 0,
            typed: String::new(),
        }
    }

    fn look(&self) -> Look {
        let (id, json) = THEMES[self.theme];
        let look = Look::of(&Theme::from_json(id, json).expect("theme"));
        look.with_form(if self.flat { Form::Flat } else { Form::Soft })
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Form => self.flat = !self.flat,
            Message::Theme => self.theme = (self.theme + 1) % THEMES.len(),
            Message::Pick(i) => self.picked = i,
            Message::Switch(on) => self.on = on,
            Message::Tab(t) => self.tab = t,
            Message::Type(s) => self.typed = s,
        }
    }

    fn view(&self) -> Element<'_, Message, Look> {
        let pick = |i: usize, name: &'static str, about: &'static str| {
            choice(
                self.picked == i,
                column![
                    row![text(name).size(15)]
                        .push((i == 0).then(|| tag("Recommended")))
                        .spacing(8),
                    hint(about)
                ]
                .spacing(4),
            )
            .on_press(Message::Pick(i))
        };
        let side = container(
            column![
                heading("TauOS"),
                container(text("1")).center(28).style(style::container::mark_done),
                container(text("2"))
                    .center(28)
                    .style(style::container::mark_current),
                container(text("3")).center(28).style(style::container::mark),
            ]
            .spacing(space::LARGE),
        )
        .padding(padding::DRAWER)
        .width(180)
        .height(Length::Fill)
        .style(style::container::page);
        let body = container(
            column![
                title("Where to install"),
                hint("F switches the form, T the theme."),
                tabs(
                    &[(0u8, "", "Simple"), (1, "", "Custom")],
                    self.tab,
                    true,
                    Message::Tab
                ),
                row![
                    pick(0, "Steam", "Your games, with gamescope and MangoHud."),
                    pick(1, "Heroic", "Games from Epic, GOG and Amazon.")
                ]
                .spacing(space::LARGE),
                field("Search programs", &self.typed).on_input(Message::Type),
                switch(
                    "Encrypt the disk",
                    None,
                    "Asked at every start.",
                    self.on,
                    Message::Switch
                ),
                card(
                    column![
                        heading("A card"),
                        hint("Things that belong together."),
                        progress_bar(0.0..=1.0, 0.4)
                    ]
                    .spacing(space::NORMAL)
                ),
                row![
                    action("Back").style(style::button::text).on_press(Message::Form),
                    action("Theme").on_press(Message::Theme),
                    action("Form").style(style::button::tonal).on_press(Message::Form),
                    action("Next")
                        .style(style::button::filled)
                        .on_press(Message::Form),
                    action("Erase")
                        .style(style::button::danger)
                        .on_press(Message::Form),
                ]
                .spacing(space::LARGE),
            ]
            .spacing(space::HUGE),
        )
        .padding(40)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(style::container::hole);
        container(row![side, body].spacing(space::NORMAL))
            .padding(space::MEDIUM)
            .style(style::container::page)
            .into()
    }

    fn keys(&self) -> Subscription<Message> {
        keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed {
                key: keyboard::Key::Character(c),
                ..
            } if c.as_str() == "f" => Some(Message::Form),
            keyboard::Event::KeyPressed {
                key: keyboard::Key::Character(c),
                ..
            } if c.as_str() == "t" => Some(Message::Theme),
            _ => None,
        })
    }
}

fn main() -> iced::Result {
    iced::application(Gallery::new, Gallery::update, Gallery::view)
        .theme(Gallery::look)
        .subscription(Gallery::keys)
        .window_size((1100.0, 760.0))
        .run()
}
