// Draws the frame with the bar into a PNG file, without a screen.
//
//     cargo run -p tau-shell --example frame -- <folder> [font files]

use iced::Settings;
use iced_test::Simulator;
use tau_shell::bar::{Bar, Message};
use tau_shell::feed::{Event, Network, Status};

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
    let _ = bar.update(Message::Feed(Event::Status(Status {
        network: Network::Cable,
        volume: Some((0.6, false)),
        mic_muted: Some(false),
        battery: None,
    })));

    let settings = Settings {
        default_font: tau_ui::font::ui(),
        fonts: fonts.into_iter().map(Into::into).collect(),
        ..Settings::default()
    };
    let mut window = Simulator::with_size(settings, (1280.0, 800.0), tau_shell::frame::view(&bar));
    let _ = std::fs::remove_file(to.join("frame-wgpu.png"));
    // a color that is not in the theme stands in for the desktop behind the hole
    let mut look = bar.look.clone();
    look.page = iced::Color::from_rgb8(0x2a, 0x4a, 0x5e);
    window
        .snapshot(&look)
        .expect("the frame draws")
        .matches_image(to.join("frame"))
        .expect("the picture is written");
}
