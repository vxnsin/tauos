//! What the login screen knows and shows.

use std::sync::mpsc::Sender;

use iced::widget::canvas::{self, Canvas, Path};
use iced::widget::{Row, button, column, container, row, space, stack, text};
use iced::{Alignment, Border, Color, Fill, Point, Rectangle, Renderer, mouse};
use serde::Deserialize;
use tau_ui::widget::{icon, mark_plain};
use tau_ui::{Element, Look, TEXT_ON_ERROR_CONTAINER, TEXT_ON_OK, font, radius, size, style};

use crate::session::{Heard, Tell};

/// Who logs in and what runs then. The installer writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Config {
    pub user: String,
    /// The session's command. Without one, the desktop.
    pub command: Vec<String>,
    /// The id of the theme the screen is drawn in.
    pub theme: String,
}

impl Config {
    pub const PATH: &str = "/etc/tau/greeter.json";

    pub fn parse(json: &str) -> Result<Config, String> {
        let mut config: Config = serde_json::from_str(json).map_err(|err| err.to_string())?;
        if config.command.is_empty() {
            config.command = vec!["tau-session".to_string()];
        }
        Ok(config)
    }
}

/// What the field looks like right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Idle,
    /// The password is with the daemon.
    Busy,
    /// It was wrong.
    Bad,
    /// It was right, the session starts.
    Good,
}

/// The two things the corner buttons do. Each wants a second click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Restart,
    ShutDown,
}

#[derive(Clone, Debug)]
pub enum Message {
    Typed(String),
    Backspace,
    Clear,
    Submit,
    Heard(Heard),
    Clock {
        time: String,
        date: String,
    },
    Power(Power),
    /// The time an armed button had is over; the number says which arming.
    Lapsed(u64),
    /// The moment between "right" and the session starting has passed.
    Launch,
    /// Try for a session again, after an error that was not a wrong password.
    Again,
}

/// What the screen wants done that it cannot do itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// Send [`Message::Lapsed`] with this number after 4000 ms.
    Disarm(u64),
    /// Send [`Message::Launch`] after 900 ms.
    LaunchSoon,
    /// Send [`Message::Again`] after 2000 ms.
    AgainSoon,
    Run(Power),
    /// The session runs: the greeter ends.
    Quit,
}

pub struct Greeter {
    pub look: Look,
    pub config: Config,
    pub hostname: String,
    pub time: String,
    pub date: String,
    pub password: String,
    pub mode: Mode,
    /// What the daemon said last, or what went wrong.
    pub status: Option<String>,
    /// The daemon has asked and waits for the answer.
    asked: bool,
    /// Enter was pressed before the daemon asked: the password goes out when it does.
    waiting: bool,
    armed: Option<Power>,
    arming: u64,
    /// The way to the conversation with the daemon. None for a screen that is only shown.
    tell: Option<Sender<Tell>>,
}

impl Greeter {
    pub fn new(look: Look, config: Config, hostname: String, tell: Option<Sender<Tell>>) -> Greeter {
        let greeter = Greeter {
            look,
            config,
            hostname,
            time: String::new(),
            date: String::new(),
            password: String::new(),
            mode: Mode::Idle,
            status: None,
            asked: false,
            waiting: false,
            armed: None,
            arming: 0,
            tell,
        };
        greeter.begin();
        greeter
    }

    fn tell(&self, tell: Tell) {
        if let Some(to) = &self.tell {
            let _ = to.send(tell);
        }
    }

    fn begin(&self) {
        if !self.config.user.is_empty() {
            self.tell(Tell::Begin(self.config.user.clone()));
        }
    }

    pub fn armed(&self) -> Option<Power> {
        self.armed
    }

    /// The line under the field.
    pub fn hint(&self) -> String {
        if self.config.user.is_empty() {
            return "no user to log in is set up".to_string();
        }
        match (self.mode, &self.status) {
            (Mode::Good, _) => "welcome".to_string(),
            (Mode::Busy, _) => "checking …".to_string(),
            (_, Some(status)) => status.clone(),
            _ => "enter to log in · esc to clear".to_string(),
        }
    }

    pub fn update(&mut self, message: Message) -> Action {
        let locked = matches!(self.mode, Mode::Busy | Mode::Good);
        match message {
            Message::Typed(_) | Message::Backspace | Message::Clear | Message::Submit if locked => {}
            Message::Typed(typed) => {
                // typing after a failure clears the red and what was said
                if self.mode == Mode::Bad {
                    self.mode = Mode::Idle;
                    self.status = None;
                }
                self.password.push_str(&typed);
            }
            Message::Backspace => {
                self.password.pop();
            }
            Message::Clear => self.password.clear(),
            Message::Submit if self.password.is_empty() => {}
            Message::Submit => {
                self.mode = Mode::Busy;
                if self.asked {
                    self.asked = false;
                    self.tell(Tell::Answer(self.password.clone()));
                } else {
                    self.waiting = true;
                }
            }
            Message::Heard(Heard::Asked { message, .. }) => {
                if self.waiting {
                    // the password was typed before the daemon was ready for it
                    self.waiting = false;
                    self.tell(Tell::Answer(self.password.clone()));
                } else {
                    // a further question after the password: its words are the hint, and
                    // the field takes the next answer
                    if self.mode == Mode::Busy {
                        self.status = Some(message.trim().trim_end_matches(':').to_lowercase());
                        self.password.clear();
                        self.mode = Mode::Idle;
                    }
                    self.asked = true;
                }
            }
            Message::Heard(Heard::Said(message)) => self.status = Some(message.trim().to_lowercase()),
            Message::Heard(Heard::Ready) => {
                self.mode = Mode::Good;
                self.status = None;
                return Action::LaunchSoon;
            }
            Message::Heard(Heard::WrongPassword) => {
                self.password.clear();
                self.mode = Mode::Bad;
                self.status = Some("wrong password, try again".to_string());
                self.asked = false;
                self.waiting = false;
                // a failed try ended the daemon's session: the next one needs a new one
                self.begin();
            }
            Message::Heard(Heard::Failed(error)) => {
                self.password.clear();
                self.mode = Mode::Bad;
                self.status = Some(error);
                self.asked = false;
                self.waiting = false;
                return Action::AgainSoon;
            }
            Message::Heard(Heard::Launched) => return Action::Quit,
            Message::Again => self.begin(),
            Message::Launch => self.tell(Tell::Launch(self.config.command.clone())),
            Message::Clock { time, date } => {
                self.time = time;
                self.date = date;
            }
            Message::Power(power) if self.armed == Some(power) => {
                self.armed = None;
                return Action::Run(power);
            }
            Message::Power(power) => {
                self.armed = Some(power);
                self.arming += 1;
                return Action::Disarm(self.arming);
            }
            Message::Lapsed(arming) => {
                if arming == self.arming {
                    self.armed = None;
                }
            }
        }
        Action::None
    }

    /// The field: the mark, a dot per character, and the button that sends it.
    fn pill(&self) -> Element<'_, Message> {
        let mode = self.mode;
        let round = |fill: Color, corner: f32| {
            move |_: &Look| container::Style {
                background: Some(fill.into()),
                border: Border {
                    radius: corner.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            }
        };
        let look = &self.look;
        let (circle, on_circle) = match mode {
            Mode::Bad => (look.error_container, TEXT_ON_ERROR_CONTAINER),
            Mode::Good => (look.ok, TEXT_ON_OK),
            Mode::Idle | Mode::Busy => (look.primary, look.on_primary),
        };
        let lead = container(mark_plain(on_circle, 24.0))
            .center(48)
            .style(round(circle, radius::FULL));

        let dots: Element<'_, Message> = if self.password.is_empty() {
            text(format!("password for {}", self.config.user))
                .size(size::NORMAL)
                .style(style::text::dim)
                .into()
        } else {
            let color = if mode == Mode::Good { look.ok } else { look.text };
            // when there are more than fit, the newest stay in sight
            let shown = self.password.chars().count().min(15);
            Row::with_children((0..shown).map(|_| {
                container(space().width(10).height(10))
                    .style(round(color, radius::FULL))
                    .into()
            }))
            .spacing(7)
            .into()
        };

        let typed = !self.password.is_empty();
        let (fill, name, on_fill, corner) = match mode {
            Mode::Good => (look.ok, "check", TEXT_ON_OK, radius::NORMAL),
            Mode::Busy => (look.primary, "progress_activity", look.on_primary, radius::NORMAL),
            _ if typed => (look.primary, "arrow_forward", look.on_primary, radius::NORMAL),
            _ => (look.high, "arrow_forward", look.dim, radius::FULL),
        };
        let send = button(
            container(icon(name).color(on_fill))
                .center(48)
                .style(round(fill, corner)),
        )
        .padding(0)
        .style(|_: &Look, _| button::Style::default())
        .on_press(Message::Submit);

        container(
            row![lead, container(dots).width(Fill).center_y(48), send]
                .spacing(12)
                .align_y(Alignment::Center),
        )
        .padding(7)
        .width(400)
        .height(62)
        .style(style::container::pill)
        .into()
    }

    /// Restart and shut down, bottom right. The first click arms, the second does it.
    fn power(&self) -> Element<'_, Message> {
        let one = |power: Power, name: &'static str| {
            let armed = self.armed == Some(power);
            let red = armed || power == Power::ShutDown && self.armed.is_none();
            button(
                container(icon(name).style(if armed {
                    style::text::primary
                } else if red {
                    style::text::error
                } else {
                    style::text::dim
                }))
                .center(40),
            )
            .padding(0)
            .width(40)
            .height(40)
            .style(style::button::icon(armed))
            .on_press(Message::Power(power))
        };
        let again = match self.armed {
            Some(Power::Restart) => "again to restart",
            Some(Power::ShutDown) => "again to shut down",
            None => "",
        };
        row![
            text(again).size(size::SMALL).style(style::text::error),
            container(
                row![
                    one(Power::Restart, "restart_alt"),
                    one(Power::ShutDown, "power_settings_new")
                ]
                .spacing(4)
            )
            .padding(8)
            .style(style::container::pill),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
        .into()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let failed = self.mode == Mode::Bad;
        let center = column![
            text(&self.time)
                .font(font::light())
                .size(size::CLOCK)
                .line_height(1.0)
                .style(style::text::primary),
            space().height(24),
            text(&self.date).size(24),
            space().height(104),
            self.pill(),
            space().height(14),
            text(self.hint()).size(size::SMALL).style(if failed {
                style::text::error
            } else {
                style::text::dim
            }),
        ]
        .align_x(Alignment::Center);

        let who = row![
            icon("person").size(24).color(self.look.tertiary),
            text(format!("{} · {}", self.config.user, self.hostname)).size(16),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        stack![
            Canvas::new(Glows).width(Fill).height(Fill),
            // raised a little above the middle
            column![
                container(center).center_x(Fill).center_y(iced::FillPortion(43)),
                space().height(iced::FillPortion(7)),
            ],
            container(who)
                .align_right(Fill)
                .padding(iced::Padding::ZERO.top(36).right(44)),
            container(self.power())
                .align_right(Fill)
                .align_bottom(Fill)
                .padding(40),
        ]
        .into()
    }
}

/// The backdrop: the page color with two soft glows, one in the accent top left and a
/// faint one bottom right.
struct Glows;

impl<Message> canvas::Program<Message, Look> for Glows {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        look: &Look,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (width, height) = (bounds.width, bounds.height);
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), look.page);
        // The toolkit has no glow of its own: many faint circles on top of each other,
        // each a little smaller, get darker toward the middle the same way
        let mut glow = |center: Point, reach: f32, color: Color, strength: f32| {
            const RINGS: u32 = 56;
            let each = 1.0 - (1.0 - strength).powf(1.0 / RINGS as f32);
            for ring in 0..RINGS {
                let size = reach * (1.0 - ring as f32 / RINGS as f32);
                frame.fill(&Path::circle(center, size), Color { a: each, ..color });
            }
        };
        glow(
            Point::new(0.22 * width, 0.18 * height),
            0.55 * width,
            look.primary_container,
            0.55,
        );
        glow(
            Point::new(0.85 * width, 0.95 * height),
            0.45 * width,
            look.tertiary,
            0.16,
        );
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;

    fn greeter() -> (Greeter, std::sync::mpsc::Receiver<Tell>) {
        let (tell, told) = channel();
        let config = Config::parse(r#"{"user":"luis"}"#).unwrap();
        let greeter = Greeter::new(Look::builtin(), config, "tauos".into(), Some(tell));
        (greeter, told)
    }

    fn asked() -> Message {
        Message::Heard(Heard::Asked {
            secret: true,
            message: "Password: ".into(),
        })
    }

    #[test]
    fn the_config_names_the_user_and_falls_back_to_the_desktop() {
        let config = Config::parse(r#"{"user":"luis","theme":"sakura"}"#).unwrap();
        assert_eq!((config.user.as_str(), config.theme.as_str()), ("luis", "sakura"));
        assert_eq!(config.command, ["tau-session"]);
        assert!(Config::parse("not json").is_err());
    }

    #[test]
    fn a_right_password_goes_to_the_daemon_and_then_the_session_starts() {
        let (mut greeter, told) = greeter();
        assert_eq!(told.try_recv(), Ok(Tell::Begin("luis".into())));
        greeter.update(asked());
        greeter.update(Message::Typed("sec".into()));
        greeter.update(Message::Typed("ret".into()));
        greeter.update(Message::Backspace);
        assert_eq!(greeter.update(Message::Submit), Action::None);
        assert_eq!(told.try_recv(), Ok(Tell::Answer("secre".into())));
        assert_eq!(greeter.mode, Mode::Busy);
        assert_eq!(greeter.hint(), "checking …");

        // nothing can be typed while it is with the daemon
        greeter.update(Message::Typed("x".into()));
        assert_eq!(greeter.password, "secre");

        assert_eq!(greeter.update(Message::Heard(Heard::Ready)), Action::LaunchSoon);
        assert_eq!(greeter.mode, Mode::Good);
        greeter.update(Message::Launch);
        assert_eq!(told.try_recv(), Ok(Tell::Launch(vec!["tau-session".into()])));
        assert_eq!(greeter.update(Message::Heard(Heard::Launched)), Action::Quit);
    }

    #[test]
    fn a_password_typed_before_the_daemon_asked_is_kept_for_it() {
        let (mut greeter, told) = greeter();
        let _ = told.try_recv();
        greeter.update(Message::Typed("secret".into()));
        greeter.update(Message::Submit);
        assert!(told.try_recv().is_err(), "nothing was asked yet");
        greeter.update(asked());
        assert_eq!(told.try_recv(), Ok(Tell::Answer("secret".into())));
    }

    #[test]
    fn a_wrong_password_clears_the_field_and_starts_over() {
        let (mut greeter, told) = greeter();
        let _ = told.try_recv();
        greeter.update(asked());
        greeter.update(Message::Typed("nope".into()));
        greeter.update(Message::Submit);
        let _ = told.try_recv();
        greeter.update(Message::Heard(Heard::WrongPassword));
        assert_eq!(greeter.mode, Mode::Bad);
        assert_eq!(greeter.password, "");
        assert_eq!(greeter.hint(), "wrong password, try again");
        assert_eq!(told.try_recv(), Ok(Tell::Begin("luis".into())));

        // typing again takes the red away
        greeter.update(Message::Typed("s".into()));
        assert_eq!(greeter.mode, Mode::Idle);
        assert_eq!(greeter.hint(), "enter to log in · esc to clear");

        // any other error waits before it tries again
        let failed = Message::Heard(Heard::Failed("no such user".into()));
        assert_eq!(greeter.update(failed), Action::AgainSoon);
        assert_eq!(greeter.hint(), "no such user");
    }

    #[test]
    fn power_wants_a_second_click_and_an_empty_enter_does_nothing() {
        let (mut greeter, told) = greeter();
        let _ = told.try_recv();
        assert_eq!(greeter.update(Message::Submit), Action::None);
        assert_eq!(greeter.mode, Mode::Idle);

        assert_eq!(greeter.update(Message::Power(Power::Restart)), Action::Disarm(1));
        assert_eq!(greeter.armed(), Some(Power::Restart));
        assert_eq!(greeter.update(Message::Power(Power::ShutDown)), Action::Disarm(2));
        greeter.update(Message::Lapsed(1));
        assert_eq!(
            greeter.armed(),
            Some(Power::ShutDown),
            "the first wait is not this arming's"
        );
        assert_eq!(
            greeter.update(Message::Power(Power::ShutDown)),
            Action::Run(Power::ShutDown)
        );
    }
}
