//! The install itself, seen from the window: it runs elsewhere and reports back.
//!
//! The window never touches a disk. It starts this same program once more with the answers
//! on its standard input, as root, and reads what that prints.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

use iced::futures::Stream;
use iced::futures::channel::mpsc::{UnboundedSender, unbounded};

use crate::run::{DryRun, execute};
use crate::{Answers, Step};

/// News from a running install.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A step began: its number, how many there are, what it does.
    Step { number: usize, of: usize, title: String },
    /// A line a command printed.
    Line(String),
    /// It is over. An error says what failed.
    Done(Result<(), String>),
}

/// What a line of the worker's output means. Steps are announced as `[3/14] Formatting`.
pub fn parse(line: &str) -> Event {
    let step = line.strip_prefix('[').and_then(|rest| {
        let (count, title) = rest.split_once("] ")?;
        let (number, of) = count.split_once('/')?;
        Some(Event::Step {
            number: number.parse().ok()?,
            of: of.parse().ok()?,
            title: title.to_string(),
        })
    });
    step.unwrap_or_else(|| Event::Line(line.to_string()))
}

/// How far pacman is, from what it has printed since the step began: it names the number
/// of packages once, then each one as it is downloaded and again as it is installed.
pub fn package_progress(lines: &[String]) -> Option<f32> {
    let total: f32 = lines.iter().find_map(|line| {
        let count = line.trim().strip_prefix("Packages (")?.split(')').next()?;
        count.parse().ok()
    })?;
    let seen = lines
        .iter()
        .filter(|line| {
            let line = line.trim();
            line.ends_with(" downloading...") || (line.starts_with("installing ") && line.ends_with("..."))
        })
        .count() as f32;
    Some((seen / (2.0 * total)).min(1.0))
}

/// Whether this program runs as root.
pub fn is_root() -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").is_ok_and(|meta| meta.uid() == 0)
}

/// A command that runs as root: directly, or through sudo, which the live system lets its
/// user use without a password.
pub fn as_root(program: impl AsRef<std::ffi::OsStr>) -> Command {
    if is_root() {
        Command::new(program)
    } else {
        let mut sudo = Command::new("sudo");
        sudo.arg("-n").arg(program);
        sudo
    }
}

/// Whether NetworkManager reaches the internet. `None` when it cannot be asked.
pub fn online() -> Option<bool> {
    let output = Command::new("nmcli")
        .args(["networking", "connectivity", "check"])
        .output()
        .ok()?;
    match String::from_utf8_lossy(&output.stdout).trim() {
        "full" => Some(true),
        "none" | "limited" | "portal" => Some(false),
        // NetworkManager was not set up to check
        _ => None,
    }
}

fn lines(from: impl Read, to: UnboundedSender<Event>) -> String {
    let mut last = String::new();
    for line in BufReader::new(from).lines().map_while(Result::ok) {
        // pacman redraws a line with carriage returns; the last state is the one to keep
        let line = line
            .rsplit('\r')
            .next()
            .unwrap_or_default()
            .trim_end()
            .to_string();
        if line.is_empty() {
            continue;
        }
        last.clone_from(&line);
        let _ = to.unbounded_send(parse(&line));
    }
    last
}

fn install_blocking(answers: &Answers, to: &UnboundedSender<Event>) -> Result<(), String> {
    let plan = toml::to_string(answers).map_err(|err| err.to_string())?;
    let program = std::env::current_exe().map_err(|err| err.to_string())?;
    let mut child = as_root(&program)
        .args(["--plan", "-", "--yes"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("the installer could not start: {err}"))?;

    // the answers hold the password: they go through a pipe, never into a file
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(plan.as_bytes()).map_err(|err| err.to_string())?;
    }
    let errors = child.stderr.take().map(|stderr| {
        let to = to.clone();
        std::thread::spawn(move || lines(stderr, to))
    });
    if let Some(stdout) = child.stdout.take() {
        lines(stdout, to.clone());
    }
    let last_error = errors.and_then(|thread| thread.join().ok()).unwrap_or_default();
    match child.wait() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) if last_error.is_empty() => Err(format!("the installer stopped: {status}")),
        Ok(_) => Err(last_error),
        Err(err) => Err(err.to_string()),
    }
}

/// Installs for real. The stream ends after its `Done`.
pub fn install(answers: Answers) -> impl Stream<Item = Event> {
    let (to, from) = unbounded();
    std::thread::spawn(move || {
        let result = install_blocking(&answers, &to);
        let _ = to.unbounded_send(Event::Done(result));
    });
    from
}

/// Walks through the steps without running anything: each is announced, and its commands
/// show up as lines. For trying the window on a machine that must stay as it is.
pub fn rehearse(steps: Vec<Step>) -> impl Stream<Item = Event> {
    let (to, from) = unbounded();
    std::thread::spawn(move || {
        for (i, step) in steps.iter().enumerate() {
            let _ = to.unbounded_send(Event::Step {
                number: i + 1,
                of: steps.len(),
                title: step.title.to_string(),
            });
            let mut printed = Vec::new();
            let _ = execute(
                std::slice::from_ref(step),
                &mut DryRun(&mut printed),
                |_, _, _| {},
            );
            for line in String::from_utf8_lossy(&printed).lines() {
                let _ = to.unbounded_send(Event::Line(line.trim().to_string()));
            }
            std::thread::sleep(Duration::from_millis(350));
        }
        let _ = to.unbounded_send(Event::Done(Ok(())));
    });
    from
}

/// A package the repositories have, as a search shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub repo: String,
    pub about: String,
}

/// The most results a search shows; who types more letters finds the rest.
const MOST_FOUND: usize = 40;

/// What `pacman -Ss` prints: `repo/name version [groups]` and the description indented
/// on the next line.
pub fn parse_search(text: &str) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    for line in text.lines() {
        if let Some(about) = line.strip_prefix("    ") {
            if let Some(last) = found.last_mut() {
                last.about = about.trim().to_string();
            }
        } else if let Some((repo, rest)) = line.split_once('/') {
            let name = rest.split_whitespace().next().unwrap_or_default();
            if !name.is_empty() {
                found.push(Found {
                    name: name.to_string(),
                    repo: repo.to_string(),
                    about: String::new(),
                });
            }
        }
    }
    found.truncate(MOST_FOUND);
    found
}

/// Searches the repositories. The live system starts without their package lists, so
/// the first search fetches them, if it `may_fetch`.
pub fn search(query: String, may_fetch: bool) -> Vec<Found> {
    let run = || {
        Command::new("pacman")
            .args(["-Ss", "--color", "never", "--", &query])
            .output()
            .map(|output| parse_search(&String::from_utf8_lossy(&output.stdout)))
            .unwrap_or_default()
    };
    let found = run();
    if !found.is_empty() || !may_fetch || std::path::Path::new("/var/lib/pacman/sync/core.db").exists() {
        return found;
    }
    let fetched = as_root("pacman")
        .args(["-Sy", "--noconfirm"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if fetched { run() } else { found }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_results_are_read_from_pacman() {
        let printed = "extra/htop 3.4.1-1\n    Interactive process viewer\n\
                       multilib/lib32-gamemode 1.8.2-1 [installed]\n    Optimise Linux system performance on demand\n\
                       tauos/heroic-games-launcher 2.22.4-1\n    Games from Epic, GOG and Amazon\n";
        let found = parse_search(printed);
        assert_eq!(found.len(), 3);
        assert_eq!(
            found[1],
            Found {
                name: "lib32-gamemode".into(),
                repo: "multilib".into(),
                about: "Optimise Linux system performance on demand".into(),
            }
        );
        assert_eq!(found[2].repo, "tauos");
        assert!(parse_search("error: no targets specified\n").is_empty());
        let many: String = (0..100).map(|n| format!("extra/p{n} 1-1\n    x\n")).collect();
        assert_eq!(parse_search(&many).len(), MOST_FOUND);
    }

    #[test]
    fn a_step_line_is_told_from_command_output() {
        assert_eq!(
            parse("[3/14] Installing packages"),
            Event::Step {
                number: 3,
                of: 14,
                title: "Installing packages".into()
            }
        );
        assert_eq!(parse("[sudo] password"), Event::Line("[sudo] password".into()));
        assert_eq!(parse(":: Synchronizing"), Event::Line(":: Synchronizing".into()));
    }

    #[test]
    fn pacman_says_how_far_it_is() {
        let lines: Vec<String> = [
            "resolving dependencies...",
            "Packages (4) a-1  b-2  c-3  d-4",
            " a-1-x86_64 downloading...",
            " b-2-x86_64 downloading...",
            " c-3-x86_64 downloading...",
            " d-4-x86_64 downloading...",
            "installing a...",
            "installing b...",
        ]
        .iter()
        .map(|line| line.to_string())
        .collect();
        assert_eq!(package_progress(&lines[..1]), None);
        assert_eq!(package_progress(&lines[..2]), Some(0.0));
        assert_eq!(package_progress(&lines[..4]), Some(0.25));
        assert_eq!(package_progress(&lines), Some(0.75));
    }

    #[test]
    fn a_rehearsal_announces_every_step_and_ends_well() {
        use crate::plan::tests::{UUID, answers, system};
        use iced::futures::StreamExt;

        let plan = crate::Plan::new(answers(), &system(), UUID).unwrap();
        let steps: Vec<Step> = crate::steps(&plan).into_iter().take(2).collect();
        let events: Vec<Event> = iced::futures::executor::block_on(rehearse(steps).collect());
        let announced = events
            .iter()
            .filter(|event| matches!(event, Event::Step { .. }))
            .count();
        assert_eq!(announced, 2);
        assert_eq!(events.last(), Some(&Event::Done(Ok(()))));
        // nothing of a password shows in what a rehearsal prints
        assert!(!events.contains(&Event::Line("secret".into())));
    }
}
