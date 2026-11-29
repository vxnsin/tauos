// Draws the login screen into PNG files, without a screen.
//
//     cargo run -p tau-greeter --example screen -- <folder> [font files]

use iced::Settings;
use iced_test::Simulator;
use tau_greeter::screen::{Config, Greeter, Message, Power};
use tau_greeter::session::Heard;
use tau_ui::Look;

fn main() {
    let mut args = std::env::args().skip(1);
    let to = std::path::PathBuf::from(args.next().expect("a folder for the pictures"));
    let fonts: Vec<Vec<u8>> = args
        .map(|path| std::fs::read(&path).unwrap_or_else(|err| panic!("{path}: {err}")))
        .collect();

    let config = Config::parse(r#"{"user":"luis"}"#).expect("the config reads");
    let mut greeter = Greeter::new(Look::builtin(), config, "tauos".into(), None);
    let shoot = |greeter: &Greeter, name: &str| {
        let settings = Settings {
            default_font: tau_ui::font::ui(),
            fonts: fonts.iter().cloned().map(Into::into).collect(),
            ..Settings::default()
        };
        let mut window = Simulator::with_size(settings, (1920.0, 1080.0), greeter.view());
        let _ = std::fs::remove_file(to.join(format!("{name}-wgpu.png")));
        window
            .snapshot(&greeter.look)
            .expect("the screen draws")
            .matches_image(to.join(name))
            .expect("the picture is written");
    };

    let _ = greeter.update(Message::Clock {
        time: "21:07".into(),
        date: "Saturday 28 November".into(),
    });
    shoot(&greeter, "greeter-1-empty");
    let _ = greeter.update(Message::Typed("secret".into()));
    let _ = greeter.update(Message::Power(Power::Restart));
    shoot(&greeter, "greeter-2-typed");
    let _ = greeter.update(Message::Heard(Heard::WrongPassword));
    shoot(&greeter, "greeter-3-wrong");
}
