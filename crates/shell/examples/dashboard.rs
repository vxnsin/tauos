// Draws the dashboard's home tab into PNG files, without a screen: with something
// playing, and with nothing.
//
//     cargo run -p tau-shell --example dashboard -- <folder> [font files]

use chrono::NaiveDate;
use iced::Settings;
use iced_test::Simulator;
use tau_shell::calendar::Calendar;
use tau_shell::dashboard::Dashboard;
use tau_shell::media::Player;
use tau_shell::performance::Performance;
use tau_shell::weather::{Hour, Report};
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
    let today = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
    let playing = vec![Player {
        bus: "org.mpris.MediaPlayer2.spotify".to_string(),
        name: "Spotify".to_string(),
        playing: true,
        title: "Midnight City".to_string(),
        artist: "M83".to_string(),
        art: String::new(),
    }];
    let mut look = tau_shell::bar::look();
    // a color that is not in the theme stands in for the desktop behind the drawer
    look.page = iced::Color::from_rgb8(0x2a, 0x4a, 0x5e);
    let report = Report {
        location: "Würzburg".to_string(),
        temperature: 4,
        high: 6,
        low: -1,
        description: "Partly cloudy".to_string(),
        icon: "partly_cloudy_day",
        sunrise: 7 * 60 + 52,
        sunset: 16 * 60 + 22,
        hours: vec![
            Hour {
                hour: 15,
                icon: "partly_cloudy_day",
                temperature: 5,
            },
            Hour {
                hour: 18,
                icon: "clear_night",
                temperature: 2,
            },
            Hour {
                hour: 21,
                icon: "weather_snowy",
                temperature: 0,
            },
        ],
    };
    // with the weather on, with it off, and on while the service has not answered
    let pictures = [
        ("dashboard", playing, true, Some(report)),
        ("dashboard-quiet", Vec::new(), false, None),
        ("dashboard-asking", Vec::new(), true, None),
    ];
    for (name, players, on, report) in pictures {
        let dashboard = Dashboard::with(Calendar::on(today), players, Performance::default())
            .weather(on, report)
            .at(13 * 60 + 10);
        let mut window = Simulator::with_size(
            settings.clone(),
            dashboard.shape().surface(),
            dashboard.view(&Slide::out()),
        );
        let _ = std::fs::remove_file(to.join(format!("{name}-wgpu.png")));
        window
            .snapshot(&look)
            .expect("it draws")
            .matches_image(to.join(name))
            .expect("the picture is written");
    }
}
