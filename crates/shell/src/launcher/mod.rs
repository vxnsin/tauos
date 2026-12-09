//! The launcher: a drawer out of the bottom of the frame with one field. What is typed
//! picks a mode by a sign or a word in front (`=` calculates, `>` runs a command, `/`
//! finds files …) and the rows below are that mode's. Super+Space opens it, Escape or
//! Super+Space again closes it.

pub mod bridges;
pub mod calc;
pub mod fuzzy;
pub mod query;
pub mod rows;
pub mod wall;

use std::collections::HashMap;
use std::path::PathBuf;

use iced::keyboard::Key;
use iced::keyboard::key::Named;
use iced::widget::{
    Column, Id, button, column, container, mouse_area, operation, rich_text, row, space, span, text,
};
use iced::{Alignment, Background, Border, Color, Fill, Size, Subscription, Task, event, keyboard};
use tau_ipc::Part;
use tau_ui::drawer::{Edge, Shape, Slide, drawer};
use tau_ui::widget::{app_tile, field, hint, icon};
use tau_ui::{Element, Look, control, font, icon_size, padding, radius, size, style};

use self::bridges::Extras;
use self::query::Kind;
use self::rows::{Act, Host, Lead, Open, Row, Tint};
use self::wall::Wall;
use crate::apps::{self, App};
use crate::power::End;
use crate::run;
use crate::wallpaper::{self, Scaling};

/// How wide the list is, and how many rows of it show.
const WIDTH: f32 = 684.0;
const ROWS: usize = 6;
const ROW: f32 = 56.0;
const ROW_GAP: f32 = 4.0;
const FOOTER: f32 = 16.0;

const SEARCH: &str = "search";

/// The drawer the launcher lives in while it shows a list: out of the bottom edge, in
/// the middle.
pub fn shape() -> Shape {
    let list = ROWS as f32 * ROW + (ROWS as f32 - 1.0) * ROW_GAP;
    let content = control::FIELD + 12.0 + list + 12.0 + FOOTER;
    Shape::new(
        Edge::Bottom,
        WIDTH + 2.0 * padding::DRAWER,
        content + 2.0 * padding::DRAWER,
    )
}

/// The size of the launcher's surface while it shows a list.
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
    /// How often each program was started from here, by its id.
    usage: HashMap<String, u32>,
    /// The file the counts are kept in. None for a made-up launcher.
    usage_file: Option<PathBuf>,
    /// The windows that are open, for "is this program running".
    windows: Vec<Open>,
    hosts: Vec<Host>,
    home: PathBuf,
    /// What the last search for files found, whether one is on its way, and a count of
    /// the searches so that an old one's answer is dropped.
    found: Vec<(PathBuf, bool)>,
    finding: bool,
    search: u64,
    /// The way to end the session that the next Enter carries out.
    armed: Option<End>,
    /// The rows for what is typed now.
    rows: Vec<Row>,
    /// The wallpapers, while that mode is on.
    wall: Option<Wall>,
    /// What the app bridges said when the launcher opened.
    extras: Extras,
    /// What the last search of Spotify found, whether one is on its way, and its number.
    music: Result<Vec<tau_ipc::Item>, String>,
    searching_music: bool,
    music_search: u64,
    /// Off for a made-up launcher, which must not start anything on the machine it is
    /// shown on.
    real: bool,
}

#[derive(Clone, Debug)]
pub enum Message {
    Query(String),
    /// Up or down in the list.
    Move(i32),
    /// The next mode, or the one before.
    Mode(i32),
    /// Enter on the picked row; `true` with Shift held.
    Run(bool),
    /// A click on a row.
    Pick(usize),
    /// The pointer is on a row.
    Over(usize),
    Close,
    /// The windows that are open were read.
    Windows(Vec<Open>),
    /// A search for files came back.
    Found(u64, Vec<(PathBuf, bool)>),
    /// The app bridges said what they have.
    Extras(Box<Extras>),
    /// A search of Spotify came back; None when a newer one replaced it.
    Music(u64, Option<Result<Vec<tau_ipc::Item>, String>>),
    /// Left or right, which only the wallpapers use.
    Side(i32),
    /// A wallpaper's small picture was read.
    Thumb(PathBuf, iced::widget::image::Handle),
    WallPick(usize),
    WallApply,
    /// Show only the pictures of the person's own folder, or all.
    WallOnly(bool),
    WallFit(Scaling),
    /// Open the folder the person's own pictures go into.
    WallFolder,
}

/// What the frame does after the launcher was told something.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    None,
    /// Take the launcher in.
    Close,
    /// Take it in and open another part of the desktop.
    Part(Part),
    /// Take it in and end the session or the machine.
    End(End),
    Sleep,
    /// Look for files, apart from the drawing: `find` with these arguments. The answer
    /// comes back as [`Message::Found`] with that number.
    Find(u64, Vec<String>),
    /// The wallpapers show now: the drawer is another size, and these pictures are
    /// wanted small, each back as a [`Message::Thumb`].
    Walls(Vec<PathBuf>),
    /// The list shows again: the drawer is its usual size.
    Resize,
    /// Put that behind the windows, and remember it.
    Wallpaper(wallpaper::State),
    /// Search Spotify apart from the drawing; the answer comes back as [`Message::Music`].
    SearchMusic(u64, String),
}

/// Puts the typing into the search field.
pub fn focus<Message: Send + 'static>() -> Task<Message> {
    operation::focus(Id::new(SEARCH))
}

/// The keys the launcher takes while it is out, also the ones the search field has taken
/// for itself.
pub fn keys() -> Subscription<Message> {
    event::listen_with(|event, status, _window| {
        let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
            return None;
        };
        match key {
            Key::Named(Named::Escape) => Some(Message::Close),
            Key::Named(Named::ArrowUp) => Some(Message::Move(-1)),
            Key::Named(Named::ArrowDown) => Some(Message::Move(1)),
            Key::Named(Named::ArrowLeft) => Some(Message::Side(-1)),
            Key::Named(Named::ArrowRight) => Some(Message::Side(1)),
            Key::Named(Named::Tab) => Some(Message::Mode(if modifiers.shift() { -1 } else { 1 })),
            // the field sends its own Run when Enter is pressed in it without Shift
            Key::Named(Named::Enter) if modifiers.shift() => Some(Message::Run(true)),
            Key::Named(Named::Enter) if status == event::Status::Ignored => Some(Message::Run(false)),
            _ => None,
        }
    })
}

/// The windows that are open now. Asks the compositor: not from the thread that draws.
pub fn windows() -> Vec<Open> {
    tau_hypr::Instance::from_env()
        .and_then(|hyprland| hyprland.clients())
        .unwrap_or_default()
        .into_iter()
        .filter(|client| client.mapped && !client.hidden)
        .map(|client| Open {
            address: client.address,
            class: client.class,
            title: client.title,
            focus: client.focus_history,
        })
        .collect()
}

/// Runs `find` and says what it found, each with whether it is a folder. Not from the
/// thread that draws.
pub fn find(args: &[String]) -> Vec<(PathBuf, bool)> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    run::said("find", &args, 4000)
        .unwrap_or_default()
        .lines()
        .take(400)
        .map(PathBuf::from)
        .map(|path| {
            let folder = path.is_dir();
            (path, folder)
        })
        .collect()
}

/// A command line with one word quoted for a shell.
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

impl Launcher {
    /// With the programs of this machine, as they are now.
    pub fn read(look: Look) -> Launcher {
        let paths = tau_config::Paths::from_env();
        let settings = paths
            .as_ref()
            .and_then(|paths| tau_config::Settings::load(&paths.settings()).ok())
            .unwrap_or_default();
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let mut launcher = Launcher::with(look, apps::list(&apps::dirs()), settings.terminal);
        launcher.hosts = std::fs::read_to_string(home.join(".ssh/config"))
            .map(|config| rows::hosts(&config))
            .unwrap_or_default();
        launcher.home = home;
        launcher.usage_file = paths.map(|paths| paths.state.join("launcher-usage.json"));
        launcher.usage = launcher
            .usage_file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        launcher.real = true;
        launcher.fill();
        launcher
    }

    /// A made-up one, for pictures and tests: it shows what it is given and starts nothing.
    pub fn with(look: Look, apps: Vec<App>, terminal: String) -> Launcher {
        let mut launcher = Launcher {
            look,
            apps,
            terminal,
            query: String::new(),
            selected: 0,
            usage: HashMap::new(),
            usage_file: None,
            windows: Vec::new(),
            hosts: Vec::new(),
            home: PathBuf::from("/home"),
            found: Vec::new(),
            finding: false,
            search: 0,
            armed: None,
            rows: Vec::new(),
            wall: None,
            extras: Extras::default(),
            music: Ok(Vec::new()),
            searching_music: false,
            music_search: 0,
            real: false,
        };
        launcher.fill();
        launcher
    }

    /// The mode what is typed is in.
    pub fn kind(&self) -> Kind {
        query::parse(&self.query).0
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// With made-up wallpapers, for pictures and tests.
    pub fn with_wall(mut self, wall: Wall) -> Launcher {
        self.query = "wall".to_string();
        self.wall = Some(wall);
        self
    }

    /// The drawer as large as what shows now.
    pub fn shape(&self) -> Shape {
        match &self.wall {
            Some(_) => Shape::new(
                Edge::Bottom,
                wall::WIDTH + 2.0 * padding::DRAWER,
                control::FIELD + 12.0 + wall::HEIGHT + 12.0 + FOOTER + 2.0 * padding::DRAWER,
            ),
            None => shape(),
        }
    }

    /// Goes into the wallpaper mode or out of it as what is typed says. Says what the
    /// frame has to do about it.
    fn walls(&mut self) -> Option<Action> {
        let (kind, rest) = query::parse(&self.query);
        match (kind == Kind::Wallpapers, &mut self.wall) {
            (true, Some(wall)) => {
                wall.word(&rest);
                None
            }
            (true, None) => {
                let in_use = if self.real {
                    wallpaper::State::load()
                } else {
                    wallpaper::State::default()
                };
                let items = if self.real {
                    let mut items = wallpaper::items(&wallpaper::folder());
                    // with the engine installed, what was picked in it is on offer too
                    if wallpaper::engine() {
                        items.insert(2, wallpaper::engine_item());
                    }
                    items
                } else {
                    wallpaper::items(std::path::Path::new("/nowhere"))
                };
                let mut wall = Wall::with(items, in_use);
                wall.word(&rest);
                let pictures = wall.pictures();
                self.wall = Some(wall);
                Some(Action::Walls(pictures))
            }
            (false, Some(_)) => {
                self.wall = None;
                Some(Action::Resize)
            }
            (false, None) => None,
        }
    }

    /// Works out the rows for what is typed now.
    fn fill(&mut self) {
        let (kind, rest) = query::parse(&self.query);
        self.rows = match kind {
            Kind::Apps => {
                let mut found = rows::apps(&rest, &self.apps, &self.usage, &self.windows);
                // the games of the library are programs too, once a name is typed
                if !rest.is_empty()
                    && let Some(games) = &self.extras.games
                {
                    found.extend(bridges::games(&rest, games).into_iter().take(4));
                }
                found
            }
            Kind::Spotify => bridges::spotify(
                &rest,
                self.extras.playback.as_ref(),
                &self.music,
                self.searching_music,
            ),
            Kind::Discord => bridges::discord(&rest, self.extras.discord.as_ref(), &self.extras.contacts),
            Kind::Games => match &self.extras.games {
                Some(games) if games.is_empty() => {
                    vec![Row::info(
                        "sports_esports",
                        "no games installed",
                        "the Steam library is empty",
                    )]
                }
                Some(games) => bridges::games(&rest, games),
                None => vec![Row::info(
                    "sports_esports",
                    "Steam is not connected",
                    "tau apps on steam sets it up",
                )],
            },
            Kind::Calculator => rows::calculator(&rest),
            Kind::Commands => rows::commands(&rest),
            Kind::Power => rows::power(&rest),
            Kind::Files => rows::files(&rest, &self.found, self.finding, &self.home),
            Kind::Ssh => rows::ssh(&rest, &self.hosts),
            Kind::Web => rows::web(&rest),
            Kind::Wallpapers => vec![Row::info("wallpaper", "wallpapers", "")],
        };
        if self.rows.is_empty() {
            self.rows.push(Row::info(
                "search_off",
                "nothing found",
                "try another word · tab switches the mode",
            ));
        }
        self.selected = self.selected.min(self.rows.len() - 1);
    }

    /// The index of the first row that shows: the list moves only as far as it must to
    /// keep the selected row in sight.
    fn first_shown(&self) -> usize {
        (self.selected + 1)
            .saturating_sub(ROWS)
            .min(self.rows.len().saturating_sub(ROWS))
    }

    /// The command line that starts a program, in a terminal if it needs one.
    fn command(&self, command: &str, terminal: bool) -> String {
        if terminal {
            format!("{} -e {command}", self.terminal)
        } else {
            command.to_string()
        }
    }

    /// Has the compositor start a command line, so that it does not end with the shell.
    fn start(&self, command: String) {
        if !self.real {
            return;
        }
        std::thread::spawn(move || match tau_hypr::Instance::from_env() {
            Ok(hyprland) => {
                let lua = format!(
                    "hl.dispatch(hl.dsp.exec_cmd({}))",
                    tau_hypr::lua::string(&command)
                );
                let _ = hyprland.eval(&lua);
            }
            Err(_) => run::start("sh", &["-c", &command]),
        });
    }

    /// One more start of that program, kept for the next time the list is ordered.
    fn count(&mut self, id: &str) {
        *self.usage.entry(id.to_string()).or_insert(0) += 1;
        if let (Some(file), Ok(text)) = (&self.usage_file, serde_json::to_string(&self.usage)) {
            let file = file.clone();
            std::thread::spawn(move || {
                if let Some(dir) = file.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::write(file, text);
            });
        }
    }

    /// Does what a row stands for.
    fn act(&mut self, act: Act) -> Action {
        match act {
            Act::None => Action::None,
            Act::Start {
                id,
                command,
                terminal,
            } => {
                self.count(&id);
                self.start(self.command(&command, terminal));
                Action::Close
            }
            Act::Fetch { id, address, .. } => {
                self.count(&id);
                if self.real {
                    // onto the workspace that shows, and in front
                    std::thread::spawn(move || {
                        if let Ok(hyprland) = tau_hypr::Instance::from_env() {
                            let window = tau_hypr::lua::window(&address);
                            let _ = hyprland.eval(&format!(
                                "hl.dispatch(hl.dsp.window.move({{ workspace = \"+0\", window = {window} }}))\nhl.dispatch(hl.dsp.focus({{ window = {window} }}))"
                            ));
                        }
                    });
                }
                Action::Close
            }
            Act::Copy(what) => {
                if self.real {
                    run::start("wl-copy", &["--", &what]);
                }
                Action::Close
            }
            Act::Query(query) => {
                self.query = query;
                self.selected = 0;
                self.fill();
                match self.walls() {
                    Some(action) => action,
                    None => self.sought(),
                }
            }
            Act::Part(part) => Action::Part(part),
            Act::Power(end) => {
                // the first Enter only arms it, the second one means it
                if self.armed == Some(end) {
                    return Action::End(end);
                }
                self.armed = Some(end);
                Action::None
            }
            Act::Sleep => Action::Sleep,
            Act::Terminal(command) => {
                let line = format!(
                    "{} -e sh -c {}",
                    self.terminal,
                    quoted(&format!("{command}; exec \"${{SHELL:-sh}}\""))
                );
                self.start(line);
                Action::Close
            }
            Act::Open(what) => {
                self.start(format!("xdg-open {}", quoted(&what)));
                Action::Close
            }
            Act::TerminalIn(folder) => {
                let line = format!(
                    "{} -e sh -c {}",
                    self.terminal,
                    quoted(&format!(
                        "cd {} && exec \"${{SHELL:-sh}}\"",
                        quoted(&folder.display().to_string())
                    ))
                );
                self.start(line);
                Action::Close
            }
            Act::Bridge(ask) => {
                if self.real {
                    std::thread::spawn(move || {
                        if let Err(err) = ask.send() {
                            eprintln!("tau-shell: {err}");
                        }
                    });
                }
                Action::Close
            }
        }
    }

    /// Starts a search for files when what is typed asks for one.
    fn sought(&mut self) -> Action {
        let (kind, rest) = query::parse(&self.query);
        if kind == Kind::Spotify {
            self.music_search += 1;
            self.music = Ok(Vec::new());
            self.searching_music = !rest.is_empty() && self.extras.playback.is_some();
            self.fill();
            return if self.searching_music {
                Action::SearchMusic(self.music_search, rest)
            } else {
                Action::None
            };
        }
        if kind != Kind::Files {
            return Action::None;
        }
        self.search += 1;
        self.found.clear();
        match rows::find_args(&self.home, &rest) {
            Some(args) => {
                self.finding = true;
                self.fill();
                Action::Find(self.search, args)
            }
            None => {
                self.finding = false;
                self.fill();
                Action::None
            }
        }
    }

    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::Query(query) => {
                self.query = query;
                self.selected = 0;
                self.armed = None;
                self.fill();
                if let Some(action) = self.walls() {
                    return action;
                }
                return self.sought();
            }
            Message::Move(by) if self.wall.is_some() => {
                // a row of the grid up or down
                if let Some(wall) = &mut self.wall {
                    wall.step(3 * by);
                }
            }
            Message::Side(by) => {
                if let Some(wall) = &mut self.wall {
                    wall.step(by);
                }
            }
            Message::Thumb(path, small) => {
                if let Some(wall) = &mut self.wall {
                    wall.thumb(path, small);
                }
            }
            Message::WallPick(place) => {
                if let Some(wall) = &mut self.wall {
                    wall.pick(place);
                }
            }
            Message::WallOnly(only) => {
                if let Some(wall) = &mut self.wall {
                    wall.only_folder(only);
                }
            }
            Message::WallApply => return self.apply_wall(),
            Message::WallFit(scaling) => {
                if let Some(wall) = &mut self.wall {
                    wall.in_use.scaling = scaling;
                    return Action::Wallpaper(wall.in_use.clone());
                }
            }
            Message::WallFolder => {
                let folder = wallpaper::folder();
                if self.real {
                    let _ = std::fs::create_dir_all(&folder);
                }
                self.start(format!("xdg-open {}", quoted(&folder.display().to_string())));
                return Action::Close;
            }
            Message::Move(by) => {
                // around the ends, and never onto a row that only says something
                let count = self.rows.len() as i64;
                self.selected = (self.selected as i64 + i64::from(by)).rem_euclid(count) as usize;
                self.armed = None;
            }
            Message::Mode(by) => {
                self.query = query::stepped(&self.query, by);
                self.selected = 0;
                self.armed = None;
                self.fill();
                if let Some(action) = self.walls() {
                    return action;
                }
                return self.sought();
            }
            Message::Over(index) => {
                if index < self.rows.len() && !self.rows[index].info && index != self.selected {
                    self.selected = index;
                    self.armed = None;
                }
            }
            Message::Run(_) if self.wall.is_some() => return self.apply_wall(),
            Message::Run(shift) => return self.run(self.selected, shift),
            Message::Pick(index) => {
                if index != self.selected {
                    self.armed = None;
                }
                self.selected = index.min(self.rows.len().saturating_sub(1));
                return self.run(self.selected, false);
            }
            Message::Close => return Action::Close,
            Message::Windows(windows) => {
                self.windows = windows;
                self.fill();
            }
            Message::Found(search, found) => {
                if search == self.search {
                    self.found = found;
                    self.finding = false;
                    self.fill();
                }
            }
            Message::Extras(extras) => {
                self.extras = *extras;
                self.fill();
                // a search typed before the bridges answered goes out now
                if self.kind() == Kind::Spotify && !self.searching_music {
                    return self.sought();
                }
            }
            Message::Music(search, Some(found)) => {
                if search == self.music_search {
                    self.music = found;
                    self.searching_music = false;
                    self.fill();
                }
            }
            Message::Music(_, None) => {}
        }
        Action::None
    }

    /// Puts the picked wallpaper behind the windows. The launcher stays open.
    fn apply_wall(&mut self) -> Action {
        let Some(wall) = &mut self.wall else {
            return Action::None;
        };
        let Some(source) = wall.picked().map(|item| item.source.clone()) else {
            return Action::None;
        };
        wall.in_use.source = source;
        Action::Wallpaper(wall.in_use.clone())
    }

    fn run(&mut self, index: usize, shift: bool) -> Action {
        let Some(row) = self.rows.get(index).filter(|row| !row.info) else {
            return Action::None;
        };
        let act = match (&row.shift, shift) {
            (Some(other), true) => other.clone(),
            _ => row.act.clone(),
        };
        self.act(act)
    }

    /// What the footer says on the right, and whether it warns.
    fn hint(&self) -> (String, bool) {
        if let Some(end) = self.armed {
            let name = match end {
                End::LogOut => "log out",
                End::Restart => "restart",
                End::ShutDown => "shut down",
            };
            return (format!("press enter again to {name}"), true);
        }
        match self.rows.get(self.selected) {
            Some(row) if !row.hint.is_empty() => (row.hint.to_string(), false),
            _ => ("↑↓ select · enter open · tab mode · esc close".to_string(), false),
        }
    }

    fn row_view<'a>(&'a self, index: usize, row: &'a Row) -> Element<'a, Message> {
        let selected = index == self.selected && !row.info;
        let lead: Element<'a, Message> = match &row.lead {
            Lead::App(name) => app_tile(name, control::APP_ICON).into(),
            Lead::Symbol(name, tint) => {
                let tint = *tint;
                let info = row.info;
                container(icon(*name).style(move |look: &Look| text::Style {
                    color: Some(match tint {
                        _ if info => look.dim,
                        Tint::Primary => look.primary,
                        Tint::Secondary => look.secondary,
                        Tint::Tertiary => look.tertiary,
                        Tint::Dim => look.dim,
                        Tint::Warn => look.warn,
                        Tint::Error => look.error,
                        Tint::Ok => look.ok,
                    }),
                }))
                .center(control::APP_ICON)
                .style(move |look: &Look| container::Style {
                    background: Some(Background::Color(if selected { look.surface } else { look.high })),
                    border: Border {
                        radius: radius::NORMAL.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into()
            }
        };
        // the letters that matched what was typed stand out
        let primary = self.look.primary;
        let dim = self.look.dim;
        let spans: Vec<text::Span<'a, ()>> = row
            .title
            .chars()
            .enumerate()
            .map(|(place, letter)| {
                let letter = span(letter.to_string());
                if row.matched.contains(&place) {
                    letter.color(primary).font(font::bold())
                } else if row.info {
                    letter.color(dim)
                } else {
                    letter
                }
            })
            .collect();
        let title = container(
            rich_text(spans)
                .font(font::strong())
                .size(size::NORMAL)
                .wrapping(text::Wrapping::None),
        )
        .height(20)
        .clip(true);
        let words = column![title]
            .push((!row.description.is_empty()).then(|| {
                container(hint(row.description.as_str()).wrapping(text::Wrapping::None))
                    .height(17)
                    .clip(true)
            }))
            .spacing(1)
            .width(Fill);
        let mut line = row![lead, words].spacing(14).align_y(Alignment::Center);
        if !row.category.is_empty() {
            line = line.push(
                text(row.category.as_str())
                    .size(size::TINY)
                    .style(style::text::dim),
            );
        }
        if selected {
            line = line.push(
                icon("keyboard_return")
                    .size(icon_size::SMALL)
                    .style(style::text::dim),
            );
        }
        let face = container(line)
            .center_y(Fill)
            .padding(iced::Padding::ZERO.left(10).right(14))
            .width(Fill)
            .height(ROW);
        if row.info {
            return container(face)
                .style(|_: &Look| container::Style::default())
                .into();
        }
        let pressed = button(face)
            .padding(0)
            .width(Fill)
            .height(ROW)
            .style(move |look: &Look, status| {
                // the picked row is filled like a selected list row; the others only
                // show the pointer
                let mut row = style::button::choice(selected, radius::MEDIUM)(look, status);
                if !selected && status == button::Status::Active {
                    row.background = Some(Background::Color(Color::TRANSPARENT));
                }
                row
            })
            .on_press(Message::Pick(index));
        mouse_area(pressed).on_enter(Message::Over(index)).into()
    }

    /// The launcher, as far out of the edge as `slide` is.
    pub fn view(&self, slide: &Slide) -> Element<'_, Message> {
        let kind = self.kind();
        let first = self.first_shown();
        let rows = self
            .rows
            .iter()
            .enumerate()
            .skip(first)
            .take(ROWS)
            .map(|(index, row)| self.row_view(index, row));
        let list: Element<'_, Message> = match &self.wall {
            Some(wall) => wall.view(),
            None => Column::with_children(rows).spacing(ROW_GAP).into(),
        };

        let chip = container(text(kind.chip()).size(size::TINY).style(style::text::dim))
            .center_y(28)
            .padding([0, 10])
            .style(style::container::chip);
        let search = container(
            row![
                icon(kind.icon()).style(style::text::dim),
                field("Search apps · > for commands · wall for wallpapers", &self.query)
                    .id(Id::new(SEARCH))
                    .padding(0)
                    .style(|look: &Look, status| {
                        // the pill around it is the field
                        let mut field = style::text_input::field(look, status);
                        field.background = Background::Color(Color::TRANSPARENT);
                        field
                    })
                    .on_input(Message::Query)
                    .on_submit(Message::Run(false)),
                chip,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .center_y(control::FIELD)
        .padding(iced::Padding::ZERO.left(18).right(12))
        .style(style::container::pill);

        let count = if self.rows.len() > ROWS {
            format!("{} / {}", self.selected + 1, self.rows.len())
        } else if self.query.is_empty() {
            "tab switches the mode".to_string()
        } else {
            String::new()
        };
        let (says, warns) = match &self.wall {
            Some(_) => (
                "←→↑↓ pick · enter apply · tab mode · esc close".to_string(),
                false,
            ),
            None => self.hint(),
        };
        let footer = container(
            row![
                text(count).size(size::TINY).style(style::text::dim),
                space().width(Fill),
                text(says).size(size::TINY).style(move |look: &Look| text::Style {
                    color: Some(if warns { look.warn } else { look.dim }),
                }),
            ]
            .align_y(Alignment::Center),
        )
        .padding([0, 8])
        .height(FOOTER);

        drawer(
            self.shape().sliding(slide),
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
            command: name.to_lowercase(),
            terminal,
            ..App::default()
        };
        let apps = ["Alacritty", "Files", "Firefox", "Htop", "Steam"]
            .into_iter()
            .map(|name| app(name, name == "Htop"))
            .collect();
        Launcher::with(Look::builtin(), apps, "kitty".to_string())
    }

    fn titles(launcher: &Launcher) -> Vec<&str> {
        launcher.rows().iter().map(|row| row.title.as_str()).collect()
    }

    #[test]
    fn typing_narrows_the_list_and_the_arrows_go_around_it() {
        let mut launcher = launcher();
        assert_eq!(launcher.rows().len(), 5);
        launcher.update(Message::Move(-1));
        assert_eq!(launcher.selected, 4, "up from the first is the last");
        launcher.update(Message::Move(1));
        assert_eq!(launcher.selected, 0);
        launcher.update(Message::Query("fi".into()));
        assert_eq!(titles(&launcher), ["Files", "Firefox"]);
        launcher.update(Message::Move(1));
        launcher.update(Message::Query("fir".into()));
        assert_eq!(launcher.selected, 0, "a new search starts at the top");
        launcher.update(Message::Query("zzz".into()));
        assert_eq!(titles(&launcher), ["nothing found"]);
        assert_eq!(
            launcher.update(Message::Run(false)),
            Action::None,
            "that row only says so"
        );
    }

    #[test]
    fn a_sign_in_front_changes_the_mode_and_tab_goes_through_them() {
        let mut launcher = launcher();
        launcher.update(Message::Query("= 6 * 7".into()));
        assert_eq!(
            (launcher.kind(), titles(&launcher)),
            (Kind::Calculator, vec!["6 * 7 = 42"])
        );
        assert_eq!(launcher.update(Message::Run(false)), Action::Close);
        launcher.update(Message::Query("st".into()));
        launcher.update(Message::Mode(1));
        assert_eq!(launcher.query, "=st");
        launcher.update(Message::Mode(-1));
        assert_eq!(
            (launcher.query.as_str(), titles(&launcher)),
            ("st", vec!["Steam"])
        );
    }

    #[test]
    fn enter_starts_a_program_and_counts_it() {
        let mut launcher = launcher();
        launcher.update(Message::Query("ste".into()));
        assert_eq!(launcher.update(Message::Run(false)), Action::Close);
        assert_eq!(launcher.usage.get("steam"), Some(&1));
        // what was started most comes first when nothing is typed
        launcher.update(Message::Query(String::new()));
        assert_eq!(titles(&launcher)[0], "Steam");
        assert_eq!(launcher.command("htop", true), "kitty -e htop");
        assert_eq!(launcher.update(Message::Close), Action::Close);
    }

    #[test]
    fn ending_the_session_takes_two_enters_on_the_same_row() {
        let mut launcher = launcher();
        launcher.update(Message::Query(":".into()));
        assert_eq!(titles(&launcher), ["logout", "suspend", "reboot", "shutdown"]);
        launcher.update(Message::Move(2));
        assert_eq!(launcher.update(Message::Run(false)), Action::None);
        assert_eq!(
            launcher.hint(),
            ("press enter again to restart".to_string(), true)
        );
        // moving away takes the arming back
        launcher.update(Message::Move(1));
        assert!(!launcher.hint().1);
        assert_eq!(
            launcher.update(Message::Run(false)),
            Action::None,
            "shutdown is only armed"
        );
        assert_eq!(launcher.update(Message::Run(false)), Action::End(End::ShutDown));
        launcher.update(Message::Query(":sus".into()));
        assert_eq!(launcher.update(Message::Run(false)), Action::Sleep);
    }

    #[test]
    fn commands_open_parts_and_files_are_searched_apart() {
        let mut launcher = launcher();
        launcher.update(Message::Query(">dash".into()));
        assert_eq!(
            launcher.update(Message::Run(false)),
            Action::Part(Part::Dashboard)
        );
        // the wallpaper command only changes what is typed
        launcher.update(Message::Query(">wallp".into()));
        assert_eq!(launcher.update(Message::Run(false)), Action::Walls(Vec::new()));
        assert_eq!(launcher.query, "wall");
        assert!(
            launcher.shape().along > shape().along,
            "the wallpapers need a wider drawer"
        );
        // there, the arrows pick and Enter applies without closing
        launcher.update(Message::Side(1));
        let Action::Wallpaper(state) = launcher.update(Message::Run(false)) else {
            panic!("a wallpaper is applied");
        };
        assert_eq!(state.source, wallpaper::Source::Plain);
        assert_eq!(launcher.update(Message::Query(String::new())), Action::Resize);
        assert_eq!(launcher.shape(), shape());

        let Action::Find(search, args) = launcher.update(Message::Query("/notes".into())) else {
            panic!("a search starts");
        };
        assert!(args.contains(&"*notes*".to_string()));
        assert_eq!(titles(&launcher), ["searching …"]);
        // an answer to an older search is dropped
        launcher.update(Message::Found(
            search - 1,
            vec![(PathBuf::from("/home/old"), false)],
        ));
        assert_eq!(titles(&launcher), ["searching …"]);
        launcher.update(Message::Found(
            search,
            vec![(PathBuf::from("/home/notes.txt"), false)],
        ));
        assert_eq!(titles(&launcher), ["notes.txt"]);
        assert_eq!(launcher.update(Message::Run(false)), Action::Close);
    }

    #[test]
    fn a_word_for_a_shell_is_quoted_whole() {
        assert_eq!(quoted("a b"), "'a b'");
        assert_eq!(quoted("it's"), "'it'\\''s'");
    }
}
