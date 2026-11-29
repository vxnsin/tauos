//! The hotkey overlay: a keyboard with the bound keys lit, and every bind by its group.
//! The binds are read from the compositor each time it opens.

use iced::widget::{Column, Row, column, container, mouse_area, opaque, row, space, stack, text};
use iced::{Alignment, Background, Border, Color, Fill, Padding};
use tau_hypr::Bind;
use tau_ui::fit::Fit;
use tau_ui::widget::icon;
use tau_ui::{Element, Look, font, icon_size, radius, size, style};

/// What a bind's description starts with when the bind is the desktop's own.
pub const OWN: &str = "tau: ";

/// The groups, in the order they show. A description "group · label" names one.
const GROUPS: [&str; 7] = [
    "shell",
    "apps",
    "canvas",
    "windows",
    "workspaces",
    "media",
    "other",
];
const OTHER: usize = 6;
const MEDIA: usize = 5;

/// How many binds of a group show before the rest is only counted.
const SHOWN: usize = 8;
const COLUMNS: usize = 4;
const GROUP_WIDTH: f32 = 360.0;
const GAP: f32 = 12.0;
const CARD_PADDING: f32 = 24.0;
/// A key one unit wide is 40 wide, and the next one starts 44 further.
const UNIT: f32 = 44.0;
const KEY_GAP: f32 = 4.0;

/// One bind, ready to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// In the order super, ctrl, alt, shift.
    pub mods: Vec<&'static str>,
    /// As the compositor names it, in lowercase.
    pub key: String,
    pub label: String,
    pub group: usize,
    /// The desktop's own, not one the user added.
    pub own: bool,
}

impl Line {
    fn has(&self, modifier: &str) -> bool {
        self.mods.contains(&modifier)
    }

    /// "super + shift + q"
    fn keys(&self) -> String {
        let mut parts: Vec<&str> = self.mods.clone();
        parts.push(&self.key);
        parts.join(" + ")
    }
}

/// What a key is called on its cap in a list.
fn cap(key: &str) -> String {
    match key {
        "mouse:272" => "left button".to_string(),
        "mouse:273" => "right button".to_string(),
        "xf86audioraisevolume" => "volume up".to_string(),
        "xf86audiolowervolume" => "volume down".to_string(),
        "xf86audiomute" => "mute".to_string(),
        "xf86audioplay" | "xf86audiopause" => "play".to_string(),
        "xf86audionext" => "next".to_string(),
        "xf86audioprev" => "previous".to_string(),
        one if one.chars().count() == 1 => one.to_uppercase(),
        other => other.to_string(),
    }
}

/// Every bind as a line: what its description says, or what can be told without one.
pub fn lines(binds: &[Bind]) -> Vec<Line> {
    binds
        .iter()
        .map(|bind| {
            let mods = [(64, "super"), (4, "ctrl"), (8, "alt"), (1, "shift")]
                .into_iter()
                .filter(|(bit, _)| bind.modmask & bit != 0)
                .map(|(_, name)| name)
                .collect();
            let key = bind.key.to_lowercase();
            let (own, said) = match bind.description.strip_prefix(OWN) {
                Some(rest) => (true, rest),
                None => (false, bind.description.as_str()),
            };
            let named = said.split_once(" · ").and_then(|(group, label)| {
                let group = GROUPS
                    .iter()
                    .position(|name| *name == group.trim().to_lowercase())?;
                Some((group, label.trim().to_string()))
            });
            let (group, label) = named.unwrap_or_else(|| {
                let group = if key.starts_with("xf86audio") {
                    MEDIA
                } else {
                    OTHER
                };
                let label = if !said.trim().is_empty() {
                    said.trim().to_string()
                } else if key.starts_with("xf86audio") {
                    cap(&key)
                } else {
                    format!("{} {}", bind.dispatcher, bind.arg).trim().to_string()
                };
                (group, label)
            });
            Line {
                mods,
                key,
                label,
                group,
                own,
            }
        })
        .collect()
}

const ARROWS: [&str; 4] = ["left", "right", "up", "down"];

/// The lines of one group as they are listed: the desktop's own first, and binds that
/// differ only in a digit or in an arrow as one line.
fn listed(lines: &[Line], group: usize) -> Vec<Line> {
    let run = |key: &str| {
        if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() {
            Some("1…0")
        } else if ARROWS.contains(&key) {
            Some("arrows")
        } else {
            None
        }
    };
    let mut out: Vec<(Line, Option<&str>, usize)> = Vec::new();
    for line in lines.iter().filter(|line| line.group == group) {
        let run = run(&line.key);
        let same = out.iter_mut().find(|(other, its, _)| {
            run.is_some()
                && *its == run
                && other.mods == line.mods
                && other.label == line.label
                && other.own == line.own
        });
        match same {
            Some((_, _, count)) => *count += 1,
            None => out.push((line.clone(), run, 1)),
        }
    }
    let mut out: Vec<Line> = out
        .into_iter()
        .map(|(mut line, run, count)| {
            if let (Some(run), true) = (run, count > 1) {
                line.key = run.to_string();
            }
            line
        })
        .collect();
    out.sort_by_key(|line| !line.own);
    out
}

/// A key of the keyboard: what is on it, what the compositor calls it, and how wide it is
/// in units. A name of "" is a key nothing can be bound to here.
type Key = (&'static str, &'static str, f32);

const GERMAN: [&[Key]; 5] = [
    &[
        ("^", "dead_circumflex", 1.0),
        ("1", "1", 1.0),
        ("2", "2", 1.0),
        ("3", "3", 1.0),
        ("4", "4", 1.0),
        ("5", "5", 1.0),
        ("6", "6", 1.0),
        ("7", "7", 1.0),
        ("8", "8", 1.0),
        ("9", "9", 1.0),
        ("0", "0", 1.0),
        ("ß", "ssharp", 1.0),
        ("´", "dead_acute", 1.0),
        ("backspace", "backspace", 2.0),
    ],
    &[
        ("tab", "tab", 1.5),
        ("Q", "q", 1.0),
        ("W", "w", 1.0),
        ("E", "e", 1.0),
        ("R", "r", 1.0),
        ("T", "t", 1.0),
        ("Z", "z", 1.0),
        ("U", "u", 1.0),
        ("I", "i", 1.0),
        ("O", "o", 1.0),
        ("P", "p", 1.0),
        ("Ü", "udiaeresis", 1.0),
        ("+", "plus", 1.0),
        ("return", "return", 1.5),
    ],
    &[
        ("caps", "caps_lock", 1.75),
        ("A", "a", 1.0),
        ("S", "s", 1.0),
        ("D", "d", 1.0),
        ("F", "f", 1.0),
        ("G", "g", 1.0),
        ("H", "h", 1.0),
        ("J", "j", 1.0),
        ("K", "k", 1.0),
        ("L", "l", 1.0),
        ("Ö", "odiaeresis", 1.0),
        ("Ä", "adiaeresis", 1.0),
        ("#", "numbersign", 1.0),
        ("", "", 1.25),
    ],
    &[
        ("shift", "", 1.25),
        ("<", "less", 1.0),
        ("Y", "y", 1.0),
        ("X", "x", 1.0),
        ("C", "c", 1.0),
        ("V", "v", 1.0),
        ("B", "b", 1.0),
        ("N", "n", 1.0),
        ("M", "m", 1.0),
        (",", "comma", 1.0),
        (".", "period", 1.0),
        ("-", "minus", 1.0),
        ("shift", "", 2.75),
    ],
    &BOTTOM,
];

const AMERICAN: [&[Key]; 5] = [
    &[
        ("`", "grave", 1.0),
        ("1", "1", 1.0),
        ("2", "2", 1.0),
        ("3", "3", 1.0),
        ("4", "4", 1.0),
        ("5", "5", 1.0),
        ("6", "6", 1.0),
        ("7", "7", 1.0),
        ("8", "8", 1.0),
        ("9", "9", 1.0),
        ("0", "0", 1.0),
        ("-", "minus", 1.0),
        ("=", "equal", 1.0),
        ("backspace", "backspace", 2.0),
    ],
    &[
        ("tab", "tab", 1.5),
        ("Q", "q", 1.0),
        ("W", "w", 1.0),
        ("E", "e", 1.0),
        ("R", "r", 1.0),
        ("T", "t", 1.0),
        ("Y", "y", 1.0),
        ("U", "u", 1.0),
        ("I", "i", 1.0),
        ("O", "o", 1.0),
        ("P", "p", 1.0),
        ("[", "bracketleft", 1.0),
        ("]", "bracketright", 1.0),
        ("\\", "backslash", 1.5),
    ],
    &[
        ("caps", "caps_lock", 1.75),
        ("A", "a", 1.0),
        ("S", "s", 1.0),
        ("D", "d", 1.0),
        ("F", "f", 1.0),
        ("G", "g", 1.0),
        ("H", "h", 1.0),
        ("J", "j", 1.0),
        ("K", "k", 1.0),
        ("L", "l", 1.0),
        (";", "semicolon", 1.0),
        ("'", "apostrophe", 1.0),
        ("return", "return", 2.25),
    ],
    &[
        ("shift", "", 2.25),
        ("Z", "z", 1.0),
        ("X", "x", 1.0),
        ("C", "c", 1.0),
        ("V", "v", 1.0),
        ("B", "b", 1.0),
        ("N", "n", 1.0),
        ("M", "m", 1.0),
        (",", "comma", 1.0),
        (".", "period", 1.0),
        ("/", "slash", 1.0),
        ("shift", "", 2.75),
    ],
    &BOTTOM,
];

const BOTTOM: [Key; 7] = [
    ("ctrl", "", 1.5),
    ("super", "super", 1.25),
    ("alt", "", 1.25),
    ("space", "space", 7.0),
    ("alt gr", "", 1.25),
    ("menu", "menu", 1.25),
    ("ctrl", "", 1.5),
];

const ARROW_KEYS: [[Key; 3]; 2] = [
    [("", "", 1.0), ("arrow_upward", "up", 1.0), ("", "", 1.0)],
    [
        ("arrow_back", "left", 1.0),
        ("arrow_downward", "down", 1.0),
        ("arrow_forward", "right", 1.0),
    ],
];

#[derive(Clone, Debug)]
pub struct Hotkeys {
    lines: Vec<Line>,
    /// The keyboard has its letters where a German one has them.
    german: bool,
    /// The key the pointer is on, by the compositor's name for it.
    hovered: Option<&'static str>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Over(&'static str),
    Left(&'static str),
    Close,
    /// A click on the card, which is not one beside it.
    Nothing,
}

/// Whether this machine's keyboard is a German one, by what the install chose.
fn german() -> bool {
    std::fs::read_to_string("/etc/vconsole.conf")
        .ok()
        .and_then(|text| {
            text.lines()
                .filter_map(|line| line.trim().strip_prefix("XKBLAYOUT="))
                .next_back()
                .map(|layout| layout.trim_matches('"').starts_with("de"))
        })
        .unwrap_or(false)
}

impl Hotkeys {
    /// With the binds the compositor has now.
    pub fn read() -> Hotkeys {
        let binds = tau_hypr::Instance::from_env()
            .and_then(|hyprland| hyprland.binds())
            .unwrap_or_default();
        Hotkeys::with(&binds, german())
    }

    pub fn with(binds: &[Bind], german: bool) -> Hotkeys {
        Hotkeys {
            lines: lines(binds),
            german,
            hovered: None,
        }
    }

    /// Whether it is to close after that.
    pub fn update(&mut self, message: Message) -> bool {
        match message {
            Message::Over(key) => self.hovered = Some(key),
            Message::Left(key) => {
                if self.hovered == Some(key) {
                    self.hovered = None;
                }
            }
            Message::Close => return true,
            Message::Nothing => {}
        }
        false
    }

    /// The binds on a key that the keyboard shows: with super, with or without shift.
    fn on(&self, key: &str) -> impl Iterator<Item = &Line> {
        self.lines
            .iter()
            .filter(move |line| line.key == key && line.has("super") && !line.has("ctrl") && !line.has("alt"))
    }

    fn key(&self, (label, name, width): Key) -> Element<'_, Message> {
        let wide = UNIT * width - KEY_GAP;
        if label.is_empty() {
            return space().width(wide).height(40).into();
        }
        let plain = !name.is_empty() && self.on(name).any(|line| !line.has("shift"));
        let shifted = !name.is_empty() && self.on(name).any(|line| line.has("shift"));
        let is_super = name == "super";
        let hovered = !name.is_empty() && self.hovered == Some(name);
        let face: Element<'_, Message> = if label.starts_with("arrow_") {
            icon(label).size(icon_size::SMALL).into()
        } else {
            let word = text(label).size(if label.chars().count() > 1 { 12.0 } else { 15.0 });
            if plain {
                word.font(font::strong()).into()
            } else {
                word.into()
            }
        };
        let cap = container(face)
            .center(Fill)
            .style(move |look: &Look| container::Style {
                background: Some(Background::Color(if plain {
                    look.primary
                } else if is_super {
                    look.primary_container
                } else {
                    look.container
                })),
                text_color: Some(if plain {
                    look.on_primary
                } else if is_super {
                    look.on_primary_container
                } else {
                    look.dim
                }),
                border: Border {
                    radius: radius::SMALL.into(),
                    width: if hovered { 2.0 } else { 0.0 },
                    color: if plain { look.on_primary } else { look.primary },
                },
                ..container::Style::default()
            });
        // a dot for a key that only does something with shift held too
        let dot = (shifted && !plain).then(|| {
            container(
                container(space().width(6).height(6)).style(|look: &Look| container::Style {
                    background: Some(Background::Color(look.tertiary)),
                    border: Border {
                        radius: 3.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }),
            )
            .align_right(Fill)
            .padding(6)
        });
        let cap = stack![cap].push(dot).width(wide).height(40);
        if name.is_empty() {
            cap.into()
        } else {
            mouse_area(cap)
                .on_enter(Message::Over(name))
                .on_exit(Message::Left(name))
                .into()
        }
    }

    fn keyboard(&self) -> Element<'_, Message> {
        let map = if self.german { &GERMAN } else { &AMERICAN };
        let rows = map.iter().map(|keys| {
            Row::with_children(keys.iter().map(|key| self.key(*key)))
                .spacing(KEY_GAP)
                .into()
        });
        let arrows = ARROW_KEYS.iter().map(|keys| {
            Row::with_children(keys.iter().map(|key| self.key(*key)))
                .spacing(KEY_GAP)
                .into()
        });
        row![
            Column::with_children(rows).spacing(KEY_GAP),
            Column::with_children(arrows).spacing(KEY_GAP),
        ]
        .spacing(22)
        .align_y(Alignment::End)
        .into()
    }

    /// What the key under the pointer does, or how to find out.
    fn hover_line(&self) -> Element<'_, Message> {
        let (name, says, lit) = match self.hovered {
            None => (
                "mouse",
                "hover a key: what super + key and super + shift + key do".to_string(),
                false,
            ),
            Some(key) => {
                let binds: Vec<String> = self
                    .on(key)
                    .map(|line| format!("{}: {}", line.keys(), line.label))
                    .collect();
                if binds.is_empty() {
                    ("info", "nothing bound with super".to_string(), true)
                } else {
                    ("info", binds.join("   ·   "), true)
                }
            }
        };
        container(
            row![
                icon(name).size(icon_size::SMALL).style(style::text::dim),
                text(says).size(size::SMALL).wrapping(text::Wrapping::None),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .center_y(36)
        .width(Fill)
        .padding(Padding::ZERO.left(14).right(16))
        .clip(true)
        .style(move |look: &Look| container::Style {
            background: Some(Background::Color(if lit {
                look.secondary_container
            } else {
                look.container
            })),
            border: Border {
                radius: 18.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
        .into()
    }

    fn group(&self, group: usize, lines: Vec<Line>) -> Element<'_, Message> {
        let key_cap = |word: String| {
            container(text(word).size(12).font(font::strong()))
                .center_y(22)
                .padding([0, 6])
                .style(|look: &Look| container::Style {
                    background: Some(Background::Color(look.high)),
                    border: Border {
                        radius: 7.0.into(),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
        };
        let more = lines.len().saturating_sub(SHOWN);
        let rows = lines.into_iter().take(SHOWN).map(|line| {
            let caps = line
                .mods
                .iter()
                .map(|modifier| modifier.to_string())
                .chain([cap(&line.key)])
                .map(|word| key_cap(word).into());
            row![
                Row::with_children(caps).spacing(4),
                // a label that is too long is cut off, not written over what follows
                container(text(line.label).size(size::SMALL).wrapping(text::Wrapping::None))
                    .width(Fill)
                    .clip(true),
                text(if line.own { "tau" } else { "yours" })
                    .size(11)
                    .style(if line.own {
                        style::text::primary
                    } else {
                        style::text::dim
                    }),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        });
        let mut name = GROUPS[group].to_string();
        name[..1].make_ascii_uppercase();
        let mut list = column![
            text(name)
                .size(size::SMALL)
                .font(font::semibold())
                .style(style::text::primary)
        ]
        .extend(rows)
        .spacing(6);
        if more > 0 {
            list = list.push(text(format!("+ {more} more")).size(12).style(style::text::dim));
        }
        container(list)
            .padding(16)
            .width(Fill)
            .clip(true)
            .style(|look: &Look| container::Style {
                background: Some(Background::Color(look.container)),
                border: Border {
                    radius: radius::LARGE.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            })
            .into()
    }

    /// The whole screen: a dark veil with the card in its middle, `shown` (0 to 1) of the
    /// way there. A click beside the card closes it.
    pub fn view(&self, shown: f32) -> Element<'_, Message> {
        let shown = shown.clamp(0.0, 1.0);
        let groups: Vec<(usize, Vec<Line>)> = (0..GROUPS.len())
            .map(|group| (group, listed(&self.lines, group)))
            .filter(|(_, lines)| !lines.is_empty())
            .collect();
        let columns = groups.len().clamp(1, COLUMNS);
        let keyboard = 15.0 * UNIT - KEY_GAP + 22.0 + 3.0 * UNIT - KEY_GAP;
        let width =
            (columns as f32 * GROUP_WIDTH + (columns as f32 - 1.0) * GAP).max(keyboard) + 2.0 * CARD_PADDING;

        let header = row![
            icon("keyboard")
                .size(icon_size::LARGE)
                .style(style::text::primary),
            text("Hotkeys").size(size::LARGE).font(font::strong()),
            text("every key the desktop listens to")
                .size(size::SMALL)
                .style(style::text::dim)
                .width(Fill),
            container(space().width(14).height(14)).style(|look: &Look| container::Style {
                background: Some(Background::Color(look.primary)),
                border: Border {
                    radius: 4.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            }),
            text("super + key").size(size::SMALL).style(style::text::dim),
            container(space().width(8).height(8)).style(|look: &Look| container::Style {
                background: Some(Background::Color(look.tertiary)),
                border: Border {
                    radius: 4.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            }),
            text("only with shift").size(size::SMALL).style(style::text::dim),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut grid = Column::new().spacing(GAP);
        let mut groups = groups.into_iter().peekable();
        while groups.peek().is_some() {
            let mut line = Row::new().spacing(GAP);
            for _ in 0..columns {
                line = match groups.next() {
                    Some((group, lines)) => line.push(self.group(group, lines)),
                    None => line.push(space().width(Fill)),
                };
            }
            grid = grid.push(line);
        }

        let card = container(
            column![
                header,
                container(self.keyboard()).center_x(Fill),
                self.hover_line(),
                grid,
                text("a click beside this closes it · read from the compositor's binds as it opened")
                    .size(size::TINY)
                    .style(style::text::dim),
            ]
            .spacing(16),
        )
        .padding(CARD_PADDING)
        .style(|look: &Look| container::Style {
            background: Some(Background::Color(look.surface)),
            text_color: Some(look.text),
            border: Border {
                radius: radius::DRAWER.into(),
                ..Border::default()
            },
            ..container::Style::default()
        });
        let card =
            mouse_area(opaque(Fit::new(card, width).scale(0.96 + 0.04 * shown))).on_press(Message::Nothing);

        let veil = mouse_area(
            container(space())
                .width(Fill)
                .height(Fill)
                .style(move |_: &Look| container::Style {
                    background: Some(Background::Color(Color::from_rgba8(8, 8, 12, 0.55 * shown))),
                    ..container::Style::default()
                }),
        )
        .on_press(Message::Close);
        stack![
            veil,
            container(card)
                .center(Fill)
                // it comes up from a little lower
                .padding(Padding::new(32.0).top(32.0 + 48.0 * (1.0 - shown))),
        ]
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(modmask: u32, key: &str, description: &str) -> Bind {
        Bind {
            modmask,
            key: key.to_string(),
            keycode: 0,
            description: description.to_string(),
            dispatcher: "exec".to_string(),
            arg: "something".to_string(),
            mouse: false,
        }
    }

    #[test]
    fn a_description_names_the_group_and_whose_bind_it_is() {
        let lines = lines(&[
            bind(64, "Q", "tau: windows · close the window"),
            bind(65, "E", "apps · editor"),
            bind(0, "XF86AudioMute", ""),
            bind(64 | 4 | 8 | 1, "X", ""),
            bind(64, "Y", "my own thing"),
        ]);
        assert_eq!(
            lines[0],
            Line {
                mods: vec!["super"],
                key: "q".to_string(),
                label: "close the window".to_string(),
                group: 3,
                own: true,
            }
        );
        assert_eq!((lines[1].group, lines[1].own), (1, false));
        assert_eq!(lines[1].keys(), "super + shift + e");
        assert_eq!((lines[2].group, lines[2].label.as_str()), (MEDIA, "mute"));
        assert_eq!(lines[3].mods, ["super", "ctrl", "alt", "shift"]);
        assert_eq!(
            (lines[3].group, lines[3].label.as_str()),
            (OTHER, "exec something")
        );
        assert_eq!((lines[4].group, lines[4].label.as_str()), (OTHER, "my own thing"));
    }

    #[test]
    fn digits_and_arrows_are_one_line_and_own_binds_come_first() {
        let mut binds = vec![bind(64, "T", "workspaces · mine")];
        for digit in ["1", "2", "3", "0"] {
            binds.push(bind(64, digit, "tau: workspaces · go to a workspace"));
            binds.push(bind(
                65,
                digit,
                "tau: workspaces · move the window to a workspace",
            ));
        }
        binds.push(bind(64, "5", "tau: workspaces · something else"));
        let listed = listed(&lines(&binds), 4);
        let shown: Vec<(&str, &str)> = listed
            .iter()
            .map(|line| (line.key.as_str(), line.label.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("1…0", "go to a workspace"),
                ("1…0", "move the window to a workspace"),
                ("5", "something else"),
                ("t", "mine"),
            ]
        );

        let arrows: Vec<Bind> = ARROWS
            .iter()
            .map(|arrow| bind(64, arrow, "tau: windows · focus the window that way"))
            .collect();
        let listed = super::listed(&lines(&arrows), 3);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].key, "arrows");
    }

    #[test]
    fn the_keyboard_lights_what_super_alone_reaches() {
        let hotkeys = Hotkeys::with(
            &[
                bind(64, "Q", "tau: windows · close"),
                bind(65, "E", "tau: shell · log out"),
                bind(64 | 8, "B", "tau: windows · back"),
            ],
            true,
        );
        assert_eq!(hotkeys.on("q").count(), 1);
        assert!(hotkeys.on("e").all(|line| line.has("shift")));
        assert_eq!(hotkeys.on("b").count(), 0, "not with alt held");
    }

    #[test]
    fn both_keyboards_are_fifteen_units_wide() {
        for map in [&GERMAN, &AMERICAN] {
            for keys in map.iter() {
                let width: f32 = keys.iter().map(|key| key.2).sum();
                assert_eq!(width, 15.0);
            }
        }
    }
}
