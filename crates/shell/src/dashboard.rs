//! The dashboard: a drawer under the clock with what is going on. Two tabs so far: the
//! home tab with what plays and the calendar, and the machine's performance.

use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Background, Border, Fill, Subscription};
use tau_ui::drawer::{Edge, Shape, Slide, drawer};
use tau_ui::widget::{icon, tabs};
use tau_ui::{Element, Look, font, padding, size, style};

use crate::calendar::{self, Calendar};
use crate::media::{self, Do, Player};
use crate::performance::{self, Performance};

/// How wide what is in the drawer is.
const WIDTH: f32 = 864.0;
const TABS: f32 = 42.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Home,
    Performance,
}

#[derive(Clone, Debug)]
pub enum Message {
    Tab(Tab),
    Calendar(calendar::Message),
    /// The media players are others, or play something else.
    Players(Vec<Player>),
    Media(Do),
    Performance(performance::Message),
}

/// What whoever holds the dashboard does after it was told something.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    None,
    /// What is in it has another height now: so has its drawer.
    Resize,
    Performance(performance::Action),
}

pub struct Dashboard {
    pub tab: Tab,
    calendar: Calendar,
    players: Vec<Player>,
    performance: Performance,
}

impl Dashboard {
    pub fn new() -> Dashboard {
        Dashboard::with(Calendar::new(), Vec::new(), Performance::default())
    }

    pub fn with(calendar: Calendar, players: Vec<Player>, performance: Performance) -> Dashboard {
        Dashboard {
            tab: Tab::Home,
            calendar,
            players,
            performance,
        }
    }

    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::Tab(tab) => {
                if tab != self.tab {
                    self.tab = tab;
                    return Action::Resize;
                }
            }
            Message::Calendar(message) => {
                let before = self.calendar.height();
                self.calendar.update(message);
                if self.calendar.height() != before {
                    return Action::Resize;
                }
            }
            Message::Players(players) => self.players = players,
            Message::Media(what) => {
                if let Some(player) = media::pick(&self.players) {
                    media::tell(&player.bus, what);
                }
            }
            Message::Performance(message) => return Action::Performance(self.performance.update(message)),
        }
        Action::None
    }

    /// What it listens to while it is out: only what the tab that shows needs.
    pub fn subscription(&self) -> Subscription<Message> {
        match self.tab {
            Tab::Home => Subscription::run(media::watch).map(Message::Players),
            Tab::Performance => Subscription::run(performance::samples)
                .map(|sample| Message::Performance(performance::Message::Sample(sample))),
        }
    }

    fn pane_height(&self) -> f32 {
        match self.tab {
            Tab::Home => self.calendar.height().max(MEDIA),
            Tab::Performance => performance::HEIGHT,
        }
    }

    /// The drawer it lives in: out of the top edge, under the clock.
    pub fn shape(&self) -> Shape {
        Shape::new(
            Edge::Top,
            WIDTH + 2.0 * padding::DRAWER,
            TABS + 14.0 + self.pane_height() + 2.0 * padding::DRAWER,
        )
    }

    /// What plays, with the buttons for it.
    fn media_card(&self) -> Element<'_, Message> {
        let player = media::pick(&self.players);
        let cover = container(
            icon(if player.is_some() {
                "music_note"
            } else {
                "music_off"
            })
            .size(24)
            .style(style::text::dim),
        )
        .center(80)
        .style(|look: &Look| container::Style {
            background: Some(Background::Color(look.high)),
            border: Border {
                radius: 20.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        });
        let (title, artist) = match player {
            Some(player) if !player.title.is_empty() => (player.title.as_str(), player.artist.as_str()),
            Some(player) => (player.name.as_str(), player.artist.as_str()),
            None => ("Nothing plays", "Music and videos show up here"),
        };
        let mut words = column![
            cut(
                text(title)
                    .size(16)
                    .font(font::strong())
                    .wrapping(text::Wrapping::None),
                22.0
            ),
            cut(
                text(artist)
                    .size(size::SMALL)
                    .style(style::text::dim)
                    .wrapping(text::Wrapping::None),
                18.0
            ),
        ]
        .width(Fill);
        if let Some(player) = player {
            let playing = player.playing;
            let side = |name: &'static str, what: Do| {
                button(container(icon(name)).center(Fill))
                    .padding(0)
                    .width(40)
                    .height(40)
                    .style(style::button::plain)
                    .on_press(Message::Media(what))
            };
            // the middle one is round while it waits and squarer while it plays
            let middle = button(container(icon(if playing { "pause" } else { "play_arrow" })).center(Fill))
                .padding(0)
                .width(40)
                .height(40)
                .style(move |look: &Look, status| {
                    let mut filled = style::button::filled(look, status);
                    filled.border.radius = if playing { 14.0 } else { 20.0 }.into();
                    filled
                })
                .on_press(Message::Media(Do::PlayPause));
            words = words.push(
                container(
                    row![
                        side("skip_previous", Do::Previous),
                        middle,
                        side("skip_next", Do::Next)
                    ]
                    .spacing(6),
                )
                .padding(iced::Padding::ZERO.top(8)),
            );
        }
        container(row![cover, words].spacing(14).align_y(Alignment::Center))
            .padding(16)
            .width(Fill)
            .height(MEDIA)
            .style(style::container::card)
            .into()
    }

    /// The dashboard, as far out of the bar as `slide` is.
    pub fn view(&self, slide: &Slide) -> Element<'_, Message> {
        let entries = [
            (Tab::Home, "dashboard", "Dashboard"),
            (Tab::Performance, "monitoring", "Performance"),
        ];
        let pane: Element<'_, Message> = match self.tab {
            Tab::Home => row![self.media_card(), self.calendar.view().map(Message::Calendar)]
                .spacing(12)
                .align_y(Alignment::Start)
                .into(),
            Tab::Performance => self.performance.view().map(Message::Performance),
        };
        drawer(
            self.shape().sliding(slide),
            column![
                container(tabs(&entries, self.tab, false, Message::Tab)).center_x(Fill),
                pane
            ]
            .spacing(14),
        )
    }
}

impl Default for Dashboard {
    fn default() -> Dashboard {
        Dashboard::new()
    }
}

/// How tall the card with what plays is.
const MEDIA: f32 = 132.0;

/// One line of text that is cut off where its room ends.
fn cut<'a>(words: iced::widget::Text<'a, Look>, height: f32) -> iced::widget::Container<'a, Message, Look> {
    container(words).height(height).clip(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn the_drawer_is_as_tall_as_the_tab_that_shows() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let mut dashboard = Dashboard::with(Calendar::on(today), Vec::new(), Performance::default());
        let home = dashboard.shape();
        assert_eq!(home.along, 900.0);
        assert_eq!(dashboard.update(Message::Tab(Tab::Home)), Action::None);
        assert_eq!(dashboard.update(Message::Tab(Tab::Performance)), Action::Resize);
        assert!(dashboard.shape().across > home.across);
        // a month with fewer weeks makes the home tab shorter
        dashboard.update(Message::Tab(Tab::Home));
        let paged = dashboard.update(Message::Calendar(calendar::Message::Page(3)));
        assert_eq!(paged, Action::Resize);
        assert!(dashboard.shape().across < home.across);
    }
}
