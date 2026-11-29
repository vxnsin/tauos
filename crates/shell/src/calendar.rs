//! The calendar card of the dashboard: one month in whole weeks, Monday first.

use chrono::{Datelike, Duration, Local, NaiveDate};
use iced::mouse::ScrollDelta;
use iced::widget::{Column, Row, button, column, container, mouse_area, text};
use iced::{Background, Border, Color, Fill};
use tau_ui::{Element, Look, font, radius, size, style};

/// How wide the card is.
pub const WIDTH: f32 = 250.0;

pub struct Calendar {
    today: NaiveDate,
    /// The first day of the month that shows.
    month: NaiveDate,
}

#[derive(Clone, Debug)]
pub enum Message {
    /// So many months on, or back.
    Page(i32),
    /// Back to the month of today.
    Today,
}

/// The first day of the month `by` months after the one `first` begins.
fn paged(first: NaiveDate, by: i32) -> NaiveDate {
    let months = first.year() * 12 + first.month0() as i32 + by;
    NaiveDate::from_ymd_opt(months.div_euclid(12), months.rem_euclid(12) as u32 + 1, 1).unwrap_or(first)
}

/// The weeks a month touches, each from its Monday.
pub fn weeks(first: NaiveDate) -> Vec<[NaiveDate; 7]> {
    let mut monday = first - Duration::days(i64::from(first.weekday().num_days_from_monday()));
    let next = paged(first, 1);
    let mut weeks = Vec::new();
    while monday < next {
        weeks.push(std::array::from_fn(|day| monday + Duration::days(day as i64)));
        monday += Duration::days(7);
    }
    weeks
}

impl Calendar {
    pub fn new() -> Calendar {
        Calendar::on(Local::now().date_naive())
    }

    /// As if today were that day.
    pub fn on(today: NaiveDate) -> Calendar {
        Calendar {
            today,
            month: today.with_day(1).unwrap_or(today),
        }
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::Page(by) => self.month = paged(self.month, by),
            Message::Today => {
                // a new day may have begun since the card was made
                self.today = Local::now().date_naive().max(self.today);
                self.month = self.today.with_day(1).unwrap_or(self.today);
            }
        }
    }

    /// How tall the card is with the month that shows.
    pub fn height(&self) -> f32 {
        let weeks = weeks(self.month).len() as f32;
        2.0 * 16.0 + 20.0 + 6.0 + 16.0 + 6.0 + weeks * 24.0 + (weeks - 1.0) * 3.0
    }

    pub fn view(&self) -> Element<'_, Message> {
        let line = |px: f32| text::LineHeight::Absolute(px.into());
        let this_month = self.month == self.today.with_day(1).unwrap_or(self.today);
        let header = button(
            text(self.month.format("%B %Y").to_string())
                .size(size::SMALL)
                .line_height(line(20.0))
                .style(if this_month {
                    style::text::dim
                } else {
                    style::text::primary
                }),
        )
        .padding(0)
        .style(|look: &Look, _| button::Style {
            text_color: look.text,
            ..button::Style::default()
        })
        .on_press(Message::Today);
        let heads = Row::with_children(["M", "T", "W", "T", "F", "S", "S"].map(|day| {
            container(
                text(day)
                    .size(size::TINY)
                    .font(font::semibold())
                    .line_height(line(16.0))
                    .style(|look: &Look| text::Style {
                        color: Some(look.secondary),
                    }),
            )
            .center_x(Fill)
            .into()
        }))
        .spacing(3);
        let weeks = weeks(self.month).into_iter().map(|week| {
            Row::with_children(week.map(|day| {
                let today = day == self.today;
                let other_month = day.month() != self.month.month();
                let number = text(day.day().to_string()).size(size::TINY).font(if today {
                    font::semibold()
                } else {
                    font::ui()
                });
                container(number)
                    .center_x(Fill)
                    .center_y(24)
                    .style(move |look: &Look| container::Style {
                        background: today.then_some(Background::Color(look.primary)),
                        text_color: Some(if today {
                            look.on_primary
                        } else {
                            Color {
                                a: if other_month { 0.35 } else { 1.0 },
                                ..look.dim
                            }
                        }),
                        border: Border {
                            radius: radius::FULL.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    })
                    .into()
            }))
            .spacing(3)
            .into()
        });
        let card = container(column![header, heads, Column::with_children(weeks).spacing(3)].spacing(6))
            .padding(16)
            .width(WIDTH)
            .style(style::container::card);
        // the wheel pages the months: up is earlier
        mouse_area(card)
            .on_scroll(|delta| {
                let up = match delta {
                    ScrollDelta::Lines { y, .. } | ScrollDelta::Pixels { y, .. } => y > 0.0,
                };
                Message::Page(if up { -1 } else { 1 })
            })
            .into()
    }
}

impl Default for Calendar {
    fn default() -> Calendar {
        Calendar::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn a_month_shows_in_whole_weeks_from_monday() {
        // November 2026 begins on a Sunday and ends on a Monday
        let november = weeks(day(2026, 11, 1));
        assert_eq!(november.len(), 6);
        assert_eq!(november[0][0], day(2026, 10, 26));
        assert_eq!(november[0][6], day(2026, 11, 1));
        assert_eq!(november[5][0], day(2026, 11, 30));
        assert_eq!(november[5][6], day(2026, 12, 6));
        // February 2027 begins on a Monday and has exactly four weeks
        let february = weeks(day(2027, 2, 1));
        assert_eq!(february.len(), 4);
        assert_eq!(february[3][6], day(2027, 2, 28));
    }

    #[test]
    fn paging_crosses_the_year_and_comes_back() {
        let mut calendar = Calendar::on(day(2026, 11, 29));
        calendar.update(Message::Page(1));
        calendar.update(Message::Page(1));
        assert_eq!(calendar.month, day(2027, 1, 1));
        calendar.update(Message::Page(-14));
        assert_eq!(calendar.month, day(2025, 11, 1));
        assert_eq!(paged(day(2026, 1, 1), -1), day(2025, 12, 1));
        let tall = Calendar::on(day(2026, 11, 29)).height();
        let short = Calendar::on(day(2027, 2, 10)).height();
        assert_eq!(tall - short, 2.0 * 27.0);
    }
}
