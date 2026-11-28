//! Keyboards, languages and time zones to pick from.

/// A keyboard, and what people who type on it usually also want.
pub struct Keyboard {
    pub name: &'static str,
    /// The xkb layout, for the desktop.
    pub layout: &'static str,
    /// The console keymap.
    pub keymap: &'static str,
    pub locale: &'static str,
    pub timezone: &'static str,
}

const fn keyboard(
    name: &'static str,
    layout: &'static str,
    keymap: &'static str,
    locale: &'static str,
    timezone: &'static str,
) -> Keyboard {
    Keyboard {
        name,
        layout,
        keymap,
        locale,
        timezone,
    }
}

pub const KEYBOARDS: &[Keyboard] = &[
    keyboard("English (US)", "us", "us", "en_US.UTF-8", "America/New_York"),
    keyboard("English (UK)", "gb", "uk", "en_GB.UTF-8", "Europe/London"),
    keyboard("German", "de", "de-latin1", "de_DE.UTF-8", "Europe/Berlin"),
    keyboard("French", "fr", "fr", "fr_FR.UTF-8", "Europe/Paris"),
    keyboard("Spanish", "es", "es", "es_ES.UTF-8", "Europe/Madrid"),
    keyboard("Italian", "it", "it", "it_IT.UTF-8", "Europe/Rome"),
    keyboard("Portuguese", "pt", "pt-latin1", "pt_PT.UTF-8", "Europe/Lisbon"),
    keyboard(
        "Portuguese (Brazil)",
        "br",
        "br-abnt2",
        "pt_BR.UTF-8",
        "America/Sao_Paulo",
    ),
    keyboard("Dutch", "nl", "nl", "nl_NL.UTF-8", "Europe/Amsterdam"),
    keyboard("Polish", "pl", "pl", "pl_PL.UTF-8", "Europe/Warsaw"),
    keyboard("Swedish", "se", "sv-latin1", "sv_SE.UTF-8", "Europe/Stockholm"),
    keyboard("Norwegian", "no", "no", "nb_NO.UTF-8", "Europe/Oslo"),
    keyboard("Danish", "dk", "dk", "da_DK.UTF-8", "Europe/Copenhagen"),
    keyboard("Finnish", "fi", "fi", "fi_FI.UTF-8", "Europe/Helsinki"),
    keyboard("Czech", "cz", "cz", "cs_CZ.UTF-8", "Europe/Prague"),
    keyboard("Hungarian", "hu", "hu", "hu_HU.UTF-8", "Europe/Budapest"),
    keyboard("Turkish", "tr", "trq", "tr_TR.UTF-8", "Europe/Istanbul"),
    keyboard("Russian", "ru", "ru", "ru_RU.UTF-8", "Europe/Moscow"),
    keyboard("Ukrainian", "ua", "ua", "uk_UA.UTF-8", "Europe/Kyiv"),
    keyboard("Japanese", "jp", "jp106", "ja_JP.UTF-8", "Asia/Tokyo"),
];

/// The languages the installed system can speak: a name and its locale.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("English (US)", "en_US.UTF-8"),
    ("English (UK)", "en_GB.UTF-8"),
    ("German", "de_DE.UTF-8"),
    ("French", "fr_FR.UTF-8"),
    ("Spanish", "es_ES.UTF-8"),
    ("Italian", "it_IT.UTF-8"),
    ("Portuguese", "pt_PT.UTF-8"),
    ("Portuguese (Brazil)", "pt_BR.UTF-8"),
    ("Dutch", "nl_NL.UTF-8"),
    ("Polish", "pl_PL.UTF-8"),
    ("Swedish", "sv_SE.UTF-8"),
    ("Norwegian", "nb_NO.UTF-8"),
    ("Danish", "da_DK.UTF-8"),
    ("Finnish", "fi_FI.UTF-8"),
    ("Czech", "cs_CZ.UTF-8"),
    ("Hungarian", "hu_HU.UTF-8"),
    ("Turkish", "tr_TR.UTF-8"),
    ("Russian", "ru_RU.UTF-8"),
    ("Ukrainian", "uk_UA.UTF-8"),
    ("Japanese", "ja_JP.UTF-8"),
];

/// Every time zone the system knows, read from tzdata's table. Without the table the
/// zones of the keyboards above still are there.
pub fn timezones() -> Vec<String> {
    let table = ["/usr/share/zoneinfo/zone1970.tab", "/usr/share/zoneinfo/zone.tab"]
        .iter()
        .find_map(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    let mut zones = parse_zones(&table);
    if zones.is_empty() {
        zones = KEYBOARDS.iter().map(|k| k.timezone.to_string()).collect();
    }
    zones.push("UTC".to_string());
    zones.sort();
    zones.dedup();
    zones
}

/// The zone names of a `zone.tab`: the third column of every line that is not a comment.
fn parse_zones(table: &str) -> Vec<String> {
    table
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split('\t').nth(2))
        .map(str::to_string)
        .collect()
}

/// Whether a zone matches what was typed: every word must be in it, in any case. A space
/// finds the underscore in names like `New_York`.
pub fn matches(zone: &str, typed: &str) -> bool {
    let zone = zone.to_lowercase().replace('_', " ");
    typed
        .to_lowercase()
        .split_whitespace()
        .all(|word| zone.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_come_from_the_third_column() {
        let table = "# comment\nDE\t+5230+01322\tEurope/Berlin\tmost of Germany\nUS\t+404251-0740023\tAmerica/New_York\n";
        assert_eq!(parse_zones(table), ["Europe/Berlin", "America/New_York"]);
    }

    #[test]
    fn typing_finds_a_zone() {
        assert!(matches("Europe/Berlin", "berl"));
        assert!(matches("America/New_York", "new york"));
        assert!(matches("America/New_York", "york america"));
        assert!(!matches("Europe/Berlin", "paris"));
        assert!(matches("Europe/Berlin", ""));
    }

    #[test]
    fn every_keyboard_gives_answers_a_plan_accepts() {
        use crate::plan::tests::{UUID, answers, system};
        for keyboard in KEYBOARDS {
            let mut answers = answers();
            answers.keymap = keyboard.keymap.to_string();
            answers.keyboard = Some(keyboard.layout.to_string());
            answers.locale = keyboard.locale.to_string();
            answers.timezone = keyboard.timezone.to_string();
            let plan = crate::Plan::new(answers, &system(), UUID);
            assert!(plan.is_ok(), "{}: {:?}", keyboard.name, plan.err());
            assert!(LANGUAGES.iter().any(|(_, locale)| *locale == keyboard.locale));
        }
    }
}
