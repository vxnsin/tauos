//! The programs' own icons, so the store shows them as people know them. TauOS ships the
//! ones of the packages it builds itself; for everything in Arch's repositories the
//! AppStream data has them, named `<package>_<app id>.png`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use iced::widget::image::Handle;
use iced::widget::svg;

use crate::catalog;

/// The size the store draws them at, twice over for sharp edges.
const PIXELS: u32 = 88;

/// A picture a program is known by: a drawn one, or one its makers drew as lines.
#[derive(Clone, Debug)]
pub enum Icon {
    Raster(Handle),
    Vector(svg::Handle),
}

#[derive(Clone, Debug, Default)]
pub struct Icons {
    /// By catalog id for the catalog's programs, by package name for the rest.
    found: HashMap<String, Icon>,
    folders: Vec<PathBuf>,
}

impl Icons {
    /// Every catalog program's icon that is on this machine.
    pub fn load() -> Icons {
        Icons::load_from(Path::new("/"))
    }

    pub fn load_from(root: &Path) -> Icons {
        let mut icons = Icons {
            found: HashMap::new(),
            folders: folders(root),
        };
        let ours = root.join("usr/share/tau/installer-icons");
        let programs = catalog::TERMINALS
            .iter()
            .chain(catalog::BROWSERS)
            .chain(catalog::GROUPS.iter().flat_map(|group| group.programs));
        for program in programs {
            // ours first: a language or a tool has no icon in AppStream, and Code is known
            // by VS Code's
            let png = ours.join(format!("{}.png", program.id));
            let lines = ours.join(format!("{}.svg", program.id));
            let handle = decode(&png)
                .or_else(|| {
                    lines
                        .is_file()
                        .then(|| Icon::Vector(svg::Handle::from_path(&lines)))
                })
                .or_else(|| {
                    program
                        .packages
                        .iter()
                        .find_map(|package| icons.find_package(package))
                });
            if let Some(handle) = handle {
                icons.found.insert(program.id.to_string(), handle);
            }
        }
        // Steam is a switch, not a catalog program, and shows its icon all the same
        if let Some(handle) = icons.find_package("steam") {
            icons.found.insert("steam".to_string(), handle);
        }
        icons
    }

    /// Looks for the icons of packages a search found, once each.
    pub fn add_packages<'a>(&mut self, packages: impl IntoIterator<Item = &'a str>) {
        for package in packages {
            if self.found.contains_key(package) {
                continue;
            }
            if let Some(handle) = self.find_package(package) {
                self.found.insert(package.to_string(), handle);
            }
        }
    }

    pub fn get(&self, id: &str) -> Option<&Icon> {
        self.found.get(id)
    }

    fn find_package(&self, package: &str) -> Option<Icon> {
        let prefix = format!("{package}_");
        self.folders.iter().find_map(|folder| {
            let mut names: Vec<PathBuf> = std::fs::read_dir(folder)
                .ok()?
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(".png"))
                })
                .collect();
            // a package with several apps: the one named like the package first
            names.sort_by_key(|path| path.file_name().map(|name| name.len()));
            names.iter().find_map(|path| decode(path))
        })
    }
}

/// Where Arch's AppStream data keeps its icons; newer releases moved it.
fn folders(root: &Path) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    for base in ["usr/share/swcatalog/icons", "usr/share/app-info/icons"] {
        let Ok(repos) = std::fs::read_dir(root.join(base)) else {
            continue;
        };
        let mut repos: Vec<PathBuf> = repos.flatten().map(|entry| entry.path()).collect();
        repos.sort();
        for repo in repos {
            for size in ["128x128", "64x64"] {
                let folder = repo.join(size);
                if folder.is_dir() {
                    folders.push(folder);
                }
            }
        }
    }
    folders
}

fn decode(path: &Path) -> Option<Icon> {
    let picture = image::open(path).ok()?;
    let picture = picture
        .resize(PIXELS, PIXELS, image::imageops::FilterType::Triangle)
        .into_rgba8();
    let (width, height) = picture.dimensions();
    Some(Icon::Raster(Handle::from_rgba(width, height, picture.into_raw())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        image::RgbaImage::from_pixel(64, 64, image::Rgba([200, 100, 50, 255]))
            .save(path)
            .unwrap();
    }

    #[test]
    fn ours_first_then_appstream_by_package_name() {
        let root = std::env::temp_dir().join(format!("tauos-icons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        png(&root.join("usr/share/tau/installer-icons/heroic.png"));
        std::fs::write(
            root.join("usr/share/tau/installer-icons/rust.svg"),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 8 8\"/>",
        )
        .unwrap();
        let store = root.join("usr/share/swcatalog/icons/archlinux-arch-extra/64x64");
        png(&store.join("obs-studio_com.obsproject.Studio.png"));
        png(&store.join("htop_htop.png"));
        // a package whose name only starts like one we look for
        png(&store.join("firefox-developer-edition_firefox-developer-edition.png"));

        let mut icons = Icons::load_from(&root);
        assert!(matches!(icons.get("heroic"), Some(Icon::Raster(_))));
        assert!(matches!(icons.get("rust"), Some(Icon::Vector(_))));
        assert!(icons.get("obs").is_some(), "obs is the catalog id of obs-studio");
        assert!(icons.get("firefox").is_none());
        assert!(icons.get("htop").is_none());
        icons.add_packages(["htop", "nothing"]);
        assert!(icons.get("htop").is_some());
        assert!(icons.get("nothing").is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}
