//! What rides in a drawer: content that keeps its full size while only a part of it is in
//! sight. iced's own containers would squeeze it into the part that shows.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{self, Widget};
use iced::advanced::{Clipboard, Shell, mouse, overlay, renderer};
use iced::{Event, Length, Point, Rectangle, Size, Vector};

use crate::{Element, Look};

/// `content` laid out at `full` size, of which the part `shown` at `offset` is drawn and
/// takes clicks.
pub struct Ride<'a, Message> {
    content: Element<'a, Message>,
    full: Size,
    shown: Size,
    offset: Vector,
}

impl<'a, Message> Ride<'a, Message> {
    /// `offset` is where the content's top left corner lies, seen from the top left
    /// corner of the part that shows. It is zero or less.
    pub fn new(
        content: impl Into<Element<'a, Message>>,
        full: Size,
        shown: Size,
        offset: Vector,
    ) -> Ride<'a, Message> {
        Ride {
            content: content.into(),
            full,
            shown,
            offset,
        }
    }
}

impl<Message> Widget<Message, Look, iced::Renderer> for Ride<'_, Message> {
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
        Size::new(Length::Fixed(self.shown.width), Length::Fixed(self.shown.height))
    }

    fn layout(
        &mut self,
        tree: &mut widget::Tree,
        renderer: &iced::Renderer,
        _limits: &layout::Limits,
    ) -> layout::Node {
        // the content is given its whole size whatever room there is
        let node = self
            .content
            .as_widget_mut()
            .layout(tree, renderer, &layout::Limits::new(self.full, self.full))
            .move_to(Point::new(self.offset.x, self.offset.y));
        layout::Node::with_children(self.shown, vec![node])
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
        viewport: &Rectangle,
    ) {
        // the pointer counts only on the part that is in sight
        let cursor = if cursor.is_over(layout.bounds()) {
            cursor
        } else {
            mouse::Cursor::Unavailable
        };
        self.content.as_widget_mut().update(
            tree,
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &widget::Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::None;
        }
        self.content.as_widget().mouse_interaction(
            tree,
            layout.children().next().unwrap(),
            cursor,
            viewport,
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
        let cursor = if cursor.is_over(shown) {
            cursor
        } else {
            mouse::Cursor::Unavailable
        };
        renderer.with_layer(shown, |renderer| {
            self.content.as_widget().draw(
                tree,
                renderer,
                look,
                style,
                layout.children().next().unwrap(),
                cursor,
                &shown,
            );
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

impl<'a, Message: 'a> From<Ride<'a, Message>> for Element<'a, Message> {
    fn from(ride: Ride<'a, Message>) -> Element<'a, Message> {
        Element::new(ride)
    }
}
