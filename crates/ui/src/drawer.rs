//! A drawer: a panel that grows out of an edge of the frame and joins it with soft curves,
//! so that frame and panel read as one piece.
//!
//! The surface a drawer lives on does not move. What grows is one filled shape: the body,
//! and at its two ends on the edge a concave quarter circle that flares into the frame.

use iced::widget::canvas::{self, Canvas, Path};
use iced::widget::{container, stack};
use iced::{Padding, Point, Rectangle, Renderer, Size, Vector, mouse};

use crate::ride::Ride;
use crate::time::Glide;
use crate::{Element, Look, motion, padding, radius};

/// How far what is in a drawer moves toward the edge while it fades.
const NUDGE: f32 = 8.0;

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
    /// On its way back in: what is in it then fades sooner than it came.
    pub closing: bool,
    /// The radius of the two corners that are free of the frame.
    pub corner: f32,
    /// The room between the body's edge and what is in it.
    pub padding: f32,
}

impl Shape {
    pub fn new(edge: Edge, along: f32, across: f32) -> Shape {
        Shape {
            edge,
            along,
            across,
            progress: 1.0,
            closing: false,
            corner: radius::DRAWER,
            padding: padding::DRAWER,
        }
    }

    /// A menu that hangs off the bar: a drawer out of the top edge around content of that
    /// size, with less room inside and tighter corners.
    pub fn menu(width: f32, height: f32) -> Shape {
        let padding = 6.0;
        Shape {
            corner: radius::LARGE,
            padding,
            ..Shape::new(Edge::Top, width + 2.0 * padding, height + 2.0 * padding)
        }
    }

    /// The same drawer, as far out as `slide` is.
    pub fn sliding(self, slide: &Slide) -> Shape {
        Shape {
            progress: slide.progress(),
            closing: slide.is_closing(),
            ..self
        }
    }

    /// Where on the surface the body is when it is all the way out. The joints beside it
    /// are drawn, but a click there is not for the drawer.
    pub fn body(&self) -> Rectangle {
        match self.edge {
            Edge::Top | Edge::Bottom => Rectangle::new(
                Point::new(radius::FILLET, 0.0),
                Size::new(self.along, self.across),
            ),
            Edge::Left | Edge::Right => Rectangle::new(
                Point::new(0.0, radius::FILLET),
                Size::new(self.across, self.along),
            ),
        }
    }

    /// How much of what is in it shows, from 0 to 1. It comes in after the shape is a
    /// third out, and is gone when the shape is a third of the way back.
    pub fn opacity(&self) -> f32 {
        let progress = self.progress.clamp(0.0, 1.0);
        let opacity = if self.closing {
            1.5 * progress - 0.5
        } else {
            (progress - 0.35) / 0.65
        };
        opacity.clamp(0.0, 1.0)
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

/// The drawer's own color over what is in it, which fades the content: the body has one
/// flat color, so a veil of it is the same as content that is not all there.
struct Veil(Shape);

impl<Message> canvas::Program<Message, Look> for Veil {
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
        if let Some(path) = self.0.path(bounds.size()) {
            let veil = iced::Color {
                a: look.surface.a * (1.0 - self.0.opacity()),
                ..look.surface
            };
            frame.fill(&path, veil);
        }
        vec![frame.into_geometry()]
    }
}

/// A drawer's way out of its edge and back in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slide {
    glide: Glide,
    closing: bool,
}

impl Slide {
    /// In, and not on its way anywhere.
    pub fn away() -> Slide {
        Slide {
            glide: Glide::at(0.0),
            closing: true,
        }
    }

    /// All the way out.
    pub fn out() -> Slide {
        Slide {
            glide: Glide::at(1.0),
            closing: false,
        }
    }

    /// Standing still part of the way, for a picture of it.
    pub fn held(progress: f32, closing: bool) -> Slide {
        Slide {
            glide: Glide::at(progress),
            closing,
        }
    }

    /// Sets off outward from where it is. Gives the time that takes, in milliseconds.
    pub fn open(&mut self) -> u64 {
        self.closing = false;
        self.glide.go(1.0, motion::DRAWER_IN, motion::DECELERATE);
        motion::DRAWER_IN
    }

    /// Sets off back in from where it is. Gives the time that takes, in milliseconds.
    pub fn close(&mut self) -> u64 {
        self.closing = true;
        self.glide.go(0.0, motion::DRAWER_OUT, motion::DECELERATE);
        motion::DRAWER_OUT
    }

    pub fn progress(&self) -> f32 {
        self.glide.value()
    }

    pub fn is_closing(&self) -> bool {
        self.closing
    }

    /// Back in all the way.
    pub fn is_away(&self) -> bool {
        self.closing && self.glide.done()
    }
}

/// A drawer with `content` in its body, as far out as its shape says. The surface it is
/// put on must have the size [`Shape::surface`] gives. The content has the body's full
/// size all along: its far side rides on the edge that moves, and what is not out yet is
/// cut off. On the way it fades, and sits a little nearer the edge it came from.
pub fn drawer<'a, Message: 'a>(
    shape: Shape,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let joint = radius::FILLET;
    let extent = (shape.progress.clamp(0.0, 1.0) * shape.across).max(0.0);
    let opacity = shape.opacity();
    let nudge = NUDGE * (1.0 - opacity);
    // the body at its full size, of which the part that is out shows; its far side is on
    // the edge that moves, less the nudge toward the edge it came from
    let hidden = shape.across - extent + nudge;
    let (full, shown, offset) = match shape.edge {
        Edge::Top => (
            Size::new(shape.along, shape.across),
            Size::new(shape.along, extent),
            Vector::new(0.0, -hidden),
        ),
        Edge::Bottom => (
            Size::new(shape.along, shape.across),
            Size::new(shape.along, extent),
            Vector::new(0.0, nudge),
        ),
        Edge::Left => (
            Size::new(shape.across, shape.along),
            Size::new(extent, shape.along),
            Vector::new(-hidden, 0.0),
        ),
        Edge::Right => (
            Size::new(shape.across, shape.along),
            Size::new(extent, shape.along),
            Vector::new(nudge, 0.0),
        ),
    };
    let body = container(content)
        .padding(shape.padding)
        .width(iced::Fill)
        .height(iced::Fill);
    let out = Ride::new(body, full, shown, offset);
    // and that part sits against the edge the drawer comes out of, between the joints
    let placed = match shape.edge {
        Edge::Top => container(out)
            .padding(Padding::ZERO.left(joint))
            .align_top(iced::Fill),
        Edge::Bottom => container(out)
            .padding(Padding::ZERO.left(joint))
            .align_bottom(iced::Fill),
        Edge::Left => container(out)
            .padding(Padding::ZERO.top(joint))
            .align_left(iced::Fill),
        Edge::Right => container(out)
            .padding(Padding::ZERO.top(joint))
            .align_right(iced::Fill),
    }
    .width(iced::Fill)
    .height(iced::Fill);
    let layers = stack![Canvas::new(shape).width(iced::Fill).height(iced::Fill), placed];
    if opacity < 0.995 {
        layers
            .push(Canvas::new(Veil(shape)).width(iced::Fill).height(iced::Fill))
            .into()
    } else {
        layers.into()
    }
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

    #[test]
    fn what_is_in_it_comes_late_and_leaves_early() {
        let shape = Shape::new(Edge::Top, 200.0, 100.0);
        let at = |progress: f32, closing: bool| {
            Shape {
                progress,
                closing,
                ..shape
            }
            .opacity()
        };
        assert_eq!(at(0.3, false), 0.0);
        assert!((at(0.675, false) - 0.5).abs() < 0.001);
        assert_eq!(at(1.0, false), 1.0);
        assert_eq!(at(1.0, true), 1.0);
        assert!((at(0.6, true) - 0.4).abs() < 0.001);
        assert_eq!(at(0.3, true), 0.0);
    }

    #[test]
    fn a_slide_goes_out_and_comes_back() {
        let mut slide = Slide::away();
        assert!(slide.is_away());
        assert_eq!(slide.open(), motion::DRAWER_IN);
        assert!(!slide.is_closing() && !slide.is_away());
        assert_eq!(slide.close(), motion::DRAWER_OUT);
        assert!(slide.is_closing() && !slide.is_away(), "it takes its time back");
        assert_eq!(Slide::out().progress(), 1.0);
        let shape = Shape::new(Edge::Right, 600.0, 430.0).sliding(&Slide::held(0.5, true));
        assert_eq!((shape.progress, shape.closing), (0.5, true));
        assert_eq!(
            shape.body(),
            Rectangle::new(Point::new(0.0, 26.0), Size::new(430.0, 600.0))
        );
    }
}
