//! Building: the packages into a repository, the archiso profile, the ISO. Everything
//! lands in `distro/out`. Only `profile` runs anywhere; the rest needs Arch.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The name pacman knows the repository by.
pub const REPOSITORY: &str = "tauos";
/// Where the live system keeps the packages it installs from.
pub const LIVE_REPOSITORY: &str = "/opt/tauos/repo";

pub fn out(repo: &Path) -> PathBuf {
    repo.join("distro/out")
}

fn io<T>(result: std::io::Result<T>, path: &Path) -> Result<T, String> {
    result.map_err(|err| format!("{}: {err}", path.display()))
}

/// Runs a program and fails with its name when it does.
pub fn run(command: &mut Command) -> Result<(), String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let status = command.status().map_err(|err| format!("{name}: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{name} failed: {status}"))
    }
}

/// Copies a folder with everything in it. Symlinks stay symlinks: the profile enables
/// systemd units with them.
pub fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    io(std::fs::create_dir_all(to), to)?;
    let mut entries: Vec<_> = io(std::fs::read_dir(from), from)?.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = io(entry.file_type(), &source)?;
        if kind.is_dir() {
            copy_tree(&source, &target)?;
        } else if kind.is_symlink() {
            let _ = std::fs::remove_file(&target);
            let link = io(std::fs::read_link(&source), &source)?;
            io(std::os::unix::fs::symlink(link, &target), &target)?;
        } else {
            io(std::fs::copy(&source, &target), &source)?;
        }
    }
    Ok(())
}

/// The folders under `distro/packages` that hold a PKGBUILD, sorted.
pub fn package_dirs(repo: &Path) -> Result<Vec<PathBuf>, String> {
    let dir = repo.join("distro/packages");
    let mut dirs: Vec<PathBuf> = io(std::fs::read_dir(&dir), &dir)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("PKGBUILD").is_file())
        .collect();
    dirs.sort();
    Ok(dirs)
}

/// Builds every PKGBUILD and puts the packages into `distro/out/repo` as a pacman
/// repository. The tau packages are built from the checkout, not from a release.
pub fn repository(repo: &Path, version: &str) -> Result<PathBuf, String> {
    let out = out(repo);
    let (build, packages) = (out.join("build"), out.join("repo"));
    for dir in [&build, &packages] {
        let _ = std::fs::remove_dir_all(dir);
        io(std::fs::create_dir_all(dir), dir)?;
    }

    for source in package_dirs(repo)? {
        let name = source.file_name().unwrap_or_default();
        let dir = build.join(name);
        copy_tree(&source, &dir)?;
        if name == "tau" {
            // makepkg takes a source that is already there instead of downloading it
            let tarball = dir.join(format!("tau-{version}.tar.gz"));
            run(Command::new("tar")
                .arg("--create")
                .arg("--gzip")
                .arg("--file")
                .arg(&tarball)
                .args([
                    "--exclude=./target",
                    "--exclude=./distro/out",
                    "--exclude=./.git",
                    "--exclude=./plan",
                ])
                // file names only: a link's target must stay what it is
                .arg(format!("--transform=flags=r;s,^\\.,tauos-{version},"))
                .arg("--directory")
                .arg(repo)
                .arg("."))?;
        }
        // The tests ran before this; what the packages need is installed by whoever calls
        run(Command::new("makepkg")
            .args(["--force", "--nodeps", "--nocheck"])
            .env("PKGDEST", &packages)
            .current_dir(&dir))?;
    }

    let mut files: Vec<PathBuf> = io(std::fs::read_dir(&packages), &packages)?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.to_string_lossy().contains(".pkg.tar."))
        .collect();
    files.sort();
    run(Command::new("repo-add")
        .arg(packages.join(format!("{REPOSITORY}.db.tar.zst")))
        .args(&files))?;
    Ok(packages)
}

/// Writes the archiso profile into `distro/out/profile`: the profile from the repo, the
/// TauOS packages on board, and pacman.conf pointed at them.
pub fn profile(repo: &Path, packages: &Path) -> Result<PathBuf, String> {
    let (source, profile) = (repo.join("distro/profile"), out(repo).join("profile"));
    let _ = std::fs::remove_dir_all(&profile);
    copy_tree(&source, &profile)?;

    let conf_path = source.join("pacman.conf");
    let conf = io(std::fs::read_to_string(&conf_path), &conf_path)?;
    if !conf.contains("@REPO@") {
        return Err(format!("{}: no @REPO@ to fill in", conf_path.display()));
    }
    // mkarchiso reads the packages from where they were built, the live system from the ISO
    let build = conf.replace("@REPO@", &packages.display().to_string());
    io(std::fs::write(profile.join("pacman.conf"), build), &profile)?;
    let live = profile.join("airootfs/etc/pacman.conf");
    io(
        std::fs::write(&live, conf.replace("@REPO@", LIVE_REPOSITORY)),
        &live,
    )?;

    let on_board = profile
        .join("airootfs")
        .join(LIVE_REPOSITORY.trim_start_matches('/'));
    io(std::fs::create_dir_all(&on_board), &on_board)?;
    // files, not links: repo-add makes tauos.db a link to tauos.db.tar.zst
    for entry in io(std::fs::read_dir(packages), packages)?.flatten() {
        let path = entry.path();
        if io(std::fs::metadata(&path), &path)?.is_file() {
            io(std::fs::copy(&path, on_board.join(entry.file_name())), &path)?;
        }
    }
    Ok(profile)
}

/// Runs mkarchiso on the profile. Needs root. Returns the ISO.
pub fn iso(repo: &Path) -> Result<PathBuf, String> {
    let out = out(repo);
    let (work, target) = (out.join("work"), out.join("iso"));
    let _ = std::fs::remove_dir_all(&target);
    run(Command::new("mkarchiso")
        .arg("-v")
        .arg("-w")
        .arg(&work)
        .arg("-o")
        .arg(&target)
        .arg(out.join("profile")))?;
    io(std::fs::read_dir(&target), &target)?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "iso"))
        .ok_or_else(|| format!("mkarchiso left no ISO in {}", target.display()))
}
