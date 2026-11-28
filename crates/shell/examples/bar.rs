// Draws the bar into a PNG file, without a screen.
//
//     cargo run -p tau-shell --example bar -- <folder> [font files]

use iced::Settings;
use iced_test::Simulator;
use tau_shell::bar::{Bar, HEIGHT, Message};
use tau_shell::feed::{Desktop, Event, Workspace};

fn main() {
    let mut args = std::env::args().skip(1);
    let to = std::path::PathBuf::from(args.next().expect("a folder for the picture"));
    let fonts: Vec<Vec<u8>> = args
        .map(|path| std::fs::read(&path).unwrap_or_else(|err| panic!("{path}: {err}")))
        .collect();

    let mut bar = Bar::new();
    let _ = bar.update(Message::Feed(Event::Clock {
        time: "21:07".into(),
        date: "Sat 28 Nov".into(),
    }));
    let _ = bar.update(Message::Feed(Event::Desktop(Desktop {
        workspaces: vec![
            Workspace { id: 1, windows: 2 },
            Workspace { id: 2, windows: 1 },
            Workspace { id: 4, windows: 1 },
        ],
        active: 2,
        title: "tauos: cargo test".into(),
    })));

    let settings = Settings {
        default_font: tau_ui::font::ui(),
        fonts: fonts.into_iter().map(Into::into).collect(),
        ..Settings::default()
    };
    let mut window = Simulator::with_size(settings, (1280.0, f32::from(HEIGHT)), bar.view());
    let _ = std::fs::remove_file(to.join("bar-wgpu.png"));
    window
        .snapshot(&bar.look)
        .expect("the bar draws")
        .matches_image(to.join("bar"))
        .expect("the picture is written");
}
