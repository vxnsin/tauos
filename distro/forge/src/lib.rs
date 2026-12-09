//! What forge knows: the workspace's programs, how they are split into packages, the
//! PKGBUILD that follows from that and the ISO's package list.

pub mod build;
mod lists;
mod manifest;
mod pkgbuild;
pub mod vm;
pub mod workspace;

use std::collections::BTreeMap;
use std::path::Path;

pub use lists::{package_list, parse_list};
pub use manifest::{Manifest, Package};
pub use pkgbuild::pkgbuild;
pub use workspace::Workspace;

/// The live system's packages, in the file archiso reads
pub const ISO_PACKAGES: &str = "distro/profile/packages.x86_64";

/// Everything that is wrong, as sentences. Empty when a release could be cut.
pub fn check(repo: &Path, workspace: &Workspace, manifest: &Manifest, written_pkgbuild: &str) -> Vec<String> {
    let mut problems = Vec::new();

    // every program in exactly one package, or skipped on purpose
    let mut homes: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (name, package) in &manifest.package {
        for bin in &package.bins {
            homes.entry(bin).or_default().push(name);
        }
    }
    for bin in &workspace.bins {
        match (homes.get(bin.as_str()), manifest.skip.contains(bin)) {
            (None, false) => {
                problems.push(format!("{bin} is built but in no package (distro/packages.toml)"))
            }
            (Some(packages), true) => {
                problems.push(format!("{bin} is skipped and in {}", packages.join(", ")))
            }
            (Some(packages), false) if packages.len() > 1 => problems.push(format!(
                "{bin} is in more than one package: {}",
                packages.join(", ")
            )),
            _ => {}
        }
    }
    for (bin, packages) in &homes {
        if !workspace.bins.iter().any(|built| built == bin) {
            problems.push(format!(
                "{} wants {bin}, which the workspace does not build",
                packages.join(", ")
            ));
        }
    }
    for skipped in &manifest.skip {
        if !workspace.bins.contains(skipped) {
            problems.push(format!(
                "{skipped} is skipped but the workspace does not build it"
            ));
        }
    }
    for (name, package) in &manifest.package {
        for folder in &package.share {
            if !repo.join(folder).is_dir() {
                problems.push(format!("{name} ships {folder}/, which is not there"));
            }
        }
        for unit in &package.units {
            if !repo.join(unit).is_file() {
                problems.push(format!("{name} ships the unit {unit}, which is not there"));
            }
        }
    }

    if written_pkgbuild != pkgbuild(workspace, manifest) {
        problems.push("distro/packages/tau/PKGBUILD is out of date, run: tauos-forge pkgbuild".to_string());
    }

    if let Err(err) = package_list(&repo.join(ISO_PACKAGES)) {
        problems.push(err);
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn manifest(packages: &str) -> Manifest {
        Manifest::parse(&format!(
            "maintainer = \"m\"\nurl = \"u\"\nlicense = \"l\"\nskip = [\"tool\"]\n{packages}"
        ))
        .unwrap()
    }

    fn workspace(bins: &[&str]) -> Workspace {
        Workspace {
            version: "1.2.3".into(),
            bins: bins.iter().map(|b| b.to_string()).collect(),
        }
    }

    // The repo itself must always pass: a new program without a package fails the tests
    #[test]
    fn this_repo_is_sound() {
        let repo = repo();
        let workspace = workspace::read(&repo).unwrap();
        let manifest = Manifest::load(&repo.join("distro/packages.toml")).unwrap();
        let written = std::fs::read_to_string(repo.join("distro/packages/tau/PKGBUILD")).unwrap();
        assert_eq!(
            check(&repo, &workspace, &manifest, &written),
            Vec::<String>::new()
        );
        assert!(workspace.bins.contains(&"taud".to_string()));
        assert!(workspace.bins.contains(&"tau".to_string()));
        assert!(
            !workspace.bins.contains(&"tau-theme".to_string()),
            "a library is not a program"
        );
    }

    #[test]
    fn finds_what_is_left_out_doubled_or_made_up() {
        let m = manifest(
            "[package.a]\ndescription = \"A\"\nbins = [\"one\", \"two\", \"ghost\"]\nshare = [\"nowhere\"]\n\
             [package.b]\ndescription = \"B\"\nbins = [\"two\", \"tool\"]\n",
        );
        let w = workspace(&["one", "two", "three", "tool"]);
        let problems = check(&repo(), &w, &m, &pkgbuild(&w, &m));
        assert_eq!(
            problems,
            [
                "two is in more than one package: a, b",
                "three is built but in no package (distro/packages.toml)",
                "tool is skipped and in b",
                "a wants ghost, which the workspace does not build",
                "a ships nowhere/, which is not there",
            ]
        );
    }

    #[test]
    fn a_stale_pkgbuild_is_noticed() {
        let m = manifest("[package.a]\ndescription = \"A\"\nbins = [\"one\"]\n");
        let w = workspace(&["one", "tool"]);
        assert!(check(&repo(), &w, &m, &pkgbuild(&w, &m)).is_empty());
        let stale = check(&repo(), &w, &m, "# old\n");
        assert_eq!(
            stale,
            ["distro/packages/tau/PKGBUILD is out of date, run: tauos-forge pkgbuild"]
        );
    }

    #[test]
    fn the_pkgbuild_splits_the_workspace() {
        let m = manifest(
            "[package.tau-desktop]\ndescription = \"The desktop\"\nbins = [\"tau\", \"taud\"]\nshare = [\"themes\"]\ndepends = [\"hyprland\", \"greetd\"]\n\
             [package.tau-apps]\ndescription = \"The apps\"\nbins = [\"tau-files\"]\n",
        );
        let text = pkgbuild(&workspace(&["tau", "taud", "tau-files", "tool"]), &m);
        assert!(
            text.contains("pkgname=(tau-apps tau-desktop)\npkgver=1.2.3\n"),
            "{text}"
        );
        assert!(text.contains("cargo build --frozen --release --workspace"));
        assert!(text.contains(
            "package_tau-desktop() {\n  pkgdesc=\"The desktop\"\n  depends=(hyprland greetd)\n  cd \"tauos-$pkgver\"\n  \
             install -Dm0755 -t \"$pkgdir/usr/bin/\" target/release/tau target/release/taud\n  \
             install -d \"$pkgdir/usr/share/tau\"\n  cp -r --parents themes \"$pkgdir/usr/share/tau/\"\n}\n"
        ));
        assert!(text.contains("package_tau-apps() {\n  pkgdesc=\"The apps\"\n  cd \"tauos-$pkgver\"\n"));
    }

    #[test]
    fn the_profile_points_pacman_at_the_packages() {
        let root = std::env::temp_dir().join(format!("tauos-forge-{}-profile", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let packages = root.join("built");
        std::fs::create_dir_all(&packages).unwrap();
        std::fs::write(packages.join("tauos.db.tar.zst"), "db").unwrap();
        std::os::unix::fs::symlink("tauos.db.tar.zst", packages.join("tauos.db")).unwrap();
        std::fs::write(packages.join("tau-desktop-0.1.0-1-x86_64.pkg.tar.zst"), "pkg").unwrap();
        // a stand-in repo: the real profile, written somewhere else
        build::copy_tree(&repo().join("distro/profile"), &root.join("distro/profile")).unwrap();

        let profile = build::profile(&root, &packages).unwrap();
        let read = |path: &str| std::fs::read_to_string(profile.join(path)).unwrap();
        assert!(read("pacman.conf").ends_with(&format!("Server = file://{}\n", packages.display())));
        assert!(read("airootfs/etc/pacman.conf").ends_with("Server = file:///opt/tauos/repo\n"));
        // the database is a file on the ISO, not a link that points nowhere
        let db = profile.join("airootfs/opt/tauos/repo/tauos.db");
        assert!(!db.symlink_metadata().unwrap().is_symlink());
        assert_eq!(std::fs::read_to_string(db).unwrap(), "db");
        assert!(
            profile
                .join("airootfs/opt/tauos/repo/tau-desktop-0.1.0-1-x86_64.pkg.tar.zst")
                .is_file()
        );
        // units stay enabled: their links are copied as links
        let unit = profile.join("airootfs/etc/systemd/system/multi-user.target.wants/NetworkManager.service");
        assert!(unit.symlink_metadata().unwrap().is_symlink());
        assert!(read("profiledef.sh").contains("/usr/local/bin/tauos-autoinstall"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn every_package_folder_is_found() {
        let names: Vec<String> = build::package_dirs(&repo())
            .unwrap()
            .iter()
            .map(|dir| dir.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            [
                "glint",
                "goxlr-utility",
                "heroic-games-launcher",
                "millennium",
                "proton-ge-custom",
                "spicetify-cli",
                "tau",
                "tau-channels",
                "tauos-base",
                "tauos-gaming",
                "ttf-rubik",
                "ttf-tau-symbols",
                "vesktop"
            ]
        );
    }

    #[test]
    fn package_lists() {
        assert_eq!(
            parse_list("# kernel\nlinux\n\n  linux-headers  # for dkms\n").unwrap(),
            ["linux", "linux-headers"]
        );
        assert_eq!(
            parse_list("ok\nNot Ok\n").unwrap_err(),
            "line 2: \"Not Ok\" is not a package name"
        );
        assert!(parse_list("-rf\n").is_err());

        let iso = package_list(&repo().join(ISO_PACKAGES)).unwrap();
        for needed in ["linux", "mkinitcpio-archiso", "syslinux", "tauos-install"] {
            assert!(iso.contains(&needed.to_string()), "{needed} is not on the ISO");
        }
        assert!(
            package_list(Path::new("/nowhere/list"))
                .unwrap_err()
                .starts_with("no package list")
        );

        let dir = std::env::temp_dir().join(format!("tauos-forge-{}-lists", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("twice"), "base\nlinux\nbase\n").unwrap();
        assert!(
            package_list(&dir.join("twice"))
                .unwrap_err()
                .ends_with("twice: base is listed twice")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
