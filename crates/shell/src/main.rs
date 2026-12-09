// tau-shell: draws the desktop's own parts on Hyprland: the frame with the bar, which
// stays, and the drawers that come out of it. `tau shell` tells it what to open.

#[cfg(target_os = "linux")]
mod surfaces {
    use iced::Task;
    use iced::widget::{mouse_area, space};
    use iced::window::Id;
    use iced_exwlshell::actions::{ExWlShellCustomAction, ExWlShellCustomActionWithId, RegionActionCB};
    use iced_exwlshell::daemon;
    use iced_exwlshell::reexport::{
        Anchor, KeyboardInteractivity, Layer, LayerSize, Margin, NewLayerShellSettings,
    };
    use iced_exwlshell::settings::LayerShellSettings;
    use tau_ipc::{Part, ShellCall};
    use tau_shell::bar::Bar;
    use tau_shell::control::{self, ControlCenter, Facts};
    use tau_shell::dashboard::{self, Dashboard};
    use tau_shell::devices;
    use tau_shell::feed::Event;
    use tau_shell::hotkeys::{self, Hotkeys};
    use tau_shell::launcher::{self, Launcher};
    use tau_shell::notifications::{self, Effect, Notifications};
    use tau_shell::osd::{self, Osd};
    use tau_shell::performance;
    use tau_shell::power::{self, PowerMenu};
    use tau_shell::run::start;
    use tau_shell::wallpaper::{self, Source};
    use tau_shell::weather::{self, Report};
    use tau_ui::drawer::{Shape, Slide};
    use tau_ui::time::{Glide, beats};
    use tau_ui::{Element, frame, motion, radius};

    /// What the frame's process is told: what its parts are told, and what the layer shell
    /// needs to hear to open and close the surfaces around them.
    #[derive(Clone, Debug)]
    pub enum Message {
        Bar(tau_shell::bar::Message),
        Power(power::Message),
        Control(control::Message),
        Launcher(launcher::Message),
        Notes(notifications::Message),
        Dashboard(dashboard::Message),
        /// The weather service answered.
        Weather(Report),
        /// The wallpaper's picture was read, or could not be.
        Picture(std::path::PathBuf, Option<iced::widget::image::Handle>),
        Hotkeys(hotkeys::Message),
        /// The binds were read: the overlay can come.
        HotkeysRead(Option<Hotkeys>),
        /// The overlay that set off on that turn has faded.
        HotkeysGone(u64),
        /// Something is moving: draw again.
        Beat,
        /// A drawer that set off back in on that turn has had its time.
        Gone(Panel, u64),
        /// The time the volume line had since that change is over.
        OsdLapsed(u64),
        /// The volume line that set off back in on that turn has had its time.
        OsdGone(u64),
        /// A click beside what is out, or Escape: it closes.
        Dismiss,
        /// A surface is there.
        Shown(Id),
        /// Open a surface.
        Open {
            id: Id,
            settings: NewLayerShellSettings,
        },
        /// Take a surface away.
        Remove(Id),
        /// Say which part of a surface takes clicks.
        Input {
            id: Id,
            region: RegionActionCB,
        },
        /// Give a surface another size.
        Resize {
            id: Id,
            anchor: Anchor,
            size: LayerSize,
        },
        /// Say whether a surface takes the keyboard.
        Keyboard {
            id: Id,
            takes: KeyboardInteractivity,
        },
    }

    impl TryInto<ExWlShellCustomActionWithId> for Message {
        type Error = Message;

        fn try_into(self) -> Result<ExWlShellCustomActionWithId, Message> {
            match self {
                Message::Open { id, settings } => Ok(ExWlShellCustomActionWithId::new(
                    None,
                    ExWlShellCustomAction::NewLayerShell { settings, id },
                )),
                Message::Remove(id) => Ok(ExWlShellCustomActionWithId::new(
                    Some(id),
                    ExWlShellCustomAction::RemoveWindow,
                )),
                Message::Input { id, region } => Ok(ExWlShellCustomActionWithId::new(
                    Some(id),
                    ExWlShellCustomAction::SetInputRegion(region),
                )),
                Message::Resize { id, anchor, size } => Ok(ExWlShellCustomActionWithId::new(
                    Some(id),
                    ExWlShellCustomAction::LayoutChange { anchor, size },
                )),
                Message::Keyboard { id, takes } => Ok(ExWlShellCustomActionWithId::new(
                    Some(id),
                    ExWlShellCustomAction::KeyboardInteractivityChange(takes),
                )),
                other => Err(other),
            }
        }
    }

    /// The drawers that come out of the frame when asked. One is out at a time; the one
    /// before it may still be on its way back in.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Panel {
        Power,
        Control,
        Launcher,
        History,
        Dashboard,
    }

    const PANELS: [Panel; 5] = [
        Panel::Power,
        Panel::Control,
        Panel::Launcher,
        Panel::History,
        Panel::Dashboard,
    ];

    /// A drawer's surface, while it has one, and how far out it is.
    struct Drawer {
        surface: Option<Id>,
        slide: Slide,
        /// Counts its openings and closings, so that a wait that was overtaken by the next
        /// one does nothing.
        turn: u64,
    }

    impl Drawer {
        fn away() -> Drawer {
            Drawer {
                surface: None,
                slide: Slide::away(),
                turn: 0,
            }
        }
    }

    struct Frame {
        bar: Bar,
        /// The surface over the whole screen, once it is there.
        frame: Option<Id>,
        /// The four empty surfaces along the edges.
        zones: Vec<Id>,
        power: PowerMenu,
        /// There while it is out or on its way.
        control: Option<ControlCenter>,
        /// What was last heard of Wi-Fi, Bluetooth and game mode: asked again, apart from
        /// the drawing, each time the control center opens.
        facts: Facts,
        /// Read anew every time it opens.
        launcher: Option<Launcher>,
        /// One for each of [`PANELS`], in that order.
        /// There while it is out or on its way.
        dashboard: Option<Dashboard>,
        /// What is behind the windows, its surface, and the picture once it is read.
        wallpaper: wallpaper::State,
        /// None while the wallpaper engine draws there.
        backdrop: Option<Id>,
        picture: Option<(std::path::PathBuf, iced::widget::image::Handle)>,
        /// Whether the weather is asked for, of where and how often, and the last answer.
        weather: tau_config::Weather,
        report: Option<Report>,
        drawers: [Drawer; 5],
        /// The drawer that is out and takes clicks and keys.
        out: Option<Panel>,
        /// The see-through surface over the hole that catches the click beside it.
        catcher: Option<Id>,
        /// What programs have to say: the cards on the screen and the history.
        notes: Notifications,
        /// The surface the cards are on, while there are any.
        cards: Option<Id>,
        /// The line that says the volume changed.
        osd: Option<Osd>,
        osd_drawer: Drawer,
        /// The overlay with every key, while it shows: read anew each time.
        hotkeys: Option<Hotkeys>,
        hotkeys_surface: Option<Id>,
        /// How much of it shows, 0 to 1, and whether it is on its way out.
        hotkeys_shown: Glide,
        hotkeys_leaving: bool,
        hotkeys_turn: u64,
        started: std::time::Instant,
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
        (id, Task::done(Message::Open { id, settings }))
    }

    /// A message that arrives after `millis`.
    fn later(millis: u64, message: Message) -> Task<Message> {
        Task::perform(tau_ui::time::after(millis), move |()| message.clone())
    }

    /// Draws again and again for as long as something moves.
    fn moving(millis: u64) -> Task<Message> {
        Task::run(beats(millis + 60), |()| Message::Beat)
    }

    /// Reads the wallpaper's picture apart from the drawing, no larger than a large screen.
    fn read_picture(source: &Source) -> Task<Message> {
        let Source::File(path) = source else {
            return Task::none();
        };
        let path = path.clone();
        let read = path.clone();
        Task::perform(
            tau_ui::time::apart(move || wallpaper::decode(&read, 3840, 2160)),
            move |picture| Message::Picture(path.clone(), picture.flatten()),
        )
    }

    /// The surface behind every window, under everything else the desktop draws.
    fn behind() -> NewLayerShellSettings {
        NewLayerShellSettings {
            size: LayerSize::FILL,
            layer: Layer::Background,
            anchor: Anchor::all(),
            exclusive_zone: Some(-1),
            keyboard_interactivity: KeyboardInteractivity::None,
            events_transparent: true,
            namespace: Some("tau-wallpaper".to_string()),
            ..NewLayerShellSettings::default()
        }
    }

    /// The page color, with something in the middle of it.
    fn page<'a>(inside: Element<'a, Message>) -> Element<'a, Message> {
        iced::widget::container(inside)
            .center(iced::Fill)
            .style(tau_ui::style::container::page)
            .into()
    }

    /// Ends the session or the machine.
    fn end_with(end: power::End) {
        match end {
            power::End::LogOut => {
                std::thread::spawn(|| {
                    if let Ok(hyprland) = tau_hypr::Instance::from_env() {
                        let _ = hyprland.eval("hl.dispatch(hl.dsp.exit())");
                    }
                });
            }
            power::End::Restart => start("systemctl", &["reboot"]),
            power::End::ShutDown => start("systemctl", &["poweroff"]),
        }
    }

    /// Only the body of a drawer takes clicks; beside it they go to what lies under it.
    fn body_only(id: Id, shape: Shape) -> Task<Message> {
        let body = shape.body();
        Task::done(Message::Input {
            id,
            region: RegionActionCB::new(move |region| {
                let _ = region.add(
                    body.x as i32,
                    body.y as i32,
                    body.width as i32,
                    body.height as i32,
                );
            }),
        })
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
            // behind every window, under everything else the desktop draws
            let backdrop = Id::unique();
            let wallpaper = wallpaper::State::load();
            let mut opens = opens;
            let engine = wallpaper::engine();
            let here = wallpaper::drawn_here(&wallpaper, engine);
            if here {
                opens.push(Task::done(Message::Open {
                    id: backdrop,
                    settings: behind(),
                }));
                opens.push(read_picture(&wallpaper.source));
            }
            if engine {
                wallpaper::tell_engine(&wallpaper);
            }
            let frame = Frame {
                wallpaper,
                backdrop: here.then_some(backdrop),
                picture: None,
                bar: Bar::new(),
                frame: None,
                zones: ids,
                power: PowerMenu::default(),
                control: None,
                facts: Facts::default(),
                launcher: None,
                dashboard: None,
                weather: tau_shell::bar::settings().weather,
                report: None,
                drawers: std::array::from_fn(|_| Drawer::away()),
                notes: Notifications::new(),
                cards: None,
                out: None,
                catcher: None,
                osd: None,
                osd_drawer: Drawer::away(),
                hotkeys: None,
                hotkeys_surface: None,
                hotkeys_shown: Glide::at(0.0),
                hotkeys_leaving: false,
                hotkeys_turn: 0,
                started: std::time::Instant::now(),
            };
            (frame, Task::batch(opens))
        }

        /// The drawer whose surface this is.
        fn panel_on(&self, id: Id) -> Option<Panel> {
            PANELS
                .into_iter()
                .find(|panel| self.drawers[*panel as usize].surface == Some(id))
        }

        /// Whether a surface is one this program opened itself. The one it did not open is
        /// the frame, which the layer shell makes at the start.
        fn opened(&self, id: Id) -> bool {
            self.zones.contains(&id)
                || self.backdrop == Some(id)
                || self.catcher == Some(id)
                || self.osd_drawer.surface == Some(id)
                || self.hotkeys_surface == Some(id)
                || self.cards == Some(id)
                || self.panel_on(id).is_some()
        }

        /// The shape of a drawer that is all the way out.
        fn shape(&self, panel: Panel) -> Shape {
            match (panel, &self.control) {
                (Panel::Power, _) => power::shape(),
                (Panel::Control, Some(center)) => center.shape(),
                (Panel::Control, None) => {
                    ControlCenter::made_up(self.bar.status, None, None, None, None).shape()
                }
                (Panel::Launcher, _) => self
                    .launcher
                    .as_ref()
                    .map_or_else(launcher::shape, Launcher::shape),
                (Panel::History, _) => self.notes.shape(),
                (Panel::Dashboard, _) => self
                    .dashboard
                    .as_ref()
                    .map_or_else(|| Dashboard::new().shape(), Dashboard::shape),
            }
        }

        /// Brings a drawer out. Whatever else is out goes back in meanwhile.
        fn open(&mut self, panel: Panel) -> Task<Message> {
            let mut other = match self.out {
                Some(other) if other != panel => self.shut(other, true),
                _ => Task::none(),
            };
            // what is in it, and where on the hole's edge it comes out
            let (anchor, margin, namespace, keyboard) = match panel {
                Panel::Power => {
                    self.power.reset();
                    self.bar.power_open = true;
                    // under its button at the right end, as far from the hole's corner as
                    // the corner is round
                    let margin = Margin {
                        top: 0,
                        right: radius::HOLE as i32,
                        bottom: 0,
                        left: 0,
                    };
                    (
                        Anchor::Top | Anchor::Right,
                        margin,
                        "tau-menu",
                        KeyboardInteractivity::OnDemand,
                    )
                }
                Panel::Control => {
                    self.control = Some(
                        ControlCenter::open(self.bar.status, self.facts)
                            .with_devices(self.bar.peripherals.clone(), self.bar.batteries.clone())
                            .with_goxlr(self.bar.goxlr.clone()),
                    );
                    self.bar.control_open = true;
                    let asked = Task::perform(tau_ui::time::apart(Facts::read), |facts| {
                        Message::Control(control::Message::Facts(facts.unwrap_or_default()))
                    });
                    other = Task::batch([other, asked]);
                    let margin = Margin {
                        top: control::OFFSET as i32,
                        right: 0,
                        bottom: 0,
                        left: 0,
                    };
                    (
                        Anchor::Right | Anchor::Top,
                        margin,
                        "tau-control",
                        KeyboardInteractivity::OnDemand,
                    )
                }
                Panel::Launcher => {
                    self.launcher = Some(Launcher::read(self.bar.look.clone()));
                    // which programs run is asked of the compositor, apart from the drawing
                    let asked = Task::perform(tau_ui::time::apart(launcher::windows), |windows| {
                        Message::Launcher(launcher::Message::Windows(windows.unwrap_or_default()))
                    });
                    // and what Spotify, Discord and Steam have, of their bridges
                    let extras = Task::perform(tau_ui::time::apart(launcher::bridges::extras), |extras| {
                        Message::Launcher(launcher::Message::Extras(Box::new(extras.unwrap_or_default())))
                    });
                    other = Task::batch([other, asked, extras]);
                    let none = Margin {
                        top: 0,
                        right: 0,
                        bottom: 0,
                        left: 0,
                    };
                    // in the middle of the bottom edge; what is typed is for it alone
                    (
                        Anchor::Bottom,
                        none,
                        "tau-launcher",
                        KeyboardInteractivity::Exclusive,
                    )
                }
                Panel::Dashboard => {
                    self.dashboard = Some(Dashboard::new().weather(self.weather.on, self.report.clone()));
                    let none = Margin {
                        top: 0,
                        right: 0,
                        bottom: 0,
                        left: 0,
                    };
                    // under the clock, in the middle of the bar
                    (
                        Anchor::Top,
                        none,
                        "tau-dashboard",
                        KeyboardInteractivity::OnDemand,
                    )
                }
                Panel::History => {
                    // looking at it is seeing them all
                    self.notes.seen();
                    self.bar.missed = 0;
                    self.bar.history_open = true;
                    let margin = Margin {
                        top: notifications::OFFSET as i32,
                        right: 0,
                        bottom: 0,
                        left: 0,
                    };
                    (
                        Anchor::Right | Anchor::Top,
                        margin,
                        "tau-history",
                        KeyboardInteractivity::OnDemand,
                    )
                }
            };
            let size = self.shape(panel).surface();
            self.out = Some(panel);

            // First the surface that fills the hole and takes the click beside the drawer,
            // then the drawer, so that it lies on top
            let mut surfaces = Task::none();
            if self.catcher.is_none() {
                let id = Id::unique();
                self.catcher = Some(id);
                let settings = NewLayerShellSettings {
                    size: LayerSize::FILL,
                    layer: Layer::Top,
                    anchor: Anchor::all(),
                    exclusive_zone: Some(0),
                    keyboard_interactivity: KeyboardInteractivity::None,
                    namespace: Some("tau-catch".to_string()),
                    ..NewLayerShellSettings::default()
                };
                surfaces = surfaces.chain(Task::done(Message::Open { id, settings }));
            }
            let drawer = &mut self.drawers[panel as usize];
            // one that is still on its way in is left where it is: the new surface starts
            // as far out, and lies over the catcher
            if let Some(old) = drawer.surface.take() {
                surfaces = surfaces.chain(Task::done(Message::Remove(old)));
            }
            let id = Id::unique();
            drawer.surface = Some(id);
            drawer.turn += 1;
            let millis = drawer.slide.open();
            let settings = NewLayerShellSettings {
                size: LayerSize::px(size.width as u32, size.height as u32),
                layer: Layer::Top,
                anchor,
                exclusive_zone: Some(0),
                margin: Some(margin),
                keyboard_interactivity: keyboard,
                namespace: Some(namespace.to_string()),
                ..NewLayerShellSettings::default()
            };
            surfaces = surfaces.chain(Task::done(Message::Open { id, settings }));
            Task::batch([other, surfaces, moving(millis)])
        }

        /// Sends a drawer back in. Its surface goes when it has arrived.
        fn shut(&mut self, panel: Panel, keep_catcher: bool) -> Task<Message> {
            match panel {
                Panel::Power => self.bar.power_open = false,
                Panel::Control => self.bar.control_open = false,
                Panel::History => self.bar.history_open = false,
                Panel::Launcher | Panel::Dashboard => {}
            }
            if self.out == Some(panel) {
                self.out = None;
            }
            let mut tasks = Vec::new();
            if !keep_catcher && let Some(catcher) = self.catcher.take() {
                tasks.push(Task::done(Message::Remove(catcher)));
            }
            let drawer = &mut self.drawers[panel as usize];
            if let Some(id) = drawer.surface
                && !drawer.slide.is_closing()
            {
                drawer.turn += 1;
                let millis = drawer.slide.close();
                // what is typed from now on is for the windows again
                tasks.push(Task::done(Message::Keyboard {
                    id,
                    takes: KeyboardInteractivity::None,
                }));
                tasks.push(moving(millis));
                tasks.push(later(millis + 40, Message::Gone(panel, drawer.turn)));
            }
            Task::batch(tasks)
        }

        /// Takes in whatever is out.
        fn close(&mut self) -> Task<Message> {
            match self.out {
                Some(panel) => self.shut(panel, false),
                None => Task::none(),
            }
        }

        fn toggle(&mut self, panel: Panel) -> Task<Message> {
            if self.out == Some(panel) {
                self.close()
            } else {
                self.open(panel)
            }
        }

        /// Says that the volume changed, for a moment, out of the bottom edge.
        fn show_osd(&mut self, level: f32, muted: bool) -> Task<Message> {
            self.osd = Some(Osd {
                label: osd::output_name(),
                level,
                muted,
            });
            self.osd_drawer.turn += 1;
            let wait = later(osd::STAYS, Message::OsdLapsed(self.osd_drawer.turn));
            if self.osd_drawer.surface.is_some() {
                // it is there: if it was on its way back in, it turns around
                if !self.osd_drawer.slide.is_closing() {
                    return wait;
                }
                let millis = self.osd_drawer.slide.open();
                return Task::batch([wait, moving(millis)]);
            }
            let id = Id::unique();
            self.osd_drawer.surface = Some(id);
            let millis = self.osd_drawer.slide.open();
            let size = osd::shape().surface();
            let settings = NewLayerShellSettings {
                size: LayerSize::px(size.width as u32, size.height as u32),
                // over fullscreen windows too, and never in the way of a click
                layer: Layer::Overlay,
                anchor: Anchor::Bottom,
                exclusive_zone: Some(0),
                keyboard_interactivity: KeyboardInteractivity::None,
                events_transparent: true,
                namespace: Some("tau-osd".to_string()),
                ..NewLayerShellSettings::default()
            };
            Task::batch([Task::done(Message::Open { id, settings }), wait, moving(millis)])
        }

        /// Only the cards take clicks; between and beside them the windows do.
        fn cards_take_clicks(&self) -> Task<Message> {
            let Some(id) = self.cards else {
                return Task::none();
            };
            let places = self.notes.places();
            Task::done(Message::Input {
                id,
                region: RegionActionCB::new(move |region| {
                    for place in &places {
                        let _ = region.add(
                            place.x as i32,
                            place.y as i32,
                            place.width as i32,
                            place.height as i32,
                        );
                    }
                }),
            })
        }

        /// Does what the notifications asked for after they were told something.
        fn after(&mut self, effects: Vec<Effect>) -> Task<Message> {
            self.bar.missed = self.notes.missed;
            let mut tasks = Vec::new();
            for effect in effects {
                match effect {
                    Effect::After(millis, message) => tasks.push(later(millis, Message::Notes(message))),
                    Effect::Move(millis) => tasks.push(moving(millis)),
                    // the surface is as large as the cards on it: it comes with the
                    // first, changes with each, and goes with the last
                    Effect::Changed => {
                        let size = self.notes.surface();
                        let size = LayerSize::px(size.width as u32, size.height as u32);
                        let anchor = Anchor::Top | Anchor::Right;
                        match (self.cards, self.notes.any_cards()) {
                            (None, true) => {
                                let id = Id::unique();
                                self.cards = Some(id);
                                let settings = NewLayerShellSettings {
                                    size,
                                    // over fullscreen windows too
                                    layer: Layer::Overlay,
                                    anchor,
                                    exclusive_zone: Some(0),
                                    keyboard_interactivity: KeyboardInteractivity::None,
                                    namespace: Some("tau-notifications".to_string()),
                                    ..NewLayerShellSettings::default()
                                };
                                tasks.push(Task::done(Message::Open { id, settings }));
                            }
                            (Some(id), true) => tasks.push(
                                Task::done(Message::Resize { id, anchor, size })
                                    .chain(self.cards_take_clicks()),
                            ),
                            (Some(id), false) => {
                                self.cards = None;
                                tasks.push(Task::done(Message::Remove(id)));
                            }
                            (None, false) => {}
                        }
                    }
                }
            }
            Task::batch(tasks)
        }

        /// What is behind the windows.
        fn backdrop_view(&self) -> Element<'_, Message> {
            match (&self.wallpaper.source, &self.picture) {
                (Source::Glow, _) => tau_ui::backdrop::glows(),
                (Source::File(wanted), Some((path, picture))) if wanted == path => page(
                    iced::widget::image(picture.clone())
                        .width(iced::Fill)
                        .height(iced::Fill)
                        .content_fit(match self.wallpaper.scaling {
                            wallpaper::Scaling::Fill => iced::ContentFit::Cover,
                            wallpaper::Scaling::Fit => iced::ContentFit::Contain,
                        })
                        .into(),
                ),
                // the bare page, also while a picture is still being read
                _ => page(space().into()),
            }
        }

        /// Gives the control center's surface the size its drawer has now, if that is
        /// another than `before`: another tab, or devices that came or went.
        fn reshape_control(&self, before: Shape) -> Task<Message> {
            let (Some(center), Some(id)) = (&self.control, self.drawers[Panel::Control as usize].surface)
            else {
                return Task::none();
            };
            let shape = center.shape();
            if shape == before {
                return Task::none();
            }
            let size = shape.surface();
            Task::done(Message::Resize {
                id,
                anchor: Anchor::Right | Anchor::Top,
                size: LayerSize::px(size.width as u32, size.height as u32),
            })
            .chain(body_only(id, shape))
        }

        /// Gives the launcher's surface the size its drawer has now.
        fn resize_launcher(&self) -> Task<Message> {
            let (Some(launcher), Some(id)) = (&self.launcher, self.drawers[Panel::Launcher as usize].surface)
            else {
                return Task::none();
            };
            let shape = launcher.shape();
            let size = shape.surface();
            Task::done(Message::Resize {
                id,
                anchor: Anchor::Bottom,
                size: LayerSize::px(size.width as u32, size.height as u32),
            })
            .chain(body_only(id, shape))
        }

        /// Whether the overlay with every key is there to stay.
        fn hotkeys_out(&self) -> bool {
            self.hotkeys_surface.is_some() && !self.hotkeys_leaving
        }

        /// Shows every key over everything else, once the binds are read.
        fn open_hotkeys(&mut self) -> Task<Message> {
            self.hotkeys_turn += 1;
            Task::perform(tau_ui::time::apart(Hotkeys::read), Message::HotkeysRead)
        }

        fn close_hotkeys(&mut self) -> Task<Message> {
            if !self.hotkeys_out() {
                return Task::none();
            }
            self.hotkeys_leaving = true;
            self.hotkeys_turn += 1;
            self.hotkeys_shown.go(0.0, motion::SMALL, motion::ACCELERATE);
            Task::batch([
                moving(motion::SMALL),
                later(motion::SMALL + 40, Message::HotkeysGone(self.hotkeys_turn)),
            ])
        }

        /// What `tau shell` asked for.
        fn call(&mut self, call: ShellCall) -> Task<Message> {
            let panel = |part: Part| match part {
                Part::PowerMenu => Some(Panel::Power),
                Part::ControlCenter => Some(Panel::Control),
                Part::Launcher => Some(Panel::Launcher),
                Part::Notifications => Some(Panel::History),
                Part::Dashboard => Some(Panel::Dashboard),
                _ => None,
            };
            match call {
                ShellCall::Toggle(Part::Hotkeys) if self.hotkeys_out() => self.close_hotkeys(),
                ShellCall::Toggle(Part::Hotkeys) | ShellCall::Open(Part::Hotkeys) => {
                    if self.hotkeys_out() {
                        Task::none()
                    } else {
                        self.open_hotkeys()
                    }
                }
                ShellCall::Close(Part::Hotkeys) => self.close_hotkeys(),
                ShellCall::Reload => {
                    self.weather = tau_shell::bar::settings().weather;
                    if !self.weather.on {
                        self.report = None;
                    }
                    let reload = tau_shell::bar::Message::Feed(Event::Call(ShellCall::Reload));
                    self.bar.update(reload).map(Message::Bar)
                }
                ShellCall::Toggle(part) => panel(part).map_or_else(Task::none, |panel| self.toggle(panel)),
                ShellCall::Open(part) => match panel(part) {
                    Some(panel) if self.out != Some(panel) => self.open(panel),
                    _ => Task::none(),
                },
                ShellCall::Close(part) => match panel(part) {
                    Some(panel) if self.out == Some(panel) => self.close(),
                    _ => Task::none(),
                },
            }
        }

        fn update(&mut self, message: Message) -> Task<Message> {
            use tau_shell::bar::Message as FromBar;
            match message {
                Message::Bar(FromBar::Power) => self.toggle(Panel::Power),
                Message::Bar(FromBar::Control) => self.toggle(Panel::Control),
                Message::Bar(FromBar::Launcher) => self.toggle(Panel::Launcher),
                Message::Bar(FromBar::Bell) => self.toggle(Panel::History),
                Message::Bar(FromBar::Dashboard) => self.toggle(Panel::Dashboard),
                Message::Dashboard(message) if self.out == Some(Panel::Dashboard) => {
                    let Some(dashboard) = &mut self.dashboard else {
                        return Task::none();
                    };
                    match dashboard.update(message) {
                        dashboard::Action::None
                        | dashboard::Action::Performance(performance::Action::None) => Task::none(),
                        // another tab is as tall as it is: the surface follows at once
                        dashboard::Action::Resize => {
                            let shape = dashboard.shape();
                            let size = shape.surface();
                            match self.drawers[Panel::Dashboard as usize].surface {
                                Some(id) => Task::done(Message::Resize {
                                    id,
                                    anchor: Anchor::Top,
                                    size: LayerSize::px(size.width as u32, size.height as u32),
                                })
                                .chain(body_only(id, shape)),
                                None => Task::none(),
                            }
                        }
                        dashboard::Action::Performance(performance::Action::Wait(arming)) => later(
                            performance::ARMED_FOR,
                            Message::Dashboard(dashboard::Message::Performance(
                                performance::Message::Lapsed(arming),
                            )),
                        ),
                        dashboard::Action::Performance(performance::Action::Close(address)) => {
                            // the compositor is asked apart from the drawing
                            std::thread::spawn(move || {
                                if let Ok(hyprland) = tau_hypr::Instance::from_env() {
                                    let lua = format!(
                                        "hl.dispatch(hl.dsp.window.close({{ window = {} }}))",
                                        tau_hypr::lua::window(&address)
                                    );
                                    let _ = hyprland.eval(&lua);
                                }
                            });
                            Task::none()
                        }
                        // it is a setting: it stays on or off after the next start too
                        dashboard::Action::Weather(on) => {
                            self.weather.on = on;
                            if !on {
                                self.report = None;
                            }
                            std::thread::spawn(move || {
                                if let Some(paths) = tau_config::Paths::from_env() {
                                    let _ = tau_config::Settings::set(&paths.settings(), "weather.on", on);
                                }
                            });
                            Task::none()
                        }
                        dashboard::Action::Performance(performance::Action::Kill(pids)) => {
                            let pids: Vec<String> = pids.iter().map(u32::to_string).collect();
                            let mut args = vec!["-9"];
                            args.extend(pids.iter().map(String::as_str));
                            start("kill", &args);
                            Task::none()
                        }
                    }
                }
                Message::Dashboard(_) => Task::none(),
                Message::Picture(path, picture) => {
                    // only if it is still the one that is wanted
                    if self.wallpaper.source == Source::File(path.clone()) {
                        self.picture = picture.map(|picture| (path, picture));
                    }
                    Task::none()
                }
                Message::Weather(report) => {
                    if !self.weather.on {
                        return Task::none();
                    }
                    self.report = Some(report.clone());
                    self.update(Message::Dashboard(dashboard::Message::Report(report)))
                }
                Message::Notes(message) => {
                    let effects = self.notes.update(message);
                    self.after(effects)
                }
                Message::Bar(FromBar::Feed(Event::Call(call))) => self.call(call),
                Message::Bar(FromBar::Feed(Event::Goxlr(mixer))) => {
                    self.bar.goxlr = mixer.clone();
                    let Some(center) = &mut self.control else {
                        return Task::none();
                    };
                    let shape = center.shape();
                    center.follow_goxlr(mixer);
                    self.reshape_control(shape)
                }
                Message::Bar(FromBar::Feed(Event::Peripherals(list))) => {
                    let before = std::mem::replace(&mut self.bar.peripherals, list);
                    let alerts = devices::alerts(&before, &self.bar.peripherals, &self.bar.batteries);
                    let mut tasks: Vec<Task<Message>> = alerts
                        .into_iter()
                        .map(|alert| {
                            let heard =
                                tau_shell::bus::own("Battery", &alert.title, &alert.body, alert.critical);
                            Task::done(Message::Notes(notifications::Message::Heard(heard)))
                        })
                        .collect();
                    if let Some(center) = &mut self.control {
                        let shape = center.shape();
                        center.follow_devices(self.bar.peripherals.clone());
                        tasks.push(self.reshape_control(shape));
                    }
                    Task::batch(tasks)
                }
                Message::Bar(message) => {
                    let before = self.bar.status.volume;
                    // the clock's minute also makes the notifications' ages older
                    if matches!(message, FromBar::Feed(Event::Clock { .. })) {
                        self.notes.update(notifications::Message::Tick);
                    }
                    let mut task = self.bar.update(message).map(Message::Bar);
                    // A new volume shows as a line at the bottom. Not what the desktop
                    // settles on while it starts, and not while the control center, whose
                    // slider shows it anyway, is out
                    let settled = self.started.elapsed().as_millis() > u128::from(osd::QUIET_AT_START);
                    if let Some((level, muted)) = self.bar.status.volume
                        && before.is_some()
                        && before != self.bar.status.volume
                        && settled
                        && self.out != Some(Panel::Control)
                    {
                        task = Task::batch([task, self.show_osd(level, muted)]);
                    }
                    // an open control center shows the same network and sound as the bar
                    if let Some(center) = &mut self.control {
                        center.follow(self.bar.status);
                    }
                    task
                }
                Message::Beat => Task::none(),
                Message::Hotkeys(message) => {
                    let close = self
                        .hotkeys
                        .as_mut()
                        .is_some_and(|hotkeys| hotkeys.update(message));
                    if close { self.close_hotkeys() } else { Task::none() }
                }
                Message::HotkeysRead(read) => {
                    let Some(read) = read else {
                        return Task::none();
                    };
                    self.hotkeys = Some(read);
                    self.hotkeys_leaving = false;
                    self.hotkeys_shown.go(1.0, motion::MEDIUM, motion::DECELERATE);
                    if self.hotkeys_surface.is_some() {
                        return moving(motion::MEDIUM);
                    }
                    let id = Id::unique();
                    self.hotkeys_surface = Some(id);
                    let settings = NewLayerShellSettings {
                        size: LayerSize::FILL,
                        // over the frame and over fullscreen windows; the keys stay with
                        // the compositor
                        layer: Layer::Overlay,
                        anchor: Anchor::all(),
                        exclusive_zone: Some(-1),
                        keyboard_interactivity: KeyboardInteractivity::None,
                        namespace: Some("tau-hotkeys".to_string()),
                        ..NewLayerShellSettings::default()
                    };
                    Task::batch([Task::done(Message::Open { id, settings }), moving(motion::MEDIUM)])
                }
                Message::HotkeysGone(turn) if turn == self.hotkeys_turn && self.hotkeys_leaving => {
                    self.hotkeys = None;
                    self.hotkeys_leaving = false;
                    self.hotkeys_surface
                        .take()
                        .map_or_else(Task::none, |id| Task::done(Message::Remove(id)))
                }
                Message::HotkeysGone(_) => Task::none(),
                Message::Dismiss => self.close(),
                Message::Gone(panel, turn) => {
                    let drawer = &mut self.drawers[panel as usize];
                    if drawer.turn != turn || !drawer.slide.is_closing() {
                        return Task::none();
                    }
                    let surface = drawer.surface.take();
                    match panel {
                        Panel::Power => self.power.reset(),
                        Panel::Control => self.control = None,
                        Panel::Launcher => self.launcher = None,
                        Panel::History => {}
                        Panel::Dashboard => self.dashboard = None,
                    }
                    surface.map_or_else(Task::none, |id| Task::done(Message::Remove(id)))
                }
                Message::OsdLapsed(turn) if turn == self.osd_drawer.turn => {
                    let millis = self.osd_drawer.slide.close();
                    Task::batch([moving(millis), later(millis + 40, Message::OsdGone(turn))])
                }
                Message::OsdGone(turn)
                    if turn == self.osd_drawer.turn && self.osd_drawer.slide.is_closing() =>
                {
                    self.osd = None;
                    self.osd_drawer
                        .surface
                        .take()
                        .map_or_else(Task::none, |id| Task::done(Message::Remove(id)))
                }
                Message::OsdLapsed(_) | Message::OsdGone(_) => Task::none(),
                Message::Control(control::Message::Facts(facts)) => {
                    self.facts = facts;
                    if let Some(center) = &mut self.control {
                        center.update(control::Message::Facts(facts));
                    }
                    Task::none()
                }
                // the settings open in a window of their own, and the drawer goes back in
                Message::Control(control::Message::Settings) if self.out == Some(Panel::Control) => {
                    if let Some(center) = &mut self.control {
                        center.update(control::Message::Settings);
                    }
                    self.close()
                }
                // a drawer on its way back in no longer listens
                Message::Control(message) if self.out == Some(Panel::Control) => {
                    let Some(center) = &mut self.control else {
                        return Task::none();
                    };
                    let before = center.shape();
                    center.update(message);
                    self.reshape_control(before)
                }
                Message::Launcher(message) if self.out == Some(Panel::Launcher) => {
                    match self.launcher.as_mut().map(|launcher| launcher.update(message)) {
                        Some(launcher::Action::Close) => self.close(),
                        // the other part takes the launcher's place
                        Some(launcher::Action::Part(part)) => {
                            Task::batch([self.close(), self.call(ShellCall::Open(part))])
                        }
                        Some(launcher::Action::End(end)) => {
                            end_with(end);
                            self.close()
                        }
                        Some(launcher::Action::Sleep) => {
                            start("systemctl", &["suspend"]);
                            self.close()
                        }
                        // files are looked for apart from the drawing
                        Some(launcher::Action::Find(search, args)) => {
                            Task::perform(tau_ui::time::apart(move || launcher::find(&args)), move |found| {
                                Message::Launcher(launcher::Message::Found(search, found.unwrap_or_default()))
                            })
                        }
                        Some(launcher::Action::SearchMusic(search, words)) => Task::perform(
                            tau_ui::time::apart(move || launcher::bridges::search(search, words)),
                            move |found| Message::Launcher(launcher::Message::Music(search, found.flatten())),
                        ),
                        // the wallpapers need more room, and their pictures read small
                        Some(launcher::Action::Walls(pictures)) => Task::batch([
                            self.resize_launcher(),
                            Task::run(wallpaper::thumbs(pictures), |(path, small)| {
                                Message::Launcher(launcher::Message::Thumb(path, small))
                            }),
                        ]),
                        Some(launcher::Action::Resize) => self.resize_launcher(),
                        Some(launcher::Action::Wallpaper(state)) => {
                            let engine = wallpaper::engine();
                            let here = wallpaper::drawn_here(&state, engine);
                            let mut tasks = Vec::new();
                            // the surface behind the windows is there only while the
                            // desktop draws on it itself
                            match (here, self.backdrop) {
                                (true, None) => {
                                    let id = Id::unique();
                                    self.backdrop = Some(id);
                                    tasks.push(Task::done(Message::Open {
                                        id,
                                        settings: behind(),
                                    }));
                                }
                                (false, Some(id)) => {
                                    self.backdrop = None;
                                    self.picture = None;
                                    tasks.push(Task::done(Message::Remove(id)));
                                }
                                _ => {}
                            }
                            if here && self.wallpaper.source != state.source {
                                tasks.push(read_picture(&state.source));
                            }
                            if engine {
                                wallpaper::tell_engine(&state);
                            }
                            self.wallpaper = state;
                            self.wallpaper.save();
                            Task::batch(tasks)
                        }
                        Some(launcher::Action::None) | None => Task::none(),
                    }
                }
                Message::Power(message) if self.out == Some(Panel::Power) => match self.power.update(message)
                {
                    power::Action::None => Task::none(),
                    power::Action::Close => self.close(),
                    power::Action::Wait(arming) => {
                        later(power::ARMED_FOR, Message::Power(power::Message::Lapsed(arming)))
                    }
                    power::Action::Sleep => {
                        start("systemctl", &["suspend"]);
                        self.close()
                    }
                    power::Action::End(end) => {
                        end_with(end);
                        self.close()
                    }
                },
                Message::Control(_) | Message::Launcher(_) | Message::Power(_) => Task::none(),
                // The frame covers the whole screen, but only its top edge, the bar, takes
                // clicks: everything else goes through to the windows in the hole
                Message::Shown(id) if self.frame.is_none() && !self.opened(id) => {
                    self.frame = Some(id);
                    Task::done(Message::Input {
                        id,
                        region: RegionActionCB::new(|region| {
                            let width = region.surface_width() as i32;
                            let _ = region.add(0, 0, width, frame::BAR as i32);
                        }),
                    })
                }
                Message::Shown(id) if self.cards == Some(id) => self.cards_take_clicks(),
                Message::Shown(id) => match self.panel_on(id) {
                    // the launcher's field takes the typing as soon as it is there
                    Some(Panel::Launcher) => {
                        Task::batch([body_only(id, self.shape(Panel::Launcher)), launcher::focus()])
                    }
                    Some(panel) => body_only(id, self.shape(panel)),
                    None => Task::none(),
                },
                Message::Open { .. }
                | Message::Resize { .. }
                | Message::Remove(_)
                | Message::Input { .. }
                | Message::Keyboard { .. } => Task::none(),
            }
        }

        fn view(&self, window: Id) -> Element<'_, Message> {
            if let Some(panel) = self.panel_on(window) {
                let slide = &self.drawers[panel as usize].slide;
                if let (Panel::Dashboard, Some(dashboard)) = (panel, &self.dashboard) {
                    return dashboard.view(slide).map(Message::Dashboard);
                }
                return match (panel, &self.control, &self.launcher) {
                    (Panel::History, _, _) => self.notes.history_view(slide).map(Message::Notes),
                    (Panel::Power, _, _) => self.power.view(slide).map(Message::Power),
                    (Panel::Control, Some(center), _) => center.view(slide).map(Message::Control),
                    (Panel::Launcher, _, Some(launcher)) => launcher.view(slide).map(Message::Launcher),
                    _ => space().into(),
                };
            }
            if self.catcher == Some(window) {
                return mouse_area(space().width(iced::Fill).height(iced::Fill))
                    .on_press(Message::Dismiss)
                    .into();
            }
            if self.cards == Some(window) {
                return self.notes.cards().map(Message::Notes);
            }
            if self.hotkeys_surface == Some(window) {
                return match &self.hotkeys {
                    Some(hotkeys) => hotkeys.view(self.hotkeys_shown.value()).map(Message::Hotkeys),
                    None => space().into(),
                };
            }
            if self.osd_drawer.surface == Some(window) {
                return match &self.osd {
                    Some(osd) => osd.view(&self.osd_drawer.slide),
                    None => space().into(),
                };
            }
            if self.backdrop == Some(window) {
                return self.backdrop_view();
            }
            if self.zones.contains(&window) {
                space().into()
            } else {
                tau_shell::frame::view(&self.bar).map(Message::Bar)
            }
        }

        fn subscription(&self) -> iced::Subscription<Message> {
            let heard = iced::Subscription::run(tau_shell::bus::heard)
                .map(|heard| Message::Notes(notifications::Message::Heard(heard)));
            let mut always = vec![self.bar.subscription().map(Message::Bar), heard];
            // the weather is asked for only while its setting is on
            if self.weather.on {
                let asking: weather::Asking = (self.weather.city.clone(), self.weather.every);
                always.push(iced::Subscription::run_with(asking, weather::watch).map(Message::Weather));
            }
            let bar = iced::Subscription::batch(always);
            match self.out {
                None => bar,
                // the launcher has keys of its own, Escape among them
                Some(Panel::Launcher) => {
                    iced::Subscription::batch([bar, launcher::keys().map(Message::Launcher)])
                }
                // Escape closes what is out, whichever surface has the keyboard
                Some(panel) => {
                    let escape = iced::event::listen_with(|event, _status, _window| match event {
                        iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                            key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                            ..
                        }) => Some(Message::Dismiss),
                        _ => None,
                    });
                    // the dashboard reads the machine and the players only while it is out
                    match (panel, &self.dashboard) {
                        (Panel::Dashboard, Some(dashboard)) => iced::Subscription::batch([
                            bar,
                            escape,
                            dashboard.subscription().map(Message::Dashboard),
                        ]),
                        // what plays where, only while the control center is out
                        (Panel::Control, _) => iced::Subscription::batch([
                            bar,
                            escape,
                            iced::Subscription::run(tau_shell::sound::watch)
                                .map(|sound| Message::Control(control::Message::Sound(sound))),
                        ]),
                        _ => iced::Subscription::batch([bar, escape]),
                    }
                }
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
            .subscription(Frame::subscription)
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
}

#[cfg(target_os = "linux")]
fn main() {
    if let Some(other) = std::env::args().nth(1) {
        eprintln!("tau-shell: there is no {other}. It takes no arguments; `tau shell` talks to it.");
        std::process::exit(2);
    }
    if let Err(err) = surfaces::frame() {
        eprintln!("tau-shell: {err}");
        std::process::exit(1);
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("tau-shell draws on Wayland, which this system does not have");
    std::process::exit(1);
}
