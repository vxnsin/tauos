//! The switch: a track with a thumb that is small when off, larger when on, wide while
//! pressed, and springs from one side to the other.

use iced::widget::canvas::{self, Action, Canvas, Path, Stroke};
use iced::{Color, Event, Point, Rectangle, Renderer, Size, mouse, window};

use crate::look::mix;
use crate::time::Glide;
use crate::{DISABLED, Element, Look, control, motion};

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

impl<Message> canvas::Program<Message, Look> for Switch<'_, Message> {
    type State = State;

    fn update(
        &self,
        state: &mut State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        // whoever holds the value changed it: the thumb sets off
        if state.was != Some(self.on) {
            if state.was.is_some() {
                let mut side = state.side.unwrap_or(Glide::at(if self.on { 0.0 } else { 1.0 }));
                side.go(if self.on { 1.0 } else { 0.0 }, motion::SPRINGY, motion::SPRING);
                state.side = Some(side);
            }
            state.was = Some(self.on);
        }
        let toggled = self.toggled.as_ref()?;
        let hold = |state: &mut State, held: bool| {
            state.held = held;
            let mut hold = state.hold.unwrap_or(Glide::at(if held { 0.0 } else { 1.0 }));
            hold.go(if held { 1.0 } else { 0.0 }, motion::SMALL, motion::DECELERATE);
            state.hold = Some(hold);
        };
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if cursor.is_over(bounds) => {
                hold(state, true);
                Some(Action::request_redraw().and_capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.held => {
                hold(state, false);
                if cursor.is_over(bounds) {
                    Some(Action::publish(toggled(!self.on)).and_capture())
                } else {
                    Some(Action::request_redraw())
                }
            }
            // while something moves, every frame asks for the next
            Event::Window(window::Event::RedrawRequested(_)) => {
                let moving = [state.side, state.hold]
                    .into_iter()
                    .flatten()
                    .any(|glide| !glide.done());
                moving.then(Action::request_redraw)
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &State,
        renderer: &Renderer,
        look: &Look,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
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

        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let inset = BORDER / 2.0;
        let track = Path::rounded_rectangle(
            Point::new(inset, inset),
            Size::new(control::SWITCH_WIDTH - BORDER, control::SWITCH_HEIGHT - BORDER),
            ((control::SWITCH_HEIGHT - BORDER) / 2.0).into(),
        );
        frame.fill(&track, faded(mix(look.high, look.primary, shade)));
        frame.stroke(
            &track,
            Stroke::default()
                .with_width(BORDER)
                .with_color(faded(mix(look.outline, look.primary, shade))),
        );
        let thumb = thumb(side, hold);
        frame.fill(
            &Path::rounded_rectangle(thumb.position(), thumb.size(), (thumb.height / 2.0).into()),
            faded(mix(look.outline, look.on_primary, shade)),
        );
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.toggled.is_some() && cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }
}

/// A switch that shows `on`. A click says what it would be then; it never changes by
/// itself. Without `toggled` it is disabled.
pub fn toggle<'a, Message: 'a>(
    on: bool,
    toggled: Option<Box<dyn Fn(bool) -> Message + 'a>>,
) -> Element<'a, Message> {
    Canvas::new(Switch { on, toggled })
        .width(control::SWITCH_WIDTH)
        .height(control::SWITCH_HEIGHT)
        .into()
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
