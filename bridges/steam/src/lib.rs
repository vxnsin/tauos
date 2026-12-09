//! The Steam library as Steam keeps it on disk: `libraryfolders.vdf` names the library
//! folders, and each installed game has an `appmanifest_<id>.acf` in one of them. Both
//! are Valve's KeyValues text.

use std::path::{Path, PathBuf};

use tau_ipc::Game;

/// A KeyValues value: a text, or keys with values in the order the file has them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Vdf {
    Text(String),
    Map(Vec<(String, Vdf)>),
}

impl Vdf {
    /// The value under a key; keys are matched without regard to case, as Steam does.
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(entries) => entries
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(key))
                .map(|(_, value)| value),
            Vdf::Text(_) => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Vdf::Text(text) => Some(text),
            Vdf::Map(_) => None,
        }
    }

    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Map(entries) => entries,
            Vdf::Text(_) => &[],
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Word(String),
    Open,
    Close,
}

fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close),
            '"' => {
                let mut word = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => word.push('\n'),
                            Some('t') => word.push('\t'),
                            Some(other) => word.push(other),
                            None => {}
                        },
                        other => word.push(other),
                    }
                }
                out.push(Token::Word(word));
            }
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => {}
            // a word without quotes, and a [$WIN32] condition after a value, which is dropped
            '[' => {
                for c in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                }
            }
            c => {
                let mut word = c.to_string();
                while let Some(&next) = chars.peek() {
                    if next.is_whitespace() || matches!(next, '{' | '}' | '"') {
                        break;
                    }
                    word.push(next);
                    chars.next();
                }
                out.push(Token::Word(word));
            }
        }
    }
    out
}

fn map(tokens: &mut std::iter::Peekable<std::vec::IntoIter<Token>>) -> Vec<(String, Vdf)> {
    let mut entries = Vec::new();
    while let Some(token) = tokens.next() {
        let Token::Word(key) = token else {
            // a close ends this map; a stray open is skipped
            if token == Token::Close {
                break;
            }
            continue;
        };
        match tokens.next() {
            Some(Token::Word(value)) => entries.push((key, Vdf::Text(value))),
            Some(Token::Open) => entries.push((key, Vdf::Map(map(tokens)))),
            Some(Token::Close) | None => break,
        }
    }
    entries
}

/// Reads KeyValues text. What does not fit is skipped rather than refused: a half
/// written file gives what was there.
pub fn parse(text: &str) -> Vdf {
    let mut tokens = tokens(text).into_iter().peekable();
    Vdf::Map(map(&mut tokens))
}

/// The folders Steam may be installed in under a home: the native one, where
/// `~/.steam/steam` points, and the Flatpak's.
pub fn roots(home: &Path) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for candidate in [
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ] {
        let real = std::fs::canonicalize(&candidate).unwrap_or(candidate);
        if real.join("steamapps").is_dir() && !roots.contains(&real) {
            roots.push(real);
        }
    }
    roots
}

/// The library folders a Steam has: its own and the ones `libraryfolders.vdf` names.
pub fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut found = vec![root.to_path_buf()];
    let text = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let vdf = parse(&text);
    if let Some(folders) = vdf.get("libraryfolders") {
        for (_, folder) in folders.entries() {
            // older files have the path as the value itself
            let path = folder.get("path").and_then(Vdf::text).or(folder.text());
            if let Some(path) = path.map(PathBuf::from)
                && path.is_absolute()
                && !found.contains(&path)
            {
                found.push(path);
            }
        }
    }
    found
}

/// Steam's own tools: they have manifests like games but are nothing to start.
fn is_tool(id: u32, name: &str) -> bool {
    id == 228980
        || [
            "Proton",
            "Steam Linux Runtime",
            "Steamworks Common Redistributables",
            "Steam Runtime",
        ]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// A game from its manifest, if it is one and fully installed.
pub fn game(manifest: &str) -> Option<Game> {
    let vdf = parse(manifest);
    let state = vdf.get("AppState")?;
    let field = |key: &str| state.get(key).and_then(Vdf::text);
    let app_id: u32 = field("appid")?.parse().ok()?;
    let name = field("name")?.trim().to_string();
    // 4 is "fully installed"; a game that updates keeps it
    let flags: u32 = field("StateFlags")
        .and_then(|flags| flags.parse().ok())
        .unwrap_or(0);
    if name.is_empty() || flags & 4 == 0 || is_tool(app_id, &name) {
        return None;
    }
    Some(Game {
        app_id,
        name,
        last_played: field("LastPlayed").and_then(|at| at.parse().ok()).unwrap_or(0),
    })
}

/// Every installed game under a home, the one played last first, each once.
pub fn games(home: &Path) -> Vec<Game> {
    let mut found: Vec<Game> = Vec::new();
    for root in roots(home) {
        for library in libraries(&root) {
            let Ok(entries) = std::fs::read_dir(library.join("steamapps")) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                    continue;
                }
                if let Some(game) = std::fs::read_to_string(entry.path())
                    .ok()
                    .and_then(|text| game(&text))
                    && !found.iter().any(|known| known.app_id == game.app_id)
                {
                    found.push(game);
                }
            }
        }
    }
    found.sort_by(|a, b| {
        b.last_played
            .cmp(&a.last_played)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    found
}

/// What starts a game through Steam.
pub fn play_command(app_id: u32) -> (String, Vec<String>) {
    ("steam".to_string(), vec![format!("steam://rungameid/{app_id}")])
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDERS: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"/home/tau/.local/share/Steam"
		"label"		""
		"apps"
		{
			"228980"		"0"
		}
	}
	"1"
	{
		"path"		"/mnt/games/SteamLibrary"
	}
}
"#;

    fn manifest(id: u32, name: &str, flags: u32, played: u64) -> String {
        format!(
            "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"Universe\"\t\t\"1\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n\t\"LastPlayed\"\t\t\"{played}\"\n\t\"UserConfig\"\n\t{{\n\t\t\"language\"\t\t\"english\"\n\t}}\n}}\n"
        )
    }

    #[test]
    fn keyvalues_are_read_with_nesting_escapes_and_comments() {
        let vdf = parse(FOLDERS);
        let folders = vdf.get("LibraryFolders").unwrap();
        assert_eq!(folders.entries().len(), 2);
        assert_eq!(
            folders.get("1").and_then(|f| f.get("path")).and_then(Vdf::text),
            Some("/mnt/games/SteamLibrary")
        );
        let odd = parse("// a comment\n\"a\" \"say \\\"hi\\\"\" bare word [$WIN32]\n\"b\" { \"c\" \"d\" }");
        assert_eq!(odd.get("a").and_then(Vdf::text), Some("say \"hi\""));
        assert_eq!(odd.get("bare").and_then(Vdf::text), Some("word"));
        assert_eq!(
            odd.get("b").and_then(|b| b.get("c")).and_then(Vdf::text),
            Some("d")
        );
        // cut off in the middle: what was there is kept
        let cut = parse("\"AppState\" { \"appid\" \"570\" \"name\"");
        assert_eq!(
            cut.get("AppState")
                .and_then(|s| s.get("appid"))
                .and_then(Vdf::text),
            Some("570")
        );
    }

    #[test]
    fn games_are_installed_ones_and_no_tools() {
        let dota = game(&manifest(570, "Dota 2", 4, 1_700_000_000)).unwrap();
        assert_eq!(
            (dota.app_id, dota.name.as_str(), dota.last_played),
            (570, "Dota 2", 1_700_000_000)
        );
        assert!(
            game(&manifest(570, "Dota 2", 1026, 0)).is_none(),
            "still downloading"
        );
        assert!(game(&manifest(1493710, "Proton Experimental", 4, 0)).is_none());
        assert!(game(&manifest(1628350, "Steam Linux Runtime 3.0 (sniper)", 4, 0)).is_none());
        assert!(game("nothing").is_none());
        assert_eq!(play_command(570).1, ["steam://rungameid/570"]);
    }

    #[test]
    fn the_library_is_every_folder_played_last_first() {
        let home = std::env::temp_dir().join(format!("tau-bridge-steam-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let root = home.join(".local/share/Steam");
        let other = home.join("SteamLibrary");
        std::fs::create_dir_all(root.join("steamapps")).unwrap();
        std::fs::create_dir_all(other.join("steamapps")).unwrap();
        let folders = FOLDERS
            .replace("/home/tau/.local/share/Steam", &root.display().to_string())
            .replace("/mnt/games/SteamLibrary", &other.display().to_string())
            .replace('\\', "/");
        std::fs::write(root.join("steamapps/libraryfolders.vdf"), folders).unwrap();
        let write = |dir: &Path, id: u32, name: &str, played: u64| {
            std::fs::write(
                dir.join(format!("steamapps/appmanifest_{id}.acf")),
                manifest(id, name, 4, played),
            )
            .unwrap();
        };
        write(&root, 570, "Dota 2", 10);
        write(&root, 228980, "Steamworks Common Redistributables", 0);
        write(&other, 1091500, "Cyberpunk 2077", 20);
        write(&other, 413150, "Stardew Valley", 0);
        std::fs::write(other.join("steamapps/notes.txt"), "x").unwrap();

        let names: Vec<String> = games(&home).into_iter().map(|game| game.name).collect();
        assert_eq!(names, ["Cyberpunk 2077", "Dota 2", "Stardew Valley"]);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
