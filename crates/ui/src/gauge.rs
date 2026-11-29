//! The gauge: three quarters of a ring, open at the bottom, filled as far as its value.

use iced::widget::canvas::{self, Canvas, LineCap, Path, Stroke, path::Arc};
use iced::widget::{container, stack};
use iced::{Color, Point, Radians, Rectangle, Renderer, mouse};

use crate::{Element, Look};

const THICKNESS: f32 = 10.0;

/// What a gauge's value means: its arc is drawn in the accent, or in a color that warns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Fine,
    Warn,
    Error,
}

impl Level {
    /// The level of `value`, given from where it warns and from where it is an error.
    pub fn of(value: f32, warn: f32, error: f32) -> Level {
        if value >= error {
            Level::Error
        } else if value >= warn {
            Level::Warn
        } else {
            Level::Fine
        }
    }
}

struct Ring {
    value: f32,
    level: Level,
}

impl<Message> canvas::Program<Message, Look> for Ring {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        look: &Look,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let size = bounds.width.min(bounds.height);
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        // from the bottom left over the top to the bottom right
        let arc = |sweep: f32| {
            Path::new(|path| {
                path.arc(Arc {
                    center,
                    radius: (size - THICKNESS) / 2.0,
                    start_angle: Radians(135.0_f32.to_radians()),
                    end_angle: Radians((135.0 + sweep).to_radians()),
                });
            })
        };
        let stroke = |color: Color| {
            Stroke::default()
                .with_width(THICKNESS)
                .with_line_cap(LineCap::Round)
                .with_color(color)
        };
        frame.stroke(&arc(270.0), stroke(look.high));
        let value = self.value.clamp(0.0, 1.0);
        // nothing at all at zero, or the round cap would show as a dot
        if value > 0.0 {
            frame.stroke(
                &arc(270.0 * value),
                stroke(match self.level {
                    Level::Fine => look.primary,
                    Level::Warn => look.warn,
                    Level::Error => look.error,
                }),
            );
        }
        vec![frame.into_geometry()]
    }
}

/// A gauge `size` across that is filled `value` (0 to 1) of the way, with `inside` in its
/// middle.
pub fn gauge<'a, Message: 'a>(
    value: f32,
    size: f32,
    level: Level,
    inside: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    stack![
        Canvas::new(Ring { value, level }).width(size).height(size),
        container(inside).center(size),
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_warns_near_its_end() {
        assert_eq!(Level::of(0.5, 0.85, 0.95), Level::Fine);
        assert_eq!(Level::of(0.85, 0.85, 0.95), Level::Warn);
        assert_eq!(Level::of(0.97, 0.85, 0.95), Level::Error);
    }
}
