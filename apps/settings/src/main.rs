// tau-settings: the settings of the desktop, written to ~/.config/tau/tau.toml.

mod app;
mod devices;

fn main() -> iced::Result {
    app::run()
}
