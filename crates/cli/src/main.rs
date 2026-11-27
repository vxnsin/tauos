// The tau command: themes, layouts and a way to talk to the running desktop.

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
    /// Show or change how windows are arranged: tile, canvas or desk
    Layout { name: Option<String> },
    /// Open and close parts of the shell
    Shell {
        #[command(subcommand)]
        action: ShellAction,
    },
}

#[derive(Subcommand)]
enum ThemeAction {
    /// Every theme, the one in use marked
    List,
    /// Switch to a theme
    Set { id: String },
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
        Command::Layout { name: None } => commands::layout_show(&paths, &mut out),
        Command::Layout { name: Some(name) } => commands::layout_set(&paths, &name, &mut out),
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
