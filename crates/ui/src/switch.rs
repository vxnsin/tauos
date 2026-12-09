//! The switch: a track with a thumb that is small when off, larger when on, wide while
//! pressed, and springs from one side to the other.
//!
//! Drawn as quads, like the containers around it. A canvas leaves its last picture behind
//! in the software renderer when the page it was on goes away.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{self, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, renderer};
use iced::{Background, Border, Color, Event, Length, Point, Rectangle, Size, window};

use crate::look::mix;
use crate::style::soft;
use crate::time::Glide;
use crate::{DISABLED, Element, Form, Look, control, motion};

const BORDER: f32 = 2.0;

struct Switch<'a, Message> {
    on: bool,
    /// What a click says, given what the switch would be after it. Without it the switch
    /// is disabled.
    toggled: Option<Box<dyn Fn(bool) -> Message + 'a>>,
}

/// Where the thumb is on its way, and whether the pointer holds it.
#[derive(Default)]
pub struct State {
    /// What the switch last showed, once it has shown anything.
    was: Option<bool>,
    /// From off (0) to on (1), while it moves.
    side: Option<Glide>,
    /// From let go (0) to held (1), while it changes.
    hold: Option<Glide>,
    held: bool,
}

/// The thumb's place on the track and its size, `side` of the way from off to on and
/// `hold` of the way from let go to held.
fn thumb(side: f32, hold: f32) -> Rectangle {
    let between = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let rest = 16.0 + 8.0 * side.clamp(0.0, 1.0);
    let width = between(rest, 28.0, hold);
    let height = between(rest, 24.0, hold);
    // off it starts 6 in, held 2; on it ends 4 before the track does
    let x = between(between(6.0, 2.0, hold), control::SWITCH_WIDTH - 4.0 - width, side);
    Rectangle::new(
        Point::new(x, (control::SWITCH_HEIGHT - height) / 2.0),
        Size::new(width, height),
    )
}

impl<Message> Widget<Message, Look, iced::Renderer> for Switch<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(
            Length::Fixed(control::SWITCH_WIDTH),
            Length::Fixed(control::SWITCH_HEIGHT),
        )
    }

    fn layout(
        &mut self,
        _tree: &mut widget::Tree,
        _renderer: &iced::Renderer,
        _limits: &layout::Limits,
    ) -> layout::Node {
        layout::Node::new(Size::new(control::SWITCH_WIDTH, control::SWITCH_HEIGHT))
    }

    fn update(
        &mut self,
        tree: &mut widget::Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &iced::Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        // whoever holds the value changed it: the thumb sets off
        if state.was != Some(self.on) {
            if state.was.is_some() {
                let mut side = state.side.unwrap_or(Glide::at(if self.on { 0.0 } else { 1.0 }));
                side.go(if self.on { 1.0 } else { 0.0 }, motion::SPRINGY, motion::SPRING);
                state.side = Some(side);
                shell.request_redraw();
            }
            state.was = Some(self.on);
        }
        let Some(toggled) = self.toggled.as_ref() else {
            return;
        };
        let hold = |state: &mut State, held: bool| {
            state.held = held;
            let mut hold = state.hold.unwrap_or(Glide::at(if held { 0.0 } else { 1.0 }));
            hold.go(if held { 1.0 } else { 0.0 }, motion::SMALL, motion::DECELERATE);
            state.hold = Some(hold);
        };
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if cursor.is_over(bounds) => {
                hold(state, true);
                shell.request_redraw();
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.held => {
                hold(state, false);
                shell.request_redraw();
                if cursor.is_over(bounds) {
                    shell.publish(toggled(!self.on));
                    shell.capture_event();
                }
            }
            // while something moves, every frame asks for the next
            Event::Window(window::Event::RedrawRequested(_)) => {
                let moving = [state.side, state.hold]
                    .into_iter()
                    .flatten()
                    .any(|glide| !glide.done());
                if moving {
                    shell.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &widget::Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if self.toggled.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &widget::Tree,
        renderer: &mut iced::Renderer,
        look: &Look,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        let state = tree.state.downcast_ref::<State>();
        let side = state
            .side
            .map_or(if self.on { 1.0 } else { 0.0 }, |glide| glide.value());
        let hold = state
            .hold
            .map_or(if state.held { 1.0 } else { 0.0 }, |glide| glide.value());
        // colors go straight from one to the other; only the thumb overshoots
        let shade = side.clamp(0.0, 1.0);
        let alpha = if self.toggled.is_some() { 1.0 } else { DISABLED };
        let faded = |color: Color| Color {
            a: color.a * alpha,
            ..color
        };
        let origin = layout.bounds().position();
        let track = Rectangle::new(origin, Size::new(control::SWITCH_WIDTH, control::SWITCH_HEIGHT));
        let thumb = thumb(side, hold);
        let thumb = Rectangle::new(Point::new(origin.x + thumb.x, origin.y + thumb.y), thumb.size());
        let round = |height: f32| Border {
            radius: (height / 2.0).into(),
            ..Border::default()
        };

        if look.form == Form::Soft {
            // a groove in the base that fills with the accent; the thumb stands in it
            let groove = mix(look.ground(), look.primary, shade);
            renderer.fill_quad(
                renderer::Quad {
                    bounds: track,
                    border: round(track.height),
                    ..renderer::Quad::default()
                },
                if alpha < 1.0 {
                    Background::Color(faded(groove))
                } else {
                    soft::concave(look, groove)
                },
            );
            let knob = mix(mix(look.ground(), Color::WHITE, 0.12), look.on_primary, shade);
            renderer.fill_quad(
                renderer::Quad {
                    bounds: thumb,
                    border: round(thumb.height),
                    shadow: soft::shadow(look, 2.0),
                    ..renderer::Quad::default()
                },
                if alpha < 1.0 {
                    Background::Color(faded(knob))
                } else {
                    soft::face(look, knob)
                },
            );
            return;
        }

        renderer.fill_quad(
            renderer::Quad {
                bounds: track,
                border: Border {
                    color: faded(mix(look.outline, look.primary, shade)),
                    width: BORDER,
                    ..round(track.height)
                },
                ..renderer::Quad::default()
            },
            faded(mix(look.high, look.primary, shade)),
        );
        renderer.fill_quad(
            renderer::Quad {
                bounds: thumb,
                border: round(thumb.height),
                ..renderer::Quad::default()
            },
            faded(mix(look.outline, look.on_primary, shade)),
        );
    }
}

/// A switch that shows `on`. A click says what it would be then; it never changes by
/// itself. Without `toggled` it is disabled.
pub fn toggle<'a, Message: 'a>(
    on: bool,
    toggled: Option<Box<dyn Fn(bool) -> Message + 'a>>,
) -> Element<'a, Message> {
    Element::new(Switch { on, toggled })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_grows_and_crosses_the_track() {
        let off = thumb(0.0, 0.0);
        assert_eq!((off.x, off.y, off.width, off.height), (6.0, 8.0, 16.0, 16.0));
        let on = thumb(1.0, 0.0);
        assert_eq!((on.x, on.y, on.width, on.height), (24.0, 4.0, 24.0, 24.0));
        let off_held = thumb(0.0, 1.0);
        assert_eq!((off_held.x, off_held.width, off_held.height), (2.0, 28.0, 24.0));
        let on_held = thumb(1.0, 1.0);
        assert_eq!((on_held.x, on_held.width, on_held.height), (20.0, 28.0, 24.0));
        // the spring carries it a little past the end
        assert!(thumb(1.05, 0.0).x > on.x);
    }
}
