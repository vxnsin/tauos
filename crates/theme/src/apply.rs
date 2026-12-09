use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use crate::{TemplateError, render};

#[derive(Debug)]
pub enum ApplyError {
    Io { path: PathBuf, source: std::io::Error },
    Template { path: PathBuf, source: TemplateError },
}

impl fmt::Display for ApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApplyError::Io { path, source } => write!(f, "{}: {source}", path.display()),
            ApplyError::Template { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for ApplyError {}

/// Renders every template into `home` and returns the files it wrote.
///
/// A template folder mirrors the home folder: `<dir>/.config/alacritty/tau.toml` becomes
/// `~/.config/alacritty/tau.toml`. With the same file in two folders the earlier folder
/// wins. Nothing is written unless every template renders.
pub fn apply(
    palette: &BTreeMap<String, String>,
    template_dirs: &[PathBuf],
    home: &Path,
) -> Result<Vec<PathBuf>, ApplyError> {
    let mut seen = BTreeSet::new();
    let mut rendered = Vec::new();
    for dir in template_dirs {
        let mut files = Vec::new();
        collect(dir, dir, &mut files)?;
        files.sort();
        for relative in files {
            if !seen.insert(relative.clone()) {
                continue;
            }
            let path = dir.join(&relative);
            let text = std::fs::read_to_string(&path).map_err(|source| ApplyError::Io {
                path: path.clone(),
                source,
            })?;
            let text = render(&text, palette).map_err(|source| ApplyError::Template { path, source })?;
            rendered.push((home.join(relative), text));
        }
    }

    let mut written = Vec::new();
    for (path, text) in rendered {
        let io = |source| ApplyError::Io {
            path: path.clone(),
            source,
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        // Programs that watch the file must never read half of it
        let mut tmp = path.clone().into_os_string();
        tmp.push(".tmp");
        std::fs::write(&tmp, text).map_err(io)?;
        std::fs::rename(&tmp, &path).map_err(io)?;
        written.push(path);
    }
    Ok(written)
}

// Every file under `dir`, as a path relative to `root`. A folder that is not there has none.
fn collect(root: &Path, dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), ApplyError> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(ApplyError::Io {
                path: dir.to_path_buf(),
                source,
            });
        }
    };
    for entry in entries {
        let entry = entry.map_err(|source| ApplyError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, files)?;
        } else if let Ok(relative) = path.strip_prefix(root) {
            files.push(relative.to_path_buf());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Theme;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tau-theme-apply-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn write(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn palette() -> BTreeMap<String, String> {
        [("name", "Test"), ("colors.bg", "#102030")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn mirrors_the_template_folder_into_home() {
        let root = temp("mirror");
        let (user, shipped, home) = (root.join("user"), root.join("shipped"), root.join("home"));
        write(shipped.join(".config/a/colors"), "bg={{colors.bg|bare}}\n");
        write(shipped.join(".config/b/deep/name"), "{{name}}");
        write(user.join(".config/a/colors"), "mine {{colors.bg}}\n");

        let written = apply(&palette(), &[user, shipped, root.join("not-there")], &home).unwrap();
        assert_eq!(written.len(), 2);
        assert_eq!(
            std::fs::read_to_string(home.join(".config/a/colors")).unwrap(),
            "mine #102030\n"
        );
        assert_eq!(
            std::fs::read_to_string(home.join(".config/b/deep/name")).unwrap(),
            "Test"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_broken_template_writes_nothing() {
        let root = temp("broken");
        let (shipped, home) = (root.join("shipped"), root.join("home"));
        write(shipped.join("a"), "{{name}}");
        write(shipped.join("b"), "{{colors.nope}}");

        let err = apply(&palette(), &[shipped], &home).unwrap_err();
        assert!(
            err.to_string().ends_with("b: line 1: unknown key colors.nope"),
            "{err}"
        );
        assert!(!home.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_shipped_templates_render_in_every_theme() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = temp("shipped");
        for id in Theme::list(&[repo.join("themes")]) {
            let mut palette = Theme::load(&repo.join("themes"), &id).unwrap().palette();
            for key in ["fonts.ui", "fonts.mono", "fonts.icons"] {
                palette.insert(key.to_string(), "Some Font".to_string());
            }
            let written = apply(&palette, &[repo.join("templates")], &root.join(&id)).unwrap();
            assert!(written.len() >= 2, "{id}");
            for path in written {
                let text = std::fs::read_to_string(path).unwrap();
                assert!(!text.contains("{{"), "{id}: {text}");
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_app_themes_render_in_every_theme_and_form() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = temp("apps");
        let apps = ["spotify", "discord", "steam"];
        for id in Theme::list(&[repo.join("themes")]) {
            let theme = Theme::load(&repo.join("themes"), &id).unwrap();
            for form in tau_config::Form::ALL {
                let mut palette = theme.palette();
                for key in ["fonts.ui", "fonts.mono", "fonts.icons"] {
                    palette.insert(key.to_string(), "Some Font".to_string());
                }
                palette.extend(crate::look(&theme, form));
                let dirs: Vec<PathBuf> = apps.iter().map(|app| repo.join("app-themes").join(app)).collect();
                let home = root.join(format!("{id}-{}", form.name()));
                let written = apply(&palette, &dirs, &home).unwrap();
                assert!(written.len() >= 9, "{id}: {written:?}");
                for path in written {
                    let text = std::fs::read_to_string(&path).unwrap();
                    assert!(!text.contains("{{"), "{}: {text}", path.display());
                }
                let skin =
                    std::fs::read_to_string(home.join(".local/share/Steam/millennium/themes/tau/skin.json"))
                        .unwrap();
                serde_json::from_str::<serde_json::Value>(&skin).unwrap();
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
