//! The bar: the top edge of the frame. Workspaces on the left, the focused window's title
//! in the middle, the date and the time on the right.

use iced::widget::{Row, button, container, row, space, text};
use iced::{Alignment, Background, Border, Color, Fill, Subscription, Task};
use tau_ui::widget::mark;
use tau_ui::{Element, Look, font, radius, space as gap, style};

use crate::feed::{self, Desktop, Event};

/// How tall the bar is, which is also how much of the screen it keeps for itself.
pub const HEIGHT: u16 = 40;

/// Workspaces that always show, used or not.
const ALWAYS: i64 = 5;

pub struct Bar {
    pub look: Look,
    pub desktop: Desktop,
    pub time: String,
    pub date: String,
}

#[derive(Clone, Debug)]
pub enum Message {
    Feed(Event),
    /// A workspace was clicked.
    Go(i64),
}

// The bar never asks the layer shell for anything after it is up
#[cfg(target_os = "linux")]
impl TryInto<iced_exwlshell::actions::ExWlShellCustomActionWithId> for Message {
    type Error = Message;

    fn try_into(self) -> Result<iced_exwlshell::actions::ExWlShellCustomActionWithId, Message> {
        Err(self)
    }
}

/// The look of the theme the settings name, or the built-in one.
pub fn look() -> Look {
    let Some(paths) = tau_config::Paths::from_env() else {
        return Look::builtin();
    };
    let settings = tau_config::Settings::load(&paths.settings()).unwrap_or_default();
    tau_theme::Theme::find(&paths.theme_dirs(), &settings.theme)
        .map_or_else(|_| Look::builtin(), |theme| Look::of(&theme))
}

impl Default for Bar {
    fn default() -> Bar {
        Bar::new()
    }
}

impl Bar {
    pub fn new() -> Bar {
        Bar {
            look: look(),
            desktop: Desktop {
                active: 1,
                ..Desktop::default()
            },
            time: String::new(),
            date: String::new(),
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Feed(Event::Clock { time, date }) => {
                self.time = time;
                self.date = date;
            }
            Message::Feed(Event::Desktop(desktop)) => self.desktop = desktop,
            Message::Go(id) => {
                if let Ok(hyprland) = tau_hypr::Instance::from_env() {
                    let _ = hyprland.eval(&format!("hl.dispatch(hl.dsp.focus({{ workspace = {id} }}))"));
                }
            }
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        Subscription::run(feed::feed).map(Message::Feed)
    }

    /// The ids to draw: the first few always, and every one beyond them that exists.
    fn shown(&self) -> Vec<i64> {
        let last = self
            .desktop
            .workspaces
            .iter()
            .map(|workspace| workspace.id)
            .chain([self.desktop.active, ALWAYS])
            .max()
            .unwrap_or(ALWAYS);
        (1..=last).collect()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let workspaces = self.shown().into_iter().map(|id| {
            let active = id == self.desktop.active;
            let used = self
                .desktop
                .workspaces
                .iter()
                .any(|workspace| workspace.id == id && workspace.windows > 0);
            // the one in front is a pill, one with windows a full dot, an empty one a ring
            button(space().width(if active { 26 } else { 10 }).height(10))
                .padding(0)
                .style(move |look: &Look, _| button::Style {
                    background: Some(Background::Color(if active {
                        look.primary
                    } else if used {
                        look.dim
                    } else {
                        Color::TRANSPARENT
                    })),
                    border: Border {
                        color: if active || used {
                            Color::TRANSPARENT
                        } else {
                            look.outline
                        },
                        width: if active || used { 0.0 } else { 2.0 },
                        radius: radius::FULL.into(),
                    },
                    ..button::Style::default()
                })
                .on_press(Message::Go(id))
                .into()
        });

        let title: String = if self.desktop.title.chars().count() > 80 {
            self.desktop.title.chars().take(79).chain(['…']).collect()
        } else {
            self.desktop.title.clone()
        };

        let bar = row![
            row![
                mark(&self.look, 20.0),
                Row::with_children(workspaces)
                    .spacing(7)
                    .align_y(Alignment::Center)
            ]
            .spacing(gap::M)
            .align_y(Alignment::Center)
            .width(Fill),
            text(title).size(13).style(style::text::dim),
            row![
                space().width(Fill),
                text(&self.date).size(13).style(style::text::dim),
                text(&self.time).font(font::strong()).size(14),
            ]
            .spacing(gap::S + 2.0)
            .align_y(Alignment::Center)
            .width(Fill),
        ]
        .align_y(Alignment::Center);
        container(bar)
            .padding([0, 14])
            .width(Fill)
            .height(f32::from(HEIGHT))
            .center_y(f32::from(HEIGHT))
            .style(style::container::frame)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::Workspace;

    #[test]
    fn the_first_workspaces_always_show_and_later_ones_when_they_exist() {
        let mut bar = Bar::new();
        assert_eq!(bar.shown(), [1, 2, 3, 4, 5]);

        bar.desktop.workspaces = vec![Workspace { id: 2, windows: 1 }, Workspace { id: 7, windows: 3 }];
        assert_eq!(bar.shown(), [1, 2, 3, 4, 5, 6, 7]);
        bar.desktop.active = 9;
        assert_eq!(bar.shown().last(), Some(&9));
    }

    #[test]
    fn the_feed_ends_up_on_the_bar() {
        let mut bar = Bar::new();
        let _ = bar.update(Message::Feed(Event::Clock {
            time: "21:07".into(),
            date: "Sat 28 Nov".into(),
        }));
        let desktop = Desktop {
            workspaces: vec![Workspace { id: 3, windows: 2 }],
            active: 3,
            title: "Alacritty".into(),
        };
        let _ = bar.update(Message::Feed(Event::Desktop(desktop.clone())));
        assert_eq!((bar.time.as_str(), bar.date.as_str()), ("21:07", "Sat 28 Nov"));
        assert_eq!(bar.desktop, desktop);
    }
}
