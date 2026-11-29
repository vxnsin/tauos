//! The dashboard: a drawer under the clock with what is going on. Two tabs so far: the
//! home tab with the weather, what plays, the calendar and the daylight, and the machine's
//! performance.

use chrono::Timelike;
use iced::widget::{Row, button, column, container, row, space, text};
use iced::{Alignment, Background, Border, Color, Fill, Subscription};
use tau_ui::drawer::{Edge, Shape, Slide, drawer};
use tau_ui::widget::{icon, tabs, toggle};
use tau_ui::{Element, Look, font, padding, size, style};

use crate::calendar::{self, Calendar};
use crate::media::{self, Do, Player};
use crate::performance::{self, Performance};
use crate::weather::{self, Report};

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
    /// The weather service answered.
    Report(Report),
    /// The switch on the weather card.
    WeatherSwitch(bool),
}

/// What whoever holds the dashboard does after it was told something.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    None,
    /// What is in it has another height now: so has its drawer.
    Resize,
    Performance(performance::Action),
    /// Turn the weather on or off, for good: it is a setting.
    Weather(bool),
}

pub struct Dashboard {
    pub tab: Tab,
    calendar: Calendar,
    players: Vec<Player>,
    performance: Performance,
    /// Whether the weather is asked for at all, and what was last heard.
    weather_on: bool,
    report: Option<Report>,
    /// The minutes after midnight it is, when that is made up for a picture.
    now: Option<u32>,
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
            weather_on: false,
            report: None,
            now: None,
        }
    }

    /// With the weather on or off, and what is known of it.
    pub fn weather(mut self, on: bool, report: Option<Report>) -> Dashboard {
        self.weather_on = on;
        self.report = report.filter(|_| on);
        self
    }

    /// As if it were so many minutes after midnight.
    pub fn at(mut self, minutes: u32) -> Dashboard {
        self.now = Some(minutes);
        self
    }

    fn minutes(&self) -> u32 {
        self.now.unwrap_or_else(|| {
            let now = chrono::Local::now();
            now.hour() * 60 + now.minute()
        })
    }

    pub fn update(&mut self, message: Message) -> Action {
        let before = self.shape();
        let action = self.told(message);
        // whatever made it taller or shorter, the drawer follows
        if action == Action::None && self.shape() != before {
            return Action::Resize;
        }
        action
    }

    fn told(&mut self, message: Message) -> Action {
        match message {
            Message::Report(report) => {
                if self.weather_on {
                    self.report = Some(report);
                }
            }
            Message::WeatherSwitch(on) => {
                self.weather_on = on;
                if !on {
                    self.report = None;
                }
                return Action::Weather(on);
            }
            Message::Tab(tab) => {
                if tab != self.tab {
                    self.tab = tab;
                    return Action::Resize;
                }
            }
            Message::Calendar(message) => self.calendar.update(message),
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
            Tab::Home => {
                let daylight = if self.report.is_some() {
                    12.0 + DAYLIGHT
                } else {
                    0.0
                };
                let weather = if self.report.is_some() {
                    WEATHER
                } else {
                    WEATHER_BARE
                };
                (self.calendar.height() + daylight).max(MEDIA).max(weather)
            }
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

    /// The weather, or the switch that turns it on.
    fn weather_card(&self) -> Element<'_, Message> {
        let line = |px: f32| text::LineHeight::Absolute(px.into());
        let big = |name: &'static str| {
            container(icon(name).size(64).style(|look: &Look| text::Style {
                color: Some(look.tertiary),
            }))
            .padding(iced::Padding::ZERO.top(4))
        };
        let small = |words: String, lines: f32| {
            container(
                text(words)
                    .size(size::SMALL)
                    .line_height(line(18.0))
                    .style(style::text::dim),
            )
            .height(lines * 18.0)
            .clip(true)
        };
        let place = |words: String| {
            cut(
                text(words)
                    .size(size::SMALL)
                    .line_height(line(16.0))
                    .style(style::text::dim)
                    .wrapping(text::Wrapping::None),
                16.0,
            )
        };
        let degrees = |words: String| {
            text(words)
                .size(size::DISPLAY)
                .font(font::strong())
                .line_height(line(52.0))
        };
        let mut card = match (&self.report, self.weather_on) {
            (Some(report), _) => {
                let chips = report.hours.iter().map(|hour| {
                    container(
                        column![
                            text(format!("{:02}", hour.hour))
                                .size(size::TINY)
                                .line_height(line(16.0))
                                .style(style::text::dim),
                            icon(hour.icon).size(20).style(|look: &Look| text::Style {
                                color: Some(look.secondary),
                            }),
                            text(format!("{}°", hour.temperature))
                                .size(size::TINY)
                                .line_height(line(16.0)),
                        ]
                        .spacing(4)
                        .align_x(Alignment::Center),
                    )
                    .padding([8, 0])
                    .center_x(Fill)
                    .style(|look: &Look| container::Style {
                        background: Some(Background::Color(look.high)),
                        border: Border {
                            radius: 14.0.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    })
                    .into()
                });
                column![
                    place(report.location.clone()),
                    big(report.icon),
                    degrees(format!("{}°", report.temperature)),
                    small(
                        format!("{} · {}° to {}°", report.description, report.low, report.high),
                        2.0
                    ),
                    container(Row::with_children(chips).spacing(4)).padding(iced::Padding::ZERO.top(12)),
                ]
            }
            (None, true) => column![
                place("Weather".to_string()),
                big("cloud_sync"),
                degrees("–".to_string()),
                small("wttr.in has not answered yet".to_string(), 2.0),
            ],
            (None, false) => column![
                place("Weather".to_string()),
                big("cloud_off"),
                small(
                    "Off. Turned on, it asks wttr.in, which then sees the address this computer has on the internet.".to_string(),
                    6.0
                ),
            ],
        }
        .spacing(4);
        // the switch stays at the bottom, whatever is above it
        card = card.push(space().height(Fill)).push(
            row![
                text("from wttr.in")
                    .size(size::TINY)
                    .style(style::text::dim)
                    .width(Fill),
                toggle(self.weather_on, Some(Box::new(Message::WeatherSwitch))),
            ]
            .align_y(Alignment::Center),
        );
        container(card)
            .padding(16)
            .width(220)
            .height(Fill)
            .style(style::container::card)
            .into()
    }

    /// How much of the day's light is left, or how long until it comes.
    fn daylight_card(&self, report: &Report) -> Element<'_, Message> {
        let now = self.minutes();
        let (rise, set) = (report.sunrise, report.sunset);
        let day = now >= rise && now < set;
        let (title, says) = if day {
            (
                format!("Sunset at {}", weather::clock(set)),
                format!("{} of daylight left", weather::span(set - now)),
            )
        } else if now < rise {
            (
                format!("Sunrise at {}", weather::clock(rise)),
                format!("in {}", weather::span(rise - now)),
            )
        } else {
            (
                format!("Sunrise at {}", weather::clock(rise)),
                format!("dark since {}", weather::clock(set)),
            )
        };
        // how far the day is through its light: nothing before dawn, all of it after dark
        let through = if now < rise {
            0.0
        } else if now >= set || set <= rise {
            1.0
        } else {
            (now - rise) as f32 / (set - rise) as f32
        };
        let tile = container(icon(if day { "wb_twilight" } else { "bedtime" }).size(20))
            .center(40)
            .style(move |look: &Look| container::Style {
                background: Some(Background::Color(if day {
                    look.secondary_container
                } else {
                    look.high
                })),
                border: Border {
                    radius: 14.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            });
        let bar = |portion: u16, lit: bool| {
            container(space())
                .width(iced::Length::FillPortion(portion.max(1)))
                .height(4)
                .style(move |look: &Look| container::Style {
                    background: Some(Background::Color(match (lit, day) {
                        (false, _) => look.high,
                        (true, true) => look.primary,
                        (true, false) => look.dim,
                    })),
                    border: Border {
                        radius: 2.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
        };
        let lit = (through * 1000.0).round() as u16;
        let mut track = Row::new();
        if lit > 0 {
            track = track.push(bar(lit, true));
        }
        if lit < 1000 {
            track = track.push(bar(1000 - lit, false));
        }
        let faint = |look: &Look| text::Style {
            color: Some(Color { a: 0.7, ..look.dim }),
        };
        container(
            column![
                row![
                    tile,
                    column![
                        cut(
                            text(title).font(font::semibold()).wrapping(text::Wrapping::None),
                            20.0
                        ),
                        cut(
                            text(says)
                                .size(size::SMALL)
                                .style(style::text::dim)
                                .wrapping(text::Wrapping::None),
                            18.0
                        ),
                    ]
                    .width(Fill),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
                track,
                row![
                    text(weather::clock(rise))
                        .size(size::SMALL)
                        .style(style::text::dim),
                    container(
                        text(format!("{} of light", weather::span(set.saturating_sub(rise))))
                            .size(size::SMALL)
                            .style(faint)
                    )
                    .center_x(Fill),
                    text(weather::clock(set))
                        .size(size::SMALL)
                        .style(style::text::dim),
                ]
                .height(18)
                .align_y(Alignment::Center),
            ]
            .spacing(8),
        )
        .padding(16)
        .width(calendar::WIDTH)
        .height(DAYLIGHT)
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
            Tab::Home => row![
                self.weather_card(),
                self.media_card(),
                column![self.calendar.view().map(Message::Calendar)]
                    .push(self.report.as_ref().map(|report| self.daylight_card(report)))
                    .spacing(12),
            ]
            .spacing(12)
            .height(self.pane_height())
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
/// How tall the weather card has to be: with the weather on it, and without.
const WEATHER: f32 = 2.0 * 16.0 + 16.0 + 72.0 + 56.0 + 40.0 + 12.0 + 76.0 + 16.0 + 32.0;
const WEATHER_BARE: f32 = 2.0 * 16.0 + 16.0 + 72.0 + 112.0 + 16.0 + 32.0;
/// How tall the card with the day's light is.
const DAYLIGHT: f32 = 2.0 * 16.0 + 40.0 + 8.0 + 4.0 + 8.0 + 18.0;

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
        // the weather card is the tallest thing on the home tab while it only has its switch
        dashboard.update(Message::Tab(Tab::Home));
        let paged = dashboard.update(Message::Calendar(calendar::Message::Page(3)));
        assert_eq!(paged, Action::None);
        assert_eq!(dashboard.shape(), home);
    }

    #[test]
    fn the_weather_is_only_there_while_it_is_on() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let report = Report {
            location: "Berlin".to_string(),
            temperature: 0,
            high: 0,
            low: -4,
            description: "Overcast".to_string(),
            icon: "cloud",
            sunrise: 472,
            sunset: 958,
            hours: Vec::new(),
        };
        let mut dashboard = Dashboard::with(Calendar::on(today), Vec::new(), Performance::default());
        let off = dashboard.shape();
        // an answer that still comes in after it was turned off is not shown
        assert_eq!(dashboard.update(Message::Report(report.clone())), Action::None);
        assert!(dashboard.report.is_none());
        assert_eq!(
            dashboard.update(Message::WeatherSwitch(true)),
            Action::Weather(true)
        );
        // with the weather comes the card for the daylight, and the drawer grows
        assert_eq!(dashboard.update(Message::Report(report)), Action::Resize);
        assert!(dashboard.shape().across > off.across);
        // then a month with fewer weeks makes it shorter again
        let tall = dashboard.shape();
        let paged = dashboard.update(Message::Calendar(calendar::Message::Page(3)));
        assert_eq!(paged, Action::Resize);
        assert!(dashboard.shape().across < tall.across);
        assert_eq!(
            dashboard.update(Message::WeatherSwitch(false)),
            Action::Weather(false)
        );
        assert!(dashboard.report.is_none());
        assert_eq!(dashboard.shape(), off);
    }
}
