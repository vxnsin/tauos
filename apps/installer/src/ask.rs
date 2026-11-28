//! The questions on the console, for installing without a plan file.

use std::io::{self, BufRead, Write};

use crate::{Answers, System};

const GIB: u64 = 1024 * 1024 * 1024;

/// Where the answers come from. Split out so a test can type them.
pub trait Console {
    fn say(&mut self, text: &str) -> io::Result<()>;
    /// One line, without its line break.
    fn line(&mut self) -> io::Result<String>;
    /// One line that must not show on the screen while it is typed.
    fn secret(&mut self) -> io::Result<String>;
    /// Switches the keyboard to this keymap for the rest of the questions.
    fn keymap(&mut self, name: &str);
}

/// The real console. `stty` turns the echo off for passwords.
pub struct Terminal;

impl Terminal {
    fn echo(on: bool) {
        let _ = std::process::Command::new("stty")
            .arg(if on { "echo" } else { "-echo" })
            .status();
    }
}

impl Console for Terminal {
    fn say(&mut self, text: &str) -> io::Result<()> {
        let mut out = io::stdout().lock();
        out.write_all(text.as_bytes())?;
        out.flush()
    }

    fn line(&mut self) -> io::Result<String> {
        let mut line = String::new();
        if io::stdin().lock().read_line(&mut line)? == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "no more input"));
        }
        Ok(line.trim().to_string())
    }

    fn secret(&mut self) -> io::Result<String> {
        Terminal::echo(false);
        let line = self.line();
        Terminal::echo(true);
        self.say("\n")?;
        line
    }

    fn keymap(&mut self, name: &str) {
        // only names loadkeys can take; a wrong one is reported with the other answers
        if name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            let _ = std::process::Command::new("loadkeys").arg(name).status();
        }
    }
}

fn question(console: &mut impl Console, text: &str, default: &str) -> io::Result<String> {
    if default.is_empty() {
        console.say(&format!("{text}: "))?;
    } else {
        console.say(&format!("{text} [{default}]: "))?;
    }
    let typed = console.line()?;
    Ok(if typed.is_empty() {
        default.to_string()
    } else {
        typed
    })
}

fn yes(console: &mut impl Console, text: &str, default: bool) -> io::Result<bool> {
    loop {
        console.say(&format!("{text} [{}]: ", if default { "Y/n" } else { "y/N" }))?;
        match console.line()?.to_lowercase().as_str() {
            "" => return Ok(default),
            "y" | "yes" | "j" | "ja" => return Ok(true),
            "n" | "no" | "nein" => return Ok(false),
            _ => continue,
        }
    }
}

/// Typed twice, so a typo does not lock anyone out.
fn secret_twice(console: &mut impl Console, text: &str, may_be_empty: bool) -> io::Result<String> {
    loop {
        console.say(&format!("{text}: "))?;
        let first = console.secret()?;
        if first.is_empty() && may_be_empty {
            return Ok(first);
        }
        if first.is_empty() {
            continue;
        }
        console.say("Once more: ")?;
        if console.secret()? == first {
            return Ok(first);
        }
        console.say("Those were not the same.\n")?;
    }
}

/// Asks everything an install needs. `before` holds the answers of an earlier round, shown
/// as defaults; the passwords are always asked again.
pub fn ask(system: &System, before: &Answers, console: &mut impl Console) -> io::Result<Answers> {
    let mut answers = before.clone();

    // First, and used at once: a password typed on the wrong layout locks its owner out
    answers.keymap = question(console, "Keyboard (us, de-latin1, uk, fr ...)", &before.keymap)?;
    console.keymap(&answers.keymap);

    if system.disks.is_empty() {
        return Err(io::Error::other("there is no disk to install on"));
    }
    console.say("\nDisks:\n")?;
    for (i, disk) in system.disks.iter().enumerate() {
        console.say(&format!(
            "  {}  {}  {} GiB  {}\n",
            i + 1,
            disk.path,
            disk.bytes / GIB,
            disk.model
        ))?;
    }
    answers.disk = loop {
        let typed = question(
            console,
            "Install on which disk (number). Everything on it is erased",
            "",
        )?;
        match typed.parse::<usize>() {
            Ok(n) if (1..=system.disks.len()).contains(&n) => break system.disks[n - 1].path.clone(),
            _ => continue,
        }
    };

    answers.user = question(console, "Your user name", &before.user)?;
    answers.password = secret_twice(console, "Password", false)?;
    answers.hostname = question(console, "Name of this computer", &before.hostname)?;
    answers.timezone = question(console, "Time zone (like Europe/Berlin)", &before.timezone)?;
    answers.locale = question(
        console,
        "Language (like en_US.UTF-8, de_DE.UTF-8)",
        &before.locale,
    )?;
    let passphrase = secret_twice(console, "Disk encryption passphrase, empty for none", true)?;
    answers.encryption = (!passphrase.is_empty()).then_some(passphrase);
    answers.games = yes(console, "Install Steam and what games need", before.games)?;
    answers.autologin = yes(
        console,
        "Log in without asking for the password",
        before.autologin,
    )?;
    Ok(answers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::tests::system;
    use crate::{Filesystem, Plan};

    /// Types the lines it was given and remembers what it was shown.
    struct Typed {
        lines: std::collections::VecDeque<&'static str>,
        shown: String,
        /// Each switch, and how many lines were still to be typed then.
        keymaps: Vec<(String, usize)>,
    }

    impl Typed {
        fn new(lines: &[&'static str]) -> Typed {
            Typed {
                lines: lines.iter().copied().collect(),
                shown: String::new(),
                keymaps: Vec::new(),
            }
        }
    }

    impl Console for Typed {
        fn say(&mut self, text: &str) -> io::Result<()> {
            self.shown.push_str(text);
            Ok(())
        }
        fn line(&mut self) -> io::Result<String> {
            self.lines
                .pop_front()
                .map(str::to_string)
                .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "no more input"))
        }
        fn secret(&mut self) -> io::Result<String> {
            self.line()
        }
        fn keymap(&mut self, name: &str) {
            self.keymaps.push((name.to_string(), self.lines.len()));
        }
    }

    #[test]
    fn enter_takes_the_default() {
        let mut typed = Typed::new(&["", "1", "luis", "pw", "pw", "", "", "", "", "", ""]);
        let answers = ask(&system(), &Answers::default(), &mut typed).unwrap();
        assert_eq!(answers.disk, "/dev/nvme0n1");
        assert_eq!((answers.user.as_str(), answers.password.as_str()), ("luis", "pw"));
        assert_eq!(answers.hostname, "tauos");
        assert_eq!(answers.encryption, None);
        assert_eq!(answers.filesystem, Filesystem::Btrfs);
        assert!(answers.games && !answers.autologin);
        assert!(
            typed.shown.contains("1  /dev/nvme0n1  1000 GiB  Samsung SSD 990"),
            "{}",
            typed.shown
        );
        // and it is a plan the installer accepts
        Plan::new(answers, &system(), "6f2b1c0e-8a4d-4e7b-9c31-5d2a7f0b9e44").unwrap();
    }

    #[test]
    fn wrong_input_is_asked_again() {
        let mut typed = Typed::new(&[
            "de-latin1", // the keyboard comes first
            "9",
            "x",
            "2", // the disk, until it is one of them
            "luis",
            "one",
            "two",
            "pw",
            "pw", // the password, until both are the same
            "box",
            "Europe/Berlin",
            "de_DE.UTF-8",
            "open sesame",
            "open sesame",
            "maybe",
            "n",
            "j",
        ]);
        let answers = ask(&system(), &Answers::default(), &mut typed).unwrap();
        assert_eq!(answers.disk, "/dev/sda");
        assert_eq!(answers.password, "pw");
        assert_eq!(answers.keymap, "de-latin1");
        assert_eq!(answers.encryption.as_deref(), Some("open sesame"));
        assert!(!answers.games && answers.autologin);
        assert!(typed.shown.contains("Those were not the same."));
        // switched before anything else was typed, the passwords included
        assert_eq!(typed.keymaps, [("de-latin1".to_string(), 16)]);
    }

    #[test]
    fn running_out_of_input_is_an_error_not_a_loop() {
        let mut typed = Typed::new(&["", "9"]);
        assert!(ask(&system(), &Answers::default(), &mut typed).is_err());
    }
}
