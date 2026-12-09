use std::collections::BTreeMap;
use std::path::PathBuf;

use tau_config::{AppThemes, Form, Paths, Settings};

use crate::{ApplyError, Color, Theme, apply};

/// Renders every template into a user's home: the theme's colors plus the fonts and the
/// form from the settings. The themes of the apps that wear one come along. Returns the
/// files it wrote.
pub fn apply_to_home(theme: &Theme, settings: &Settings, paths: &Paths) -> Result<Vec<PathBuf>, ApplyError> {
    let mut palette = theme.palette();
    palette.insert("fonts.ui".to_string(), settings.fonts.ui.clone());
    palette.insert("fonts.mono".to_string(), settings.fonts.mono.clone());
    palette.insert("fonts.icons".to_string(), settings.fonts.icons.clone());
    palette.insert("home".to_string(), paths.home.display().to_string());
    palette.extend(look(theme, settings.form));
    apply(&palette, &template_dirs(paths, &settings.apps), &paths.home)
}

/// The desktop's templates, then those of each app that wears the theme.
pub fn template_dirs(paths: &Paths, apps: &AppThemes) -> Vec<PathBuf> {
    let mut dirs = paths.template_dirs();
    for app in AppThemes::NAMES.into_iter().filter(|app| apps.on(app)) {
        dirs.extend(paths.app_theme_dirs(app));
    }
    dirs
}

/// What the form makes of the theme, for the templates of apps that draw panels: the
/// colors of the base and of what stands on it, and the CSS shadows of the soft form.
///
/// `look.base` is behind everything, `look.face` a panel on it, `look.rim` the edge the
/// light catches around a panel. `look.lift` is the box-shadow of a panel and
/// `look.hollow` that of a field sunk into it; both are `none` in the flat form.
pub fn look(theme: &Theme, form: Form) -> BTreeMap<String, String> {
    let t = &theme.tones;
    let light = t.surface.luminance() > 0.4;
    let ground = t.container.mix(t.high, 40);
    let (base, face, rim, lift, hollow) = match form {
        Form::Soft => {
            let lift = if light {
                let shade = ground.darken(45);
                format!("4px 6px 14px rgba({}, {}, {}, 0.4)", shade.r, shade.g, shade.b)
            } else {
                "4px 6px 14px rgba(0, 0, 0, 0.6)".to_string()
            };
            let hollow = if light {
                "inset 3px 3px 7px rgba(0, 0, 0, 0.15), inset -3px -3px 7px rgba(255, 255, 255, 0.7)"
            } else {
                "inset 3px 3px 7px rgba(0, 0, 0, 0.45), inset -2px -2px 6px rgba(255, 255, 255, 0.04)"
            };
            (
                ground,
                ground.lighten(if light { 35 } else { 4 }),
                ground.lighten(if light { 80 } else { 9 }),
                lift,
                hollow.to_string(),
            )
        }
        Form::Flat => (
            t.page,
            t.surface,
            t.surface,
            "none".to_string(),
            "none".to_string(),
        ),
    };
    let color = |c: Color| c.to_string();
    [
        ("form", form.name().to_string()),
        ("look.base", color(base)),
        ("look.face", color(face)),
        ("look.rim", color(rim)),
        ("look.lift", lift),
        ("look.hollow", hollow),
        ("look.radius", "18px".to_string()),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value))
    .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn nebula() -> Theme {
        Theme::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes"),
            "nebula",
        )
        .unwrap()
    }

    #[test]
    fn the_form_shapes_what_the_apps_draw() {
        let soft = look(&nebula(), Form::Soft);
        let flat = look(&nebula(), Form::Flat);
        assert_eq!(soft["form"], "soft");
        assert!(
            soft["look.lift"].starts_with("4px 6px 14px rgba("),
            "{}",
            soft["look.lift"]
        );
        assert!(soft["look.hollow"].starts_with("inset"));
        assert_ne!(soft["look.face"], soft["look.rim"]);
        assert_eq!(flat["look.lift"], "none");
        assert_eq!(flat["look.base"], nebula().tones.page.to_string());
        assert_eq!(
            flat["look.face"], flat["look.rim"],
            "no rim to see in the flat form"
        );
    }

    #[test]
    fn only_the_apps_that_wear_the_theme_get_their_files() {
        let paths = Paths::under(Path::new("/root"));
        let none = template_dirs(&paths, &AppThemes::default());
        assert_eq!(none, paths.template_dirs());
        let steam = template_dirs(
            &paths,
            &AppThemes {
                steam: true,
                ..AppThemes::default()
            },
        );
        assert_eq!(steam.len(), none.len() + 2);
        assert!(steam.iter().any(|dir| dir.ends_with("app-themes/steam")));
        assert!(!steam.iter().any(|dir| dir.ends_with("app-themes/spotify")));
    }
}
