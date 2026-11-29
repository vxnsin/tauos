//! Notifications: what is on the screen, what was, and the rules between the two. Cards
//! come out at the top right; the history is a drawer behind the bar's bell.

use std::time::Instant;

use iced::widget::{Column, Row, button, column, container, mouse_area, row, scrollable, space, stack, text};
use iced::{Alignment, Background, Border, Color, Fill, Padding, Rectangle, Shadow, Size, Vector};
use tau_ui::drawer::{Edge, Shape, Slide, drawer};
use tau_ui::time::Glide;
use tau_ui::widget::{app_tile, icon, lines};
use tau_ui::{Element, Look, control, font, motion, padding, radius, size, style};

use crate::bus::{self, Heard, Tell};

/// How long a notification stays that does not say so itself, in milliseconds.
pub const STAYS: u64 = 5000;
/// How many show at once. One more, and the oldest leaves the screen.
pub const ON_SCREEN: usize = 3;
/// How many the history keeps.
pub const KEPT: usize = 50;

/// How wide a card is, the room around the column of cards, and between two of them.
pub const WIDTH: f32 = 460.0;
const ROOM: f32 = 16.0;
const GAP: f32 = 10.0;
const PICTURE: f32 = 46.0;
/// How wide the history's rows are, and how tall its list may get before it scrolls.
const HISTORY_WIDTH: f32 = 400.0;
const HISTORY_LIST: f32 = 620.0;
/// How far below the hole's top corner the history starts.
pub const OFFSET: f32 = 70.0;

/// A button on a notification: what its sender wants to hear back, and what it says.
#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: u32,
    /// Who sent it, in lowercase.
    pub app: String,
    pub title: String,
    pub body: String,
    /// Always shown, never timed out.
    pub critical: bool,
    /// Milliseconds on the screen; 0 stays.
    pub timeout: u64,
    /// When it came, in seconds since 1970.
    pub at: u64,
    pub buttons: Vec<Button>,
    /// The sender wants to hear of a click on the notification itself.
    pub has_default: bool,
}

/// How long a notification stays: a critical one for good, another as long as it asks,
/// or [`STAYS`].
pub fn timeout(critical: bool, asked: i32) -> u64 {
    if critical {
        0
    } else if asked > 0 {
        asked as u64
    } else {
        STAYS
    }
}

/// Text as it is shown: markup is not drawn, so its tags go and its escapes are undone.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for letter in text.chars() {
        match letter {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(letter),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
        .trim()
        .to_string()
}

/// How long ago, in the fewest letters: now, 5m, 3h.
pub fn age(seconds: u64) -> String {
    match seconds {
        0..60 => "now".to_string(),
        60..3600 => format!("{}m", seconds / 60),
        _ => format!("{}h", seconds / 3600),
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// A notification on the screen, and where it is on its way in and out.
struct Card {
    entry: Entry,
    /// 0 to 1 as it comes in.
    appear: Glide,
    /// 0 to 1 as it leaves, then its height folds away.
    gone: Option<Glide>,
    fold: Option<Glide>,
    /// What is left of its time, and since when that runs. It waits under the pointer.
    left: u64,
    since: Option<Instant>,
    /// Counts the starts of its countdown, so that an overtaken wait does nothing.
    turn: u64,
}

impl Card {
    /// How much of its time is left, 1 to 0.
    fn remaining(&self) -> f32 {
        if self.entry.timeout == 0 {
            return 1.0;
        }
        let run = self.since.map_or(0, |since| since.elapsed().as_millis() as u64);
        (self.left.saturating_sub(run) as f32 / self.entry.timeout as f32).clamp(0.0, 1.0)
    }

    fn leaving(&self) -> bool {
        self.gone.is_some()
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Heard(Heard),
    Over(u32),
    Out(u32),
    /// The card's close button.
    Close(u32),
    /// A button on a card or on a row of the history.
    Act(u32, String),
    /// A card's time may be over, if it is still on that turn.
    Lapsed(u32, u64),
    /// A card has slid away; now its room closes.
    Gone(u32),
    Folded(u32),
    /// Do not disturb, on or off.
    Silent,
    /// Empty the history.
    Clear,
    /// Half a minute went by: the ages are older.
    Tick,
}

/// What whoever holds the notifications does after they were told something.
#[derive(Clone, Debug)]
pub enum Effect {
    /// Send that message back after so many milliseconds.
    After(u64, Message),
    /// Something moves for so many milliseconds.
    Move(u64),
    /// The cards on the screen are others than before: their surface changes.
    Changed,
}

#[derive(Default)]
pub struct Notifications {
    /// On the screen, the newest first.
    cards: Vec<Card>,
    /// Everything that came, the newest first.
    history: Vec<Entry>,
    /// How many came while they were held back, since the history was last looked at.
    pub missed: usize,
    /// Do not disturb: all but the critical go to the history only.
    pub silent: bool,
    hovered: Option<u32>,
    /// The time the ages are told from.
    now: u64,
}

fn body_width(of: f32) -> f32 {
    of - 2.0 * padding::CARD - PICTURE - 12.0
}

/// How tall a card is: its text decides, never less than its picture.
fn card_height(entry: &Entry) -> f32 {
    let body = lines(&entry.body, body_width(WIDTH), size::SMALL, font::ui()).min(3);
    let mut words = 16.0 + 2.0 + 20.0;
    if body > 0 {
        words += 2.0 + body as f32 * 18.0;
    }
    let mut height = words.max(PICTURE);
    if !entry.buttons.is_empty() {
        height += 8.0 + control::BUTTON;
    }
    height + 2.0 * padding::CARD
}

impl Notifications {
    pub fn new() -> Notifications {
        Notifications {
            now: now(),
            ..Notifications::default()
        }
    }

    /// Whether anything is on the screen.
    pub fn any_cards(&self) -> bool {
        !self.cards.is_empty()
    }

    pub fn history(&self) -> &[Entry] {
        &self.history
    }

    fn card(&mut self, id: u32) -> Option<&mut Card> {
        self.cards.iter_mut().find(|card| card.entry.id == id)
    }

    /// Sends a card off the screen. Its entry stays in the history.
    fn leave(&mut self, id: u32) -> Vec<Effect> {
        let Some(card) = self.card(id) else {
            return Vec::new();
        };
        if card.leaving() {
            return Vec::new();
        }
        card.turn += 1;
        card.since = None;
        let mut gone = Glide::at(0.0);
        gone.go(1.0, motion::SMALL, motion::ACCELERATE);
        card.gone = Some(gone);
        vec![
            Effect::Move(motion::SMALL),
            Effect::After(motion::SMALL, Message::Gone(id)),
        ]
    }

    /// Takes a new notification: onto the screen, or only into the history while they
    /// are held back.
    fn take(&mut self, entry: Entry) -> Vec<Effect> {
        let id = entry.id;
        // one that replaces an earlier one takes its place in the history
        self.history.retain(|old| old.id != id);
        self.history.insert(0, entry.clone());
        self.history.truncate(KEPT);
        if self.silent && !entry.critical {
            self.cards.retain(|card| card.entry.id != id);
            self.missed += 1;
            return vec![Effect::Changed];
        }
        let mut effects = vec![Effect::Changed, Effect::Move(motion::DRAWER_IN)];
        let timeout = entry.timeout;
        let turn = match self.card(id) {
            // the same notification with new words: it stays where it is and starts over
            Some(card) if !card.leaving() => {
                card.entry = entry;
                card.left = timeout;
                card.since = (timeout > 0).then(Instant::now);
                card.turn += 1;
                card.turn
            }
            _ => {
                self.cards.retain(|card| card.entry.id != id);
                let mut appear = Glide::at(0.0);
                appear.go(1.0, motion::DRAWER_IN, motion::SPRING);
                self.cards.insert(
                    0,
                    Card {
                        entry,
                        appear,
                        gone: None,
                        fold: None,
                        left: timeout,
                        since: (timeout > 0).then(Instant::now),
                        turn: 0,
                    },
                );
                0
            }
        };
        if timeout > 0 {
            effects.push(Effect::Move(timeout));
            effects.push(Effect::After(timeout, Message::Lapsed(id, turn)));
        }
        // one too many: the oldest that is not leaving anyway goes
        let staying: Vec<u32> = self
            .cards
            .iter()
            .filter(|card| !card.leaving())
            .map(|card| card.entry.id)
            .collect();
        if staying.len() > ON_SCREEN
            && let Some(oldest) = staying.last()
        {
            effects.extend(self.leave(*oldest));
        }
        effects
    }

    pub fn update(&mut self, message: Message) -> Vec<Effect> {
        match message {
            Message::Heard(Heard::Notify(entry)) => self.take(entry),
            Message::Heard(Heard::Close(id)) => {
                bus::tell(Tell::Closed {
                    id,
                    reason: bus::CLOSED_BY_SENDER,
                });
                self.leave(id)
            }
            Message::Over(id) => {
                self.hovered = Some(id);
                // its time waits while the pointer is on it
                if let Some(card) = self.card(id)
                    && let Some(since) = card.since.take()
                {
                    card.left = card.left.saturating_sub(since.elapsed().as_millis() as u64);
                    card.turn += 1;
                }
                Vec::new()
            }
            Message::Out(id) => {
                if self.hovered == Some(id) {
                    self.hovered = None;
                }
                match self.card(id) {
                    Some(card) if card.entry.timeout > 0 && card.since.is_none() && !card.leaving() => {
                        card.since = Some(Instant::now());
                        card.turn += 1;
                        vec![
                            Effect::Move(card.left),
                            Effect::After(card.left, Message::Lapsed(id, card.turn)),
                        ]
                    }
                    _ => Vec::new(),
                }
            }
            Message::Lapsed(id, turn) => {
                let due = self
                    .card(id)
                    .is_some_and(|card| card.turn == turn && card.since.is_some());
                if !due {
                    return Vec::new();
                }
                bus::tell(Tell::Closed {
                    id,
                    reason: bus::EXPIRED,
                });
                self.leave(id)
            }
            Message::Close(id) => {
                bus::tell(Tell::Closed {
                    id,
                    reason: bus::DISMISSED,
                });
                self.leave(id)
            }
            Message::Act(id, action) => {
                // the sender hears of it at once, whatever the card still does
                bus::tell(Tell::Invoked { id, action });
                bus::tell(Tell::Closed {
                    id,
                    reason: bus::DISMISSED,
                });
                self.history.retain(|entry| entry.id != id);
                let mut effects = self.leave(id);
                effects.push(Effect::Changed);
                effects
            }
            Message::Gone(id) => match self.card(id) {
                Some(card) => {
                    let mut fold = Glide::at(0.0);
                    fold.go(1.0, motion::SMALL, motion::DECELERATE);
                    card.fold = Some(fold);
                    vec![
                        Effect::Move(motion::SMALL),
                        Effect::After(motion::SMALL, Message::Folded(id)),
                    ]
                }
                None => Vec::new(),
            },
            Message::Folded(id) => {
                self.cards.retain(|card| card.entry.id != id || !card.leaving());
                if self.hovered == Some(id) {
                    self.hovered = None;
                }
                vec![Effect::Changed]
            }
            Message::Silent => {
                self.silent = !self.silent;
                vec![Effect::Changed]
            }
            Message::Clear => {
                self.history.clear();
                self.missed = 0;
                vec![Effect::Changed]
            }
            Message::Tick => {
                self.now = now();
                Vec::new()
            }
        }
    }

    /// The history was looked at: nothing is missed any more.
    pub fn seen(&mut self) {
        self.missed = 0;
        self.now = now();
    }

    /// How large the surface for the cards has to be.
    pub fn surface(&self) -> Size {
        let cards: f32 = self.cards.iter().map(|card| card_height(&card.entry)).sum();
        let gaps = GAP * self.cards.len().saturating_sub(1) as f32;
        Size::new(WIDTH + 2.0 * ROOM, cards + gaps + 2.0 * ROOM)
    }

    /// Where on that surface the cards are: what is between them lets clicks through.
    pub fn places(&self) -> Vec<Rectangle> {
        let mut y = ROOM;
        self.cards
            .iter()
            .map(|card| {
                let height = card_height(&card.entry);
                let place = Rectangle::new(iced::Point::new(ROOM, y), Size::new(WIDTH, height));
                y += height + GAP;
                place
            })
            .collect()
    }

    fn buttons<'a>(entry: &'a Entry, compact: bool) -> Element<'a, Message> {
        let height = if compact {
            control::BUTTON_COMPACT
        } else {
            control::BUTTON
        };
        let buttons = entry.buttons.iter().enumerate().map(|(index, each)| {
            let label = text(&each.label)
                .size(if compact { 12.0 } else { 14.0 })
                .font(font::strong());
            let pressed = Message::Act(entry.id, each.id.clone());
            let button = button(container(label).center_y(Fill))
                .height(height)
                .padding([0, 14])
                .on_press(pressed);
            // the first is what the sender suggests
            if index == 0 {
                button.style(style::button::filled).into()
            } else {
                button.style(style::button::plain).into()
            }
        });
        Row::with_children(buttons).spacing(8).into()
    }

    fn card_view<'a>(&'a self, card: &'a Card) -> Element<'a, Message> {
        let entry = &card.entry;
        let hovered = self.hovered == Some(entry.id);
        let height = card_height(entry);
        let line = |px: f32| text::LineHeight::Absolute(px.into());
        let mut words = column![
            row![
                text(&entry.app)
                    .size(size::TINY)
                    .line_height(line(16.0))
                    .style(style::text::dim)
                    .width(Fill),
                text(age(self.now.saturating_sub(entry.at)))
                    .size(size::TINY)
                    .line_height(line(16.0))
                    .style(style::text::dim),
            ]
            .spacing(8),
            container(
                text(&entry.title)
                    .size(size::NORMAL)
                    .font(font::semibold())
                    .line_height(line(20.0))
                    .wrapping(text::Wrapping::None)
            )
            .height(20)
            .clip(true),
        ]
        .spacing(2)
        .width(Fill);
        let body = lines(&entry.body, body_width(WIDTH), size::SMALL, font::ui()).min(3);
        if body > 0 {
            words = words.push(
                container(
                    text(&entry.body)
                        .size(size::SMALL)
                        .line_height(line(18.0))
                        .style(style::text::dim),
                )
                .height(body as f32 * 18.0)
                .clip(true),
            );
        }
        let mut inside = column![
            row![app_tile(&entry.app, PICTURE), words]
                .spacing(12)
                .align_y(Alignment::Start)
        ];
        if !entry.buttons.is_empty() {
            inside = inside.push(
                container(Self::buttons(entry, false)).padding(Padding::ZERO.top(8).left(PICTURE + 12.0)),
            );
        }
        let critical = entry.critical;
        let face = container(inside)
            .padding(padding::CARD)
            .width(WIDTH)
            .height(height)
            .style(|look: &Look| container::Style {
                background: Some(Background::Color(look.container)),
                text_color: Some(look.text),
                border: Border {
                    radius: radius::LARGE.into(),
                    ..Border::default()
                },
                shadow: Shadow {
                    color: Color::from_rgba8(0, 0, 0, 0.44),
                    offset: Vector::new(0.0, 10.0),
                    blur_radius: 40.0,
                },
                ..container::Style::default()
            });
        let mut layers = stack![face];
        // what is left of its time, as a line along the bottom that shrinks to the left
        if entry.timeout > 0 {
            let inset = 0.8 * radius::LARGE;
            let length = ((WIDTH - 2.0 * inset) * card.remaining()).max(0.0);
            layers = layers.push(
                container(
                    container(space().width(length).height(3)).style(move |look: &Look| {
                        let color = if critical { look.error } else { look.primary };
                        container::Style {
                            background: Some(Background::Color(Color { a: 0.7, ..color })),
                            border: Border {
                                radius: 1.5.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }
                    }),
                )
                .align_bottom(Fill)
                .padding(Padding::ZERO.left(inset)),
            );
        }
        if hovered {
            layers = layers.push(
                container(
                    button(container(icon("close").size(16)).center(Fill))
                        .padding(0)
                        .width(28)
                        .height(28)
                        .style(style::button::icon(true))
                        .on_press(Message::Close(entry.id)),
                )
                .align_right(Fill)
                .padding(8),
            );
        }
        let face = mouse_area(layers.width(WIDTH).height(height))
            .on_enter(Message::Over(entry.id))
            .on_exit(Message::Out(entry.id));

        // Coming, it slides in from the right; leaving, it slides back and then its room
        // closes. At rest it is drawn as it is, with its whole shadow
        let appear = card.appear.value();
        let gone = card.gone.map_or(0.0, |gone| gone.value());
        let fold = card.fold.map_or(0.0, |fold| fold.value());
        let aside = 70.0 * (1.0 - appear.min(1.0)) + 50.0 * gone - 12.0 * (appear - 1.0).max(0.0);
        let at_rest = card.appear.done() && card.gone.is_none();
        if at_rest {
            return container(face).padding(Padding::ZERO.left(ROOM)).into();
        }
        let shown = Size::new(WIDTH + 2.0 * ROOM, (height * (1.0 - fold)).max(0.0));
        // gone, it is past the edge altogether
        let aside = if gone >= 1.0 {
            WIDTH + 2.0 * ROOM
        } else {
            ROOM + aside
        };
        tau_ui::ride::Ride::new(
            face,
            Size::new(WIDTH, height),
            shown,
            Vector::new(aside.max(0.0), 0.0),
        )
        .into()
    }

    /// The cards, for the surface at the top right of the hole.
    pub fn cards(&self) -> Element<'_, Message> {
        let cards = self.cards.iter().map(|card| self.card_view(card));
        container(Column::with_children(cards).spacing(GAP))
            .padding(Padding::ZERO.top(ROOM).bottom(ROOM))
            .into()
    }

    /// How tall the history's list is: as tall as its rows, up to where it scrolls.
    fn list_height(&self) -> f32 {
        if self.history.is_empty() {
            return 16.0 + 43.0 + 8.0 + 20.0 + 16.0;
        }
        let rows: f32 = self.history.iter().map(row_height).sum();
        (rows + 8.0 * (self.history.len() - 1) as f32).min(HISTORY_LIST)
    }

    /// The drawer the history lives in: out of the right edge, under the bar.
    pub fn shape(&self) -> Shape {
        let height = control::BUTTON_COMPACT + 12.0 + self.list_height();
        Shape::new(
            Edge::Right,
            height + 2.0 * padding::DRAWER,
            HISTORY_WIDTH + 2.0 * padding::DRAWER,
        )
    }

    /// The history, as far out of the edge as `slide` is.
    pub fn history_view(&self, slide: &Slide) -> Element<'_, Message> {
        let silent = self.silent;
        let chip = button(
            row![
                icon(if silent {
                    "notifications_off"
                } else {
                    "notifications"
                })
                .size(16),
                text("silent").size(size::TINY),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .height(control::CHIP_COMPACT)
        .padding([0, 10])
        .style(style::button::pill(silent))
        .on_press(Message::Silent);
        let mut header = row![
            text("Notifications")
                .size(size::MEDIUM)
                .font(font::strong())
                .width(Fill),
            chip,
        ]
        .spacing(8)
        .height(control::BUTTON_COMPACT)
        .align_y(Alignment::Center);
        if !self.history.is_empty() {
            header = header.push(
                button(
                    row![icon("clear_all").size(18), text("clear all").size(size::SMALL)]
                        .spacing(6)
                        .align_y(Alignment::Center),
                )
                .height(control::BUTTON_COMPACT)
                .padding([0, 12])
                .style(style::button::text)
                .on_press(Message::Clear),
            );
        }

        let list: Element<'_, Message> = if self.history.is_empty() {
            container(
                column![
                    icon("notifications_none").size(43).style(style::text::dim),
                    text("Nothing new")
                        .size(size::SMALL)
                        .line_height(text::LineHeight::Absolute(20.0.into()))
                        .style(style::text::dim),
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .center(Fill)
            .into()
        } else {
            let rows = self.history.iter().map(|entry| self.row_view(entry));
            scrollable(Column::with_children(rows).spacing(8))
                .height(Fill)
                .into()
        };
        drawer(self.shape().sliding(slide), column![header, list].spacing(12))
    }

    fn row_view<'a>(&'a self, entry: &'a Entry) -> Element<'a, Message> {
        let line = |px: f32| text::LineHeight::Absolute(px.into());
        let mut words = column![
            row![
                container(
                    text(&entry.title)
                        .size(14)
                        .font(font::strong())
                        .line_height(line(18.0))
                        .wrapping(text::Wrapping::None),
                )
                .width(Fill)
                .height(18)
                .clip(true),
                text(age(self.now.saturating_sub(entry.at)))
                    .size(size::TINY)
                    .line_height(line(18.0))
                    .style(style::text::dim),
            ]
            .spacing(8),
            text(&entry.app)
                .size(size::TINY)
                .line_height(line(16.0))
                .style(style::text::dim),
        ]
        .width(Fill);
        let body = lines(&entry.body, row_body_width(), size::SMALL, font::ui()).min(2);
        if body > 0 {
            words = words.push(
                container(
                    text(&entry.body)
                        .size(size::SMALL)
                        .line_height(line(18.0))
                        .style(style::text::dim),
                )
                .height(body as f32 * 18.0)
                .clip(true),
            );
        }
        if !entry.buttons.is_empty() {
            words = words.push(container(Self::buttons(entry, true)).padding(Padding::ZERO.top(4)));
        }
        container(
            row![app_tile(&entry.app, 36.0), words]
                .spacing(12)
                .align_y(Alignment::Start),
        )
        .padding(12)
        .width(Fill)
        .height(row_height(entry))
        .style(style::container::card)
        .into()
    }
}

fn row_body_width() -> f32 {
    HISTORY_WIDTH - 2.0 * 12.0 - 36.0 - 12.0
}

/// How tall a row of the history is.
fn row_height(entry: &Entry) -> f32 {
    let body = lines(&entry.body, row_body_width(), size::SMALL, font::ui()).min(2);
    let mut words = 18.0 + 16.0 + body as f32 * 18.0;
    if !entry.buttons.is_empty() {
        words += 4.0 + control::BUTTON_COMPACT;
    }
    words.max(36.0) + 2.0 * 12.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u32, title: &str) -> Entry {
        Entry {
            id,
            app: "chat".to_string(),
            title: title.to_string(),
            body: String::new(),
            critical: false,
            timeout: 5000,
            at: 0,
            buttons: Vec::new(),
            has_default: false,
        }
    }

    fn on_screen(all: &Notifications) -> Vec<u32> {
        all.cards
            .iter()
            .filter(|card| !card.leaving())
            .map(|card| card.entry.id)
            .collect()
    }

    #[test]
    fn times_ages_and_markup() {
        assert_eq!(timeout(true, 3000), 0);
        assert_eq!(timeout(false, 3000), 3000);
        assert_eq!(timeout(false, -1), STAYS);
        assert_eq!(timeout(false, 0), STAYS);
        assert_eq!(age(0), "now");
        assert_eq!(age(59), "now");
        assert_eq!(age(60), "1m");
        assert_eq!(age(3599), "59m");
        assert_eq!(age(3 * 3600 + 5), "3h");
        assert_eq!(age(50 * 3600), "50h");
        assert_eq!(plain("<b>Hi</b> &lt;you&gt; &amp; me "), "Hi <you> & me");
        assert_eq!(plain("2 > 1"), "2 > 1");
    }

    #[test]
    fn three_show_and_the_oldest_makes_room() {
        let mut all = Notifications::new();
        for id in 1..=3 {
            all.update(Message::Heard(Heard::Notify(entry(id, "hello"))));
        }
        assert_eq!(on_screen(&all), [3, 2, 1]);
        let effects = all.update(Message::Heard(Heard::Notify(entry(4, "one more"))));
        assert_eq!(on_screen(&all), [4, 3, 2]);
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::After(_, Message::Gone(1))))
        );
        // it is still in the history, which has the newest first
        let ids: Vec<u32> = all.history().iter().map(|entry| entry.id).collect();
        assert_eq!(ids, [4, 3, 2, 1]);
        // gone and folded, it is off the list
        all.update(Message::Gone(1));
        all.update(Message::Folded(1));
        assert_eq!(all.cards.len(), 3);
    }

    #[test]
    fn its_time_waits_under_the_pointer() {
        let mut all = Notifications::new();
        let effects = all.update(Message::Heard(Heard::Notify(entry(1, "hello"))));
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::After(5000, Message::Lapsed(1, 0))))
        );
        all.update(Message::Over(1));
        // the wait that was running is overtaken
        assert!(all.update(Message::Lapsed(1, 0)).is_empty());
        assert_eq!(on_screen(&all), [1]);
        let effects = all.update(Message::Out(1));
        let Some(Effect::After(left, Message::Lapsed(1, turn))) = effects.last().cloned() else {
            panic!("the countdown starts again");
        };
        assert!(left <= 5000);
        assert!(!all.update(Message::Lapsed(1, turn)).is_empty());
        assert!(on_screen(&all).is_empty());
    }

    #[test]
    fn silent_keeps_all_but_the_critical_off_the_screen() {
        let mut all = Notifications::new();
        all.update(Message::Silent);
        all.update(Message::Heard(Heard::Notify(entry(1, "psst"))));
        assert!(on_screen(&all).is_empty());
        assert_eq!((all.missed, all.history().len()), (1, 1));
        let mut loud = entry(2, "fire");
        loud.critical = true;
        loud.timeout = 0;
        let effects = all.update(Message::Heard(Heard::Notify(loud)));
        assert_eq!(on_screen(&all), [2]);
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::After(_, Message::Lapsed(..))))
        );
        all.seen();
        assert_eq!(all.missed, 0);
    }

    #[test]
    fn a_new_one_with_an_old_number_takes_its_place() {
        let mut all = Notifications::new();
        all.update(Message::Heard(Heard::Notify(entry(1, "10 %"))));
        all.update(Message::Heard(Heard::Notify(entry(2, "other"))));
        all.update(Message::Heard(Heard::Notify(entry(1, "20 %"))));
        assert_eq!(on_screen(&all), [2, 1]);
        assert_eq!(all.cards[1].entry.title, "20 %");
        assert_eq!(all.history().len(), 2);
        assert_eq!(all.history()[0].title, "20 %");
    }

    #[test]
    fn a_pressed_button_takes_it_out_of_the_history_too() {
        let mut all = Notifications::new();
        let mut asks = entry(1, "call");
        asks.buttons = vec![Button {
            id: "accept".to_string(),
            label: "accept".to_string(),
        }];
        all.update(Message::Heard(Heard::Notify(asks)));
        all.update(Message::Act(1, "accept".to_string()));
        assert!(on_screen(&all).is_empty());
        assert!(all.history().is_empty());
        all.update(Message::Heard(Heard::Notify(entry(2, "kept"))));
        all.update(Message::Clear);
        assert!(all.history().is_empty());
        assert_eq!(on_screen(&all), [2], "what is on the screen stays there");
    }

    #[test]
    fn the_surface_is_as_tall_as_its_cards() {
        let mut all = Notifications::new();
        all.update(Message::Heard(Heard::Notify(entry(1, "one"))));
        let one = all.surface();
        assert_eq!(one.width, WIDTH + 32.0);
        assert_eq!(one.height, card_height(&entry(1, "one")) + 32.0);
        all.update(Message::Heard(Heard::Notify(entry(2, "two"))));
        assert_eq!(all.surface().height, 2.0 * (one.height - 32.0) + GAP + 32.0);
        let places = all.places();
        assert_eq!(places.len(), 2);
        assert_eq!(places[1].y, 16.0 + places[0].height + GAP);
    }
}
