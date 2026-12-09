// The tau command: themes, layouts and a way to talk to the running desktop.

mod apps;
mod commands;

use clap::{Parser, Subcommand};
use tau_config::Paths;

#[derive(Parser)]
#[command(name = "tau", version, about = "The TauOS desktop from the command line")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show, list or change the color theme
    Theme {
        #[command(subcommand)]
        action: Option<ThemeAction>,
    },
    /// Show or change how surfaces are shaped: soft (neumorphism) or flat
    Form { name: Option<String> },
    /// Show how windows are arranged. TauOS has only canvas
    Layout { name: Option<String> },
    /// Spotify, Discord and Steam in the theme: show them, or switch one on or off
    Apps {
        #[command(subcommand)]
        action: Option<AppsAction>,
    },
    /// Open and close parts of the shell
    Shell {
        #[command(subcommand)]
        action: ShellAction,
    },
    /// Move over the canvas
    Canvas {
        #[command(subcommand)]
        action: CanvasAction,
    },
    /// Show game mode, or switch it on or off by hand
    GameMode { state: Option<String> },
    /// Show the graphics hardware and the drivers it still needs
    Hardware {
        /// Install the missing drivers (needs root)
        #[arg(long)]
        install: bool,
    },
}

#[derive(Subcommand)]
enum CanvasAction {
    /// Move the view by that many pixels
    Pan {
        #[arg(allow_negative_numbers = true)]
        dx: f64,
        #[arg(allow_negative_numbers = true)]
        dy: f64,
        /// The monitor whose canvas is meant, without it the focused one
        #[arg(long)]
        monitor: Option<String>,
    },
    /// Put a point of the canvas in the middle of the screen
    LookAt {
        #[arg(allow_negative_numbers = true)]
        x: f64,
        #[arg(allow_negative_numbers = true)]
        y: f64,
    },
    /// Focus a window and bring it to the middle
    Select { address: String },
    /// Back to where the canvas started
    Home,
    /// Every window into a grid around the middle
    Tidy,
}

#[derive(Subcommand)]
enum ThemeAction {
    /// Every theme, the one in use marked
    List,
    /// Switch to a theme
    Set { id: String },
}

#[derive(Subcommand)]
enum AppsAction {
    /// Every app, whether it wears the theme and whether its bridge runs
    List,
    /// Give an app the theme: spotify, discord or steam
    On { app: String },
    /// Give it its own look back
    Off { app: String },
    /// Build Vencord with the tauBridge plugin, so Discord shows in the shell
    Plugin,
    /// Set up the apps that wear the theme and are not set up yet; runs at login
    Sync,
}

#[derive(Subcommand)]
enum ShellAction {
    Toggle {
        part: String,
    },
    Open {
        part: String,
    },
    Close {
        part: String,
    },
    /// Read the theme and the settings again
    Reload,
}

fn main() {
    let cli = Cli::parse();
    let Some(paths) = Paths::from_env() else {
        eprintln!("tau: HOME is not set");
        std::process::exit(1);
    };
    let mut out = std::io::stdout().lock();
    let result = match cli.command {
        Command::Theme { action: None } => commands::theme_show(&paths, &mut out),
        Command::Theme {
            action: Some(ThemeAction::List),
        } => commands::theme_list(&paths, &mut out),
        Command::Theme {
            action: Some(ThemeAction::Set { id }),
        } => commands::theme_set(&paths, &id, &mut out),
        Command::Form { name: None } => commands::form_show(&paths, &mut out),
        Command::Form { name: Some(name) } => commands::form_set(&paths, &name, &mut out),
        Command::Layout { name: None } => commands::layout_show(&paths, &mut out),
        Command::Layout { name: Some(name) } => commands::layout_set(&paths, &name, &mut out),
        Command::Apps {
            action: None | Some(AppsAction::List),
        } => apps::list(&paths, &mut out),
        Command::Apps {
            action: Some(AppsAction::On { app }),
        } => apps::App::named(&app).and_then(|app| apps::switch(&paths, app, true, &mut out)),
        Command::Apps {
            action: Some(AppsAction::Off { app }),
        } => apps::App::named(&app).and_then(|app| apps::switch(&paths, app, false, &mut out)),
        Command::Apps {
            action: Some(AppsAction::Plugin),
        } => apps::plugin(&paths, &mut out),
        Command::Apps {
            action: Some(AppsAction::Sync),
        } => apps::sync(&paths, &mut out),
        Command::Canvas { action } => commands::canvas(match action {
            CanvasAction::Pan { dx, dy, monitor } => tau_ipc::CanvasCall::Pan { dx, dy, monitor },
            CanvasAction::LookAt { x, y } => tau_ipc::CanvasCall::LookAt { x, y, monitor: None },
            CanvasAction::Select { address } => tau_ipc::CanvasCall::Select { address },
            CanvasAction::Home => tau_ipc::CanvasCall::Home,
            CanvasAction::Tidy => tau_ipc::CanvasCall::Tidy,
        }),
        Command::GameMode { state } => commands::game_mode(state.as_deref(), &mut out),
        Command::Hardware { install } => commands::hardware(install, &mut out),
        Command::Shell { action } => {
            let (verb, part) = match &action {
                ShellAction::Toggle { part } => ("toggle", Some(part.as_str())),
                ShellAction::Open { part } => ("open", Some(part.as_str())),
                ShellAction::Close { part } => ("close", Some(part.as_str())),
                ShellAction::Reload => ("reload", None),
            };
            commands::shell(verb, part)
        }
    };
    if let Err(message) = result {
        eprintln!("tau: {message}");
        std::process::exit(1);
    }
}
