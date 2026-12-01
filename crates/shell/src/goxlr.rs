//! The GoXLR in the control center: its faders as they stand on the device, and a mute
//! button for each. Software cannot move a fader, so where one stands is only shown.

use iced::widget::{Column, container, progress_bar, row, text};
use iced::{Alignment, Fill};
use tau_ipc::{Fader, Mixer};
use tau_ui::widget::{icon, icon_button};
use tau_ui::{Element, Look, control, icon_size, padding, size, style};

/// One fader's row, as tall as its mute button, and the room between two.
pub const ROW: f32 = control::ICON_BUTTON;
pub const GAP: f32 = 4.0;
/// The card's heading, and the room under it.
pub const HEADING: f32 = 18.0;
pub const UNDER_HEADING: f32 = 8.0;

pub fn icon_of(channel: &str) -> &'static str {
    match channel {
        "Mic" => "mic",
        "Chat" => "forum",
        "Music" => "music_note",
        "Game" => "sports_esports",
        "System" => "desktop_windows",
        "Console" => "videogame_asset",
        "LineIn" => "input",
        "Sample" => "graphic_eq",
        "Headphones" => "headphones",
        "MicMonitor" => "hearing",
        "LineOut" => "output",
        _ => "tune",
    }
}

/// `LineIn` as `Line in`.
pub fn name_of(channel: &str) -> String {
    let mut name = String::new();
    for (at, letter) in channel.chars().enumerate() {
        if at > 0 && letter.is_uppercase() {
            name.push(' ');
            name.extend(letter.to_lowercase());
        } else {
            name.push(letter);
        }
    }
    name
}

/// The fader the microphone is on, if one is.
pub fn mic(mixer: &Mixer) -> Option<&Fader> {
    mixer.faders.iter().find(|fader| fader.channel == "Mic")
}

/// How tall the card is.
pub fn height(mixer: &Mixer) -> f32 {
    let faders = mixer.faders.len() as f32;
    2.0 * padding::CARD + HEADING + UNDER_HEADING + faders * ROW + (faders - 1.0).max(0.0) * GAP
}

/// The card with every fader, `mute` saying what a press on a fader's button sends.
pub fn card<'a, Message: Clone + 'a>(
    mixer: &Mixer,
    mute: impl Fn(String) -> Message,
) -> Element<'a, Message> {
    let mut list = Column::new().spacing(GAP);
    for fader in &mixer.faders {
        let muted = fader.muted;
        let bar = progress_bar(0.0..=100.0, f32::from(fader.percent))
            .girth(6)
            .style(move |look: &Look| {
                let mut bar = style::progress_bar::bar(look);
                if muted {
                    bar.bar = look.outline.into();
                }
                bar
            });
        let value = if muted {
            text("muted").size(size::TINY).style(style::text::error)
        } else {
            text(format!("{}%", fader.percent))
                .size(size::TINY)
                .style(style::text::dim)
        };
        list = list.push(
            row![
                icon(icon_of(&fader.channel))
                    .size(icon_size::SMALL)
                    .style(style::text::dim),
                container(text(name_of(&fader.channel)).size(size::SMALL)).width(64),
                container(bar).width(Fill),
                container(value).align_right(44),
                icon_button(if muted { "volume_off" } else { "volume_up" }, muted)
                    .on_press(mute(fader.name.clone())),
            ]
            .spacing(10)
            .height(ROW)
            .align_y(Alignment::Center),
        );
    }
    tau_ui::widget::card(
        Column::new()
            .push(container(text("GoXLR faders").size(size::TINY).style(style::text::dim)).height(HEADING))
            .push(list)
            .spacing(UNDER_HEADING),
    )
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mini() -> Mixer {
        let fader = |name: &str, channel: &str| Fader {
            name: name.into(),
            channel: channel.into(),
            percent: 50,
            muted: false,
        };
        Mixer {
            serial: "S1".into(),
            mini: true,
            faders: vec![
                fader("A", "Mic"),
                fader("B", "Chat"),
                fader("C", "Music"),
                fader("D", "Game"),
            ],
            volumes: [("System".to_string(), 40)].into(),
        }
    }

    #[test]
    fn names_icons_and_the_mic() {
        assert_eq!(name_of("LineIn"), "Line in");
        assert_eq!(name_of("MicMonitor"), "Mic monitor");
        assert_eq!(name_of("Game"), "Game");
        assert_eq!(icon_of("Chat"), "forum");
        assert_eq!(mic(&mini()).map(|fader| fader.name.as_str()), Some("A"));
        assert_eq!(
            height(&mini()),
            2.0 * padding::CARD + HEADING + UNDER_HEADING + 4.0 * ROW + 3.0 * GAP
        );
    }
}
