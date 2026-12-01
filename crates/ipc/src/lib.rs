//! How the parts of the desktop talk: one unix socket per process, JSON, one message per
//! line. A client sends calls and gets one reply for each; a process may also send events
//! nobody asked for, which a client reads between replies.
//!
//! ```text
//! -> {"id":1,"call":{"toggle":"launcher"}}
//! <- {"id":1,"ok":null}
//! <- {"event":{"opened":"launcher"}}
//! ```

mod client;
mod messages;
mod server;
mod wire;

pub use client::Client;
pub use messages::{
    Battery, BatteryCall, BatteryEvent, CanvasCall, DaemonCall, DaemonEvent, Fader, GoxlrCall, GoxlrEvent,
    Kind, Layout, Mixer, Part, Peripheral, ShellCall, ShellEvent,
};
pub use server::{Connection, Sender, listen};
pub use wire::{Call, Endpoint, Error, Frame};
