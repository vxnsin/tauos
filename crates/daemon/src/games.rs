use std::collections::BTreeSet;

/// Whether a window is a game: one of Steam's (`steam_app_<id>`), gamescope, or one that
/// matches a pattern from the settings.
///
/// A pattern is a window class, case does not matter and `*` stands for anything. With
/// `title:` in front it is matched against the window's title instead.
pub fn is_game(class: &str, title: &str, patterns: &[String]) -> bool {
    let class = class.to_lowercase();
    if class.starts_with("steam_app_") || class == "gamescope" {
        return true;
    }
    let title = title.to_lowercase();
    patterns.iter().any(|pattern| {
        let pattern = pattern.to_lowercase();
        match pattern.strip_prefix("title:") {
            Some(pattern) => matches(pattern, &title),
            None => matches(&pattern, &class),
        }
    })
}

// Glob with `*` only: the pieces between the stars must appear in order, the first at
// the start and the last at the end unless a star is there.
fn matches(pattern: &str, text: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    let pieces: Vec<&str> = pattern.split('*').collect();
    if pieces.len() == 1 {
        return pattern == text;
    }
    let (first, last) = (pieces[0], pieces[pieces.len() - 1]);
    if !text.starts_with(first) || text.len() < first.len() + last.len() {
        return false;
    }
    let mut rest = &text[first.len()..];
    for piece in &pieces[1..pieces.len() - 1] {
        match rest.find(piece) {
            Some(at) => rest = &rest[at + piece.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

/// The games that are open right now, by window address.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Games(BTreeSet<String>);

impl Games {
    pub fn any(&self) -> bool {
        !self.0.is_empty()
    }

    /// A window opened. Returns whether it is a game.
    pub fn opened(&mut self, address: &str, class: &str, title: &str, patterns: &[String]) -> bool {
        let game = is_game(class, title, patterns);
        if game {
            self.0.insert(address.to_string());
        }
        game
    }

    pub fn closed(&mut self, address: &str) {
        self.0.remove(address);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patterns(list: &[&str]) -> Vec<String> {
        list.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn steam_and_gamescope_are_always_games() {
        assert!(is_game("steam_app_1245620", "ELDEN RING", &[]));
        assert!(is_game("gamescope", "", &[]));
        assert!(!is_game("steam", "Steam", &[]));
        assert!(!is_game("zen", "steam_app_ in a title", &[]));
    }

    #[test]
    fn patterns_match_class_or_title() {
        let p = patterns(&["sober", "*geforce*", "title:*GeForce NOW*", "org.vinegarhq.*"]);
        assert!(is_game("Sober", "", &p));
        assert!(!is_game("sober-settings", "", &p));
        assert!(is_game("com.nvidia.GeForceNOW", "", &p));
        assert!(is_game("zen", "Play - GeForce NOW - Zen", &p));
        assert!(is_game("org.vinegarhq.Sober", "", &p));
        assert!(!is_game("zen", "Mail", &p));
        assert!(!is_game("anything", "", &patterns(&[""])));
        assert!(is_game("anything", "", &patterns(&["*"])));
    }

    #[test]
    fn stars_in_the_middle() {
        assert!(matches("a*b*c", "a-b-c"));
        assert!(matches("a*b*c", "abc"));
        assert!(!matches("a*b*c", "a-c-b"));
        assert!(!matches("ab*ba", "aba"));
        assert!(matches("*x", "x"));
        assert!(!matches("x*", "ax"));
    }

    #[test]
    fn tracks_open_games() {
        let mut games = Games::default();
        assert!(!games.any());
        assert!(!games.opened("0x1", "zen", "", &[]));
        assert!(games.opened("0x2", "steam_app_10", "", &[]));
        assert!(games.opened("0x3", "gamescope", "", &[]));
        games.closed("0x2");
        assert!(games.any());
        games.closed("0x3");
        games.closed("0x9");
        assert!(!games.any());
    }
}
