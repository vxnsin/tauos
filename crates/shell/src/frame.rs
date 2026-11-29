//! The frame around the screen: the bar as its top edge, a thin border on the other three,
//! and the desktop as a hole with round corners. It is one see-through surface over the
//! whole screen; four empty surfaces along the edges keep the windows inside the hole.

use iced::widget::canvas::{self, Canvas, Fill, Path, fill::Rule};
use iced::widget::{column, space, stack};
use iced::{Point, Rectangle, Renderer, Size, mouse};
use tau_ui::{Element, Look, frame, radius};

use crate::bar::{Bar, Message};

/// The surface color everywhere but in the hole.
struct Around;

impl canvas::Program<Message, Look> for Around {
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
        let (width, height) = (bounds.width, bounds.height);
        let (left, top) = (frame::BORDER, frame::BAR);
        let hole = Size::new(width - 2.0 * frame::BORDER, height - frame::BAR - frame::BORDER);
        if hole.width <= 0.0 || hole.height <= 0.0 {
            return vec![frame.into_geometry()];
        }
        let corner = radius::HOLE.min(hole.width / 2.0).min(hole.height / 2.0);
        // one shape, the whole screen with the hole cut out of it: where the two overlap
        // an even count of edges is crossed, and nothing is filled
        let shape = Path::new(|path| {
            path.rectangle(Point::ORIGIN, Size::new(width, height));
            path.rounded_rectangle(Point::new(left, top), hole, corner.into());
        });
        frame.fill(
            &shape,
            Fill {
                style: canvas::Style::Solid(look.surface),
                rule: Rule::EvenOdd,
            },
        );
        vec![frame.into_geometry()]
    }
}

/// The frame with the bar in its top edge, as large as the screen.
pub fn view(bar: &Bar) -> Element<'_, Message> {
    stack![
        Canvas::new(Around).width(iced::Fill).height(iced::Fill),
        column![bar.view(), space().height(iced::Fill)],
    ]
    .into()
}
