// Draws the hotkey overlay into PNG files, without a screen.
//
//     cargo run -p tau-shell --example hotkeys -- <folder> [font files]

use iced::Settings;
use iced_test::Simulator;
use tau_hypr::Bind;
use tau_shell::hotkeys::Hotkeys;

fn main() {
    let mut args = std::env::args().skip(1);
    let to = std::path::PathBuf::from(args.next().expect("a folder for the picture"));
    let fonts: Vec<Vec<u8>> = args
        .map(|path| std::fs::read(&path).unwrap_or_else(|err| panic!("{path}: {err}")))
        .collect();

    let bind = |modmask: u32, key: &str, description: &str| Bind {
        modmask,
        key: key.to_string(),
        keycode: 0,
        description: description.to_string(),
        dispatcher: String::new(),
        arg: String::new(),
        mouse: false,
    };
    let mut binds = vec![
        bind(64, "Return", "tau: apps · terminal"),
        bind(64, "Q", "tau: windows · close the window"),
        bind(64, "F", "tau: windows · fullscreen"),
        bind(64, "M", "tau: windows · maximize"),
        bind(64, "V", "tau: windows · float or tile"),
        bind(64, "Space", "tau: shell · launcher"),
        bind(64, "C", "tau: shell · control center"),
        bind(64, "F1", "tau: shell · hotkeys"),
        bind(8, "Tab", "tau: windows · next window, brought up"),
        bind(64 | 8, "B", "tau: windows · window to the back"),
        bind(65, "E", "tau: shell · log out"),
        bind(64, "B", "apps · browser"),
        bind(0, "XF86AudioRaiseVolume", "tau: media · volume up"),
        bind(0, "XF86AudioLowerVolume", "tau: media · volume down"),
        bind(0, "XF86AudioMute", "tau: media · mute"),
    ];
    for arrow in ["left", "right", "up", "down"] {
        binds.push(bind(64, arrow, "tau: windows · focus the window that way"));
        binds.push(bind(65, arrow, "tau: windows · move the window that way"));
    }
    for digit in 0..10 {
        binds.push(bind(
            64,
            &digit.to_string(),
            "tau: workspaces · go to a workspace",
        ));
        binds.push(bind(
            65,
            &digit.to_string(),
            "tau: workspaces · move the window to a workspace",
        ));
    }
    let look = tau_shell::bar::look();
    let settings = Settings {
        default_font: tau_ui::font::ui(),
        fonts: fonts.into_iter().map(Into::into).collect(),
        ..Settings::default()
    };
    // on a large screen, on a small one where it has to shrink, and on its way in
    let pictures = [
        ("hotkeys", true, (1920.0, 1080.0), 1.0),
        ("hotkeys-small", false, (1280.0, 800.0), 1.0),
        ("hotkeys-coming", true, (1920.0, 1080.0), 0.4),
    ];
    for (name, german, size, shown) in pictures {
        let hotkeys = Hotkeys::with(&binds, german);
        let mut window = Simulator::with_size(settings.clone(), size, hotkeys.view(shown));
        let _ = std::fs::remove_file(to.join(format!("{name}-wgpu.png")));
        window
            .snapshot(&look)
            .expect("the overlay draws")
            .matches_image(to.join(name))
            .expect("the picture is written");
    }
}
