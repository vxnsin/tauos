//! What the bar shows, as it changes: the time, and the workspaces and focused window
//! Hyprland reports.

use std::time::Duration;

use chrono::{Local, Timelike};
use iced::futures::Stream;
use iced::futures::channel::mpsc::{UnboundedSender, unbounded};
use tau_hypr::Instance;

/// One workspace as the bar draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Workspace {
    pub id: i64,
    pub windows: i64,
}

/// The state of the desktop the bar cares about.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Desktop {
    pub workspaces: Vec<Workspace>,
    /// The id of the workspace in front.
    pub active: i64,
    /// The focused window's title. Empty on an empty workspace.
    pub title: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A new minute: the time and the date, as they are shown.
    Clock {
        time: String,
        date: String,
    },
    Desktop(Desktop),
}

fn clock(to: &UnboundedSender<Event>) {
    loop {
        let now = Local::now();
        let event = Event::Clock {
            time: now.format("%H:%M").to_string(),
            date: now.format("%a %-d %b").to_string(),
        };
        if to.unbounded_send(event).is_err() {
            return;
        }
        // until the minute turns, and a moment more so the new one is surely there
        std::thread::sleep(
            Duration::from_secs(u64::from(60 - now.second().min(59))) + Duration::from_millis(50),
        );
    }
}

/// Asks Hyprland for everything in [`Desktop`]. Special workspaces have negative ids and
/// are left out.
pub fn desktop(hyprland: &Instance) -> Result<Desktop, tau_hypr::Error> {
    let mut workspaces: Vec<Workspace> = hyprland
        .workspaces()?
        .into_iter()
        .filter(|workspace| workspace.id > 0)
        .map(|workspace| Workspace {
            id: workspace.id,
            windows: workspace.windows,
        })
        .collect();
    workspaces.sort_by_key(|workspace| workspace.id);
    let active = hyprland
        .monitors()?
        .into_iter()
        .find(|monitor| monitor.focused)
        .map_or(1, |monitor| monitor.active_workspace.id);
    let title = hyprland
        .active_window()?
        .map(|window| window.title)
        .unwrap_or_default();
    Ok(Desktop {
        workspaces,
        active,
        title,
    })
}

fn watch(to: &UnboundedSender<Event>) {
    let Ok(hyprland) = Instance::from_env() else {
        return;
    };
    let report = |hyprland: &Instance| match desktop(hyprland) {
        Ok(desktop) => to.unbounded_send(Event::Desktop(desktop)).is_ok(),
        Err(_) => true,
    };
    // The event socket first, so nothing that happens during the first look is missed
    let Ok(events) = hyprland.events() else {
        return;
    };
    if !report(&hyprland) {
        return;
    }
    for event in events {
        use tau_hypr::Event as E;
        let changes = matches!(
            event,
            Ok(E::Workspace { .. }
                | E::FocusedMonitor { .. }
                | E::ActiveWindow { .. }
                | E::OpenWindow { .. }
                | E::CloseWindow { .. }
                | E::MoveWindow { .. })
        );
        if changes && !report(&hyprland) {
            return;
        }
    }
}

/// Everything the bar is told, from now on. Each source has a thread of its own, because
/// Hyprland's sockets block.
pub fn feed() -> impl Stream<Item = Event> {
    let (to, from) = unbounded();
    let for_clock = to.clone();
    std::thread::spawn(move || clock(&for_clock));
    std::thread::spawn(move || watch(&to));
    from
}
