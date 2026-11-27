//! taud: what the desktop knows and must not forget when the shell restarts. For now that
//! is the theme, the layout and game mode; the services come one by one.

mod games;
mod serve;
mod state;

pub use games::{Games, is_game};
pub use serve::{broadcast, serve};
pub use state::State;
