//! The desktop's notification service on the session bus: programs send what they have to
//! say to `org.freedesktop.Notifications`, and hear back what became of it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};

use iced::futures::Stream;
use iced::futures::channel::mpsc::{UnboundedSender, unbounded};
use zbus::zvariant::Value;

use crate::notifications::{Button, Entry, plain, timeout};

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

/// Why a notification is no longer there, in the numbers the bus knows.
pub const EXPIRED: u32 = 1;
pub const DISMISSED: u32 = 2;
pub const CLOSED_BY_SENDER: u32 = 3;

/// What a program asked for.
#[derive(Clone, Debug)]
pub enum Heard {
    Notify(Entry),
    Close(u32),
}

/// What the programs are told.
#[derive(Clone, Debug)]
pub enum Tell {
    Closed { id: u32, reason: u32 },
    Invoked { id: u32, action: String },
}

static TELL: OnceLock<Mutex<Sender<Tell>>> = OnceLock::new();

/// Tells whoever sent a notification what became of it. Nothing happens while the
/// service is not up.
pub fn tell(what: Tell) {
    if let Some(to) = TELL.get()
        && let Ok(to) = to.lock()
    {
        let _ = to.send(what);
    }
}

struct Service {
    heard: UnboundedSender<Heard>,
}

/// The number the next notification gets, whether a program sent it or the desktop.
static NEXT: AtomicU32 = AtomicU32::new(1);

pub fn next_id() -> u32 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// A notification of the desktop's own, as if `app` had sent it.
pub fn own(app: &str, title: &str, body: &str, critical: bool) -> Heard {
    Heard::Notify(entry(next_id(), app, title, body, &[], critical, -1, now()))
}

/// One notification as it arrives, turned into an [`Entry`].
#[allow(clippy::too_many_arguments)]
pub fn entry(
    id: u32,
    app: &str,
    title: &str,
    body: &str,
    actions: &[&str],
    critical: bool,
    asked: i32,
    now: u64,
) -> Entry {
    // actions come as pairs: what to send back, and what to write on the button
    let buttons = actions
        .chunks(2)
        .filter(|pair| pair.len() == 2 && pair[0] != "default")
        .map(|pair| Button {
            id: pair[0].to_string(),
            label: pair[1].to_lowercase(),
        })
        .collect();
    Entry {
        id,
        app: app.to_lowercase(),
        title: plain(title),
        body: plain(body),
        critical,
        timeout: timeout(critical, asked),
        at: now,
        buttons,
        has_default: actions.chunks(2).any(|pair| pair[0] == "default"),
    }
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Service {
    fn get_capabilities(&self) -> Vec<&str> {
        vec!["body", "actions", "persistence"]
    }

    fn get_server_information(&self) -> (&str, &str, &str, &str) {
        ("tau-shell", "TauOS", env!("CARGO_PKG_VERSION"), "1.2")
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        _app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<&str>,
        hints: HashMap<&str, Value<'_>>,
        expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id != 0 { replaces_id } else { next_id() };
        let critical = matches!(hints.get("urgency"), Some(Value::U8(2)));
        let entry = entry(
            id,
            app_name,
            summary,
            body,
            &actions,
            critical,
            expire_timeout,
            now(),
        );
        let _ = self.heard.unbounded_send(Heard::Notify(entry));
        id
    }

    fn close_notification(&self, id: u32) {
        let _ = self.heard.unbounded_send(Heard::Close(id));
    }
}

/// Takes the service's name on the session bus and gives what programs ask of it, for as
/// long as it is listened to. Without a bus, or with another notification service
/// already there, it gives nothing.
pub fn heard() -> impl Stream<Item = Heard> {
    let (to, from) = unbounded();
    std::thread::spawn(move || {
        let service = Service { heard: to };
        let connection = zbus::blocking::connection::Builder::session()
            .and_then(|bus| bus.name(NAME))
            .and_then(|bus| bus.serve_at(PATH, service))
            .and_then(|bus| bus.build());
        let connection = match connection {
            Ok(connection) => connection,
            Err(err) => {
                eprintln!("tau-shell: no notifications: {err}");
                return;
            }
        };
        let (tell, told) = channel();
        let _ = TELL.set(Mutex::new(tell));
        for what in told {
            let sent = match what {
                Tell::Closed { id, reason } => {
                    connection.emit_signal(None::<&str>, PATH, NAME, "NotificationClosed", &(id, reason))
                }
                Tell::Invoked { id, action } => {
                    connection.emit_signal(None::<&str>, PATH, NAME, "ActionInvoked", &(id, action))
                }
            };
            if let Err(err) = sent {
                eprintln!("tau-shell: {err}");
            }
        }
    });
    from
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_arrives_becomes_an_entry() {
        let entry = entry(
            7,
            "Firefox",
            "Download <b>done</b>",
            "file.zip &amp; more",
            &["default", "", "open", "Open", "folder", "Show Folder", "odd"],
            false,
            -1,
            100,
        );
        assert_eq!(entry.app, "firefox");
        assert_eq!(entry.title, "Download done");
        assert_eq!(entry.body, "file.zip & more");
        assert_eq!(entry.timeout, 5000);
        assert!(entry.has_default);
        let labels: Vec<&str> = entry.buttons.iter().map(|button| button.label.as_str()).collect();
        assert_eq!(labels, ["open", "show folder"]);
        assert_eq!(entry.buttons[1].id, "folder");
    }
}
