// tauos-forge: turns the workspace into packages. Run it from anywhere inside the repo.

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use tauos_forge::{Manifest, build, check, pkgbuild, vm, workspace};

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
    /// Build every package into distro/out/repo. Needs Arch, and not root
    Repo,
    /// Write the archiso profile into distro/out/profile
    Profile,
    /// Build the ISO from the profile. Needs Arch and root
    Iso,
    /// Try an ISO in QEMU
    Vm {
        #[command(subcommand)]
        action: Vm,
    },
}

#[derive(Subcommand)]
enum Vm {
    /// Install from the ISO onto an empty disk, unattended
    Install {
        iso: PathBuf,
        /// The answers for the installer, with disk = "/dev/vda"
        #[arg(long)]
        plan: PathBuf,
    },
    /// Boot the ISO through its own boot menu, install by pressing keys in the installer's
    /// window, boot the result, and take pictures all along
    Window { iso: PathBuf },
    /// Start the installed disk as far as the login prompt, with pictures of the boot menu
    Starts {
        /// What the pictures are called after, like the bootloader's name
        #[arg(long)]
        name: String,
    },
    /// Boot the installed disk, log in and check that the desktop runs
    Boot {
        #[arg(long)]
        user: String,
        #[arg(long)]
        password: String,
        /// The terminal the plan chose, which has to open
        #[arg(long, default_value = "alacritty")]
        terminal: String,
        /// A package the plan picked, which has to be installed. May be given more than once
        #[arg(long = "package")]
        packages: Vec<String>,
    },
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
        Command::Repo => {
            let packages = build::repository(&repo, &workspace.version).unwrap_or_else(|err| fail(err));
            println!("packages in {}", packages.display());
        }
        Command::Profile => {
            let packages = build::out(&repo).join("repo");
            let profile = build::profile(&repo, &packages).unwrap_or_else(|err| fail(err));
            println!("wrote {}", profile.display());
        }
        Command::Iso => {
            let iso = build::iso(&repo).unwrap_or_else(|err| fail(err));
            println!("{}", iso.display());
        }
        Command::Vm { action } => {
            let dir = build::out(&repo).join("vm");
            match action {
                Vm::Install { iso, plan } => {
                    let disk = vm::install(&iso, &plan, &dir).unwrap_or_else(|err| fail(err));
                    println!("installed on {}", disk.display());
                }
                Vm::Window { iso } => {
                    for picture in vm::window(&iso, &dir).unwrap_or_else(|err| fail(err)) {
                        println!("{}", picture.display());
                    }
                }
                Vm::Starts { name } => {
                    for picture in vm::starts(&dir, &name).unwrap_or_else(|err| fail(err)) {
                        println!("{}", picture.display());
                    }
                    println!("it starts with {name}");
                }
                Vm::Boot {
                    user,
                    password,
                    terminal,
                    packages,
                } => {
                    let failed = vm::boot(&dir, &user, &password, &terminal, &packages)
                        .unwrap_or_else(|err| fail(err));
                    if !failed.is_empty() {
                        fail(format!("not right: {}", failed.join(", ")));
                    }
                    println!("the desktop runs");
                }
            }
        }
        Command::Pkgbuild => {
            std::fs::write(&target, pkgbuild(&workspace, &manifest)).unwrap_or_else(|err| fail(err));
            println!("wrote {}", target.display());
        }
    }
}
