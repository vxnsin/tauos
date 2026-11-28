// tau-shell: draws the desktop's own parts on Hyprland. Without an argument that is the
// bar, which stays; `tau-shell launcher` opens the launcher, or closes the one that is open.

#[cfg(target_os = "linux")]
mod surfaces {
    use iced_exwlshell::layershell::application;
    use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer, LayerSize};
    use iced_exwlshell::settings::LayerShellSettings;
    use tau_shell::bar::{Bar, HEIGHT};
    use tau_shell::launcher::{Launcher, SIZE};

    pub fn bar() -> Result<(), iced_exwlshell::Error> {
        application(Bar::new, "tau-bar", Bar::update, Bar::view)
            .theme(|bar: &Bar| bar.look.clone())
            .subscription(Bar::subscription)
            .default_font(tau_ui::font::ui())
            .layer_settings(LayerShellSettings {
                anchor: Anchor::Top | Anchor::Left | Anchor::Right,
                layer: Layer::Top,
                exclusive_zone: i32::from(HEIGHT),
                size: LayerSize::fill_width(u32::from(HEIGHT)),
                keyboard_interactivity: KeyboardInteractivity::None,
                ..LayerShellSettings::default()
            })
            .run()
    }

    /// The launcher that is open, by the process id it left in a file.
    fn open_launcher(note: &std::path::Path) -> Option<u32> {
        let pid: u32 = std::fs::read_to_string(note).ok()?.trim().parse().ok()?;
        let name = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
        (name.trim() == "tau-shell").then_some(pid)
    }

    pub fn launcher() -> Result<(), iced_exwlshell::Error> {
        // The key that opens it also closes it: a second launcher ends the first and goes
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into());
        let note = std::path::PathBuf::from(runtime).join("tau-launcher.pid");
        if let Some(pid) = open_launcher(&note) {
            let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
            let _ = std::fs::remove_file(&note);
            return Ok(());
        }
        let _ = std::fs::write(&note, std::process::id().to_string());

        application(Launcher::boot, "tau-launcher", Launcher::update, Launcher::view)
            .theme(|launcher: &Launcher| launcher.look.clone())
            // only the rounded sheet shows, the corners around it stay clear
            .style(|_, look| iced::theme::Style {
                background_color: iced::Color::TRANSPARENT,
                text_color: look.text,
            })
            .subscription(Launcher::subscription)
            .default_font(tau_ui::font::ui())
            .layer_settings(LayerShellSettings {
                anchor: Anchor::empty(),
                layer: Layer::Overlay,
                exclusive_zone: 0,
                size: LayerSize::px(SIZE.0, SIZE.1),
                keyboard_interactivity: KeyboardInteractivity::Exclusive,
                ..LayerShellSettings::default()
            })
            .run()
    }
}

#[cfg(target_os = "linux")]
fn main() {
    let result = match std::env::args().nth(1).as_deref() {
        None => surfaces::bar(),
        Some("launcher") => surfaces::launcher(),
        Some(other) => {
            eprintln!("tau-shell: there is no {other}. It takes nothing, or launcher.");
            std::process::exit(2);
        }
    };
    if let Err(err) = result {
        eprintln!("tau-shell: {err}");
        std::process::exit(1);
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("tau-shell draws on Wayland, which this system does not have");
    std::process::exit(1);
}
