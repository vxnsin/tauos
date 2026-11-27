/// A line from the event socket. Only the events the desktop acts on have a shape of their
/// own; the rest arrive as [`Event::Other`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The focused workspace changed.
    Workspace {
        id: String,
        name: String,
    },
    FocusedMonitor {
        monitor: String,
        workspace: String,
    },
    ActiveWindow {
        address: String,
    },
    OpenWindow {
        address: String,
        workspace: String,
        class: String,
        title: String,
    },
    CloseWindow {
        address: String,
    },
    MoveWindow {
        address: String,
        workspace: String,
    },
    Fullscreen(bool),
    Floating {
        address: String,
        floating: bool,
    },
    Minimized {
        address: String,
        minimized: bool,
    },
    MonitorAdded {
        name: String,
    },
    MonitorRemoved {
        name: String,
    },
    ConfigReloaded,
    Other {
        name: String,
        data: String,
    },
}

impl Event {
    /// Parses `NAME>>DATA`. A line without `>>` is not an event.
    pub fn parse(line: &str) -> Option<Event> {
        let (name, data) = line.trim_end_matches(['\r', '\n']).split_once(">>")?;
        // Addresses come without the 0x that every other place uses
        let address = |raw: &str| format!("0x{raw}");
        // The last field may hold commas itself (a window title), so never split further
        let fields = |n: usize| -> Vec<&str> { data.splitn(n, ',').collect() };
        let other = || Event::Other {
            name: name.to_string(),
            data: data.to_string(),
        };

        Some(match name {
            "workspacev2" => match fields(2)[..] {
                [id, name] => Event::Workspace {
                    id: id.to_string(),
                    name: name.to_string(),
                },
                _ => other(),
            },
            "focusedmon" => match fields(2)[..] {
                [monitor, workspace] => Event::FocusedMonitor {
                    monitor: monitor.to_string(),
                    workspace: workspace.to_string(),
                },
                _ => other(),
            },
            "activewindowv2" => Event::ActiveWindow {
                address: address(data),
            },
            "openwindow" => match fields(4)[..] {
                [addr, workspace, class, title] => Event::OpenWindow {
                    address: address(addr),
                    workspace: workspace.to_string(),
                    class: class.to_string(),
                    title: title.to_string(),
                },
                _ => other(),
            },
            "closewindow" => Event::CloseWindow {
                address: address(data),
            },
            "movewindow" => match fields(2)[..] {
                [addr, workspace] => Event::MoveWindow {
                    address: address(addr),
                    workspace: workspace.to_string(),
                },
                _ => other(),
            },
            "fullscreen" => Event::Fullscreen(data == "1"),
            "changefloatingmode" => match fields(2)[..] {
                [addr, floating] => Event::Floating {
                    address: address(addr),
                    floating: floating == "1",
                },
                _ => other(),
            },
            "minimized" => match fields(2)[..] {
                [addr, minimized] => Event::Minimized {
                    address: address(addr),
                    minimized: minimized == "1",
                },
                _ => other(),
            },
            "monitoradded" => Event::MonitorAdded {
                name: data.to_string(),
            },
            "monitorremoved" => Event::MonitorRemoved {
                name: data.to_string(),
            },
            "configreloaded" => Event::ConfigReloaded,
            _ => other(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_events_the_desktop_needs() {
        assert_eq!(
            Event::parse("openwindow>>55d0c0,1,zen,Mail, inbox, 3 new\n"),
            Some(Event::OpenWindow {
                address: "0x55d0c0".into(),
                workspace: "1".into(),
                class: "zen".into(),
                title: "Mail, inbox, 3 new".into(),
            })
        );
        assert_eq!(
            Event::parse("closewindow>>55d0c0"),
            Some(Event::CloseWindow {
                address: "0x55d0c0".into()
            })
        );
        assert_eq!(Event::parse("fullscreen>>1"), Some(Event::Fullscreen(true)));
        assert_eq!(
            Event::parse("changefloatingmode>>55d0c0,0"),
            Some(Event::Floating {
                address: "0x55d0c0".into(),
                floating: false
            })
        );
        assert_eq!(Event::parse("configreloaded>>"), Some(Event::ConfigReloaded));
        assert_eq!(
            Event::parse("workspacev2>>3,name, with comma"),
            Some(Event::Workspace {
                id: "3".into(),
                name: "name, with comma".into()
            })
        );
    }

    #[test]
    fn keeps_what_it_does_not_know_and_drops_what_is_no_event() {
        assert_eq!(
            Event::parse("submap>>resize"),
            Some(Event::Other {
                name: "submap".into(),
                data: "resize".into()
            })
        );
        assert_eq!(
            Event::parse("openwindow>>55d0c0,1"),
            Some(Event::Other {
                name: "openwindow".into(),
                data: "55d0c0,1".into()
            })
        );
        assert_eq!(Event::parse("not an event"), None);
    }
}
