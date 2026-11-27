// tauos-forge: turns the workspace into packages. Run it from anywhere inside the repo.

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use tauos_forge::{Manifest, check, pkgbuild, workspace};

#[derive(Parser)]
#[command(name = "tauos-forge", version, about = "Packages TauOS")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Make sure every program is packaged and the ISO's package list is sound
    Check,
    /// Write distro/packages/tau/PKGBUILD from distro/packages.toml
    Pkgbuild,
}

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("tauos-forge: {message}");
    std::process::exit(1)
}

// The folder with the workspace's Cargo.toml, looked for from here upwards
fn repo() -> PathBuf {
    let mut dir = std::env::current_dir().unwrap_or_else(|err| fail(err));
    loop {
        if dir.join("distro/packages.toml").is_file() {
            return dir;
        }
        if !dir.pop() {
            fail("not inside the tauos repo");
        }
    }
}

fn main() {
    let cli = Cli::parse();
    let repo = repo();
    let workspace = workspace::read(&repo).unwrap_or_else(|err| fail(err));
    let manifest = Manifest::load(&repo.join("distro/packages.toml")).unwrap_or_else(|err| fail(err));
    let target = repo.join("distro/packages/tau/PKGBUILD");

    match cli.command {
        Command::Check => {
            let written = std::fs::read_to_string(&target).unwrap_or_default();
            let problems = check(&repo, &workspace, &manifest, &written);
            for problem in &problems {
                eprintln!("tauos-forge: {problem}");
            }
            if !problems.is_empty() {
                std::process::exit(1);
            }
            println!(
                "{} programs in {} packages, nothing left out",
                workspace.bins.len(),
                manifest.package.len()
            );
        }
        Command::Pkgbuild => {
            std::fs::write(&target, pkgbuild(&workspace, &manifest)).unwrap_or_else(|err| fail(err));
            println!("wrote {}", target.display());
        }
    }
}
