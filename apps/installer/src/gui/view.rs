//! What the window shows: the steps on the left, the page on the right.

use iced::widget::{Column, Id, Row, button, column, container, progress_bar, row, scrollable, space, text};
use iced::{Alignment, Border, Color, Fill, FillPortion, Length};
use tau_ui::widget::{
    action, app_tile, card, choice, choice_row, field, heading, hint, icon, labeled, mark, switch, tag, title,
};
use tau_ui::{Element, Look, font, icon as glyph, radius, space as gap, style};

use super::places::{KEYBOARDS, LANGUAGES};
use super::{App, Message, Page, Slot, missing};
use crate::catalog::{self, Program};
use crate::{Bootloader, DiskKind, Filesystem, Firmware};

/// The ids of the fields the window moves the typing to by itself.
pub const USER: &str = "user";
pub const PASSPHRASE: &str = "passphrase";

const GIB: u64 = 1 << 30;

pub fn view(app: &App) -> Element<'_, Message> {
    let sheet = container(page(app))
        .width(Fill)
        .height(Fill)
        .style(style::container::hole);
    container(row![sidebar(app), sheet])
        .padding(12)
        .width(Fill)
        .height(Fill)
        .style(style::container::page)
        .into()
}

fn step_name(page: Page) -> &'static str {
    match page {
        Page::Welcome => "Welcome",
        Page::Keyboard => "Keyboard",
        Page::Region => "Language and time",
        Page::Disk => "Disk",
        Page::User => "You",
        Page::Desktop => "Colors",
        Page::Programs => "Programs",
        Page::Summary => "Summary",
        Page::Install | Page::Done => "Install",
    }
}

/// The steps so far, as part of the frame around the page: each one done has its check,
/// the current one slides in, the ones still to come are only counted.
fn sidebar(app: &App) -> Element<'_, Message> {
    let mut pages = vec![Page::Welcome];
    if let Some(mode) = app.mode {
        pages.extend(mode.pages());
    }
    pages.push(Page::Install);
    let installed = app.progress.outcome == Some(Ok(()));
    let here = if app.page == Page::Done {
        Page::Install
    } else {
        app.page
    };
    let at = pages.iter().position(|page| *page == here).unwrap_or(0);
    let coming = app.step_in.interpolate(0.0_f32, 1.0, app.now);

    let steps = pages.iter().take(at + 1).enumerate().map(|(i, page)| {
        let current = i == at && !installed;
        let name = step_name(*page);
        if !current {
            return row![
                container(icon(glyph::CHECK).size(15))
                    .style(style::container::mark_done)
                    .center(26),
                text(name).size(14).style(style::text::dim)
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .into();
        }
        let fade = move |look: &Look| text::Style {
            color: Some(Color {
                a: coming,
                ..look.text
            }),
        };
        let pill = row![
            container(text(i + 1).font(font::strong()).size(13))
                .style(style::container::mark_current)
                .center(20.0 + 8.0 * coming),
            text(name).font(font::strong()).size(15).style(fade)
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        container(pill)
            .padding(iced::Padding::from([8, 12]).left(12.0 + 18.0 * (1.0 - coming)))
            .width(Fill)
            .style(|look: &Look| container::Style {
                background: Some(look.secondary_container.into()),
                border: Border {
                    radius: 999.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            })
            .into()
    });

    let still = pages.len().saturating_sub(at + 1);
    let mut side = column![
        row![mark(&app.look, 34.0), text("TauOS").font(font::strong()).size(21)]
            .spacing(10)
            .align_y(Alignment::Center),
        space().height(gap::HUGE),
        Column::with_children(steps).spacing(10),
    ];
    if still > 0 && app.mode.is_some() {
        side = side.push(
            container(hint(if still == 1 {
                "1 more step".to_string()
            } else {
                format!("{still} more steps")
            }))
            .padding([10, 14]),
        );
    }
    side = side.push(space().height(Fill));
    if app.rehearsal {
        side = side
            .push(space().height(gap::NORMAL))
            .push(hint("Rehearsal: nothing on this machine is changed."));
    }
    container(side).padding([28, 22]).width(232).height(Fill).into()
}

fn page(app: &App) -> Element<'_, Message> {
    let (heading, about, body): (&str, String, Element<'_, Message>) = match app.page {
        Page::Welcome => (
            "Welcome to TauOS",
            "Simple asks five questions and picks the rest. Custom asks everything.".into(),
            welcome(app),
        ),
        Page::Keyboard => (
            "Keyboard",
            "First the keyboard, so that everything after it is typed the way you expect.".into(),
            keyboard(app),
        ),
        Page::Region => (
            "Language and time",
            "The language the system speaks, and the clock it shows.".into(),
            region(app),
        ),
        Page::Disk => (
            "Where to install",
            "TauOS takes a whole disk. Everything on that disk is erased.".into(),
            disk(app),
        ),
        Page::User => (
            "About you",
            "The account you log in with. It may change the system with its password.".into(),
            user(app),
        ),
        Page::Desktop => (
            "Your colors",
            "Pick a set, or make one. It can be changed any time.".into(),
            desktop(app),
        ),
        Page::Programs => (
            "Your programs",
            "What is there when the desktop starts for the first time. Everything else can be installed later.".into(),
            programs(app),
        ),
        Page::Summary => (
            "Ready to install",
            "Nothing has been changed so far. Check that this is what you want.".into(),
            summary(app),
        ),
        Page::Install => (
            "Installing TauOS",
            "The packages come from the network, so this takes a few minutes.".into(),
            install(app),
        ),
        Page::Done => match &app.progress.outcome {
            Some(Err(_)) => (
                "The install stopped",
                "The disk may be half written. What was done is still mounted at /mnt.".into(),
                install(app),
            ),
            _ => (
                "TauOS is installed",
                "Take the stick out, then restart.".into(),
                install(app),
            ),
        },
    };

    let content = column![
        column![title(heading), hint(about).size(15)].spacing(6),
        container(body).height(Fill),
        footer(app),
    ]
    .spacing(gap::HUGE)
    .max_width(860);
    container(content)
        .padding([36, 40])
        .center_x(Fill)
        .height(Fill)
        .into()
}

fn footer(app: &App) -> Element<'_, Message> {
    let back = app
        .back_page()
        .map(|_| action("Back").style(style::button::text).on_press(Message::Back));
    let needs = missing(app, app.page).into_iter().next().unwrap_or_default();
    // nothing to press while it runs, and the first page is answered by its two ways
    if matches!(app.page, Page::Install | Page::Welcome) {
        return space().height(44).into();
    }
    let forward = match app.page {
        Page::Summary => action(if app.rehearsal {
            "Rehearse the install"
        } else {
            "Erase disk and install"
        })
        .style(style::button::danger)
        .on_press(Message::Install),
        Page::Done if app.progress.outcome == Some(Ok(())) => action("Restart")
            .style(style::button::filled)
            .on_press(Message::Restart),
        Page::Done => action("Close").on_press(Message::Quit),
        _ => action("Next")
            .style(style::button::filled)
            .on_press_maybe(app.can_go_on().then_some(Message::Next)),
    };
    Row::new()
        .push(back)
        .push(space().width(Fill))
        .push(hint(needs))
        .push(forward)
        .spacing(gap::LARGE)
        .align_y(Alignment::Center)
        .into()
}

fn welcome(app: &App) -> Element<'_, Message> {
    let way = |name: &'static str, line: &'static str, recommended: bool, mode: super::Mode| {
        choice(
            false,
            column![
                Row::new()
                    .push(text(name).font(font::strong()).size(19))
                    .push(recommended.then(|| tag("Recommended")))
                    .spacing(gap::NORMAL)
                    .align_y(Alignment::Center),
                hint(line).size(14),
            ]
            .spacing(8),
        )
        .padding(24)
        .on_press(Message::Mode(mode))
    };
    let found = found_rows(app).into_iter().map(|(symbol, name, detail, status)| {
        let status: Element<'_, Message> = match status {
            Some((words, Status::Ok)) => tag(words).into(),
            Some((words, Status::Note)) => text(words).size(13).style(style::text::dim).into(),
            Some((words, Status::Warn)) => warned_owned(words),
            None => space().into(),
        };
        row![
            container(icon(symbol).size(20))
                .center(36)
                .style(style::container::mark),
            column![text(name).size(15), hint(detail).size(13)]
                .spacing(2)
                .width(Fill),
            status,
        ]
        .spacing(gap::NORMAL + 4.0)
        .align_y(Alignment::Center)
        .into()
    });
    column![
        row![
            way(
                "Simple installation",
                "Five questions. The rest is what is recommended.",
                true,
                super::Mode::Simple,
            ),
            way(
                "Custom installation",
                "Every choice, from the disk to the colors.",
                false,
                super::Mode::Custom,
            ),
        ]
        .spacing(gap::LARGE),
        heading("Found on this computer"),
        card(Column::with_children(found).spacing(gap::NORMAL)).padding(16),
    ]
    .spacing(gap::LARGE)
    .into()
}

#[derive(Clone, Copy)]
enum Status {
    /// Something TauOS does for it.
    Ok,
    Note,
    Warn,
}

type Found = (&'static str, String, String, Option<(String, Status)>);

/// What the first page tells about the machine, with what TauOS does about each thing.
fn found_rows(app: &App) -> Vec<Found> {
    let system = &app.system;
    let mut rows: Vec<Found> = Vec::new();
    for gpu in &system.gpus {
        let status = match gpu {
            crate::Gpu::Nvidia => ("Driver will be installed".to_string(), Status::Ok),
            crate::Gpu::NvidiaLegacy => ("Runs on nouveau".to_string(), Status::Note),
            crate::Gpu::Generic => ("No driver needed".to_string(), Status::Note),
            crate::Gpu::Amd | crate::Gpu::Intel => ("Driver comes with Mesa".to_string(), Status::Ok),
        };
        rows.push((
            "developer_board",
            gpu.name().to_string(),
            "Graphics".to_string(),
            Some(status),
        ));
    }
    if let Some(cpu) = &system.cpu {
        rows.push(("memory", cpu.clone(), "Processor".to_string(), None));
    }
    if let Some(gib) = system.memory_gib {
        rows.push(("memory_alt", format!("{gib} GiB"), "Memory".to_string(), None));
    }
    let biggest = system.disks.iter().max_by_key(|disk| disk.bytes);
    if let Some(disk) = biggest {
        let name = if disk.model.is_empty() {
            "Disk"
        } else {
            disk.model.as_str()
        };
        let others = match system.disks.len() {
            1 => String::new(),
            n => format!(", and {} more", n - 1),
        };
        rows.push((
            "hard_drive",
            name.to_string(),
            format!("{} GiB{others}", disk.bytes / GIB),
            None,
        ));
    }
    for device in &system.devices {
        let status = if device.is_goxlr() {
            ("GoXLR Utility will be installed".to_string(), Status::Ok)
        } else {
            ("Battery bridge available".to_string(), Status::Ok)
        };
        let symbol = if device.is_goxlr() { "tune" } else { "headphones" };
        rows.push((
            symbol,
            device.name().to_string(),
            "Plugged in".to_string(),
            Some(status),
        ));
    }
    let keyboard = KEYBOARDS.get(app.keyboard).map_or("", |k| k.name);
    rows.push((
        "keyboard",
        keyboard.to_string(),
        app.answers.timezone.clone(),
        None,
    ));
    let internet = match app.online {
        Some(true) => Some(("Connected".to_string(), Status::Ok)),
        Some(false) => Some(("Needed to install".to_string(), Status::Warn)),
        None => Some(("Checking".to_string(), Status::Note)),
    };
    rows.push((
        "wifi",
        "Internet".to_string(),
        "For the packages".to_string(),
        internet,
    ));
    rows
}

fn warned_owned<'a>(line: String) -> Element<'a, Message> {
    text(line)
        .size(13)
        .style(|look: &Look| text::Style {
            color: Some(look.warn),
        })
        .into()
}

/// A list that scrolls, with room for its scroller.
fn list<'a>(rows: impl IntoIterator<Item = Element<'a, Message>>) -> Element<'a, Message> {
    scrollable(
        Column::with_children(rows)
            .spacing(6)
            .padding(iced::Padding::ZERO.right(14)),
    )
    .height(Fill)
    .into()
}

/// A row to pick: a name, a word about it if there is one, and something dim at its
/// right end.
fn pick<'a>(
    selected: bool,
    name: &'a str,
    word: Option<&'a str>,
    detail: &'a str,
    message: Message,
) -> Element<'a, Message> {
    choice_row(
        selected,
        Row::new()
            .push(text(name).size(15))
            .push(word.map(tag))
            .push(space().width(Fill))
            .push(text(detail).size(13).font(font::mono()).style(style::text::dim))
            .spacing(gap::NORMAL)
            .align_y(Alignment::Center),
    )
    .height(48)
    .on_press(message)
    .into()
}

fn keyboard(app: &App) -> Element<'_, Message> {
    let keyboards = KEYBOARDS.iter().enumerate().map(|(i, keyboard)| {
        pick(
            app.keyboard == i,
            keyboard.name,
            None,
            keyboard.layout,
            Message::Keyboard(i),
        )
    });
    let try_it = card(
        column![
            heading("Try it"),
            hint("Type y and z, and the signs your passwords have. They should come out as printed on the keys."),
            field("Type here", &app.tried)
                .style(style::text_input::raised)
                .on_input(Message::Try),
        ]
        .spacing(gap::NORMAL + 2.0),
    )
    .padding(18);
    let help = card(
        column![
            heading("Which one is mine?"),
            hint("Look at the six letters at the top left of your keyboard. QWERTY is English, QWERTZ is German, AZERTY is French."),
        ]
        .spacing(gap::NORMAL),
    )
    .padding(18);
    row![
        container(list(keyboards)).width(FillPortion(5)),
        column![try_it, help].spacing(gap::LARGE).width(FillPortion(4)),
    ]
    .spacing(gap::HUGE)
    .into()
}

fn region(app: &App) -> Element<'_, Message> {
    let (suggested_locale, suggested_zone) = app.suggested();
    let languages = LANGUAGES.iter().enumerate().map(|(i, (name, locale))| {
        let code = locale.trim_end_matches(".UTF-8");
        let word = (*locale == suggested_locale).then_some("Fits your keyboard");
        pick(
            app.answers.locale == *locale,
            name,
            word,
            code,
            Message::Language(i),
        )
    });
    let zones = app.found_zones().map(|zone| {
        let word = (zone == suggested_zone).then_some("Fits your keyboard");
        pick(
            app.answers.timezone == *zone,
            zone,
            word,
            "",
            Message::Zone(zone.clone()),
        )
    });
    row![
        column![
            heading("Language"),
            hint("Menus, dates and numbers are written this way."),
            list(languages)
        ]
        .spacing(gap::NORMAL + 2.0)
        .width(FillPortion(1)),
        column![
            row![
                heading("Time zone"),
                space().width(Fill),
                text(&app.answers.timezone).size(14).style(style::text::primary)
            ],
            hint("The nearest big city in your country is the right one."),
            field("Search, like Berlin", &app.zone_search).on_input(Message::ZoneSearch),
            list(zones)
        ]
        .spacing(gap::NORMAL + 2.0)
        .width(FillPortion(1)),
    ]
    .spacing(gap::HUGE)
    .into()
}

fn disk(app: &App) -> Element<'_, Message> {
    let recommended = app.recommended_disk().map(|disk| disk.path.clone());
    let disks = app.system.disks.iter().map(|disk| {
        let fits = disk.bytes >= 20 * GIB;
        let name = if disk.model.is_empty() {
            "Disk"
        } else {
            disk.model.as_str()
        };
        let kind = match disk.kind {
            DiskKind::Ssd => "SSD, fast",
            DiskKind::HardDisk => "Hard disk, slow for games",
            DiskKind::Removable => "Plugged in from outside",
            DiskKind::Virtual => "Virtual disk",
        };
        let holds = match disk.partitions {
            0 => "empty".to_string(),
            1 => "1 partition on it, which will be erased".to_string(),
            n => format!("{n} partitions on it, which will be erased"),
        };
        let size = if fits {
            text(format!("{} GiB", disk.bytes / GIB)).size(15)
        } else {
            text(format!("{} GiB, too small", disk.bytes / GIB))
                .size(14)
                .style(style::text::dim)
        };
        let word = (recommended.as_deref() == Some(disk.path.as_str())).then_some("Recommended");
        choice(
            app.answers.disk == disk.path,
            row![
                icon(glyph::STORAGE).style(style::text::dim),
                column![
                    Row::new()
                        .push(text(name).font(font::strong()).size(15))
                        .push(word.map(tag))
                        .spacing(gap::NORMAL)
                        .align_y(Alignment::Center),
                    hint(format!("{kind} · {holds}")).size(13),
                    text(&disk.path)
                        .size(12)
                        .font(font::mono())
                        .style(style::text::dim)
                ]
                .spacing(3)
                .width(Fill),
                size
            ]
            .spacing(14)
            .align_y(Alignment::Center),
        )
        .on_press_maybe(fits.then(|| Message::Disk(disk.path.clone())))
        .into()
    });

    let filesystem =
        |kind: Filesystem, name: &'static str, word: Option<&'static str>, about: &'static str| {
            choice(
                app.answers.filesystem == kind,
                column![
                    Row::new()
                        .push(text(name).font(font::strong()).size(15))
                        .push(word.map(tag))
                        .spacing(gap::NORMAL)
                        .align_y(Alignment::Center),
                    hint(about)
                ]
                .spacing(3),
            )
            .on_press(Message::Filesystem(kind))
        };

    let uefi = app.system.firmware == Firmware::Uefi;
    let bootloader = |kind: Bootloader,
                      name: &'static str,
                      word: Option<&'static str>,
                      about: &'static str,
                      works: bool| {
        choice(
            app.answers.bootloader == kind,
            column![
                Row::new()
                    .push(text(name).font(font::strong()).size(15))
                    .push(word.map(tag))
                    .spacing(gap::NORMAL)
                    .align_y(Alignment::Center),
                hint(about)
            ]
            .spacing(3),
        )
        .on_press_maybe(works.then_some(Message::Bootloader(kind)))
    };

    let mut page = column![Column::with_children(disks).spacing(6)].spacing(gap::LARGE - 2.0);
    // the simple install keeps Btrfs and Limine, the recommended ones
    let choices = column![
        column![
            heading("File system"),
            hint("How files are kept on the disk. You do not notice it in daily use.")
        ]
        .spacing(4),
        row![
            filesystem(
                Filesystem::Btrfs,
                "Btrfs",
                Some("Recommended"),
                "Keeps a snapshot before every update. If an update breaks something, you go back."
            ),
            filesystem(
                Filesystem::Ext4,
                "ext4",
                None,
                "Plain and proven. No snapshots, so no way back after a bad update."
            ),
        ]
        .spacing(gap::NORMAL),
        column![
            heading("Boot menu"),
            hint("The first thing on the screen after switching on. It starts TauOS after three seconds.")
        ]
        .spacing(4),
        row![
            bootloader(
                Bootloader::Limine,
                "Limine",
                Some("Recommended"),
                "Small and fast. Its menu comes in the colors you pick.",
                true
            ),
            bootloader(
                Bootloader::Grub,
                "GRUB",
                None,
                "The one most guides are written for. Its menu comes in your colors too.",
                true
            ),
            bootloader(
                Bootloader::SystemdBoot,
                "systemd-boot",
                None,
                if uefi {
                    "The plainest: white text on black, nothing to theme."
                } else {
                    "Not on this computer: it starts the older way (BIOS)."
                },
                uefi
            ),
        ]
        .spacing(gap::NORMAL),
    ]
    .spacing(gap::LARGE - 2.0);
    if app.mode != Some(super::Mode::Simple) {
        page = page.push(choices);
    }
    page = page.push(switch(
        "Encrypt the disk",
        None,
        "Good for a laptop: nobody reads the disk without the passphrase. It is asked at every start, and if you forget it the files are gone.",
        app.encrypt,
        Message::Encrypt,
    ));
    if app.system.disks.is_empty() {
        page = column![card(hint("There is no disk here to install on."))];
    }
    if app.encrypt {
        page = page.push(
            row![
                field("Passphrase", &app.passphrase)
                    .id(Id::new(PASSPHRASE))
                    .secure(true)
                    .on_input(Message::Passphrase),
                field("Once more", &app.passphrase_again)
                    .secure(true)
                    .on_input(Message::PassphraseAgain)
                    .on_submit(Message::Next),
            ]
            .spacing(gap::NORMAL),
        );
    }
    scrollable(page.padding(iced::Padding::ZERO.right(14)))
        .height(Fill)
        .into()
}

/// A field with its name above and a line below that says what it is for.
fn explained<'a>(
    label: &'static str,
    input: Element<'a, Message>,
    about: &'static str,
) -> Column<'a, Message, Look> {
    column![labeled(label, input), hint(about).size(13)].spacing(5)
}

fn user(app: &App) -> Element<'_, Message> {
    let page = column![
        explained(
            "User name",
            field("like luis", &app.answers.user)
                .id(Id::new(USER))
                .on_input(Message::User)
                .on_submit(Message::Focus { back: false })
                .into(),
            "Short, lowercase, no spaces. Your first name works."
        ),
        row![
            explained(
                "Password",
                field("", &app.answers.password)
                    .secure(true)
                    .on_input(Message::Password)
                    .on_submit(Message::Focus { back: false })
                    .into(),
                "For logging in and for installing software later. Do not lose it."
            )
            .width(FillPortion(1)),
            explained(
                "Once more",
                field("", &app.password_again)
                    .secure(true)
                    .on_input(Message::PasswordAgain)
                    .on_submit(Message::Focus { back: false })
                    .into(),
                "Twice, so a typo does not lock you out."
            )
            .width(FillPortion(1)),
        ]
        .spacing(gap::NORMAL),
        explained(
            "Name of this computer",
            field("tauos", &app.answers.hostname)
                .on_input(Message::Hostname)
                .on_submit(Message::Next)
                .into(),
            "How other devices in your network see it. The suggestion is fine."
        ),
        switch(
            "Log in by itself",
            None,
            "The desktop starts without asking for the password. Handy at home, but anyone who switches the computer on is in.",
            app.answers.autologin,
            Message::Autologin
        ),
    ]
    .spacing(gap::LARGE)
    .max_width(600);
    scrollable(page.padding(iced::Padding::ZERO.right(14)))
        .height(Fill)
        .into()
}

/// A round dot in one color.
fn dot<'a>(color: Color) -> Element<'a, Message> {
    container(space().width(18).height(18))
        .style(move |_: &Look| container::Style {
            background: Some(color.into()),
            border: Border {
                radius: radius::FULL.into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
        .into()
}

/// The colors to click for the background, and for the three others.
const BACKGROUNDS: [u32; 8] = [
    0x141218, 0x0f1115, 0x101412, 0x171310, 0x000000, 0x1e1e2e, 0xf4f1f8, 0xfaf7f2,
];
const HUES: [u32; 10] = [
    0xd0bcff, 0xa8c7fa, 0x7fd6e0, 0x8fdcb0, 0xcfe08a, 0xf2c97d, 0xffb07a, 0xff9a9a, 0xffa8d0, 0xe6e0e9,
];

fn theme_color(rgb: u32) -> tau_theme::Color {
    tau_theme::Color::new((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn drawn(color: tau_theme::Color) -> Color {
    Color::from_rgb8(color.r, color.g, color.b)
}

/// One row of the color picker: what the color is for, colors to click, and a field for
/// those who know the color they want by its code.
fn picker<'a>(app: &'a App, slot: Slot, name: &'static str, about: &'static str) -> Element<'a, Message> {
    let now = slot.of(&app.picks);
    let offered: &[u32] = if slot == Slot::Background {
        &BACKGROUNDS
    } else {
        &HUES
    };
    let dots = offered.iter().map(|rgb| {
        let color = theme_color(*rgb);
        let chosen = color == now;
        button(space().width(26).height(26))
            .padding(0)
            .style(move |look: &Look, _| button::Style {
                background: Some(drawn(color).into()),
                border: Border {
                    color: if chosen { look.text } else { look.outline },
                    width: if chosen { 3.0 } else { 1.0 },
                    radius: radius::FULL.into(),
                },
                ..button::Style::default()
            })
            .on_press(Message::Pick(slot, color))
            .into()
    });
    row![
        column![text(name).size(15), hint(about).size(13)]
            .spacing(2)
            .width(190),
        Row::with_children(dots).spacing(7).width(Fill),
        field("#rrggbb", &app.hex[slot as usize])
            .font(font::mono())
            .size(13)
            .padding([9, 12])
            .width(112)
            .style(style::text_input::raised)
            .on_input(move |typed| Message::Hex(slot, typed)),
    ]
    .spacing(gap::LARGE)
    .align_y(Alignment::Center)
    .into()
}

fn desktop(app: &App) -> Element<'_, Message> {
    let swatches = |look: &Look| {
        row![
            dot(look.page),
            dot(look.primary),
            dot(look.secondary),
            dot(look.tertiary)
        ]
        .spacing(4)
    };
    let mut cards: Vec<Element<'_, Message>> = app
        .themes
        .iter()
        .enumerate()
        .map(|(i, theme)| {
            let word = (theme.id == "nebula").then_some("Recommended");
            choice(
                app.answers.theme == theme.id,
                column![
                    swatches(&Look::of(theme)),
                    Row::new()
                        .push(text(&theme.name).font(font::strong()).size(15))
                        .push(word.map(tag))
                        .spacing(gap::NORMAL)
                        .align_y(Alignment::Center),
                    hint(&theme.description).size(13),
                ]
                .spacing(6),
            )
            .on_press(Message::Theme(i))
            .into()
        })
        .collect();
    cards.push(
        choice(
            app.own_colors(),
            column![
                swatches(&Look::of(&tau_theme::Theme::custom(&app.picks))),
                text("Your own").font(font::strong()).size(15),
                hint("pick the colors yourself").size(13),
            ]
            .spacing(6),
        )
        .on_press(Message::OwnColors)
        .into(),
    );

    let grid = grid(cards, 4);
    let mut page = column![
        column![heading("Colors"), hint("The window shows a choice at once.")].spacing(4),
        grid
    ]
    .spacing(gap::LARGE - 2.0);
    if app.own_colors() {
        page = page.push(
            card(
                column![
                    picker(app, Slot::Background, "Background", "behind everything"),
                    picker(app, Slot::Primary, "Main color", "buttons, what is chosen"),
                    picker(app, Slot::Secondary, "Second color", "quieter things next to it"),
                    picker(app, Slot::Accent, "Highlights", "what should stand out"),
                ]
                .spacing(gap::LARGE - 2.0),
            )
            .padding(18),
        );
    }
    let gpus = &app.system.gpus;
    if gpus.contains(&crate::Gpu::Amd) && !gpus.contains(&crate::Gpu::Nvidia) {
        page = page.push(
            row![program_icon(app, "glint", "glint", 32.0), hint("Moving wallpapers come with your AMD card: glint draws them, Wallpaper Engine scenes too.")]
                .spacing(gap::NORMAL)
                .align_y(Alignment::Center),
        );
    } else if gpus.contains(&crate::Gpu::Nvidia) {
        page = page.push(hint(
            "Moving wallpapers do not run on NVIDIA cards yet. Pictures do.",
        ));
    }
    scrollable(page.padding(iced::Padding::ZERO.right(14)))
        .height(Fill)
        .into()
}

/// Cards in lines of `across`, all the same width.
fn grid<'a>(cards: Vec<Element<'a, Message>>, across: usize) -> Column<'a, Message, Look> {
    let mut grid = Column::new().spacing(gap::NORMAL);
    let mut cards = cards.into_iter().peekable();
    while cards.peek().is_some() {
        let mut line = Row::new().spacing(gap::NORMAL);
        for _ in 0..across {
            line = match cards.next() {
                Some(card) => line.push(container(card).width(FillPortion(1))),
                None => line.push(space().width(FillPortion(1))),
            };
        }
        grid = grid.push(line);
    }
    grid
}

/// A program's icon, or a tile with its first letter where none was found.
fn program_icon<'a>(app: &App, id: &str, name: &str, size: f32) -> Element<'a, Message> {
    match app.icons.get(id) {
        Some(super::icons::Icon::Raster(handle)) => iced::widget::image(handle.clone())
            .width(size)
            .height(size)
            .into(),
        Some(super::icons::Icon::Vector(handle)) => {
            iced::widget::svg(handle.clone()).width(size).height(size).into()
        }
        None => app_tile(name, size).into(),
    }
}

/// How tall every program card is, so that a line of them stays a line.
const CARD_HEIGHT: f32 = 76.0;

/// Program cards in a line.
const ACROSS: usize = 2;

/// The round mark on the right of a card: a check when it is taken, an empty ring when not.
fn picked_mark<'a>(taken: bool) -> Element<'a, Message> {
    if taken {
        return container(icon(glyph::CHECK).size(15))
            .style(style::container::mark_current)
            .center(24)
            .into();
    }
    container(space())
        .center(24)
        .style(|look: &Look| container::Style {
            border: Border {
                color: look.dim,
                width: 1.5,
                radius: 999.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

/// A program to take or leave: its icon, its name and what it is, and whether it is taken.
fn card_for<'a>(
    app: &App,
    id: &str,
    name: &str,
    about: &str,
    taken: bool,
    badge: Option<String>,
    message: Option<Message>,
) -> Element<'a, Message> {
    let heading = Row::new()
        .push(text(name.to_string()).font(font::strong()).size(14))
        .push(badge.map(tag))
        .spacing(gap::NORMAL)
        .align_y(Alignment::Center);
    let mut words = column![heading].spacing(2).width(Fill);
    if !about.is_empty() {
        words = words.push(text(about.to_string()).size(12).style(style::text::dim));
    }
    let body = row![program_icon(app, id, name, 40.0), words, picked_mark(taken)]
        .spacing(gap::MEDIUM)
        .align_y(Alignment::Center);
    choice(taken, container(body).center_y(Fill).clip(true))
        .padding([8, 12])
        .height(CARD_HEIGHT)
        .on_press_maybe(message)
        .into()
}

fn program_card<'a>(
    app: &App,
    program: &'static Program,
    taken: bool,
    message: Message,
) -> Element<'a, Message> {
    // the virtual channels are what a GoXLR's utility makes already
    let locked = program.id == "channels" && app.has_goxlr();
    let badge = if locked {
        Some("GoXLR has them".to_string())
    } else {
        catalog::MODDED
            .contains(&program.id)
            .then(|| "Modded".to_string())
    };
    card_for(
        app,
        program.id,
        program.name,
        program.about,
        taken,
        badge,
        (!locked).then_some(message),
    )
}

fn steam_card<'a>(app: &App) -> Element<'a, Message> {
    card_for(
        app,
        catalog::STEAM,
        "Steam",
        "Your games, with gamescope, MangoHud, gamemode and the 32-bit drivers.",
        app.answers.games,
        None,
        Some(Message::Games),
    )
}

fn warned(line: &str) -> Element<'_, Message> {
    text(line)
        .size(13)
        .style(|look: &Look| text::Style {
            color: Some(look.warn),
        })
        .into()
}

/// The name of a part of the page, above its cards.
fn section<'a>(name: &'a str) -> Element<'a, Message> {
    text(name)
        .font(font::strong())
        .size(13)
        .style(style::text::dim)
        .into()
}

fn programs(app: &App) -> Element<'_, Message> {
    let answers = &app.answers;
    let simple = app.mode == Some(super::Mode::Simple);
    let mut page = Column::new().spacing(gap::LARGE);

    if simple && !app.basics_open {
        let mut line = Row::new().spacing(gap::LARGE).align_y(Alignment::Center);
        let picked = [
            catalog::browser(&answers.browser),
            catalog::terminal(&answers.terminal),
        ];
        for program in picked.into_iter().flatten() {
            line = line.push(
                row![
                    program_icon(app, program.id, program.name, 28.0),
                    text(program.name).size(14)
                ]
                .spacing(gap::NORMAL)
                .align_y(Alignment::Center),
            );
        }
        page = page.push(section("Browser and terminal")).push(
            card(
                line.push(space().width(Fill)).push(
                    action("Change")
                        .style(style::button::text)
                        .on_press(Message::Basics),
                ),
            )
            .padding([10, 14]),
        );
    } else {
        let browsers: Vec<Element<'_, Message>> = catalog::BROWSERS
            .iter()
            .map(|program| {
                program_card(
                    app,
                    program,
                    answers.browser == program.id,
                    Message::Browser(program.id),
                )
            })
            .chain(std::iter::once(card_for(
                app,
                catalog::NO_BROWSER,
                "None",
                "I install one myself.",
                answers.browser == catalog::NO_BROWSER,
                None,
                Some(Message::Browser(catalog::NO_BROWSER)),
            )))
            .collect();
        let terminals = catalog::TERMINALS
            .iter()
            .map(|program| {
                program_card(
                    app,
                    program,
                    answers.terminal == program.id,
                    Message::Terminal(program.id),
                )
            })
            .collect();
        page = page
            .push(section("Browser"))
            .push(grid(browsers, ACROSS))
            .push(section("Terminal, opened with Super+Return"))
            .push(grid(terminals, ACROSS));
    }

    page = page.push(
        field(
            "Search programs and packages, like blender or htop",
            &app.store_search,
        )
        .on_input(Message::StoreSearch),
    );

    // packages picked by name stay in sight, so they can be dropped again
    let by_name: Vec<Element<'_, Message>> = answers
        .packages
        .iter()
        .map(|name| {
            card_for(
                app,
                name,
                name,
                "",
                true,
                None,
                Some(Message::Package(name.clone())),
            )
        })
        .collect();
    if !by_name.is_empty() {
        page = page.push(section("Your own picks")).push(grid(by_name, ACROSS));
    }

    if !app.store_search.trim().is_empty() {
        page = page.push(store(app));
    } else {
        let amd = app.system.gpus.contains(&crate::Gpu::Amd);
        for group in catalog::GROUPS {
            // glint comes with an AMD card by itself
            if group.name == "Wallpapers" && amd {
                continue;
            }
            let mut cards: Vec<Element<'_, Message>> = Vec::new();
            if group.name == "Games" {
                cards.push(steam_card(app));
            }
            cards.extend(group.programs.iter().map(|program| {
                let taken = answers.programs.iter().any(|id| id == program.id);
                program_card(app, program, taken, Message::Program(program.id))
            }));
            page = page.push(section(group.name)).push(grid(cards, ACROSS));
            page = versions(app, group.programs, page);
            if group
                .programs
                .iter()
                .any(|program| catalog::MODDED.contains(&program.id))
                && answers
                    .programs
                    .iter()
                    .any(|id| catalog::MODDED.contains(&id.as_str()))
            {
                page = page.push(warned(catalog::MODDED_NOTE));
            }
        }
    }
    scrollable(page.padding(iced::Padding::ZERO.right(14)))
        .height(Fill)
        .into()
}

/// For each taken program that comes in versions, a line to pick one.
fn versions<'a>(
    app: &'a App,
    programs: &'static [Program],
    mut page: Column<'a, Message, Look>,
) -> Column<'a, Message, Look> {
    for program in programs.iter().filter(|program| !program.versions.is_empty()) {
        if !app.answers.programs.iter().any(|id| id == program.id) {
            continue;
        }
        let picked = app
            .answers
            .versions
            .get(program.id)
            .map_or(program.versions[0].id, String::as_str);
        let choices = program.versions.iter().map(|version| {
            choice(version.id == picked, text(version.name).size(13))
                .padding([6, 12])
                .width(Length::Shrink)
                .on_press(Message::Version(program.id, version.id))
                .into()
        });
        page = page.push(
            row![
                text(program.name).size(14).width(90),
                Row::with_children(choices).spacing(6).wrap()
            ]
            .spacing(gap::NORMAL)
            .align_y(Alignment::Center),
        );
    }
    page
}

/// What a search finds: the catalog's programs first, then the repositories' packages
/// that no program here brings already.
fn store(app: &App) -> Element<'_, Message> {
    let answers = &app.answers;
    let mut results = Column::new().spacing(gap::LARGE);

    let query = app.store_search.trim().to_lowercase();
    let matching = catalog::matching(&app.store_search);
    let mut programs: Vec<Element<'_, Message>> = Vec::new();
    if "steam".contains(&query) || query.contains("steam") {
        programs.push(steam_card(app));
    }
    programs.extend(matching.iter().map(|program| {
        let taken = answers.programs.iter().any(|id| id == program.id);
        program_card(app, program, taken, Message::Program(program.id))
    }));
    if !programs.is_empty() {
        results = results.push(section("Programs")).push(grid(programs, ACROSS));
        if matching
            .iter()
            .any(|program| catalog::MODDED.contains(&program.id))
            && answers
                .programs
                .iter()
                .any(|id| catalog::MODDED.contains(&id.as_str()))
        {
            results = results.push(warned(catalog::MODDED_NOTE));
        }
    }

    let packages: Vec<Element<'_, Message>> = app
        .found
        .iter()
        .filter(|found| !catalog::in_catalog(&found.name))
        .map(|found| {
            let taken = answers.packages.contains(&found.name);
            card_for(
                app,
                &found.name,
                &found.name,
                &found.about,
                taken,
                Some(found.repo.clone()),
                Some(Message::Package(found.name.clone())),
            )
        })
        .collect();
    if packages.is_empty() {
        let words = if query.chars().count() < 2 {
            "One more letter searches the repositories."
        } else {
            "Nothing more in the repositories, or the search is still running."
        };
        results = results.push(hint(words));
    } else {
        results = results
            .push(section("From the repositories, as they are"))
            .push(grid(packages, ACROSS));
    }
    results.into()
}

fn summary(app: &App) -> Element<'_, Message> {
    let answers = &app.answers;
    let keyboard = KEYBOARDS.get(app.keyboard).map_or("", |k| k.name);
    let language = LANGUAGES
        .iter()
        .find(|(_, locale)| *locale == answers.locale)
        .map_or(answers.locale.as_str(), |(name, _)| name);
    let disk = app.system.disks.iter().find(|disk| disk.path == answers.disk);
    let on = disk.map_or_else(
        || "none chosen".to_string(),
        |disk| {
            format!(
                "{} ({}, {} GiB)",
                disk.path,
                if disk.model.is_empty() {
                    "disk"
                } else {
                    &disk.model
                },
                disk.bytes / GIB
            )
        },
    );
    let filesystem = match (answers.filesystem, app.encrypt) {
        (Filesystem::Btrfs, false) => "Btrfs with snapshots",
        (Filesystem::Btrfs, true) => "Btrfs with snapshots, encrypted",
        (Filesystem::Ext4, false) => "ext4",
        (Filesystem::Ext4, true) => "ext4, encrypted",
    };
    let theme = if app.own_colors() {
        "Your own"
    } else {
        app.themes
            .iter()
            .find(|theme| theme.id == answers.theme)
            .map_or(answers.theme.as_str(), |theme| theme.name.as_str())
    };
    let login = if answers.autologin {
        format!("{}, logged in by itself", answers.user)
    } else {
        answers.user.clone()
    };

    let mut picked: Vec<&str> = Vec::new();
    if answers.games {
        picked.push("Steam");
    }
    picked.extend(
        answers
            .programs
            .iter()
            .filter_map(|id| catalog::extra(id))
            .map(|program| program.name),
    );
    picked.extend(answers.packages.iter().map(String::as_str));
    let extras = if picked.is_empty() {
        "none".to_string()
    } else {
        picked.join(", ")
    };

    let line = |name: &'static str, value: String| -> Element<'_, Message> {
        row![
            text(name).size(14).style(style::text::dim).width(150),
            text(value).size(15)
        ]
        .into()
    };
    let facts = card(
        column![
            line("Disk", on.clone()),
            line("File system", filesystem.to_string()),
            line(
                "Boot menu",
                match answers.bootloader {
                    Bootloader::Limine => "Limine",
                    Bootloader::Grub => "GRUB",
                    Bootloader::SystemdBoot => "systemd-boot",
                }
                .to_string()
            ),
            line("User", login),
            line("Computer", answers.hostname.clone()),
            line("Keyboard", keyboard.to_string()),
            line("Language", language.to_string()),
            line("Time zone", answers.timezone.clone()),
            line("Colors", theme.to_string()),
            line(
                "Terminal",
                catalog::terminal(&answers.terminal)
                    .map_or("", |program| program.name)
                    .to_string()
            ),
            line(
                "Browser",
                catalog::browser(&answers.browser)
                    .map_or("none", |program| program.name)
                    .to_string()
            ),
            line("Programs", extras),
        ]
        .spacing(10),
    )
    .padding(20);
    let warning = container(
        row![
            icon(glyph::WARNING).style(style::text::error),
            text(format!("Everything on {on} will be erased.")).size(15)
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([14, 18])
    .width(Fill)
    .style(style::container::danger);

    let mut page = column![facts].spacing(gap::LARGE);
    if disk.is_some() {
        page = page.push(warning);
    }
    if app.online == Some(false) {
        page = page.push(
            card(
                row![
                    column![
                        text("This computer is not online").size(15),
                        hint("The packages come from the network. Plug in a cable, or open a terminal with Super+Return and run: sudo nmtui"),
                    ]
                    .spacing(2)
                    .width(Fill),
                    action("Check again").on_press(Message::CheckOnline),
                ]
                .spacing(gap::LARGE)
                .align_y(Alignment::Center),
            )
            .padding([14, 18]),
        );
    }
    // a page before this one that still needs something is named here
    for needs in Page::QUESTIONS.iter().flat_map(|page| missing(app, *page)) {
        page = page.push(text(needs).size(14).style(style::text::error));
    }
    scrollable(page.padding(iced::Padding::ZERO.right(14)))
        .height(Fill)
        .into()
}

/// How long the install still takes, in words.
fn time_left(left: std::time::Duration) -> String {
    let minutes = left.as_secs().div_ceil(60);
    match minutes {
        0 | 1 if left.as_secs() < 60 => "Less than a minute left".to_string(),
        1 => "About a minute left".to_string(),
        2..60 => format!("About {minutes} minutes left"),
        _ => format!("About {} h {} min left", minutes / 60, minutes % 60),
    }
}

/// A line of a log, cut to what fits on one row.
fn short(line: &str, chars: usize) -> String {
    if line.chars().count() > chars {
        let cut: String = line.chars().take(chars - 1).collect();
        format!("{cut}…")
    } else {
        line.to_string()
    }
}

/// What a line of the install's output is, so it can be told apart at a glance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LogLine {
    Step,
    Package,
    Build,
    Warning,
    Error,
    Other,
}

impl LogLine {
    fn of(line: &str) -> LogLine {
        let line = line.trim();
        let lower = line.to_lowercase();
        if lower.starts_with("error") || lower.contains("failed") {
            LogLine::Error
        } else if lower.starts_with("warning") {
            LogLine::Warning
        } else if line.starts_with('[') && line.contains("] ") {
            LogLine::Step
        } else if line.starts_with("installing ") || line.ends_with(" downloading...") {
            LogLine::Package
        } else if line.starts_with("==>") || line.starts_with("->") {
            LogLine::Build
        } else {
            LogLine::Other
        }
    }

    fn color(self, look: &Look) -> Color {
        match self {
            LogLine::Step => look.primary,
            LogLine::Package => look.ok,
            LogLine::Build => look.tertiary,
            LogLine::Warning => look.warn,
            LogLine::Error => look.error,
            LogLine::Other => look.dim,
        }
    }
}

fn install(app: &App) -> Element<'_, Message> {
    let progress = &app.progress;
    let now = match &progress.outcome {
        Some(Ok(())) => "Done".to_string(),
        Some(Err(error)) => short(error, 400),
        None if progress.of == 0 => "Starting".to_string(),
        None => format!("Step {} of {} · {}", progress.number, progress.of, progress.title),
    };
    let failed = matches!(progress.outcome, Some(Err(_)));
    let last = progress.log.last().map_or(String::new(), |line| short(line, 96));

    let left = progress
        .remaining(std::time::Instant::now())
        .map(time_left)
        .unwrap_or_default();
    let mut page = column![
        row![
            text(now).size(16).width(Fill).style(if failed {
                style::text::error
            } else {
                style::text::primary
            }),
            hint(left),
        ]
        .spacing(gap::LARGE)
        .align_y(Alignment::Center),
        progress_bar(0.0..=1.0, progress.fraction()).girth(6),
    ]
    .spacing(gap::NORMAL + 4.0);
    // the programs already in, as pacman reaches them
    let mut seen: Vec<&'static Program> = Vec::new();
    for line in &progress.log {
        let Some(package) = line
            .trim()
            .strip_prefix("installing ")
            .map(|rest| rest.trim_end_matches("..."))
        else {
            continue;
        };
        let program = catalog::TERMINALS
            .iter()
            .chain(catalog::BROWSERS)
            .chain(catalog::GROUPS.iter().flat_map(|group| group.programs))
            .find(|program| program.packages.first() == Some(&package));
        if let Some(program) = program
            && !seen.contains(&program)
        {
            seen.push(program);
        }
    }
    if !seen.is_empty() {
        let icons = seen
            .iter()
            .map(|program| program_icon(app, program.id, program.name, 36.0));
        page = page.push(Row::with_children(icons).spacing(gap::NORMAL).wrap());
    }
    if !progress.details {
        page = page.push(text(last).size(13).font(font::mono()).style(style::text::dim));
    }
    page = page.push(
        button(
            text(if progress.details {
                "Hide details"
            } else {
                "Show details"
            })
            .size(14),
        )
        .padding([8, 14])
        .style(style::button::text)
        .on_press(Message::Details(!progress.details)),
    );
    if progress.details {
        let lines = progress.log.iter().map(|line| {
            let kind = LogLine::of(line);
            text(short(line, 110))
                .size(13)
                .font(font::mono())
                .style(move |look: &Look| text::Style {
                    color: Some(kind.color(look)),
                })
                .into()
        });
        page = page.push(
            card(
                scrollable(Column::with_children(lines).spacing(3).width(Fill))
                    .anchor_bottom()
                    .height(Fill),
            )
            .height(Length::Fill),
        );
    }
    page.into()
}
