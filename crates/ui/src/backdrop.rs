//! What is behind everything when there is no picture: the page color with two soft
//! glows. The login screen has it, and the desktop until a wallpaper is picked.

use iced::widget::canvas::{self, Canvas, Path};
use iced::{Color, Fill, Point, Rectangle, Renderer, mouse};

use crate::{Element, Look};

/// The backdrop: the page color with two soft glows, one in the accent top left and a
/// faint one bottom right.
struct Glows;

/// The glows as they were last worked out, and the colors they were worked out for. They
/// are the same from one frame to the next, and working them out again each time costs
/// far more than drawing them.
#[derive(Default)]
struct Kept {
    drawn: canvas::Cache,
    colors: std::cell::Cell<Option<(Color, Color, Color)>>,
}

impl<Message> canvas::Program<Message, Look> for Glows {
    type State = Kept;

    fn draw(
        &self,
        kept: &Kept,
        renderer: &Renderer,
        look: &Look,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        // another theme: what was kept is of the wrong colors
        let colors = (look.page, look.primary_container, look.tertiary);
        if kept.colors.get() != Some(colors) {
            kept.drawn.clear();
            kept.colors.set(Some(colors));
        }
        let glows = kept.drawn.draw(renderer, bounds.size(), |frame| {
            let (width, height) = (bounds.width, bounds.height);
            frame.fill_rectangle(Point::ORIGIN, bounds.size(), look.page);
            // The toolkit has no glow of its own: many faint circles on top of each other,
            // each a little smaller, get darker toward the middle the same way
            let mut glow = |center: Point, reach: f32, color: Color, strength: f32| {
                const RINGS: u32 = 56;
                let each = 1.0 - (1.0 - strength).powf(1.0 / RINGS as f32);
                for ring in 0..RINGS {
                    let size = reach * (1.0 - ring as f32 / RINGS as f32);
                    frame.fill(&Path::circle(center, size), Color { a: each, ..color });
                }
            };
            glow(
                Point::new(0.22 * width, 0.18 * height),
                0.55 * width,
                look.primary_container,
                0.55,
            );
            glow(
                Point::new(0.85 * width, 0.95 * height),
                0.45 * width,
                look.tertiary,
                0.16,
            );
        });
        vec![glows]
    }
}

/// The glows, as large as the room they are given.
pub fn glows<'a, Message: 'a>() -> Element<'a, Message> {
    Canvas::new(Glows).width(Fill).height(Fill).into()
}
