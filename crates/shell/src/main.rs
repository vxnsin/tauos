// tau-shell: draws the desktop's own parts on Hyprland. Without an argument that is the
// frame with the bar, which stays; `tau-shell launcher` opens the launcher, or closes the one that is open.

#[cfg(target_os = "linux")]
mod surfaces {
    use iced::Task;
    use iced::widget::space;
    use iced::window::Id;
    use iced_exwlshell::actions::{ExWlShellCustomAction, ExWlShellCustomActionWithId, RegionActionCB};
    use iced_exwlshell::daemon;
    use iced_exwlshell::layershell::application;
    use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize, NewLayerShellSettings};
    use iced_exwlshell::settings::LayerShellSettings;
    use tau_shell::bar::Bar;
    use tau_shell::launcher::{Launcher, surface};
    use tau_ui::{Element, frame};

    /// What the frame's process is told: what the bar is told, and what the layer shell
    /// needs to hear to open the surfaces around it.
    #[derive(Clone, Debug)]
    pub enum Message {
        Bar(tau_shell::bar::Message),
        /// A surface is there.
        Shown(Id),
        /// Open one of the surfaces that keep the windows off an edge.
        Zone {
            id: Id,
            settings: NewLayerShellSettings,
        },
        /// Say which part of a surface takes clicks.
        Input {
            id: Id,
            region: RegionActionCB,
        },
    }

    impl TryInto<ExWlShellCustomActionWithId> for Message {
        type Error = Message;

        fn try_into(self) -> Result<ExWlShellCustomActionWithId, Message> {
            match self {
                Message::Zone { id, settings } => Ok(ExWlShellCustomActionWithId::new(
                    None,
                    ExWlShellCustomAction::NewLayerShell { settings, id },
                )),
                Message::Input { id, region } => Ok(ExWlShellCustomActionWithId::new(
                    Some(id),
                    ExWlShellCustomAction::SetInputRegion(region),
                )),
                other => Err(other),
            }
        }
    }

    struct Frame {
        bar: Bar,
        /// The four empty surfaces along the edges.
        zones: Vec<Id>,
    }

    /// One of the four surfaces that reserve an edge: `thickness` deep, nothing drawn,
    /// nothing clicked.
    fn zone(anchor: Anchor, thickness: f32) -> (Id, Task<Message>) {
        let id = Id::unique();
        let across = anchor.contains(Anchor::Left) && anchor.contains(Anchor::Right);
        let settings = NewLayerShellSettings {
            size: if across {
                LayerSize::fill_width(thickness as u32)
            } else {
                LayerSize::fill_height(thickness as u32)
            },
            layer: Layer::Top,
            anchor,
            exclusive_zone: Some(thickness as i32),
            keyboard_interactivity: KeyboardInteractivity::None,
            events_transparent: true,
            namespace: Some("tau-zone".to_string()),
            ..NewLayerShellSettings::default()
        };
        (id, Task::done(Message::Zone { id, settings }))
    }

    impl Frame {
        fn boot() -> (Frame, Task<Message>) {
            let sides = Anchor::Left | Anchor::Right;
            let ends = Anchor::Top | Anchor::Bottom;
            let (ids, opens): (Vec<Id>, Vec<Task<Message>>) = [
                zone(Anchor::Top | sides, frame::BAR),
                zone(Anchor::Bottom | sides, frame::BORDER),
                zone(Anchor::Left | ends, frame::BORDER),
                zone(Anchor::Right | ends, frame::BORDER),
            ]
            .into_iter()
            .unzip();
            let frame = Frame {
                bar: Bar::new(),
                zones: ids,
            };
            (frame, Task::batch(opens))
        }

        fn update(&mut self, message: Message) -> Task<Message> {
            match message {
                Message::Bar(message) => self.bar.update(message).map(Message::Bar),
                // The frame covers the whole screen, but only its top edge, the bar, takes
                // clicks: everything else goes through to the windows in the hole
                Message::Shown(id) if !self.zones.contains(&id) => Task::done(Message::Input {
                    id,
                    region: RegionActionCB::new(|region| {
                        let width = region.surface_width() as i32;
                        let _ = region.add(0, 0, width, frame::BAR as i32);
                    }),
                }),
                Message::Shown(_) | Message::Zone { .. } | Message::Input { .. } => Task::none(),
            }
        }

        fn view(&self, window: Id) -> Element<'_, Message> {
            if self.zones.contains(&window) {
                space().into()
            } else {
                tau_shell::frame::view(&self.bar).map(Message::Bar)
            }
        }
    }

    pub fn frame() -> Result<(), iced_exwlshell::Error> {
        daemon(Frame::boot, "tau-frame", Frame::update, Frame::view)
            .theme(|frame: &Frame, _| frame.bar.look.clone())
            // only what is drawn shows: the hole is see-through
            .style(|_, look| iced::theme::Style {
                background_color: iced::Color::TRANSPARENT,
                text_color: look.text,
            })
            .subscription(|frame: &Frame| frame.bar.subscription().map(Message::Bar))
            .on_new_shell(|shell| Some(Message::Shown(shell.window)))
            .default_font(tau_ui::font::ui())
            .layer_settings(LayerShellSettings {
                anchor: Anchor::all(),
                layer: Layer::Top,
                // -1: it lies over the zones instead of being pushed aside by them
                exclusive_zone: -1,
                size: LayerSize::FILL,
                keyboard_interactivity: KeyboardInteractivity::None,
                ..LayerShellSettings::default()
            })
            .run()
    }

    /// The launcher that is open, by the process id it left in a file.
    fn open_launcher(note: &std::path::Path) -> Option<u32> {
        let pid: u32 = std::fs::read_to_string(note).ok()?.trim().parse().ok()?;
        let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
        (name.trim() == "tau-shell").then_some(pid)
    }

    pub fn launcher() -> Result<(), iced_exwlshell::Error> {
        // The key that opens it also closes it: a second launcher ends the first and goes
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into());
        let note = std::path::PathBuf::from(runtime).join("tau-launcher.pid");
        if let Some(pid) = open_launcher(&note) {
            let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
            let _ = std::fs::remove_file(&note);
            return Ok(());
        }
        let _ = std::fs::write(&note, std::process::id().to_string());

        application(Launcher::boot, "tau-launcher", Launcher::update, Launcher::view)
            .theme(|launcher: &Launcher| launcher.look.clone())
            // only the drawer's shape shows, what is around it stays clear
            .style(|_, look| iced::theme::Style {
                background_color: iced::Color::TRANSPARENT,
                text_color: look.text,
            })
            .subscription(Launcher::subscription)
            .default_font(tau_ui::font::ui())
            .layer_settings(LayerShellSettings {
                // out of the bottom edge of the hole, in its middle
                anchor: Anchor::Bottom,
                layer: Layer::Overlay,
                exclusive_zone: 0,
                size: LayerSize::px(surface().width as u32, surface().height as u32),
                keyboard_interactivity: KeyboardInteractivity::Exclusive,
                ..LayerShellSettings::default()
            })
            .run()
    }
}

#[cfg(target_os = "linux")]
fn main() {
    let result = match std::env::args().nth(1).as_deref() {
        None => surfaces::frame(),
        Some("launcher") => surfaces::launcher(),
        Some(other) => {
            eprintln!("tau-shell: there is no {other}. It takes nothing, or launcher.");
            std::process::exit(2);
        }
    };
    if let Err(err) = result {
        eprintln!("tau-shell: {err}");
        std::process::exit(1);
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("tau-shell draws on Wayland, which this system does not have");
    std::process::exit(1);
}
