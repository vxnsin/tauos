//! The installer as a window: a page per question, then the install with its progress.

pub mod icons;
mod places;
mod view;
pub use view::view;
pub mod work;

use iced::keyboard::key::Named;
use iced::keyboard::{self, Key};
use iced::widget::{Id, operation};
use iced::{Subscription, Task};
use tau_theme::{Picks, Theme};
use tau_ui::Look;

use crate::{Answers, Bootloader, Disk, DiskKind, Filesystem, Firmware, Gpu, Plan, Problem, System, steps};

/// How many lines of what the commands print are kept to look at.
const LOG_LINES: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Page {
    /// Simple or custom.
    Welcome,
    Keyboard,
    Region,
    Disk,
    User,
    Desktop,
    Programs,
    Summary,
    Install,
    Done,
}

impl Page {
    /// The pages with questions, in order.
    pub const QUESTIONS: [Page; 7] = [
        Page::Keyboard,
        Page::Region,
        Page::Disk,
        Page::User,
        Page::Desktop,
        Page::Programs,
        Page::Summary,
    ];
}

/// How much the installer asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The keyboard, the user, the disk and the programs; the rest is what is recommended.
    Simple,
    /// Every question.
    Custom,
}

impl Mode {
    /// The pages asked, in order. Language and time follow the keyboard where they are not
    /// asked, and the colors stay the default theme's.
    pub fn pages(self) -> &'static [Page] {
        match self {
            Mode::Simple => &[
                Page::Keyboard,
                Page::User,
                Page::Disk,
                Page::Programs,
                Page::Summary,
            ],
            Mode::Custom => &[
                Page::Keyboard,
                Page::Region,
                Page::Disk,
                Page::User,
                Page::Desktop,
                Page::Programs,
                Page::Summary,
            ],
        }
    }
}

/// One of the four colors picked by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Background,
    Primary,
    Secondary,
    Accent,
}

impl Slot {
    pub const ALL: [Slot; 4] = [Slot::Background, Slot::Primary, Slot::Secondary, Slot::Accent];

    pub fn of(self, picks: &Picks) -> tau_theme::Color {
        match self {
            Slot::Background => picks.background,
            Slot::Primary => picks.primary,
            Slot::Secondary => picks.secondary,
            Slot::Accent => picks.accent,
        }
    }

    fn set(self, picks: &mut Picks, color: tau_theme::Color) {
        match self {
            Slot::Background => picks.background = color,
            Slot::Primary => picks.primary = color,
            Slot::Secondary => picks.secondary = color,
            Slot::Accent => picks.accent = color,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Next,
    Back,
    /// Up or down in the page's list.
    Move(i32),
    Focus {
        back: bool,
    },
    Keyboard(usize),
    Try(String),
    Language(usize),
    ZoneSearch(String),
    Zone(String),
    Disk(String),
    Filesystem(Filesystem),
    Bootloader(Bootloader),
    Encrypt(bool),
    Passphrase(String),
    PassphraseAgain(String),
    User(String),
    Password(String),
    PasswordAgain(String),
    Hostname(String),
    Autologin(bool),
    Theme(usize),
    /// Colors picked by hand instead of a theme.
    OwnColors,
    Pick(Slot, tau_theme::Color),
    /// What is typed into a color's field; it counts once it is `#rrggbb`.
    Hex(Slot, String),
    Games(bool),
    Terminal(&'static str),
    Browser(&'static str),
    /// Takes a program if it is not taken yet, and drops it if it is.
    Program(&'static str),
    Profile(&'static str),
    /// Simple or custom, from the first page.
    Mode(Mode),
    /// Shows the browser, terminal and Steam in the simple install.
    Basics,
    /// A program's version, like Java 21.
    Version(&'static str, &'static str),
    /// A frame drawn while something moves.
    Frame(iced::time::Instant),
    StoreSearch(String),
    /// What the repositories have for a search, which may be an older one by now.
    Found(String, Vec<work::Found>),
    /// Takes a package by its name if it is not taken yet, and drops it if it is.
    Package(String),
    Install,
    Online(Option<bool>),
    CheckOnline,
    Work(work::Event),
    Details(bool),
    Restart,
    Quit,
}

/// Where the install is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    pub number: usize,
    pub of: usize,
    pub title: String,
    /// What the commands printed, the newest last.
    pub log: Vec<String>,
    /// Where in the log the current step began.
    pub step_began: usize,
    pub details: bool,
    pub outcome: Option<Result<(), String>>,
}

impl Progress {
    /// From 0 to 1. Steps count alike, except that the one installing packages moves
    /// with pacman.
    pub fn fraction(&self) -> f32 {
        if self.of == 0 {
            return 0.0;
        }
        if self.outcome == Some(Ok(())) {
            return 1.0;
        }
        let within = work::package_progress(&self.log[self.step_began.min(self.log.len())..]).unwrap_or(0.0);
        (self.number.saturating_sub(1) as f32 + within) / self.of as f32
    }
}

pub struct App {
    pub look: Look,
    pub system: System,
    pub rehearsal: bool,
    uuid: String,
    pub page: Page,
    pub answers: Answers,
    pub keyboard: usize,
    pub tried: String,
    pub zones: Vec<String>,
    pub zone_search: String,
    /// Still following the keyboard: picking one sets these too, until they are picked by hand.
    language_follows: bool,
    zone_follows: bool,
    pub encrypt: bool,
    pub passphrase: String,
    pub passphrase_again: String,
    pub password_again: String,
    pub themes: Vec<Theme>,
    /// The colors of the theme made by hand, and what stands in their four fields.
    pub picks: Picks,
    pub hex: [String; 4],
    /// Whether the internet is reached, as far as that can be told.
    pub online: Option<bool>,
    pub progress: Progress,
    /// What is typed into the store's search, and what the repositories have for it.
    pub store_search: String,
    pub found: Vec<work::Found>,
    /// None until simple or custom is picked on the first page.
    pub mode: Option<Mode>,
    /// The profiles picked. A program stays while any of them has it.
    pub profiles: Vec<&'static str>,
    /// Whether the simple install shows the browser, terminal and Steam to change.
    pub basics_open: bool,
    /// The programs' and packages' icons that were found, by catalog id or package name.
    pub icons: icons::Icons,
    /// The step the sidebar shows coming in, and the time the window last drew.
    pub step_in: iced::Animation<bool>,
    pub now: iced::time::Instant,
}

/// What a page still needs before the next one, in words for the person installing.
pub fn missing(app: &App, page: Page) -> Vec<String> {
    let problems = Plan::new(app.to_answers(), &app.system, &app.uuid)
        .err()
        .unwrap_or_default();
    let mut missing: Vec<String> = problems
        .iter()
        .filter(|problem| {
            let on = match problem {
                Problem::NoDisk | Problem::UnknownDisk { .. } | Problem::DiskTooSmall { .. } => Page::Disk,
                Problem::Passphrase | Problem::Bootloader => Page::Disk,
                Problem::User | Problem::Password | Problem::Hostname => Page::User,
                Problem::Locale | Problem::Timezone => Page::Region,
                Problem::Keymap | Problem::Keyboard => Page::Keyboard,
                Problem::Theme | Problem::Layout => Page::Desktop,
                Problem::Terminal
                | Problem::Browser
                | Problem::Program(_)
                | Problem::Package(_)
                | Problem::Version(_) => Page::Programs,
                Problem::Kernel | Problem::KernelParams => Page::Summary,
            };
            on == page
        })
        .map(|problem| match problem {
            Problem::NoDisk => "Pick the disk to install on.".to_string(),
            Problem::DiskTooSmall { gib, .. } => format!("This disk has {gib} GiB, TauOS needs 20."),
            Problem::Passphrase => "Type a passphrase for the encryption.".to_string(),
            Problem::Bootloader => {
                "systemd-boot does not work on this computer. Pick Limine or GRUB.".to_string()
            }
            Problem::User => {
                "The user name starts with a letter, then lowercase letters, digits, - and _.".to_string()
            }
            Problem::Password => "Type a password.".to_string(),
            Problem::Hostname => "The computer's name takes letters, digits and -.".to_string(),
            other => other.to_string(),
        })
        .collect();
    if page == Page::Disk && app.encrypt && app.passphrase != app.passphrase_again {
        missing.push("The two passphrases are not the same.".to_string());
    }
    if page == Page::User && app.answers.password != app.password_again {
        missing.push("The two passwords are not the same.".to_string());
    }
    missing
}

impl App {
    pub fn new(system: System, uuid: String, rehearsal: bool) -> App {
        let answers = Answers::default();
        let themes: Vec<Theme> = {
            let dirs = tau_config::Paths::from_env().map_or_else(tau_theme::dirs, |paths| paths.theme_dirs());
            let mut themes: Vec<Theme> = Theme::list(&dirs)
                .iter()
                .filter_map(|id| Theme::find(&dirs, id).ok())
                .collect();
            // the default first, the others by name
            themes.sort_by_key(|theme| (theme.id != answers.theme, theme.name.clone()));
            themes
        };
        let mut app = App {
            look: Look::builtin(),
            system,
            rehearsal,
            uuid,
            page: Page::Welcome,
            answers,
            keyboard: 0,
            tried: String::new(),
            zones: places::timezones(),
            zone_search: String::new(),
            language_follows: true,
            zone_follows: true,
            encrypt: false,
            passphrase: String::new(),
            passphrase_again: String::new(),
            password_again: String::new(),
            themes,
            picks: Picks::default(),
            hex: Slot::ALL.map(|slot| slot.of(&Picks::default()).to_string()),
            online: None,
            progress: Progress::default(),
            store_search: String::new(),
            found: Vec::new(),
            mode: None,
            profiles: Vec::new(),
            basics_open: false,
            icons: icons::Icons::load(),
            step_in: iced::Animation::new(true).quick(),
            now: iced::time::Instant::now(),
        };
        // TauOS is made for games: the gaming set is where everyone starts
        app.toggle_profile("gaming");
        // a GoXLR plugged in gets the program that runs it
        if app.system.devices.iter().any(|device| device.is_goxlr()) {
            app.answers.programs.push("goxlr".to_string());
        }
        app.set_keyboard(0);
        // one disk that fits is the one; with more, the choice is made by hand
        if let [disk] = app.fitting_disks().as_slice() {
            app.answers.disk = disk.path.clone();
        }
        app
    }

    /// A made-up machine, for looking at the window where there is nothing to install on.
    pub fn example_system() -> System {
        System {
            firmware: Firmware::Uefi,
            disks: vec![
                Disk {
                    path: "/dev/nvme0n1".into(),
                    bytes: 1000 << 30,
                    model: "Samsung SSD 990 PRO".into(),
                    kind: DiskKind::Ssd,
                    partitions: 0,
                },
                Disk {
                    path: "/dev/sda".into(),
                    bytes: 1863 << 30,
                    model: "WDC WD20EZAZ".into(),
                    kind: DiskKind::HardDisk,
                    partitions: 3,
                },
                Disk {
                    path: "/dev/sdb".into(),
                    bytes: 14 << 30,
                    model: "USB stick".into(),
                    kind: DiskKind::Removable,
                    partitions: 1,
                },
            ],
            gpus: vec![Gpu::Generic],
            cpu: None,
            memory_gib: None,
            devices: Vec::new(),
        }
    }

    fn fitting_disks(&self) -> Vec<&Disk> {
        self.system
            .disks
            .iter()
            .filter(|disk| disk.bytes >= 20 << 30)
            .collect()
    }

    /// The disk a beginner should take: built in, an SSD before a hard disk, then the
    /// largest. None when nothing built in fits.
    pub fn recommended_disk(&self) -> Option<&Disk> {
        self.fitting_disks()
            .into_iter()
            .filter(|disk| disk.kind != DiskKind::Removable)
            .max_by_key(|disk| (disk.kind == DiskKind::Ssd, disk.bytes))
    }

    /// The keyboard's own language and time zone, which are the suggestion.
    pub fn suggested(&self) -> (&'static str, &'static str) {
        let keyboard = &places::KEYBOARDS[self.keyboard.min(places::KEYBOARDS.len() - 1)];
        (keyboard.locale, keyboard.timezone)
    }

    pub fn own_colors(&self) -> bool {
        self.answers.theme == Theme::CUSTOM
    }

    /// Draws the window in the colors that are chosen now.
    fn recolor(&mut self) {
        if self.own_colors() {
            self.look = Look::of(&Theme::custom(&self.picks));
        } else if let Some(theme) = self.themes.iter().find(|theme| theme.id == self.answers.theme) {
            self.look = Look::of(theme);
        }
    }

    fn set_keyboard(&mut self, index: usize) {
        let Some(keyboard) = places::KEYBOARDS.get(index) else {
            return;
        };
        self.keyboard = index;
        self.answers.keymap = keyboard.keymap.to_string();
        self.answers.keyboard = Some(keyboard.layout.to_string());
        if self.language_follows {
            self.answers.locale = keyboard.locale.to_string();
        }
        if self.zone_follows && self.zones.iter().any(|zone| zone == keyboard.timezone) {
            self.answers.timezone = keyboard.timezone.to_string();
        }
        // at once, so the password is typed on the keyboard it will be typed on later
        if !self.rehearsal
            && let Ok(hyprland) = tau_hypr::Instance::from_env()
        {
            let lua = format!(
                "hl.config({{ input = {{ kb_layout = {} }} }})",
                tau_hypr::lua::string(keyboard.layout)
            );
            let _ = hyprland.eval(&lua);
        }
    }

    /// The answers as they stand, with what only the window keeps apart put in.
    pub fn to_answers(&self) -> Answers {
        Answers {
            encryption: self.encrypt.then(|| self.passphrase.clone()),
            colors: self.own_colors().then_some(self.picks),
            ..self.answers.clone()
        }
    }

    pub fn can_go_on(&self) -> bool {
        missing(self, self.page).is_empty()
    }

    /// The zones that match what was typed into the search.
    pub fn found_zones(&self) -> impl Iterator<Item = &String> {
        self.zones
            .iter()
            .filter(|zone| places::matches(zone, &self.zone_search))
    }

    /// The page after this one in the picked flow, or the install after the summary.
    fn next_page(&self) -> Option<Page> {
        let pages = self.mode?.pages();
        let at = pages.iter().position(|page| *page == self.page)?;
        pages.get(at + 1).copied()
    }

    /// The page before; the first question goes back to simple or custom.
    fn back_page(&self) -> Option<Page> {
        let pages = self.mode?.pages();
        match pages.iter().position(|page| *page == self.page)? {
            0 => Some(Page::Welcome),
            at => Some(pages[at - 1]),
        }
    }

    /// Whether a GoXLR is plugged in. Its utility makes Game, Chat, Music and System
    /// itself, so the virtual channels are not for this machine.
    pub fn has_goxlr(&self) -> bool {
        self.system.devices.iter().any(|device| device.is_goxlr())
    }

    /// Picks a profile's programs, or takes back those no other picked profile has.
    pub fn toggle_profile(&mut self, id: &str) {
        let Some(profile) = crate::catalog::profile(id) else {
            return;
        };
        let programs = &mut self.answers.programs;
        if let Some(at) = self.profiles.iter().position(|taken| *taken == profile.id) {
            self.profiles.remove(at);
            let kept: Vec<&str> = self
                .profiles
                .iter()
                .filter_map(|other| crate::catalog::profile(other))
                .flat_map(|other| other.programs.iter().copied())
                .collect();
            programs.retain(|taken| {
                !profile.programs.contains(&taken.as_str()) || kept.contains(&taken.as_str())
            });
        } else {
            self.profiles.push(profile.id);
            for id in profile.programs {
                let other = crate::catalog::other_of_pair(id);
                let has = |name: &str| programs.iter().any(|taken| taken == name);
                // someone who picked Vesktop keeps it instead of getting Discord too
                if !has(id) && !other.is_some_and(has) {
                    programs.push(id.to_string());
                }
            }
            self.answers.games |= profile.games;
        }
    }

    fn go(&mut self, page: Page) -> Task<Message> {
        if page != self.page {
            self.step_in = iced::Animation::new(false)
                .quick()
                .go(true, iced::time::Instant::now());
        }
        self.page = page;
        match page {
            Page::User => operation::focus(Id::new(view::USER)),
            // the packages come from the network; better to hear it now than at step five
            Page::Summary if !self.rehearsal => Task::perform(async { work::online() }, Message::Online),
            _ => Task::none(),
        }
    }

    fn start(&mut self) -> Task<Message> {
        let answers = self.to_answers();
        let Ok(plan) = Plan::new(answers.clone(), &self.system, &self.uuid) else {
            return Task::none();
        };
        self.page = Page::Install;
        // the output open from the start, in colors, so it shows what happens
        self.progress = Progress {
            details: true,
            ..Progress::default()
        };
        if self.rehearsal {
            Task::run(work::rehearse(steps(&plan)), Message::Work)
        } else {
            Task::run(work::install(answers), Message::Work)
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Next => match self.page {
                // Enter on the first page takes the recommended way
                Page::Welcome => return self.update(Message::Mode(Mode::Simple)),
                Page::Summary | Page::Install => {}
                Page::Done if self.progress.outcome == Some(Ok(())) => return self.update(Message::Restart),
                Page::Done => {}
                _ if self.can_go_on() => {
                    if let Some(page) = self.next_page() {
                        return self.go(page);
                    }
                }
                _ => {}
            },
            Message::Back => {
                if let Some(page) = self.back_page() {
                    return self.go(page);
                }
            }
            Message::Mode(mode) => {
                self.mode = Some(mode);
                if mode == Mode::Simple {
                    // what the simple install does not ask is what is recommended
                    self.language_follows = true;
                    self.zone_follows = true;
                    self.set_keyboard(self.keyboard);
                }
                return self.go(mode.pages()[0]);
            }
            Message::Basics => self.basics_open = true,
            Message::Version(program, version) => {
                self.answers
                    .versions
                    .insert(program.to_string(), version.to_string());
            }
            Message::Frame(now) => self.now = now,
            Message::Move(by) => self.move_in_list(by),
            Message::Focus { back: true } => return operation::focus_previous(),
            Message::Focus { back: false } => return operation::focus_next(),
            Message::Keyboard(index) => self.set_keyboard(index),
            Message::Try(text) => self.tried = text,
            Message::Language(index) => {
                if let Some((_, locale)) = places::LANGUAGES.get(index) {
                    self.answers.locale = locale.to_string();
                    self.language_follows = false;
                }
            }
            Message::ZoneSearch(text) => self.zone_search = text,
            Message::Zone(zone) => {
                self.answers.timezone = zone;
                self.zone_follows = false;
            }
            Message::Disk(path) => self.answers.disk = path,
            Message::Filesystem(filesystem) => self.answers.filesystem = filesystem,
            Message::Bootloader(bootloader) => self.answers.bootloader = bootloader,
            Message::Encrypt(on) => {
                self.encrypt = on;
                if on {
                    return operation::focus(Id::new(view::PASSPHRASE));
                }
            }
            Message::Passphrase(text) => self.passphrase = text,
            Message::PassphraseAgain(text) => self.passphrase_again = text,
            Message::User(text) => self.answers.user = text,
            Message::Password(text) => self.answers.password = text,
            Message::PasswordAgain(text) => self.password_again = text,
            Message::Hostname(text) => self.answers.hostname = text,
            Message::Autologin(on) => self.answers.autologin = on,
            Message::Theme(index) => {
                if let Some(theme) = self.themes.get(index) {
                    self.answers.theme = theme.id.clone();
                    self.recolor();
                }
            }
            Message::OwnColors => {
                self.answers.theme = Theme::CUSTOM.to_string();
                self.recolor();
            }
            Message::Pick(slot, color) => {
                slot.set(&mut self.picks, color);
                self.hex[slot as usize] = color.to_string();
                self.recolor();
            }
            Message::Hex(slot, typed) => {
                // with or without the #; anything else just stays in the field
                let hex = format!("#{}", typed.trim().trim_start_matches('#'));
                if let Ok(color) = hex.parse() {
                    slot.set(&mut self.picks, color);
                    self.recolor();
                }
                self.hex[slot as usize] = typed;
            }
            Message::Games(on) => self.answers.games = on,
            Message::Terminal(id) => self.answers.terminal = id.to_string(),
            Message::Browser(id) => self.answers.browser = id.to_string(),
            // a GoXLR brings its own channels
            Message::Program("channels") if self.has_goxlr() => {}
            Message::Program(id) => {
                let programs = &mut self.answers.programs;
                match programs.iter().position(|taken| taken == id) {
                    Some(at) => {
                        programs.remove(at);
                    }
                    None => {
                        // Discord or Vesktop: the same program, one of them
                        let other = crate::catalog::other_of_pair(id);
                        programs.retain(|taken| Some(taken.as_str()) != other);
                        programs.push(id.to_string());
                    }
                }
            }
            Message::Profile(id) => self.toggle_profile(id),
            Message::StoreSearch(typed) => {
                self.store_search = typed;
                let query = self.store_search.trim().to_string();
                // one letter matches half the repositories
                if query.chars().count() < 2 {
                    self.found.clear();
                    return Task::none();
                }
                // a rehearsal runs on someone's own machine, whose package lists are theirs
                let may_fetch = !self.rehearsal;
                return Task::perform(
                    async move {
                        let found = work::search(query.clone(), may_fetch);
                        (query, found)
                    },
                    |(query, found)| Message::Found(query, found),
                );
            }
            Message::Found(query, found) => {
                if query == self.store_search.trim() {
                    self.icons
                        .add_packages(found.iter().map(|package| package.name.as_str()));
                    self.found = found;
                }
            }
            Message::Package(name) => {
                let packages = &mut self.answers.packages;
                match packages.iter().position(|taken| *taken == name) {
                    Some(at) => {
                        packages.remove(at);
                    }
                    None => packages.push(name),
                }
            }
            Message::Install => {
                if self.page == Page::Summary
                    && Page::QUESTIONS.iter().all(|page| missing(self, *page).is_empty())
                {
                    return self.start();
                }
            }
            Message::Online(online) => self.online = online,
            Message::CheckOnline => return Task::perform(async { work::online() }, Message::Online),
            Message::Work(event) => self.work(event),
            Message::Details(on) => self.progress.details = on,
            Message::Restart => {
                if self.rehearsal {
                    return iced::exit();
                }
                let _ = work::as_root("systemctl").arg("reboot").status();
            }
            Message::Quit => return iced::exit(),
        }
        Task::none()
    }

    fn work(&mut self, event: work::Event) {
        let progress = &mut self.progress;
        match event {
            work::Event::Step { number, of, title } => {
                progress.number = number;
                progress.of = of;
                progress.title = title;
                progress.step_began = progress.log.len();
            }
            work::Event::Line(line) => {
                progress.log.push(line);
                if progress.log.len() > LOG_LINES {
                    let cut = progress.log.len() - LOG_LINES;
                    progress.log.drain(..cut);
                    progress.step_began = progress.step_began.saturating_sub(cut);
                }
            }
            work::Event::Done(outcome) => {
                progress.details = outcome.is_err();
                progress.outcome = Some(outcome);
                self.page = Page::Done;
            }
        }
    }

    /// Arrow keys move the choice on pages that are one list.
    fn move_in_list(&mut self, by: i32) {
        let step = |index: usize, len: usize| -> usize {
            (index as i64 + i64::from(by)).clamp(0, len.saturating_sub(1) as i64) as usize
        };
        match self.page {
            Page::Keyboard => self.set_keyboard(step(self.keyboard, places::KEYBOARDS.len())),
            Page::Disk => {
                let disks: Vec<String> = self
                    .fitting_disks()
                    .iter()
                    .map(|disk| disk.path.clone())
                    .collect();
                let at = disks.iter().position(|path| *path == self.answers.disk);
                let next = match at {
                    Some(at) => step(at, disks.len()),
                    None => 0,
                };
                if let Some(path) = disks.get(next) {
                    self.answers.disk = path.clone();
                }
            }
            Page::Desktop => {
                let at = self
                    .themes
                    .iter()
                    .position(|theme| theme.id == self.answers.theme)
                    .unwrap_or(0);
                let next = step(at, self.themes.len());
                if let Some(theme) = self.themes.get(next) {
                    self.answers.theme = theme.id.clone();
                    self.recolor();
                }
            }
            _ => {}
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        // frames only while the sidebar's new step is still coming in
        let frames = if self.step_in.is_animating(iced::time::Instant::now()) {
            iced::window::frames().map(Message::Frame)
        } else {
            Subscription::none()
        };
        let keys = keyboard::listen().filter_map(|event| {
            let keyboard::Event::KeyPressed { key, modifiers, .. } = event else {
                return None;
            };
            match key {
                Key::Named(Named::Enter) if modifiers.control() => Some(Message::Install),
                Key::Named(Named::Enter) => Some(Message::Next),
                Key::Named(Named::Escape) => Some(Message::Back),
                Key::Named(Named::Tab) => Some(Message::Focus {
                    back: modifiers.shift(),
                }),
                Key::Named(Named::ArrowUp) => Some(Message::Move(-1)),
                Key::Named(Named::ArrowDown) => Some(Message::Move(1)),
                _ => None,
            }
        });
        Subscription::batch([keys, frames])
    }
}

/// Opens the window and stays until it is closed.
pub fn run(system: System, uuid: String, rehearsal: bool) -> iced::Result {
    iced::application(
        move || {
            let app = App::new(system.clone(), uuid.clone(), rehearsal);
            // the first page says whether the internet is there
            let online = if rehearsal {
                Task::none()
            } else {
                Task::perform(async { work::online() }, Message::Online)
            };
            (app, online)
        },
        App::update,
        view::view,
    )
    .title("Install TauOS")
    .theme(|app: &App| app.look.clone())
    .subscription(App::subscription)
    .default_font(tau_ui::font::ui())
    .window_size((1180.0, 760.0))
    .run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::{UUID, system};

    // the custom flow with nothing picked, as the window was before simple and custom
    fn app() -> App {
        let mut app = App::new(system(), UUID.to_string(), true);
        app.toggle_profile("gaming");
        let _ = app.update(Message::Mode(Mode::Custom));
        app
    }

    fn typed(app: &mut App, messages: impl IntoIterator<Item = Message>) {
        for message in messages {
            let _ = app.update(message);
        }
    }

    #[test]
    fn the_only_disk_that_fits_is_chosen_and_a_second_one_is_not() {
        // of the two test disks one is a stick that is too small
        assert_eq!(app().answers.disk, "/dev/nvme0n1");
        let two = App::new(App::example_system(), UUID.to_string(), true);
        assert_eq!(two.answers.disk, "");
    }

    #[test]
    fn a_keyboard_brings_its_language_and_zone_until_they_are_picked_by_hand() {
        let mut app = app();
        app.zones.push("Europe/Berlin".into());
        app.zones.push("Europe/Paris".into());
        typed(&mut app, [Message::Keyboard(2)]);
        assert_eq!(app.answers.keymap, "de-latin1");
        assert_eq!(app.answers.keyboard.as_deref(), Some("de"));
        assert_eq!(app.answers.locale, "de_DE.UTF-8");
        assert_eq!(app.answers.timezone, "Europe/Berlin");

        typed(&mut app, [Message::Language(0), Message::Keyboard(3)]);
        assert_eq!(app.answers.locale, "en_US.UTF-8");
        assert_eq!(app.answers.timezone, "Europe/Paris");
    }

    #[test]
    fn pages_go_on_only_when_they_are_filled_in() {
        let mut app = app();
        typed(&mut app, [Message::Next, Message::Next, Message::Next]);
        assert_eq!(app.page, Page::User);

        typed(&mut app, [Message::Next]);
        assert_eq!(app.page, Page::User, "no user yet");
        typed(
            &mut app,
            [
                Message::User("luis".into()),
                Message::Password("secret".into()),
                Message::PasswordAgain("secrte".into()),
                Message::Next,
            ],
        );
        assert_eq!(app.page, Page::User, "the passwords differ");
        assert!(missing(&app, Page::User)[0].contains("not the same"));

        typed(&mut app, [Message::PasswordAgain("secret".into()), Message::Next]);
        assert_eq!(app.page, Page::Desktop);
        typed(&mut app, [Message::Next]);
        assert_eq!(app.page, Page::Programs);
        typed(&mut app, [Message::Back]);
        typed(&mut app, [Message::Back]);
        assert_eq!(app.page, Page::User);
    }

    #[test]
    fn the_recommended_disk_is_built_in_and_an_ssd_before_a_larger_hard_disk() {
        let app = App::new(App::example_system(), UUID.to_string(), true);
        assert_eq!(app.recommended_disk().unwrap().path, "/dev/nvme0n1");
        // of the two test disks only the SSD fits
        assert_eq!(self::app().recommended_disk().unwrap().path, "/dev/nvme0n1");

        let mut sticks = App::example_system();
        sticks.disks.retain(|disk| disk.kind == DiskKind::Removable);
        sticks.disks[0].bytes = 64 << 30;
        let app = App::new(sticks, UUID.to_string(), true);
        assert_eq!(
            app.recommended_disk(),
            None,
            "a stick can be picked but is not suggested"
        );
        assert_eq!(app.answers.disk, "/dev/sdb");
    }

    #[test]
    fn colors_picked_by_hand_recolor_the_window_and_go_into_the_answers() {
        let mut app = app();
        assert_eq!(app.to_answers().colors, None);
        let before = app.look.clone();

        let teal: tau_theme::Color = "#12abef".parse().unwrap();
        typed(&mut app, [Message::OwnColors, Message::Pick(Slot::Primary, teal)]);
        assert!(app.own_colors());
        assert_ne!(app.look, before);
        assert_eq!(app.hex[Slot::Primary as usize], "#12abef");
        assert_eq!(app.to_answers().colors.unwrap().primary, teal);

        // typed colors count once they are whole, with or without the #
        typed(&mut app, [Message::Hex(Slot::Accent, "ff00".into())]);
        assert_eq!(app.picks.accent, Picks::default().accent);
        typed(&mut app, [Message::Hex(Slot::Accent, "ff0080".into())]);
        assert_eq!(app.picks.accent, "#ff0080".parse().unwrap());
        assert!(missing(&app, Page::Desktop).is_empty());

        // a shipped theme again: the picks are kept, but not installed
        app.themes = vec![Theme::custom(&Picks::default())];
        app.themes[0].id = "nebula".into();
        typed(&mut app, [Message::Theme(0)]);
        assert_eq!(app.to_answers().colors, None);
        assert_eq!(app.picks.primary, teal);
    }

    #[test]
    fn programs_are_taken_and_dropped_and_end_up_in_the_plan() {
        let mut app = app();
        typed(
            &mut app,
            [
                Message::User("luis".into()),
                Message::Password("secret".into()),
                Message::Terminal("kitty"),
                Message::Browser(crate::catalog::NO_BROWSER),
                Message::Program("discord"),
                Message::Program("spotify"),
                Message::Program("discord"),
            ],
        );
        assert_eq!(app.answers.programs, ["spotify"]);
        assert!(missing(&app, Page::Programs).is_empty());
        let plan = Plan::new(app.to_answers(), &app.system, UUID).unwrap();
        assert_eq!(plan.terminal.id, "kitty");
        assert_eq!(plan.browser, None);
        assert_eq!(plan.programs.len(), 1);
    }

    #[test]
    fn a_profile_takes_its_programs_and_gives_them_back() {
        let mut app = app();
        typed(
            &mut app,
            [
                Message::Games(false),
                Message::Program("discord"),
                Message::Program("spotify"),
                Message::Profile("gaming"),
            ],
        );
        assert!(app.answers.games, "gaming turns Steam on");
        assert_eq!(app.profiles, ["gaming"]);
        assert_eq!(
            app.answers.programs.iter().filter(|id| *id == "discord").count(),
            1
        );

        typed(&mut app, [Message::Profile("gaming")]);
        // what the profile brought goes, what was picked besides it stays
        assert_eq!(app.answers.programs, ["spotify"]);
    }

    #[test]
    fn a_program_two_profiles_share_stays_while_one_is_picked() {
        let mut app = app();
        typed(
            &mut app,
            [Message::Profile("gaming"), Message::Profile("streaming")],
        );
        typed(&mut app, [Message::Profile("gaming")]);
        let has = |app: &App, id: &str| app.answers.programs.iter().any(|taken| taken == id);
        assert!(has(&app, "discord") && has(&app, "obs"), "streaming has them too");
        assert!(!has(&app, "heroic"));
    }

    #[test]
    fn discord_and_vesktop_are_one_choice() {
        let mut app = app();
        typed(
            &mut app,
            [Message::Program("discord"), Message::Program("vesktop")],
        );
        assert_eq!(app.answers.programs, ["vesktop"]);
        // a profile with Discord leaves Vesktop be
        typed(&mut app, [Message::Profile("gaming")]);
        assert!(!app.answers.programs.iter().any(|taken| taken == "discord"));
        typed(&mut app, [Message::Program("discord")]);
        assert!(!app.answers.programs.iter().any(|taken| taken == "vesktop"));
    }

    #[test]
    fn the_simple_install_asks_five_pages_and_starts_with_gaming() {
        let mut app = App::new(system(), UUID.to_string(), true);
        assert_eq!(app.page, Page::Welcome);
        assert_eq!(app.profiles, ["gaming"]);
        // Enter on the first page is the simple install
        typed(&mut app, [Message::Next]);
        assert_eq!(app.mode, Some(Mode::Simple));
        assert_eq!(app.page, Page::Keyboard);
        typed(
            &mut app,
            [
                Message::Next,
                Message::User("luis".into()),
                Message::Password("secret".into()),
                Message::PasswordAgain("secret".into()),
                Message::Next,
            ],
        );
        assert_eq!(app.page, Page::Disk, "no language page in between");
        typed(&mut app, [Message::Back, Message::Back, Message::Back]);
        assert_eq!(app.page, Page::Welcome);
    }

    #[test]
    fn the_store_takes_packages_by_name_and_drops_old_results() {
        let mut app = app();
        let htop = crate::gui::work::Found {
            name: "htop".into(),
            repo: "extra".into(),
            about: "Interactive process viewer".into(),
        };
        app.store_search = "htop".into();
        typed(
            &mut app,
            [
                // a search for "ht" that comes back after "htop" was typed
                Message::Found("ht".into(), vec![htop.clone(), htop.clone()]),
                Message::Found("htop".into(), vec![htop.clone()]),
                Message::Package("htop".into()),
                Message::Package("btop".into()),
                Message::Package("htop".into()),
            ],
        );
        assert_eq!(app.found, [htop]);
        assert_eq!(app.answers.packages, ["btop"]);
        typed(&mut app, [Message::StoreSearch("h".into())]);
        assert!(app.found.is_empty(), "one letter searches for nothing");
    }

    #[test]
    fn encryption_needs_its_passphrase_twice() {
        let mut app = app();
        typed(&mut app, [Message::Encrypt(true)]);
        assert!(!missing(&app, Page::Disk).is_empty());
        typed(
            &mut app,
            [
                Message::Passphrase("long one".into()),
                Message::PassphraseAgain("long one".into()),
            ],
        );
        assert!(missing(&app, Page::Disk).is_empty());
        assert_eq!(app.to_answers().encryption.as_deref(), Some("long one"));
        typed(&mut app, [Message::Encrypt(false)]);
        assert_eq!(app.to_answers().encryption, None);
    }

    #[test]
    fn enter_never_starts_the_install_and_the_install_needs_every_page() {
        let mut app = app();
        app.page = Page::Summary;
        typed(&mut app, [Message::Next, Message::Install]);
        assert_eq!(app.page, Page::Summary, "the user page is empty");

        typed(
            &mut app,
            [
                Message::User("luis".into()),
                Message::Password("secret".into()),
                Message::PasswordAgain("secret".into()),
                Message::Next,
            ],
        );
        assert_eq!(app.page, Page::Summary);
        typed(&mut app, [Message::Install]);
        assert_eq!(app.page, Page::Install);
    }

    #[test]
    fn the_virtual_channels_are_not_for_a_goxlr() {
        let mut without = app();
        without.system.devices.retain(|device| !device.is_goxlr());
        typed(&mut without, [Message::Program("channels")]);
        assert!(without.answers.programs.iter().any(|id| id == "channels"));

        let mut with = app();
        with.system.devices.push(tau_hardware::Device::GoXlrMini);
        typed(&mut with, [Message::Program("channels")]);
        assert!(with.has_goxlr());
        assert!(!with.answers.programs.iter().any(|id| id == "channels"));
        assert_eq!(
            crate::catalog::extra("channels").map(|program| program.packages),
            Some(&["tau-channels"][..])
        );
    }

    #[test]
    fn progress_follows_the_steps_and_pacman() {
        let mut app = app();
        let step = |number| {
            Message::Work(work::Event::Step {
                number,
                of: 4,
                title: "t".into(),
            })
        };
        let line = |text: &str| Message::Work(work::Event::Line(text.into()));
        typed(&mut app, [step(1)]);
        assert_eq!(app.progress.fraction(), 0.0);
        typed(
            &mut app,
            [
                step(2),
                line("Packages (2) a-1  b-2"),
                line(" a-1-x86_64 downloading..."),
                line(" b-2-x86_64 downloading..."),
            ],
        );
        assert_eq!(app.progress.fraction(), (1.0 + 0.5) / 4.0);
        typed(&mut app, [step(3)]);
        assert_eq!(app.progress.fraction(), 0.5);

        typed(
            &mut app,
            [Message::Work(work::Event::Done(Err("mkfs failed".into())))],
        );
        assert_eq!(app.page, Page::Done);
        assert!(app.progress.details, "a failure shows what was printed");
    }
}
