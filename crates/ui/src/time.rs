//! Waiting and moving, for windows that have no timer of their own.

use std::time::{Duration, Instant};

use iced::futures::Stream;
use iced::futures::channel::mpsc::unbounded;
use iced::futures::channel::oneshot;

use crate::motion;

/// Is done `millis` from now. A thread sleeps for it, so it is for the odd wait, not for
/// something that ticks.
pub async fn after(millis: u64) {
    let (done, wait) = oneshot::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(millis));
        let _ = done.send(());
    });
    let _ = wait.await;
}

/// Does `work` on a thread of its own and is done when it is: for what may take a moment,
/// which a window must never wait for while it draws.
pub async fn apart<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (done, wait) = oneshot::channel();
    std::thread::spawn(move || {
        let _ = done.send(work());
    });
    wait.await.ok()
}

/// A beat about sixty times a second for `millis`, and one more after it, so that what
/// moves by it also arrives. For the length of one animation.
pub fn beats(millis: u64) -> impl Stream<Item = ()> {
    let (to, from) = unbounded();
    std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_millis(millis);
        while Instant::now() < end {
            if to.unbounded_send(()).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(16));
        }
        let _ = to.unbounded_send(());
    });
    from
}

/// How far along a curve is at `time`, both from 0 to 1. The curve is a cubic bezier from
/// (0, 0) to (1, 1) with these two control points, as in [`motion`]; it may overshoot.
pub fn ease(curve: [f32; 4], time: f32) -> f32 {
    let [x1, y1, x2, y2] = curve;
    let time = time.clamp(0.0, 1.0);
    let bezier = |a: f32, b: f32, s: f32| {
        let inverse = 1.0 - s;
        3.0 * inverse * inverse * s * a + 3.0 * inverse * s * s * b + s * s * s
    };
    // which point of the curve lies at this time: halving finds it closely enough
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let middle = (low + high) / 2.0;
        if bezier(x1, x2, middle) < time {
            low = middle;
        } else {
            high = middle;
        }
    }
    bezier(y1, y2, (low + high) / 2.0)
}

/// A value on its way from one number to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    from: f32,
    to: f32,
    started: Instant,
    millis: u64,
    curve: [f32; 4],
}

impl Glide {
    /// Rests at `value`.
    pub fn at(value: f32) -> Glide {
        Glide {
            from: value,
            to: value,
            started: Instant::now(),
            millis: 0,
            curve: motion::DECELERATE,
        }
    }

    /// Sets off from where it is now toward `to`.
    pub fn go(&mut self, to: f32, millis: u64, curve: [f32; 4]) {
        *self = Glide {
            from: self.value(),
            to,
            started: Instant::now(),
            millis,
            curve,
        };
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn done(&self) -> bool {
        self.started.elapsed() >= Duration::from_millis(self.millis)
    }

    /// How long it still has to go, in milliseconds.
    pub fn left(&self) -> u64 {
        self.millis
            .saturating_sub(self.started.elapsed().as_millis() as u64)
    }

    /// Where it is now.
    pub fn value(&self) -> f32 {
        if self.millis == 0 || self.done() {
            return self.to;
        }
        let time = self.started.elapsed().as_secs_f32() / (self.millis as f32 / 1000.0);
        self.from + (self.to - self.from) * ease(self.curve, time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_starts_at_nothing_and_ends_at_all() {
        for curve in [
            motion::DECELERATE,
            motion::ACCELERATE,
            motion::STANDARD,
            motion::SPRING,
        ] {
            assert!(ease(curve, 0.0).abs() < 0.001);
            assert!((ease(curve, 1.0) - 1.0).abs() < 0.001);
        }
        // what arrives is most of the way there early; what leaves is not
        assert!(ease(motion::DECELERATE, 0.3) > 0.8);
        assert!(ease(motion::ACCELERATE, 0.3) < 0.2);
        // the spring goes past the end before it settles
        assert!((0..100).any(|step| ease(motion::SPRING, step as f32 / 100.0) > 1.0));
    }

    #[test]
    fn a_glide_rests_goes_and_arrives() {
        let mut glide = Glide::at(0.0);
        assert!(glide.done());
        assert_eq!(glide.value(), 0.0);
        glide.go(1.0, 40, motion::DECELERATE);
        assert!(!glide.done());
        assert_eq!(glide.target(), 1.0);
        assert!(glide.left() <= 40);
        std::thread::sleep(Duration::from_millis(60));
        assert!(glide.done());
        assert_eq!(glide.value(), 1.0);
        // setting off again starts from where it is
        glide.go(0.0, 0, motion::DECELERATE);
        assert_eq!(glide.value(), 0.0);
    }
}
