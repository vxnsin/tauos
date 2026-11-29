// Draws the dashboard's performance pane into a PNG file, without a screen.
//
//     cargo run -p tau-shell --example performance -- <folder> [font files]

use iced::Settings;
use iced::widget::container;
use iced_test::Simulator;
use tau_shell::performance::{HEIGHT, Message, Performance};
use tau_shell::stats::Stats;
use tau_shell::tasks::Task;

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
    let gb = 1024 * 1024 * 1024;
    let stats = Stats {
        cpu: 0.37,
        cpu_temperature: Some(58.0),
        memory: (11 * gb, 32 * gb),
        gpu: Some(0.91),
        gpu_memory: Some((7 * gb, 16 * gb)),
        gpu_temperature: Some(74.0),
    };
    let task = |pid: u32, name: &str, detail: &str, cpu: f32, megabytes: u64| Task {
        pid,
        name: name.to_string(),
        detail: detail.to_string(),
        cpu,
        memory: megabytes * 1024 * 1024,
        window: Some(format!("0x{pid}")),
    };
    let tasks = vec![
        task(1, "steam_app_1145350", "Hades II", 212.4, 6100),
        task(2, "firefox", "TauOS · GitHub", 14.2, 2300),
        task(3, "vesktop", "#general", 3.1, 780),
        task(4, "kitty", "~/Documents", 0.2, 96),
    ];
    let mut pane = Performance::made_up(stats, tasks);
    let _ = pane.update(Message::Kill(3));

    let look = tau_shell::bar::look();
    let view = container(pane.view())
        .padding(18)
        .style(tau_ui::style::container::surface);
    let mut window = Simulator::with_size(settings, (900.0, HEIGHT + 36.0), view);
    let _ = std::fs::remove_file(to.join("performance-wgpu.png"));
    window
        .snapshot(&look)
        .expect("it draws")
        .matches_image(to.join("performance"))
        .expect("the picture is written");
}
