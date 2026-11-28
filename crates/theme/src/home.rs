use std::path::PathBuf;

use tau_config::{Paths, Settings};

use crate::{ApplyError, Theme, apply};

/// Renders every template into a user's home: the theme's colors plus the fonts from the
/// settings. Returns the files it wrote.
pub fn apply_to_home(theme: &Theme, settings: &Settings, paths: &Paths) -> Result<Vec<PathBuf>, ApplyError> {
    let mut palette = theme.palette();
    palette.insert("fonts.ui".to_string(), settings.fonts.ui.clone());
    palette.insert("fonts.mono".to_string(), settings.fonts.mono.clone());
    palette.insert("fonts.icons".to_string(), settings.fonts.icons.clone());
    palette.insert("home".to_string(), paths.home.display().to_string());
    apply(&palette, &paths.template_dirs(), &paths.home)
}
