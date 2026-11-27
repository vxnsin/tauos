//! Carrying out the steps: for real, or printed.

use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::process::Stdio;

use crate::{Action, Command, Step};

pub trait Runner {
    fn run(&mut self, action: &Action) -> io::Result<()>;
}

/// Prints what would happen and changes nothing.
pub struct DryRun<W: Write>(pub W);

impl<W: Write> Runner for DryRun<W> {
    fn run(&mut self, action: &Action) -> io::Result<()> {
        match action {
            Action::Run(command) => writeln!(self.0, "  {command}"),
            Action::RunInto(command, path) => writeln!(self.0, "  {command} > {path}"),
            Action::Write { path, content, mode } => {
                writeln!(self.0, "  write {path} ({mode:o})")?;
                content
                    .lines()
                    .try_for_each(|line| writeln!(self.0, "    | {line}"))
            }
        }
    }
}

/// Runs the commands and writes the files.
pub struct Real;

impl Real {
    fn output(command: &Command, capture: bool) -> io::Result<Vec<u8>> {
        let mut child = std::process::Command::new(&command.program)
            .args(&command.args)
            .stdin(if command.stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(if capture { Stdio::piped() } else { Stdio::inherit() })
            .spawn()
            .map_err(|err| io::Error::new(err.kind(), format!("{}: {err}", command.program)))?;
        if let (Some(text), Some(mut stdin)) = (&command.stdin, child.stdin.take()) {
            stdin.write_all(text.as_bytes())?;
        }
        let output = child.wait_with_output()?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(io::Error::other(format!("{command} failed: {}", output.status)))
        }
    }
}

impl Runner for Real {
    fn run(&mut self, action: &Action) -> io::Result<()> {
        match action {
            Action::Run(command) => Real::output(command, false).map(|_| ()),
            Action::RunInto(command, path) => std::fs::write(path, Real::output(command, true)?),
            Action::Write { path, content, mode } => {
                if let Some(dir) = std::path::Path::new(path).parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::write(path, content)?;
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(*mode))
            }
        }
    }
}

/// Runs every step in order and stops at the first action that fails. `progress` is told
/// before each step: its number, how many there are, its title.
pub fn execute(
    steps: &[Step],
    runner: &mut impl Runner,
    mut progress: impl FnMut(usize, usize, &str),
) -> Result<(), (usize, io::Error)> {
    for (i, step) in steps.iter().enumerate() {
        progress(i + 1, steps.len(), step.title);
        for action in &step.actions {
            runner.run(action).map_err(|err| (i + 1, err))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(program: &str, args: &[&str], stdin: Option<&str>) -> Command {
        Command {
            program: program.to_string(),
            args: args.iter().map(|a| a.to_string()).collect(),
            stdin: stdin.map(str::to_string),
        }
    }

    #[test]
    fn real_runs_commands_feeds_stdin_and_writes_files() {
        let dir = std::env::temp_dir().join(format!("tauos-install-{}-run", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = |name: &str| dir.join(name).display().to_string();
        let steps = [Step {
            title: "test",
            actions: vec![
                Action::Write {
                    path: file("deep/secret"),
                    content: "x\n".into(),
                    mode: 0o440,
                },
                Action::RunInto(command("cat", &[], Some("from stdin")), file("deep/out")),
                Action::Run(command(
                    "sh",
                    &["-c", &format!("echo ran > {}", file("ran"))],
                    None,
                )),
            ],
        }];
        let mut seen = Vec::new();
        execute(&steps, &mut Real, |n, of, title| {
            seen.push(format!("{n}/{of} {title}"))
        })
        .unwrap();

        assert_eq!(seen, ["1/1 test"]);
        assert_eq!(std::fs::read_to_string(file("deep/out")).unwrap(), "from stdin");
        assert_eq!(std::fs::read_to_string(file("ran")).unwrap(), "ran\n");
        let mode = std::fs::metadata(file("deep/secret"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o440);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_failing_command_stops_everything_after_it() {
        let marker = std::env::temp_dir().join(format!("tauos-install-{}-never", std::process::id()));
        let steps = [
            Step {
                title: "fails",
                actions: vec![Action::Run(command("false", &[], None))],
            },
            Step {
                title: "never",
                actions: vec![Action::Write {
                    path: marker.display().to_string(),
                    content: String::new(),
                    mode: 0o644,
                }],
            },
        ];
        let (step, err) = execute(&steps, &mut Real, |_, _, _| {}).unwrap_err();
        assert_eq!(step, 1);
        assert!(err.to_string().starts_with("false failed"), "{err}");
        assert!(!marker.exists());

        let missing = [Step {
            title: "missing",
            actions: vec![Action::Run(command("tauos-no-such-program", &[], None))],
        }];
        let (_, err) = execute(&missing, &mut Real, |_, _, _| {}).unwrap_err();
        assert!(err.to_string().starts_with("tauos-no-such-program:"), "{err}");
    }

    #[test]
    fn a_dry_run_prints_and_hides_what_goes_in_on_stdin() {
        let steps = [Step {
            title: "t",
            actions: vec![
                Action::Run(command("chpasswd", &[], Some("luis:hunter2"))),
                Action::Write {
                    path: "/mnt/etc/hostname".into(),
                    content: "tau\n".into(),
                    mode: 0o644,
                },
            ],
        }];
        let mut out = Vec::new();
        execute(&steps, &mut DryRun(&mut out), |_, _, _| {}).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "  chpasswd <<< ***\n  write /mnt/etc/hostname (644)\n    | tau\n"
        );
    }
}
