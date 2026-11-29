//! Content that shrinks to fit: laid out at the width it wants, then drawn smaller if the
//! room is less than that. For what must never scroll.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{self, Widget};
use iced::advanced::{Clipboard, Shell, mouse, overlay, renderer};
use iced::{Event, Length, Rectangle, Size, Transformation, Vector};

use crate::{Element, Look};

/// `content` at `width` and whatever height that gives it, scaled down as far as the room
/// asks, and by `scale` on top of that.
pub struct Fit<'a, Message> {
    content: Element<'a, Message>,
    width: f32,
    scale: f32,
}

impl<'a, Message> Fit<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>, width: f32) -> Fit<'a, Message> {
        Fit {
            content: content.into(),
            width,
            scale: 1.0,
        }
    }

    pub fn scale(mut self, scale: f32) -> Fit<'a, Message> {
        self.scale = scale;
        self
    }
}

/// How the content's own coordinates turn into the screen's: scaled around the top left
/// corner of where it is.
fn placing(layout: Layout<'_>) -> Transformation {
    let bounds = layout.bounds();
    let content = layout.children().next().unwrap().bounds();
    let factor = if content.width > 0.0 {
        bounds.width / content.width
    } else {
        1.0
    };
    Transformation::translate(bounds.x, bounds.y)
        * Transformation::scale(factor)
        * Transformation::translate(-bounds.x, -bounds.y)
}

impl<Message> Widget<Message, Look, iced::Renderer> for Fit<'_, Message> {
    fn tag(&self) -> widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<widget::Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut widget::Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut widget::Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let wanted = layout::Limits::new(Size::new(self.width, 0.0), Size::new(self.width, f32::INFINITY));
        let node = self.content.as_widget_mut().layout(tree, renderer, &wanted);
        let natural = node.size();
        let room = limits.max();
        let factor = (room.width / natural.width)
            .min(room.height / natural.height)
            .min(1.0)
            * self.scale;
        layout::Node::with_children(natural * factor, vec![node])
    }

    fn operate(
        &mut self,
        tree: &mut widget::Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout.children().next().unwrap(), renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut widget::Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let content = layout.children().next().unwrap();
        self.content.as_widget_mut().update(
            tree,
            event,
            content,
            cursor * placing(layout).inverse(),
            renderer,
            clipboard,
            shell,
            &content.bounds(),
        );
    }

    fn mouse_interaction(
        &self,
        tree: &widget::Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let content = layout.children().next().unwrap();
        self.content.as_widget().mouse_interaction(
            tree,
            content,
            cursor * placing(layout).inverse(),
            &content.bounds(),
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &widget::Tree,
        renderer: &mut iced::Renderer,
        look: &Look,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        let Some(shown) = layout.bounds().intersection(viewport) else {
            return;
        };
        let placing = placing(layout);
        let content = layout.children().next().unwrap();
        renderer.with_layer(shown, |renderer| {
            renderer.with_transformation(placing, |renderer| {
                self.content.as_widget().draw(
                    tree,
                    renderer,
                    look,
                    style,
                    content,
                    cursor * placing.inverse(),
                    &content.bounds(),
                );
            });
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut widget::Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Look, iced::Renderer>> {
        self.content.as_widget_mut().overlay(
            tree,
            layout.children().next().unwrap(),
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Fit<'a, Message>> for Element<'a, Message> {
    fn from(fit: Fit<'a, Message>) -> Element<'a, Message> {
        Element::new(fit)
    }
}
