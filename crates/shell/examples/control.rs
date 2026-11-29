// Draws the control center into a PNG file, without a screen.
//
//     cargo run -p tau-shell --example control -- <folder> [font files]

use iced::Settings;
use iced_test::Simulator;
use tau_shell::control::ControlCenter;
use tau_shell::feed::{Network, Status};
use tau_ui::drawer::Slide;

fn main() {
    let mut args = std::env::args().skip(1);
    let to = std::path::PathBuf::from(args.next().expect("a folder for the picture"));
    let fonts: Vec<Vec<u8>> = args
        .map(|path| std::fs::read(&path).unwrap_or_else(|err| panic!("{path}: {err}")))
        .collect();

    let status = Status {
        network: Network::Wifi(72),
        volume: Some((0.62, false)),
        mic_muted: Some(true),
        battery: Some((0.8, false)),
    };
    let center = ControlCenter::made_up(status, Some(true), Some(false), Some(false), Some(0.45));

    let settings = Settings {
        default_font: tau_ui::font::ui(),
        fonts: fonts.into_iter().map(Into::into).collect(),
        ..Settings::default()
    };
    let mut look = tau_shell::bar::look();
    let mut window = Simulator::with_size(settings, center.shape().surface(), center.view(&Slide::out()));
    let _ = std::fs::remove_file(to.join("control-wgpu.png"));
    // a color that is not in the theme stands in for the desktop behind the drawer
    look.page = iced::Color::from_rgb8(0x2a, 0x4a, 0x5e);
    window
        .snapshot(&look)
        .expect("the control center draws")
        .matches_image(to.join("control"))
        .expect("the picture is written");
}
