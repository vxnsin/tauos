// Draws the notification cards and the history into PNG files, without a screen.
//
//     cargo run -p tau-shell --example notifications -- <folder> [font files]

use iced::Settings;
use iced_test::Simulator;
use tau_shell::bus::{Heard, entry};
use tau_shell::notifications::{Message, Notifications};
use tau_ui::drawer::Slide;

fn main() {
    let mut args = std::env::args().skip(1);
    let to = std::path::PathBuf::from(args.next().expect("a folder for the picture"));
    let fonts: Vec<Vec<u8>> = args
        .map(|path| std::fs::read(&path).unwrap_or_else(|err| panic!("{path}: {err}")))
        .collect();
    let settings = Settings {
        default_font: tau_ui::font::ui(),
        fonts: fonts.into_iter().map(Into::into).collect(),
        ..Settings::default()
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let mut all = Notifications::new();
    let arrived = [
        entry(
            1,
            "Steam",
            "Download complete",
            "Hades II is ready to play.",
            &["play", "Play"],
            false,
            -1,
            now - 400,
        ),
        entry(
            2,
            "Vesktop",
            "mara",
            "are you on tonight? we need a fourth for the raid and nobody else has answered yet, so say something",
            &["default", "", "reply", "Reply", "open", "Open"],
            false,
            -1,
            now - 70,
        ),
        entry(3, "Updates", "12 updates", "", &[], true, 0, now),
    ];
    for entry in arrived {
        all.update(Message::Heard(Heard::Notify(entry)));
    }
    all.update(Message::Over(2));
    // let them arrive before the picture is taken
    std::thread::sleep(std::time::Duration::from_millis(700));

    let mut look = tau_shell::bar::look();
    let pictures = [
        ("notifications", all.surface(), all.cards()),
        (
            "notification-history",
            all.shape().surface(),
            all.history_view(&Slide::out()),
        ),
    ];
    // a color that is not in the theme stands in for the desktop behind them
    look.page = iced::Color::from_rgb8(0x2a, 0x4a, 0x5e);
    for (name, size, view) in pictures {
        let mut window = Simulator::with_size(settings.clone(), size, view);
        let _ = std::fs::remove_file(to.join(format!("{name}-wgpu.png")));
        window
            .snapshot(&look)
            .expect("it draws")
            .matches_image(to.join(name))
            .expect("the picture is written");
    }
}
