// tauos-install: puts TauOS on a disk. Asks in a window, on the console, or takes the
// answers from a file.

use std::io::{Read, Write};
use std::path::PathBuf;

use clap::Parser;
use tauos_install::ask::{Terminal, ask};
use tauos_install::run::{DryRun, Real, execute};
use tauos_install::{Answers, Disk, Firmware, Gpu, Plan, System, steps};

#[derive(Parser)]
#[command(name = "tauos-install", version, about = "Installs TauOS on a disk")]
struct Cli {
    /// The answers as a TOML file, instead of being asked. `-` reads them from standard input
    #[arg(long)]
    plan: Option<PathBuf>,
    /// Ask on the console, also where a window could open
    #[arg(long, conflicts_with = "plan")]
    console: bool,
    /// Print every command and file instead of running anything
    #[arg(long)]
    dry_run: bool,
    /// Do not ask before the disk is erased
    #[arg(long)]
    yes: bool,
}

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("tauos-install: {message}");
    std::process::exit(1)
}

fn from_file(path: &PathBuf, dry_run: bool, uuid: &str) -> Plan {
    let text = if path.as_os_str() == "-" {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).map(|_| text)
    } else {
        std::fs::read_to_string(path)
    }
    .unwrap_or_else(|err| fail(format!("{}: {err}", path.display())));
    let answers: Answers =
        toml::from_str(&text).unwrap_or_else(|err| fail(format!("{}: {}", path.display(), err.message())));

    let mut system = System::detect();
    // A dry run on a machine without that disk still shows what would happen
    if dry_run && !answers.disk.is_empty() && !system.disks.iter().any(|disk| disk.path == answers.disk) {
        eprintln!(
            "tauos-install: {} is not here, assuming a 256 GiB disk on UEFI for the dry run",
            answers.disk
        );
        system = System {
            firmware: Firmware::Uefi,
            disks: vec![Disk {
                path: answers.disk.clone(),
                bytes: 256 << 30,
                model: "assumed".into(),
                ..Disk::default()
            }],
            gpus: vec![Gpu::Generic],
            cpu: None,
            memory_gib: None,
            devices: Vec::new(),
        };
    }
    Plan::new(answers, &system, uuid).unwrap_or_else(|problems| {
        for problem in &problems {
            eprintln!("tauos-install: {problem}");
        }
        std::process::exit(1)
    })
}

/// Asks until the answers make a plan. What was wrong is said, what was right is kept.
fn from_questions(uuid: &str) -> Plan {
    let system = System::detect();
    let mut answers = Answers::default();
    println!("TauOS installer. Enter takes what is in the brackets, Ctrl+C stops.");
    loop {
        answers = ask(&system, &answers, &mut Terminal).unwrap_or_else(|err| fail(err));
        match Plan::new(answers.clone(), &system, uuid) {
            Ok(plan) => return plan,
            Err(problems) => {
                println!();
                for problem in &problems {
                    println!("  {problem}");
                }
                println!("Once more.");
            }
        }
    }
}

/// Whether a window can open here.
fn has_display() -> bool {
    let set = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    cfg!(target_os = "macos") || set("WAYLAND_DISPLAY") || set("DISPLAY")
}

fn main() {
    let cli = Cli::parse();

    // The kernel hands out random UUIDs; a dry run elsewhere gets a placeholder
    let uuid = std::fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map(|uuid| uuid.trim().to_string())
        .unwrap_or_else(|_| "00000000-0000-4000-8000-000000000000".to_string());

    // The window starts the install as root itself; everything else has to be root already
    let window = cli.plan.is_none() && !cli.console && has_display();
    if !window && !cli.dry_run && !tauos_install::gui::work::is_root() {
        fail("installing needs root: sudo tauos-install");
    }

    let plan = match &cli.plan {
        Some(path) => from_file(path, cli.dry_run, &uuid),
        None if !window => from_questions(&uuid),
        None => {
            let mut system = System::detect();
            if cli.dry_run && system.disks.is_empty() {
                system = tauos_install::gui::App::example_system();
            }
            if let Err(err) = tauos_install::gui::run(system, uuid, cli.dry_run) {
                fail(format!(
                    "the window could not open: {err}\nTry tauos-install --console."
                ));
            }
            return;
        }
    };
    let steps = steps(&plan);

    if cli.dry_run {
        let mut out = std::io::stdout().lock();
        for step in &steps {
            let _ = writeln!(out, "{}", step.title);
            let _ = execute(std::slice::from_ref(step), &mut DryRun(&mut out), |_, _, _| {});
        }
        return;
    }

    if !cli.yes {
        println!(
            "\nEverything on {} ({}, {} GiB) will be erased.",
            plan.disk.path,
            plan.disk.model,
            plan.disk.bytes >> 30
        );
        print!("Type the disk's name to go on: ");
        let _ = std::io::stdout().flush();
        let mut typed = String::new();
        let _ = std::io::stdin().read_line(&mut typed);
        if typed.trim() != plan.disk.path {
            fail("not confirmed, nothing was changed");
        }
    }

    let result = execute(&steps, &mut Real, |n, of, title| println!("[{n}/{of}] {title}"));
    match result {
        Ok(()) => println!("TauOS is installed. Take the stick out and reboot."),
        Err((step, err)) => fail(format!(
            "step {step} failed: {err}\nThe new system is still mounted at /mnt."
        )),
    }
}
