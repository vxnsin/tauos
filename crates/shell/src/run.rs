//! Running other programs without ever waiting on one for long: the shell draws from one
//! thread, and a tool that hangs must not take the desktop with it.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// What a command prints, when it ends well within `millis`. One that takes longer is
/// stopped and counts as having said nothing.
pub fn said(program: &str, args: &[&str], millis: u64) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let end = Instant::now() + Duration::from_millis(millis);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    status.success().then_some(text)
}

/// Starts a program and goes on at once. Whatever becomes of it is not waited for here.
pub fn start(program: &str, args: &[&str]) {
    if let Ok(mut child) = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        // someone has to collect it when it ends
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_heard_and_one_that_hangs_is_not_waited_for() {
        assert_eq!(said("sh", &["-c", "echo yes"], 2000).as_deref(), Some("yes\n"));
        assert_eq!(said("sh", &["-c", "exit 3"], 2000), None);
        assert_eq!(said("no-such-program-here", &[], 2000), None);
        let before = Instant::now();
        assert_eq!(said("sleep", &["30"], 150), None);
        assert!(before.elapsed() < Duration::from_secs(5));
    }
}
