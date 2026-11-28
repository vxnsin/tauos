//! The launcher: type a few letters, press Enter, the program starts. Super+Space opens
//! it, Escape or Super+Space again closes it.

use iced::keyboard::Key;
use iced::keyboard::key::Named;
use iced::widget::{Column, Id, button, column, container, operation, row, scrollable, text};
use iced::{Alignment, Background, Border, Fill, Subscription, Task, event, keyboard};
use tau_ui::widget::{field, hint, icon};
use tau_ui::{Element, Look, font, icon as glyph, radius, space as gap, style};

use crate::apps::{self, App};

/// The size of the launcher's surface.
pub const SIZE: (u32, u32) = (640, 472);

/// How many programs show at once.
const SHOWN: usize = 7;

const SEARCH: &str = "search";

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

// The launcher never asks the layer shell for anything after it is up
#[cfg(target_os = "linux")]
impl TryInto<iced_exwlshell::actions::ExWlShellCustomActionWithId> for Message {
    type Error = Message;

    fn try_into(self) -> Result<iced_exwlshell::actions::ExWlShellCustomActionWithId, Message> {
        Err(self)
    }
}

impl Launcher {
    /// With the programs of this machine, and the typing in the search field.
    pub fn boot() -> (Launcher, Task<Message>) {
        let settings = tau_config::Paths::from_env()
            .and_then(|paths| tau_config::Settings::load(&paths.settings()).ok())
            .unwrap_or_default();
        let launcher = Launcher::with(crate::bar::look(), apps::list(&apps::dirs()), settings.terminal);
        (launcher, operation::focus(Id::new(SEARCH)))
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

    /// What fits the typing, the best first, as many as show.
    pub fn found(&self) -> Vec<&App> {
        let mut found = apps::search(&self.apps, &self.query);
        found.truncate(SHOWN);
        found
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

    pub fn update(&mut self, message: Message) -> Task<Message> {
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
                std::process::exit(0);
            }
            Message::Pick(index) => {
                self.start(index);
                std::process::exit(0);
            }
            Message::Close => std::process::exit(0),
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        // every key, also the ones the search field has taken for itself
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

    pub fn view(&self) -> Element<'_, Message> {
        let found = self.found();
        let rows = found.iter().enumerate().map(|(i, app)| {
            let letter: String = app.name.chars().take(1).flat_map(char::to_uppercase).collect();
            let badge = container(text(letter).font(font::strong()).size(14))
                .center(32)
                .style(if i == self.selected {
                    style::container::badge_primary
                } else {
                    style::container::badge
                });
            button(
                row![
                    badge,
                    column![text(&app.name).size(15), hint(&app.about).size(12)].spacing(1)
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding([7, 10])
            .width(Fill)
            .style(style::button::choice(i == self.selected))
            .on_press(Message::Pick(i))
            .into()
        });

        let list: Element<'_, Message> = if found.is_empty() {
            container(hint("Nothing with that name."))
                .padding([14, 12])
                .into()
        } else {
            scrollable(Column::with_children(rows).spacing(4))
                .height(Fill)
                .into()
        };
        let search = row![
            icon(glyph::SEARCH).style(style::text::dim),
            field("Start a program", &self.query)
                .id(Id::new(SEARCH))
                .size(17)
                .padding([10, 6])
                .style(|look: &Look, status| {
                    // no box of its own: the launcher is the box
                    let mut field = style::text_input::field(look, status);
                    field.background = Background::Color(iced::Color::TRANSPARENT);
                    field.border = Border::default();
                    field
                })
                .on_input(Message::Query)
                .on_submit(Message::Run),
        ]
        .spacing(gap::S)
        .align_y(Alignment::Center);

        container(column![search, list].spacing(gap::S))
            .padding(14)
            .width(Fill)
            .height(Fill)
            .style(|look: &Look| {
                let mut sheet = style::container::sheet(look);
                sheet.border = Border {
                    color: look.outline,
                    width: 1.0,
                    radius: radius::LARGE.into(),
                };
                sheet
            })
            .into()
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

        let _ = launcher.update(Message::Query("fi".into()));
        assert_eq!(launcher.selected, 0, "a new search starts at the top");
        let names: Vec<&str> = launcher.found().iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["Files", "Firefox"]);
        let _ = launcher.update(Message::Move(1));
        let _ = launcher.update(Message::Move(1));
        assert_eq!(launcher.selected, 1);
    }

    #[test]
    fn a_program_without_a_window_gets_the_terminal_around_it() {
        let launcher = launcher();
        let found = launcher.found();
        assert_eq!(launcher.command(found[3]), "kitty -e htop");
        assert_eq!(launcher.command(found[4]), "steam");
    }
}
