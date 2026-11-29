//! The launcher: type a few letters, press Enter, the program starts. Super+Space opens
//! it, Escape or Super+Space again closes it. It is a drawer out of the bottom of the frame.

use iced::keyboard::Key;
use iced::keyboard::key::Named;
use iced::widget::{Column, Id, button, column, container, operation, row, space, text};
use iced::{Alignment, Background, Border, Fill, Size, Subscription, Task, event, keyboard};
use tau_ui::drawer::{Edge, Shape, Slide, drawer};
use tau_ui::widget::{app_tile, field, hint, icon};
use tau_ui::{Element, Look, control, font, icon_size, padding, radius, size, style};

use crate::apps::{self, App};

/// How wide the list is, and how many rows of it show.
const WIDTH: f32 = 684.0;
const ROWS: usize = 6;
const ROW: f32 = 56.0;
const ROW_GAP: f32 = 4.0;
const FOOTER: f32 = 16.0;

const SEARCH: &str = "search";

/// The drawer the launcher lives in: out of the bottom edge, in the middle.
pub fn shape() -> Shape {
    let list = ROWS as f32 * ROW + (ROWS as f32 - 1.0) * ROW_GAP;
    let content = control::FIELD + 12.0 + list + 12.0 + FOOTER;
    Shape::new(
        Edge::Bottom,
        WIDTH + 2.0 * padding::DRAWER,
        content + 2.0 * padding::DRAWER,
    )
}

/// The size of the launcher's surface.
pub fn surface() -> Size {
    shape().surface()
}

pub struct Launcher {
    pub look: Look,
    apps: Vec<App>,
    /// The terminal for programs that need one around them.
    terminal: String,
    pub query: String,
    pub selected: usize,
}

#[derive(Clone, Debug)]
pub enum Message {
    Query(String),
    /// Up or down in the list.
    Move(i32),
    /// Start the selected program.
    Run,
    /// Start the program in that row.
    Pick(usize),
    Close,
}

/// What the frame does after the launcher was told something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// Take the launcher in.
    Close,
}

/// Puts the typing into the search field.
pub fn focus<Message: Send + 'static>() -> Task<Message> {
    operation::focus(Id::new(SEARCH))
}

/// The keys the launcher takes while it is out, also the ones the search field has taken
/// for itself.
pub fn keys() -> Subscription<Message> {
    event::listen_with(|event, status, _window| {
        let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) = event else {
            return None;
        };
        match key {
            Key::Named(Named::Escape) => Some(Message::Close),
            Key::Named(Named::ArrowUp) => Some(Message::Move(-1)),
            Key::Named(Named::ArrowDown) => Some(Message::Move(1)),
            // the field sends its own Run when Enter is pressed in it
            Key::Named(Named::Enter) if status == event::Status::Ignored => Some(Message::Run),
            _ => None,
        }
    })
}

impl Launcher {
    /// With the programs of this machine, as they are now.
    pub fn read(look: Look) -> Launcher {
        let settings = tau_config::Paths::from_env()
            .and_then(|paths| tau_config::Settings::load(&paths.settings()).ok())
            .unwrap_or_default();
        Launcher::with(look, apps::list(&apps::dirs()), settings.terminal)
    }

    pub fn with(look: Look, apps: Vec<App>, terminal: String) -> Launcher {
        Launcher {
            look,
            apps,
            terminal,
            query: String::new(),
            selected: 0,
        }
    }

    /// What fits the typing, the best first.
    pub fn found(&self) -> Vec<&App> {
        apps::search(&self.apps, &self.query)
    }

    /// The index of the first row that shows: the list moves only as far as it must to
    /// keep the selected row in sight.
    fn first_shown(&self, count: usize) -> usize {
        (self.selected + 1)
            .saturating_sub(ROWS)
            .min(count.saturating_sub(ROWS))
    }

    /// The command line that starts a program, in a terminal if it needs one.
    fn command(&self, app: &App) -> String {
        if app.terminal {
            format!("{} -e {}", self.terminal, app.command)
        } else {
            app.command.clone()
        }
    }

    fn start(&self, index: usize) {
        let Some(app) = self.found().get(index).copied() else {
            return;
        };
        let command = self.command(app);
        // Hyprland starts it, so it does not end when the launcher does
        match tau_hypr::Instance::from_env() {
            Ok(hyprland) => {
                let lua = format!(
                    "hl.dispatch(hl.dsp.exec_cmd({}))",
                    tau_hypr::lua::string(&command)
                );
                let _ = hyprland.eval(&lua);
            }
            Err(_) => {
                let _ = std::process::Command::new("sh").arg("-c").arg(&command).spawn();
            }
        }
    }

    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::Query(query) => {
                self.query = query;
                self.selected = 0;
            }
            Message::Move(by) => {
                let last = self.found().len().saturating_sub(1) as i64;
                self.selected = (self.selected as i64 + i64::from(by)).clamp(0, last) as usize;
            }
            Message::Run => {
                self.start(self.selected);
                return Action::Close;
            }
            Message::Pick(index) => {
                self.start(index);
                return Action::Close;
            }
            Message::Close => return Action::Close,
        }
        Action::None
    }

    /// The launcher, as far out of the edge as `slide` is.
    pub fn view(&self, slide: &Slide) -> Element<'_, Message> {
        let found = self.found();
        let first = self.first_shown(found.len());
        let rows = found.iter().enumerate().skip(first).take(ROWS).map(|(i, app)| {
            let selected = i == self.selected;
            let mut line = row![
                app_tile(&app.name, control::APP_ICON),
                column![text(&app.name).font(font::strong()).size(size::NORMAL)]
                    .push((!app.about.is_empty()).then(|| hint(&app.about)))
                    .spacing(1)
                    .width(Fill),
            ]
            .spacing(14)
            .align_y(Alignment::Center);
            if selected {
                line = line.push(
                    icon("keyboard_return")
                        .size(icon_size::SMALL)
                        .style(style::text::dim),
                );
            }
            button(container(line).center_y(Fill))
                .padding(iced::Padding::ZERO.left(10).right(14))
                .width(Fill)
                .height(ROW)
                .style(move |look: &Look, status| {
                    // the picked row is filled like a selected list row; the others only
                    // show the pointer
                    let mut row = style::button::choice(selected, radius::MEDIUM)(look, status);
                    if !selected && status == button::Status::Active {
                        row.background = None;
                    }
                    row
                })
                .on_press(Message::Pick(i))
                .into()
        });

        let list: Element<'_, Message> = if found.is_empty() {
            row![
                container(icon("search_off").style(style::text::dim))
                    .center(control::APP_ICON)
                    .style(|look: &Look| container::Style {
                        background: Some(Background::Color(look.high)),
                        border: Border {
                            radius: radius::NORMAL.into(),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    }),
                column![
                    text("nothing found")
                        .font(font::strong())
                        .size(size::NORMAL)
                        .style(style::text::dim),
                    hint("try another word"),
                ]
                .spacing(1),
            ]
            .spacing(14)
            .align_y(Alignment::Center)
            .padding(iced::Padding::ZERO.left(10).right(14))
            .height(ROW)
            .into()
        } else {
            Column::with_children(rows).spacing(ROW_GAP).into()
        };

        let search = container(
            row![
                icon("search").style(style::text::dim),
                field("Search apps", &self.query)
                    .id(Id::new(SEARCH))
                    .padding(0)
                    .style(|look: &Look, status| {
                        // the pill around it is the field
                        let mut field = style::text_input::field(look, status);
                        field.background = Background::Color(iced::Color::TRANSPARENT);
                        field
                    })
                    .on_input(Message::Query)
                    .on_submit(Message::Run),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .center_y(control::FIELD)
        .padding(iced::Padding::ZERO.left(18).right(12))
        .style(style::container::pill);

        let count = if found.len() > ROWS {
            format!("{} / {}", self.selected + 1, found.len())
        } else {
            String::new()
        };
        let footer = container(
            row![
                text(count).size(size::TINY).style(style::text::dim),
                space().width(Fill),
                text("enter starts · esc closes")
                    .size(size::TINY)
                    .style(style::text::dim),
            ]
            .align_y(Alignment::Center),
        )
        .padding([0, 8])
        .height(FOOTER);

        drawer(
            shape().sliding(slide),
            column![search, container(list).height(Fill), footer].spacing(12),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launcher() -> Launcher {
        let app = |name: &str, terminal: bool| App {
            id: name.to_lowercase(),
            name: name.to_string(),
            about: String::new(),
            command: name.to_lowercase(),
            terminal,
        };
        let apps = ["Alacritty", "Files", "Firefox", "Htop", "Steam"]
            .into_iter()
            .map(|name| app(name, name == "Htop"))
            .collect();
        Launcher::with(Look::builtin(), apps, "kitty".to_string())
    }

    #[test]
    fn typing_narrows_the_list_and_the_arrows_stay_inside_it() {
        let mut launcher = launcher();
        assert_eq!(launcher.found().len(), 5);
        let _ = launcher.update(Message::Move(-1));
        assert_eq!(launcher.selected, 0);
        let _ = launcher.update(Message::Move(9));
        assert_eq!(launcher.selected, 4);
        assert_eq!(launcher.first_shown(5), 0, "five rows fit");
        launcher.selected = 9;
        assert_eq!(launcher.first_shown(12), 4, "the list moved just far enough");
        assert_eq!(launcher.first_shown(8), 2);
        launcher.selected = 4;

        let _ = launcher.update(Message::Query("fi".into()));
        assert_eq!(launcher.selected, 0, "a new search starts at the top");
        let names: Vec<&str> = launcher.found().iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["Files", "Firefox"]);
        let _ = launcher.update(Message::Move(1));
        let _ = launcher.update(Message::Move(1));
        assert_eq!(launcher.selected, 1);
    }

    #[test]
    fn typing_keeps_it_out_and_escape_takes_it_in() {
        let mut launcher = launcher();
        assert_eq!(launcher.update(Message::Query("st".into())), Action::None);
        assert_eq!(launcher.update(Message::Move(1)), Action::None);
        assert_eq!(launcher.update(Message::Close), Action::Close);
    }

    #[test]
    fn a_program_without_a_window_gets_the_terminal_around_it() {
        let launcher = launcher();
        let found = launcher.found();
        assert_eq!(launcher.command(found[3]), "kitty -e htop");
        assert_eq!(launcher.command(found[4]), "steam");
    }
}
