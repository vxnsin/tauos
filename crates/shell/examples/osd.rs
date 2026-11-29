// Draws the OSD into a PNG file, without a screen.
//
//     cargo run -p tau-shell --example osd -- <folder> [font files]

use iced::Settings;
use iced_test::Simulator;
use tau_shell::osd::{Osd, shape};
use tau_ui::drawer::Slide;

fn main() {
    let mut args = std::env::args().skip(1);
    let to = std::path::PathBuf::from(args.next().expect("a folder for the picture"));
    let fonts: Vec<Vec<u8>> = args
        .map(|path| std::fs::read(&path).unwrap_or_else(|err| panic!("{path}: {err}")))
        .collect();

    let osd = Osd {
        label: "Built-in Audio Analog Stereo".into(),
        level: 0.62,
        muted: false,
    };
    let settings = Settings {
        default_font: tau_ui::font::ui(),
        fonts: fonts.into_iter().map(Into::into).collect(),
        ..Settings::default()
    };
    let mut look = tau_shell::bar::look();
    let mut window = Simulator::with_size(settings, shape().surface(), osd.view::<()>(&Slide::out()));
    let _ = std::fs::remove_file(to.join("osd-wgpu.png"));
    // a color that is not in the theme stands in for the desktop behind it
    look.page = iced::Color::from_rgb8(0x2a, 0x4a, 0x5e);
    window
        .snapshot(&look)
        .expect("the OSD draws")
        .matches_image(to.join("osd"))
        .expect("the picture is written");
}
