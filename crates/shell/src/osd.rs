//! The OSD: it says that the volume changed. A small drawer out of the bottom edge that
//! stays for a moment after the last change. It only reports; it changes nothing itself.

use iced::widget::{column, container, progress_bar, row, text};
use iced::{Alignment, Border, Fill};
use tau_ui::drawer::{Edge, Shape, Slide, drawer};
use tau_ui::widget::icon;
use tau_ui::{Element, Look, TEXT_ON_ERROR_CONTAINER, font, radius, size, style};

use crate::bar::volume_icon;

/// How wide the line is, and how tall.
const WIDTH: f32 = 376.0;
const HEIGHT: f32 = 38.0;

/// How long it stays after the last change, in milliseconds.
pub const STAYS: u64 = 1800;
/// Changes this soon after the start are the desktop settling, not somebody's hand.
pub const QUIET_AT_START: u64 = 2500;

/// What it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Osd {
    /// What changed, like the name of the output.
    pub label: String,
    pub level: f32,
    pub muted: bool,
}

/// The drawer it lives in.
pub fn shape() -> Shape {
    let pad = 12.0;
    Shape {
        padding: pad,
        ..Shape::new(Edge::Bottom, WIDTH + 8.0 + 2.0 * pad, HEIGHT + 2.0 * pad)
    }
}

/// The output's description out of what `wpctl inspect` prints for it.
pub fn parse_description(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let value = line
            .trim()
            .trim_start_matches("* ")
            .strip_prefix("node.description = ")?;
        Some(value.trim().trim_matches('"').to_string())
    })
}

/// The name of the default output, or a plain word when it cannot be asked.
pub fn output_name() -> String {
    crate::run::said("wpctl", &["inspect", "@DEFAULT_AUDIO_SINK@"], 400)
        .and_then(|text| parse_description(&text))
        .unwrap_or_else(|| "Volume".to_string())
}

impl Osd {
    /// The line, as far out of the edge as `slide` is.
    pub fn view<'a, Message: 'a>(&'a self, slide: &Slide) -> Element<'a, Message> {
        let muted = self.muted;
        let level = if muted { 0.0 } else { self.level.clamp(0.0, 1.0) };
        let value = if muted {
            "muted".to_string()
        } else {
            format!("{} %", (self.level * 100.0).round() as u32)
        };
        let mark = container(icon(volume_icon(self.level, muted)).size(20))
            .center(HEIGHT)
            .style(move |look: &Look| container::Style {
                text_color: Some(if muted {
                    TEXT_ON_ERROR_CONTAINER
                } else {
                    look.on_primary_container
                }),
                background: Some(
                    if muted {
                        look.error_container
                    } else {
                        look.primary_container
                    }
                    .into(),
                ),
                border: Border {
                    radius: radius::FULL.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            });
        let bar = progress_bar(0.0..=1.0, level).girth(6).style(move |look: &Look| {
            let mut bar = style::progress_bar::bar(look);
            if muted {
                bar.bar = look.outline.into();
            }
            bar
        });
        drawer(
            shape().sliding(slide),
            container(
                row![
                    mark,
                    column![text(&self.label).font(font::strong()).size(14), bar]
                        .spacing(6)
                        .width(Fill),
                    container(text(value).size(size::SMALL).style(if muted {
                        style::text::error
                    } else {
                        style::text::dim
                    }))
                    .align_right(52),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding([0, 4])
            .center_y(Fill),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_outputs_name_is_found_in_what_wpctl_prints() {
        let printed = "id 52, type PipeWire:Interface:Node\n    media.class = \"Audio/Sink\"\n  * node.description = \"Built-in Audio Analog Stereo\"\n  * node.name = \"alsa_output.pci\"\n";
        assert_eq!(
            parse_description(printed).as_deref(),
            Some("Built-in Audio Analog Stereo")
        );
        assert_eq!(parse_description("nothing here"), None);
    }

    #[test]
    fn the_drawer_is_as_wide_as_the_line_and_its_room() {
        assert_eq!(shape().along, 376.0 + 8.0 + 24.0);
        assert_eq!(shape().across, 62.0);
    }
}
