//! The infinite canvas: every window floats on one endless plane per workspace and the
//! screen is a view that moves over it.
//!
//! Hyprland has no camera. Moving the view by (dx, dy) means moving every window of the
//! workspace by (-dx, -dy), and its window animation turns that into a glide. A window's
//! place on the canvas is its place on the screen plus the camera of its workspace.
//!
//! The engine decides where things go and is tested against a made-up desk; `Hypr` is
//! the same desk as Hyprland.

mod camera;
mod engine;
mod geometry;
mod hypr;
mod layout;
mod snapshot;

pub use camera::Cameras;
pub use engine::{Desk, Engine, Screen, Win};
pub use geometry::{Direction, Point, Rect};
pub use hypr::Hypr;
pub use layout::{GAP, Window, into_view, nearest, place_new, tidy};
pub use snapshot::{Snapshot, SnapshotMonitor, SnapshotWindow};
