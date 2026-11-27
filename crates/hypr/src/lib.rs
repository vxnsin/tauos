//! Hyprland from the outside: its two sockets and nothing else.
//!
//! The request socket takes one command per connection and answers it; the event socket
//! sends a line for everything that happens. Since Hyprland 0.57 the config is Lua and
//! so is everything that changes something: `eval` runs Lua inside Hyprland.

mod event;
mod instance;
pub mod lua;
mod types;

pub use event::Event;
pub use instance::{Error, Events, Instance};
pub use types::{Bind, Client, Monitor, Workspace, WorkspaceRef};
