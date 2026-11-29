// Draws the launcher into a PNG file, without a screen.
//
//     cargo run -p tau-shell --example launcher -- <folder> [font files]

use iced::Settings;
use iced_test::Simulator;
use tau_shell::apps::App;
use tau_shell::launcher::{Launcher, Message, surface};
use tau_ui::drawer::Slide;

fn main() {
    let mut args = std::env::args().skip(1);
    let to = std::path::PathBuf::from(args.next().expect("a folder for the picture"));
    let fonts: Vec<Vec<u8>> = args
        .map(|path| std::fs::read(&path).unwrap_or_else(|err| panic!("{path}: {err}")))
        .collect();

    let app = |name: &str, about: &str| App {
        id: name.to_lowercase(),
        name: name.to_string(),
        about: about.to_string(),
        command: name.to_lowercase(),
        terminal: false,
        ..App::default()
    };
    let apps = vec![
        app("Discord", "Internet Messenger"),
        app("Files", "File Manager"),
        app("Firefox", "Web Browser"),
        app("kitty", "Terminal"),
        app("Lutris", "Game Launcher"),
        app("Spotify", "Music"),
        app("Steam", "Games"),
        app("Settings", ""),
    ];
    let mut launcher = Launcher::with(tau_shell::bar::look(), apps, "kitty".to_string());
    let _ = launcher.update(Message::Query("s".into()));
    let _ = launcher.update(Message::Move(1));
    let mut commands = Launcher::with(tau_shell::bar::look(), Vec::new(), "kitty".to_string());
    let _ = commands.update(Message::Query(">".into()));
    let mut sum = Launcher::with(tau_shell::bar::look(), Vec::new(), "kitty".to_string());
    let _ = sum.update(Message::Query("= (19 + 23) * 2".into()));

    let settings = Settings {
        default_font: tau_ui::font::ui(),
        fonts: fonts.into_iter().map(Into::into).collect(),
        ..Settings::default()
    };
    // all the way out, at two moments of its way, and in two other modes
    let moments = [
        ("launcher", &launcher, Slide::out()),
        ("launcher-opening", &launcher, Slide::held(0.6, false)),
        ("launcher-closing", &launcher, Slide::held(0.75, true)),
        ("launcher-commands", &commands, Slide::out()),
        ("launcher-calculator", &sum, Slide::out()),
    ];
    for (name, launcher, slide) in moments {
        let mut window = Simulator::with_size(settings.clone(), surface(), launcher.view(&slide));
        let _ = std::fs::remove_file(to.join(format!("{name}-wgpu.png")));
        window
            .snapshot(&launcher.look)
            .expect("the launcher draws")
            .matches_image(to.join(name))
            .expect("the picture is written");
    }
}
