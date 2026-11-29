//! The launcher's wallpaper mode: a large preview of the picked one, and beside it
//! everything there is to pick from.

use std::collections::HashMap;
use std::path::PathBuf;

use iced::widget::image::Handle;
use iced::widget::{Column, Row, button, column, container, image, row, scrollable, space, stack, text};
use iced::{Alignment, Background, Border, Color, ContentFit, Fill, Padding, gradient};
use tau_ui::widget::{icon, tabs};
use tau_ui::{Element, Look, SCRIM, control, font, size, style};

use super::Message;
use crate::wallpaper::{Item, Scaling, Source, State};

/// How wide the launcher is in this mode, and how tall what is under its field.
pub const WIDTH: f32 = 1144.0;
pub const HEIGHT: f32 = PREVIEW.1 + 12.0 + control::BUTTON;
const PREVIEW: (f32, f32) = (520.0, 320.0);
const COLUMNS: usize = 3;
const CELL: f32 = 106.0;

pub struct Wall {
    items: Vec<Item>,
    /// Small versions of the pictures, as they are read.
    thumbs: HashMap<PathBuf, Handle>,
    /// The picked one's place in `items`.
    picked: usize,
    /// What is behind the windows now.
    pub in_use: State,
    /// Only what is in the person's own folder shows.
    only_folder: bool,
    /// A word typed after `wall`: only titles with it show.
    word: String,
}

impl Wall {
    /// With what is there to pick; the one in use is picked.
    pub fn with(items: Vec<Item>, in_use: State) -> Wall {
        let picked = items
            .iter()
            .position(|item| item.source == in_use.source)
            .unwrap_or(0);
        Wall {
            items,
            thumbs: HashMap::new(),
            picked,
            in_use,
            only_folder: false,
            word: String::new(),
        }
    }

    /// The pictures small versions are wanted of.
    pub fn pictures(&self) -> Vec<PathBuf> {
        self.items
            .iter()
            .filter_map(|item| match &item.source {
                Source::File(path) => Some(path.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn thumb(&mut self, path: PathBuf, small: Handle) {
        self.thumbs.insert(path, small);
    }

    /// The places in `items` of what shows.
    fn shown(&self) -> Vec<usize> {
        let word = self.word.to_lowercase();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| !self.only_folder || matches!(item.source, Source::File(_)))
            .filter(|(_, item)| word.is_empty() || item.title.to_lowercase().contains(&word))
            .map(|(place, _)| place)
            .collect()
    }

    /// Keeps the picked one among what shows.
    fn settle(&mut self) {
        let shown = self.shown();
        if !shown.contains(&self.picked) {
            self.picked = shown.first().copied().unwrap_or(0);
        }
    }

    pub fn word(&mut self, word: &str) {
        self.word = word.to_string();
        self.settle();
    }

    pub fn only_folder(&mut self, only: bool) {
        self.only_folder = only;
        self.settle();
    }

    /// Moves the pick by so many places among what shows, stopping at the ends.
    pub fn step(&mut self, by: i32) {
        let shown = self.shown();
        let Some(at) = shown.iter().position(|place| *place == self.picked) else {
            return;
        };
        let to = (at as i32 + by).clamp(0, shown.len() as i32 - 1) as usize;
        self.picked = shown[to];
    }

    pub fn pick(&mut self, place: usize) {
        if place < self.items.len() {
            self.picked = place;
        }
    }

    /// The picked one, if anything shows.
    pub fn picked(&self) -> Option<&Item> {
        self.shown()
            .contains(&self.picked)
            .then(|| &self.items[self.picked])
    }

    /// One wallpaper as a picture of `width` by `height` with corners of `radius`: its
    /// small version, or for what the desktop draws itself a stand-in in its colors.
    fn picture<'a>(&'a self, item: &'a Item, width: f32, height: f32, radius: f32) -> Element<'a, Message> {
        let drawn = |glow: bool| {
            container(space())
                .width(width)
                .height(height)
                .style(move |look: &Look| container::Style {
                    background: Some(if glow {
                        Background::Gradient(
                            gradient::Linear::new(2.4)
                                .add_stop(0.0, look.primary_container)
                                .add_stop(0.55, look.page)
                                .add_stop(1.0, tau_ui::mix(look.page, look.tertiary, 0.2))
                                .into(),
                        )
                    } else {
                        Background::Color(look.page)
                    }),
                    border: Border {
                        radius: radius.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into()
        };
        match &item.source {
            Source::Glow | Source::Engine => drawn(true),
            Source::Plain => drawn(false),
            Source::File(path) => match self.thumbs.get(path) {
                Some(small) => image(small.clone())
                    .width(width)
                    .height(height)
                    .content_fit(ContentFit::Cover)
                    .border_radius(radius)
                    .into(),
                // not read yet, or not a picture after all
                None => container(icon("image").size(24).style(style::text::dim))
                    .center_x(width)
                    .center_y(height)
                    .style(move |look: &Look| container::Style {
                        background: Some(Background::Color(look.high)),
                        border: Border {
                            radius: radius.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    })
                    .into(),
            },
        }
    }

    /// A darkening toward the bottom, for white words on any picture.
    fn shade<'a>(width: f32, height: f32, radius: f32) -> Element<'a, Message> {
        container(space())
            .width(width)
            .height(height)
            .style(move |_: &Look| container::Style {
                background: Some(Background::Gradient(
                    gradient::Linear::new(std::f32::consts::PI)
                        .add_stop(0.0, Color::TRANSPARENT)
                        .add_stop(1.0, SCRIM)
                        .into(),
                )),
                border: Border {
                    radius: iced::border::Radius::default().bottom(radius),
                    ..Border::default()
                },
                ..container::Style::default()
            })
            .into()
    }

    fn preview(&self) -> Element<'_, Message> {
        let (width, height) = PREVIEW;
        let Some(item) = self.picked() else {
            return container(icon("wallpaper").size(54).style(style::text::dim))
                .center_x(width)
                .center_y(height)
                .style(style::container::card)
                .into();
        };
        let in_use = item.source == self.in_use.source;
        let (kind_icon, kind) = match item.source {
            Source::File(_) => ("folder", "your folder"),
            Source::Engine => ("play_circle", "moving · picked in glint"),
            _ => ("blur_on", "drawn by the desktop"),
        };
        let tag = container(
            row![icon(kind_icon).size(16), text(kind).size(size::TINY)]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .center_y(28)
        .padding([0, 10])
        .style(|_: &Look| container::Style {
            background: Some(Background::Color(SCRIM)),
            text_color: Some(Color::WHITE),
            border: Border {
                radius: 14.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        });
        let apply = button(
            container(
                row![
                    icon(if in_use { "check_circle" } else { "check" }).size(18),
                    text(if in_use { "in use" } else { "apply" })
                        .size(14)
                        .font(font::strong()),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .center_y(Fill),
        )
        .height(control::BUTTON)
        .padding([0, 14])
        .style(move |look: &Look, status| {
            let mut filled = style::button::filled(look, status);
            // done, it is squarer
            if in_use {
                filled.border.radius = 14.0.into();
            }
            filled
        })
        .on_press(Message::WallApply);
        let bottom = row![
            container(
                text(&item.title)
                    .size(20)
                    .font(font::semibold())
                    .color(Color::WHITE)
                    .wrapping(text::Wrapping::None),
            )
            .width(Fill)
            .height(26)
            .clip(true),
            apply,
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        stack![
            self.picture(item, width, height, 28.0),
            container(Self::shade(width, 36.0 + 32.0, 28.0)).align_bottom(height),
            container(tag).padding(14),
            container(bottom).align_bottom(height).padding(16),
        ]
        .width(width)
        .height(height)
        .into()
    }

    fn tile<'a>(&'a self, place: usize, item: &'a Item, width: f32) -> Element<'a, Message> {
        let picked = place == self.picked;
        let in_use = item.source == self.in_use.source;
        let (inner_width, inner_height) = (width - 10.0, CELL - 10.0);
        let mut layers = stack![
            self.picture(item, inner_width, inner_height, 18.0),
            container(Self::shade(inner_width, 46.0, 18.0)).align_bottom(inner_height),
            container(
                text(&item.title)
                    .size(size::TINY)
                    .font(font::strong())
                    .color(Color::WHITE)
                    .wrapping(text::Wrapping::None),
            )
            .align_bottom(inner_height)
            .padding(Padding::new(10.0).bottom(8))
            .clip(true),
        ];
        if in_use {
            layers = layers.push(
                container(
                    container(text("in use").size(size::TINY))
                        .center_y(20)
                        .padding([0, 8])
                        .style(|look: &Look| container::Style {
                            background: Some(Background::Color(look.primary)),
                            text_color: Some(look.on_primary),
                            border: Border {
                                radius: 10.0.into(),
                                ..Border::default()
                            },
                            ..container::Style::default()
                        }),
                )
                .padding(8),
            );
        }
        // the picked one has a ring around it
        button(
            container(layers.width(inner_width).height(inner_height))
                .center_x(width)
                .center_y(CELL)
                .style(move |look: &Look| container::Style {
                    border: Border {
                        radius: 22.0.into(),
                        width: if picked { 3.0 } else { 0.0 },
                        color: look.primary,
                    },
                    ..container::Style::default()
                }),
        )
        .padding(0)
        .style(|look: &Look, _| button::Style {
            text_color: look.text,
            ..button::Style::default()
        })
        .on_press(Message::WallPick(place))
        .into()
    }

    /// What is under the launcher's field in this mode.
    pub fn view(&self) -> Element<'_, Message> {
        let shown = self.shown();
        let right = WIDTH - PREVIEW.0 - 16.0;
        let cell = ((right - 8.0) / COLUMNS as f32).floor();
        let filters = [(false, "", "All"), (true, "", "Your folder")];
        let grid: Element<'_, Message> = if shown.is_empty() {
            let says = if self.only_folder && self.word.is_empty() {
                "no pictures yet · put some into ~/Pictures/wallpapers".to_string()
            } else {
                format!("no wallpaper matches “{}” · wall alone shows all", self.word)
            };
            container(text(says).size(size::SMALL).style(style::text::dim))
                .center(Fill)
                .into()
        } else {
            let lines = shown.chunks(COLUMNS).map(|line| {
                Row::with_children(
                    line.iter()
                        .map(|place| self.tile(*place, &self.items[*place], cell)),
                )
                .into()
            });
            scrollable(Column::with_children(lines)).height(Fill).into()
        };
        let fits = [(Scaling::Fill, "", "fill"), (Scaling::Fit, "", "fit")];
        let options = row![
            text("fit").size(size::SMALL).style(style::text::dim),
            tabs(&fits, self.in_use.scaling, true, Message::WallFit),
            space().width(Fill),
            button(
                container(
                    row![
                        icon("folder_open").size(18),
                        text("your folder").size(size::SMALL)
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .center_y(Fill),
            )
            .height(control::CHIP)
            .padding([0, 12])
            .style(style::button::plain)
            .on_press(Message::WallFolder),
        ]
        .spacing(12)
        .height(control::BUTTON)
        .padding(Padding::ZERO.left(6))
        .align_y(Alignment::Center);
        column![
            row![
                self.preview(),
                column![
                    tabs(&filters, self.only_folder, true, Message::WallOnly),
                    container(grid).height(Fill),
                ]
                .spacing(12)
                .width(Fill),
            ]
            .spacing(16)
            .height(PREVIEW.1),
            options,
        ]
        .spacing(12)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall() -> Wall {
        let file = |name: &str| Item {
            source: Source::File(PathBuf::from(format!("/walls/{name}.jpg"))),
            title: name.to_string(),
        };
        let mut items = vec![
            Item {
                source: Source::Glow,
                title: "Glow".to_string(),
            },
            Item {
                source: Source::Plain,
                title: "Plain".to_string(),
            },
        ];
        items.extend(["lake", "night sky", "lakeside"].map(file));
        Wall::with(
            items,
            State {
                source: Source::Plain,
                scaling: Scaling::Fill,
            },
        )
    }

    #[test]
    fn the_one_in_use_is_picked_and_the_arrows_stop_at_the_ends() {
        let mut wall = wall();
        assert_eq!(wall.picked().unwrap().title, "Plain");
        wall.step(-3);
        assert_eq!(wall.picked().unwrap().title, "Glow");
        wall.step(3);
        assert_eq!(wall.picked().unwrap().title, "night sky");
        wall.step(3);
        assert_eq!(wall.picked().unwrap().title, "lakeside");
        assert_eq!(wall.pictures().len(), 3);
    }

    #[test]
    fn a_word_and_the_folder_filter_narrow_what_shows() {
        let mut wall = wall();
        wall.word("lake");
        assert_eq!(wall.shown(), [2, 4]);
        assert_eq!(
            wall.picked().unwrap().title,
            "lake",
            "the pick moves to what still shows"
        );
        wall.step(1);
        assert_eq!(wall.picked().unwrap().title, "lakeside");
        wall.word("zzz");
        assert!(wall.picked().is_none());
        wall.word("");
        wall.only_folder(true);
        assert_eq!(wall.shown(), [2, 3, 4]);
    }
}
