//! The power menu: it hangs off the bar under the power button. Lock, sleep, and below a
//! line the three that end the session, each of which wants a second click.

use iced::widget::column;
use tau_ui::Element;
use tau_ui::drawer::{Shape, Slide, drawer};
use tau_ui::widget::{menu_row, menu_separator, menu_title};

/// How wide the menu's rows are.
const WIDTH: f32 = 220.0;
/// The title, five rows, the line, and the gaps between the seven.
const HEIGHT: f32 = 26.0 + 5.0 * 38.0 + 9.0 + 6.0 * 2.0;

/// How long a row stays armed, in milliseconds.
pub const ARMED_FOR: u64 = 3000;

/// What ends the session, and so asks twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    LogOut,
    Restart,
    ShutDown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    Sleep,
    /// A click on one of the three: the first arms it, the second does it.
    Click(End),
    /// The time an armed row had is over. The number says which arming it was.
    Lapsed(u64),
}

/// What the menu wants done by whoever holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// Close the menu.
    Close,
    Sleep,
    End(End),
    /// Send [`Message::Lapsed`] with this number once [`ARMED_FOR`] has passed.
    Wait(u64),
}

#[derive(Debug, Default)]
pub struct PowerMenu {
    armed: Option<End>,
    /// Counts the armings, so a wait that is over only disarms the arming it was for.
    arming: u64,
}

/// The drawer the menu lives in.
pub fn shape() -> Shape {
    Shape::menu(WIDTH, HEIGHT)
}

impl PowerMenu {
    /// As it is when it opens: nothing armed.
    pub fn reset(&mut self) {
        self.armed = None;
    }

    pub fn armed(&self) -> Option<End> {
        self.armed
    }

    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::Sleep => Action::Sleep,
            Message::Click(end) if self.armed == Some(end) => {
                self.armed = None;
                Action::End(end)
            }
            Message::Click(end) => {
                self.armed = Some(end);
                self.arming += 1;
                Action::Wait(self.arming)
            }
            Message::Lapsed(arming) => {
                if arming == self.arming {
                    self.armed = None;
                }
                Action::None
            }
        }
    }

    /// The menu, as far out of the bar as `slide` is.
    pub fn view(&self, slide: &Slide) -> Element<'_, Message> {
        let ending = |end: End, icon: &'static str, label: &'static str, again: &'static str, red: bool| {
            let armed = self.armed == Some(end);
            menu_row(icon, if armed { again } else { label }, red || armed).on_press(Message::Click(end))
        };
        drawer(
            shape().sliding(slide),
            column![
                menu_title("Power"),
                // there is no lock screen yet, so the row is there and cannot be used
                menu_row("lock", "Lock", false),
                menu_row("bedtime", "Sleep", false).on_press(Message::Sleep),
                menu_separator(),
                ending(End::LogOut, "logout", "Log out", "Log out? Click again", false),
                ending(
                    End::Restart,
                    "restart_alt",
                    "Restart",
                    "Restart? Click again",
                    false
                ),
                ending(
                    End::ShutDown,
                    "power_settings_new",
                    "Shut down",
                    "Shut down? Click again",
                    true
                ),
            ]
            .spacing(2),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ending_the_session_takes_two_clicks_on_the_same_row() {
        let mut menu = PowerMenu::default();
        assert_eq!(menu.update(Message::Click(End::Restart)), Action::Wait(1));
        assert_eq!(menu.armed(), Some(End::Restart));

        // another row takes the arming over, it does not fire
        assert_eq!(menu.update(Message::Click(End::ShutDown)), Action::Wait(2));
        assert_eq!(menu.armed(), Some(End::ShutDown));
        assert_eq!(
            menu.update(Message::Click(End::ShutDown)),
            Action::End(End::ShutDown)
        );
        assert_eq!(menu.armed(), None);
    }

    #[test]
    fn an_armed_row_lapses_but_only_by_its_own_wait() {
        let mut menu = PowerMenu::default();
        menu.update(Message::Click(End::LogOut));
        menu.update(Message::Click(End::Restart));
        // the wait of the first arming is over: the second one stays
        assert_eq!(menu.update(Message::Lapsed(1)), Action::None);
        assert_eq!(menu.armed(), Some(End::Restart));
        menu.update(Message::Lapsed(2));
        assert_eq!(menu.armed(), None);

        assert_eq!(menu.update(Message::Sleep), Action::Sleep);
        menu.update(Message::Click(End::LogOut));
        menu.reset();
        assert_eq!(menu.armed(), None);
    }
}
