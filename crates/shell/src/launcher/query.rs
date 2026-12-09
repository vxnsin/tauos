//! What is typed says which mode the launcher is in: a sign or a word in front, and the
//! rest is for that mode.

/// The modes there are, in the order Tab goes through them. The ones of the app bridges
/// come last and are left out of that round: they are typed, or picked among the commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Apps,
    Calculator,
    Commands,
    Power,
    Files,
    Ssh,
    Web,
    Wallpapers,
    Spotify,
    Discord,
    Games,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::Apps,
        Kind::Calculator,
        Kind::Commands,
        Kind::Power,
        Kind::Files,
        Kind::Ssh,
        Kind::Web,
        Kind::Wallpapers,
    ];

    /// What is typed in front of the rest.
    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Apps => "",
            Kind::Calculator => "=",
            Kind::Commands => ">",
            Kind::Power => ":",
            Kind::Files => "/",
            Kind::Ssh => "ssh ",
            Kind::Web => "?",
            Kind::Wallpapers => "wall",
            Kind::Spotify => "sp ",
            Kind::Discord => "dc ",
            Kind::Games => "game ",
        }
    }

    /// The name on the chip at the end of the field.
    pub fn chip(self) -> &'static str {
        match self {
            Kind::Apps => "apps",
            Kind::Calculator => "calculator",
            Kind::Commands => "commands",
            Kind::Power => "power",
            Kind::Files => "files",
            Kind::Ssh => "ssh",
            Kind::Web => "web search",
            Kind::Wallpapers => "wallpapers",
            Kind::Spotify => "spotify",
            Kind::Discord => "discord",
            Kind::Games => "games",
        }
    }

    /// The icon at the start of the field.
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Apps => "search",
            Kind::Calculator => "calculate",
            Kind::Commands => "terminal",
            Kind::Power => "power_settings_new",
            Kind::Files => "folder",
            Kind::Ssh => "dns",
            Kind::Web => "travel_explore",
            Kind::Wallpapers => "wallpaper",
            Kind::Spotify => "music_note",
            Kind::Discord => "forum",
            Kind::Games => "sports_esports",
        }
    }
}

/// The mode a query is in, and what is left for it.
pub fn parse(query: &str) -> (Kind, String) {
    let trimmed = query.trim();
    if trimmed.eq_ignore_ascii_case("wall") {
        return (Kind::Wallpapers, String::new());
    }
    let signs = [
        ('=', Kind::Calculator),
        ('>', Kind::Commands),
        (':', Kind::Power),
        ('/', Kind::Files),
        ('?', Kind::Web),
    ];
    if let Some(first) = query.chars().next()
        && let Some((_, kind)) = signs.iter().find(|(sign, _)| *sign == first)
    {
        return (*kind, query[first.len_utf8()..].trim().to_string());
    }
    // a word mode needs its word and a space; a word alone still searches the apps
    let words = [
        ("wall ", Kind::Wallpapers),
        ("ssh ", Kind::Ssh),
        ("sp ", Kind::Spotify),
        ("dc ", Kind::Discord),
        ("game ", Kind::Games),
    ];
    for (word, kind) in words {
        if query.len() >= word.len() && query[..word.len()].eq_ignore_ascii_case(word) {
            return (kind, query[word.len()..].trim().to_string());
        }
    }
    (Kind::Apps, trimmed.to_string())
}

/// The query with the same rest in the mode `by` steps further in the order of Tab.
pub fn stepped(query: &str, by: i32) -> String {
    let (kind, rest) = parse(query);
    let all = Kind::ALL;
    let at = all.iter().position(|each| *each == kind).unwrap_or(0) as i32;
    let next = all[(at + by).rem_euclid(all.len() as i32) as usize];
    match (next, rest.is_empty()) {
        // "wall" alone is the big menu, "wall word" the quick row
        (Kind::Wallpapers, true) => "wall".to_string(),
        (Kind::Wallpapers, false) => format!("wall {rest}"),
        _ => format!("{}{rest}", next.prefix()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_or_a_word_in_front_picks_the_mode() {
        assert_eq!(parse("  fire "), (Kind::Apps, "fire".to_string()));
        assert_eq!(parse("= 1 + 2"), (Kind::Calculator, "1 + 2".to_string()));
        assert_eq!(parse(">lock"), (Kind::Commands, "lock".to_string()));
        assert_eq!(parse(":"), (Kind::Power, String::new()));
        assert_eq!(parse("/notes txt"), (Kind::Files, "notes txt".to_string()));
        assert_eq!(parse("? rust"), (Kind::Web, "rust".to_string()));
        assert_eq!(parse("ssh pi"), (Kind::Ssh, "pi".to_string()));
        assert_eq!(parse(" Wall "), (Kind::Wallpapers, String::new()));
        assert_eq!(parse("wall lake"), (Kind::Wallpapers, "lake".to_string()));
        // the word alone, or as the start of another, is a search for apps
        assert_eq!(parse("ssh"), (Kind::Apps, "ssh".to_string()));
        assert_eq!(parse("wallet"), (Kind::Apps, "wallet".to_string()));
        assert_eq!(parse("sp daft punk"), (Kind::Spotify, "daft punk".to_string()));
        assert_eq!(parse("dc ana: hi"), (Kind::Discord, "ana: hi".to_string()));
        assert_eq!(parse("game "), (Kind::Games, String::new()));
        assert_eq!(parse("spy"), (Kind::Apps, "spy".to_string()));
    }

    #[test]
    fn tab_keeps_the_rest_and_swaps_what_is_in_front() {
        assert_eq!(stepped("fire", 1), "=fire");
        assert_eq!(stepped("=fire", 1), ">fire");
        assert_eq!(stepped("fire", -1), "wall fire");
        assert_eq!(stepped("", -1), "wall");
        assert_eq!(stepped("wall", 1), "");
        assert_eq!(stepped("?x", 1), "wall x");
        assert_eq!(stepped("/x", 1), "ssh x");
    }
}
