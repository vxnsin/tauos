// tau-greeter: the login screen. greetd starts it in a compositor that shows this one
// window and nothing else.

use std::time::Duration;

use chrono::{Local, Timelike};
use iced::futures::Stream;
use iced::futures::channel::mpsc::unbounded;
use iced::keyboard::key::Named;
use iced::keyboard::{self, Key};
use iced::{Subscription, Task};
use tau_greeter::screen::{Action, Config, Greeter, Message, Power};
use tau_greeter::session;
use tau_theme::Theme;
use tau_ui::Look;
use tau_ui::time::after;

/// The time and the date, now and at every new minute.
fn clock() -> impl Stream<Item = Message> {
    let (to, from) = unbounded();
    std::thread::spawn(move || {
        loop {
            let now = Local::now();
            let tick = Message::Clock {
                time: now.format("%H:%M").to_string(),
                date: now.format("%A %-d %B").to_string(),
            };
            if to.unbounded_send(tick).is_err() {
                return;
            }
            let rest = u64::from(60 - now.second().min(59));
            std::thread::sleep(Duration::from_secs(rest) + Duration::from_millis(50));
        }
    });
    from
}

/// The theme the config names, from the machine's own themes or the shipped ones.
fn look(theme: &str) -> Look {
    let dirs = ["/etc/tau/themes".into(), "/usr/share/tau/themes".into()];
    Theme::find(&dirs, theme).map_or_else(|_| Look::builtin(), |theme| Look::of(&theme))
}

fn boot() -> (Greeter, Task<Message>) {
    let config = std::fs::read_to_string(Config::PATH)
        .ok()
        .and_then(|json| Config::parse(&json).ok())
        .unwrap_or_default();
    let hostname = std::fs::read_to_string("/etc/hostname")
        .unwrap_or_default()
        .trim()
        .to_string();
    let (tell, heard) = session::start();
    let greeter = Greeter::new(look(&config.theme), config, hostname, Some(tell));
    (greeter, Task::run(heard, Message::Heard))
}

fn update(greeter: &mut Greeter, message: Message) -> Task<Message> {
    match greeter.update(message) {
        Action::None => Task::none(),
        Action::Disarm(arming) => Task::perform(after(4000), move |()| Message::Lapsed(arming)),
        Action::LaunchSoon => Task::perform(after(900), |()| Message::Launch),
        Action::AgainSoon => Task::perform(after(2000), |()| Message::Again),
        Action::Run(power) => {
            let what = match power {
                Power::Restart => "reboot",
                Power::ShutDown => "poweroff",
            };
            let _ = std::process::Command::new("systemctl").arg(what).spawn();
            Task::none()
        }
        Action::Quit => iced::exit(),
    }
}

fn subscription(_: &Greeter) -> Subscription<Message> {
    // The field has no widget of its own: every key that types goes into the password
    let keys = keyboard::listen().filter_map(|event| {
        let keyboard::Event::KeyPressed { key, text, .. } = event else {
            return None;
        };
        match key {
            Key::Named(Named::Enter) => Some(Message::Submit),
            Key::Named(Named::Escape) => Some(Message::Clear),
            Key::Named(Named::Backspace) => Some(Message::Backspace),
            _ => text
                .filter(|typed| !typed.chars().any(char::is_control))
                .map(|typed| Message::Typed(typed.to_string())),
        }
    });
    Subscription::batch([keys, Subscription::run(clock)])
}

fn main() -> iced::Result {
    iced::application(boot, update, Greeter::view)
        .title("Log in")
        .theme(|greeter: &Greeter| greeter.look.clone())
        .subscription(subscription)
        .default_font(tau_ui::font::ui())
        .decorations(false)
        .window_size((1920.0, 1080.0))
        .run()
}
