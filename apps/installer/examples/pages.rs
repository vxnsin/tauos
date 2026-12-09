// Draws every page of the installer's window into PNG files, without a screen.
//
//     cargo run -p tauos-install --example pages -- <folder> [font files]
//
// The fonts are the ones the desktop is set in; without them the pictures show whatever
// font this machine has instead.

use iced::Settings;
use iced_test::Simulator;
use tauos_install::gui::{App, Message, Page, Slot, view, work};

const UUID: &str = "6f2b1c0e-8a4d-4e7b-9c31-5d2a7f0b9e44";

fn shoot(app: &App, fonts: &[Vec<u8>], to: &std::path::Path, name: &str) {
    let settings = Settings {
        default_font: tau_ui::font::ui(),
        fonts: fonts.iter().cloned().map(Into::into).collect(),
        ..Settings::default()
    };
    let mut window = Simulator::with_size(settings, (1180.0, 760.0), view(app));
    let picture = window.snapshot(&app.look).expect("the page draws");
    picture
        .matches_image(to.join(name))
        .expect("the picture is written");
}

fn main() {
    let mut args = std::env::args().skip(1);
    let to = std::path::PathBuf::from(args.next().expect("a folder for the pictures"));
    let fonts: Vec<Vec<u8>> = args
        .map(|path| std::fs::read(&path).unwrap_or_else(|err| panic!("{path}: {err}")))
        .collect();
    let _ = std::fs::remove_dir_all(&to);

    let mut app = App::new(App::example_system(), UUID.to_string(), true);
    let step = |app: &mut App, name: &str, messages: Vec<Message>| {
        for message in messages {
            let _ = app.update(message);
        }
        shoot(app, &fonts, &to, name);
    };

    step(&mut app, "0-welcome", vec![]);
    step(
        &mut app,
        "1-keyboard",
        vec![
            Message::Mode(tauos_install::gui::Mode::Custom),
            Message::Keyboard(2),
            Message::Try("zy äöü ß".into()),
        ],
    );
    step(
        &mut app,
        "2-region",
        vec![Message::Next, Message::ZoneSearch("ber".into())],
    );
    step(
        &mut app,
        "3-disk",
        vec![
            Message::Next,
            Message::Disk("/dev/nvme0n1".into()),
            Message::Encrypt(true),
            Message::Passphrase("a long one".into()),
        ],
    );
    step(
        &mut app,
        "4-user",
        vec![
            Message::PassphraseAgain("a long one".into()),
            Message::Next,
            Message::User("luis".into()),
            Message::Password("secret".into()),
            Message::PasswordAgain("secret".into()),
        ],
    );
    step(&mut app, "5-desktop", vec![Message::Next]);
    step(
        &mut app,
        "5b-own-colors",
        vec![
            Message::OwnColors,
            Message::Pick(Slot::Primary, "#7fd6e0".parse().unwrap()),
            Message::Pick(Slot::Accent, "#f2c97d".parse().unwrap()),
            Message::Pick(Slot::Background, "#0f1115".parse().unwrap()),
        ],
    );
    step(
        &mut app,
        "5c-own-colors-light",
        vec![
            Message::Pick(Slot::Background, "#f4f1f8".parse().unwrap()),
            Message::Pick(Slot::Primary, "#d0bcff".parse().unwrap()),
        ],
    );
    step(
        &mut app,
        "6-programs",
        vec![
            Message::Pick(Slot::Background, "#141218".parse().unwrap()),
            Message::Theme(0),
            Message::Next,
            Message::Terminal("kitty"),
            Message::Program("discord"),
            Message::Program("spotify"),
        ],
    );
    step(
        &mut app,
        "6b-more",
        vec![
            Message::Games,
            Message::Program("vesktop"),
            Message::Program("obs"),
        ],
    );
    // what pacman -Ss would find; the example asks no repository
    let found = |name: &str, repo: &str, about: &str| work::Found {
        name: name.into(),
        repo: repo.into(),
        about: about.into(),
    };
    step(
        &mut app,
        "6c-store",
        vec![
            Message::StoreSearch("blender".into()),
            Message::Found(
                "blender".into(),
                vec![
                    found(
                        "blender",
                        "extra",
                        "A fully integrated 3D graphics creation suite",
                    ),
                    found("blender-plugin-bool", "extra", "Booleans for Blender, fast"),
                    found("python-bpy", "extra", "Blender as a Python module"),
                    found("blender-4.2", "extra", "The 4.2 LTS release of Blender"),
                ],
            ),
            Message::Package("python-bpy".into()),
        ],
    );
    step(
        &mut app,
        "6d-own-picks",
        vec![
            Message::Package("htop".into()),
            Message::StoreSearch(String::new()),
        ],
    );
    step(
        &mut app,
        "6e-versions",
        vec![
            Message::StoreSearch(String::new()),
            Message::Program("java"),
            Message::Version("java", "21"),
            Message::Program("node"),
        ],
    );
    step(&mut app, "7-summary", vec![Message::Next]);
    assert_eq!(app.page, Page::Summary);

    let line = |text: &str| Message::Work(work::Event::Line(text.into()));
    app.page = Page::Install;
    step(
        &mut app,
        "8-install",
        vec![
            Message::Work(work::Event::Step {
                number: 5,
                of: 12,
                title: "Installing packages".into(),
            }),
            line("Packages (553) abseil-cpp-20260817.0-2  acl-2.4.0-1  adwaita-cursors-51.0-1"),
            line(" mesa-1:26.3.1-3-x86_64 downloading..."),
            line(" hyprland-0.57.2-2-x86_64 downloading..."),
        ],
    );
    step(&mut app, "8b-details", vec![Message::Details(true)]);
    step(
        &mut app,
        "9-done",
        vec![Message::Details(false), Message::Work(work::Event::Done(Ok(())))],
    );
    step(
        &mut app,
        "10-failed",
        vec![Message::Work(work::Event::Done(Err(
            "step 5 failed: pacstrap failed: exit status: 1".into(),
        )))],
    );
    println!("{}", to.display());
}
