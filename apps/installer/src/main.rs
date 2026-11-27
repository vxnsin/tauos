// tauos-install: puts TauOS on a disk from a file of answers.

use std::io::Write;
use std::path::PathBuf;

use clap::Parser;
use tauos_install::run::{DryRun, Real, execute};
use tauos_install::{Answers, Disk, Firmware, Gpu, Plan, System, steps};

#[derive(Parser)]
#[command(name = "tauos-install", version, about = "Installs TauOS on a disk")]
struct Cli {
    /// The answers, as a TOML file
    #[arg(long)]
    plan: PathBuf,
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

fn main() {
    let cli = Cli::parse();
    let text = std::fs::read_to_string(&cli.plan)
        .unwrap_or_else(|err| fail(format!("{}: {err}", cli.plan.display())));
    let answers: Answers = toml::from_str(&text)
        .unwrap_or_else(|err| fail(format!("{}: {}", cli.plan.display(), err.message())));

    let mut system = System::detect();
    // A dry run on a machine without that disk still shows what would happen
    if cli.dry_run && !answers.disk.is_empty() && !system.disks.iter().any(|disk| disk.path == answers.disk) {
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
            }],
            gpu: Gpu::Generic,
        };
    }

    // The kernel hands out random UUIDs; a dry run elsewhere gets a placeholder
    let uuid = std::fs::read_to_string("/proc/sys/kernel/random/uuid")
        .map(|uuid| uuid.trim().to_string())
        .unwrap_or_else(|_| "00000000-0000-4000-8000-000000000000".to_string());

    let plan = Plan::new(answers, &system, &uuid).unwrap_or_else(|problems| {
        for problem in &problems {
            eprintln!("tauos-install: {problem}");
        }
        std::process::exit(1)
    });
    let steps = steps(&plan);
    let gib = plan.disk.bytes >> 30;

    if cli.dry_run {
        let mut out = std::io::stdout().lock();
        let mut titles = Vec::new();
        for step in &steps {
            titles.push(step.title);
        }
        for (step, title) in steps.iter().zip(titles) {
            let _ = writeln!(out, "{title}");
            let _ = execute(std::slice::from_ref(step), &mut DryRun(&mut out), |_, _, _| {});
        }
        return;
    }

    if !cli.yes {
        println!(
            "Everything on {} ({}, {gib} GiB) will be erased.",
            plan.disk.path, plan.disk.model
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
