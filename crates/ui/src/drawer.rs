//! A drawer: a panel that grows out of an edge of the frame and joins it with soft curves,
//! so that frame and panel read as one piece.
//!
//! The surface a drawer lives on does not move. What grows is one filled shape: the body,
//! and at its two ends on the edge a concave quarter circle that flares into the frame.

use iced::widget::canvas::{self, Canvas, Path};
use iced::widget::{container, stack};
use iced::{Padding, Point, Rectangle, Renderer, Size, mouse};

use crate::{Element, Look, padding, radius};

/// The edge of the hole a drawer comes out of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

/// The shape of a drawer that is `progress` (0 to 1) of the way out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub edge: Edge,
    /// The body's length along the edge.
    pub along: f32,
    /// The body's depth away from the edge when it is all the way out.
    pub across: f32,
    pub progress: f32,
    /// The radius of the two corners that are free of the frame.
    pub corner: f32,
}

impl Shape {
    pub fn new(edge: Edge, along: f32, across: f32) -> Shape {
        Shape {
            edge,
            along,
            across,
            progress: 1.0,
            corner: radius::DRAWER,
        }
    }

    /// How large the surface has to be: the body, and room for a joint at each end.
    pub fn surface(&self) -> Size {
        let long = self.along + 2.0 * radius::FILLET;
        match self.edge {
            Edge::Top | Edge::Bottom => Size::new(long, self.across),
            Edge::Left | Edge::Right => Size::new(self.across, long),
        }
    }

    /// A point given along the edge (`u`) and away from it (`v`), on the surface.
    fn at(&self, size: Size, u: f32, v: f32) -> Point {
        match self.edge {
            Edge::Top => Point::new(u, v),
            Edge::Bottom => Point::new(u, size.height - v),
            Edge::Left => Point::new(v, u),
            Edge::Right => Point::new(size.width - v, u),
        }
    }

    fn path(&self, size: Size) -> Option<Path> {
        let extent = self.progress.clamp(0.0, 1.0) * self.across;
        if extent < 0.5 {
            return None;
        }
        let (start, length) = (radius::FILLET, self.along);
        // the joints grow first, then the free corners
        let joint = radius::FILLET.min(extent);
        let corner = self.corner.min(extent - joint).min(length / 2.0).max(0.0);
        let at = |u: f32, v: f32| self.at(size, u, v);
        Some(Path::new(|path| {
            // a rounding of nothing is a plain corner
            let round = |path: &mut canvas::path::Builder, around: Point, to: Point, by: f32| {
                if by > 0.0 {
                    path.arc_to(around, to, by);
                } else {
                    path.line_to(around);
                    path.line_to(to);
                }
            };
            path.move_to(at(start - joint, 0.0));
            path.line_to(at(start + length + joint, 0.0));
            round(path, at(start + length, 0.0), at(start + length, joint), joint);
            path.line_to(at(start + length, extent - corner));
            round(
                path,
                at(start + length, extent),
                at(start + length - corner, extent),
                corner,
            );
            path.line_to(at(start + corner, extent));
            round(path, at(start, extent), at(start, extent - corner), corner);
            path.line_to(at(start, joint));
            round(path, at(start, 0.0), at(start - joint, 0.0), joint);
            path.close();
        }))
    }
}

impl<Message> canvas::Program<Message, Look> for Shape {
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
        if let Some(path) = self.path(bounds.size()) {
            frame.fill(&path, look.surface);
        }
        vec![frame.into_geometry()]
    }
}

/// A drawer that is all the way out, with `content` in its body. The surface it is put on
/// must have the size [`Shape::surface`] gives.
pub fn drawer<'a, Message: 'a>(
    shape: Shape,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let (pad, joint) = (padding::DRAWER, radius::FILLET);
    // the body lies between the joints; the content keeps the drawer's padding from it
    let inside = match shape.edge {
        Edge::Top | Edge::Bottom => Padding::new(pad).left(joint + pad).right(joint + pad),
        Edge::Left | Edge::Right => Padding::new(pad).top(joint + pad).bottom(joint + pad),
    };
    stack![
        Canvas::new(shape).width(iced::Fill).height(iced::Fill),
        container(content)
            .padding(inside)
            .width(iced::Fill)
            .height(iced::Fill),
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_surface_has_room_for_a_joint_at_each_end() {
        let bottom = Shape::new(Edge::Bottom, 720.0, 486.0);
        assert_eq!(bottom.surface(), Size::new(772.0, 486.0));
        let right = Shape::new(Edge::Right, 600.0, 430.0);
        assert_eq!(right.surface(), Size::new(430.0, 652.0));
    }

    #[test]
    fn the_shape_starts_at_the_edge_it_comes_out_of() {
        let size = Size::new(772.0, 486.0);
        let bottom = Shape::new(Edge::Bottom, 720.0, 486.0);
        assert_eq!(bottom.at(size, 26.0, 0.0), Point::new(26.0, 486.0));
        assert_eq!(bottom.at(size, 26.0, 486.0), Point::new(26.0, 0.0));
        let top = Shape::new(Edge::Top, 720.0, 486.0);
        assert_eq!(top.at(size, 26.0, 10.0), Point::new(26.0, 10.0));

        // nearly closed, there is nothing to draw
        let closed = Shape {
            progress: 0.0005,
            ..bottom
        };
        assert!(closed.path(size).is_none());
        assert!(bottom.path(size).is_some());
    }
}
