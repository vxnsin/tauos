//! What plays: the media players on the session bus (MPRIS), what each is playing, and
//! the buttons to tell them with.

use iced::futures::Stream;
use iced::futures::channel::mpsc::unbounded;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

/// A media player and what it has on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Player {
    /// Its name on the bus, which is how it is told things.
    pub bus: String,
    /// Its name for people.
    pub name: String,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    /// Where its cover is: a file or a web address, or nothing.
    pub art: String,
}

/// What a player can be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    PlayPause,
    Next,
    Previous,
}

/// The name a player goes by when it does not say one: the end of its bus name, without
/// the number some put after it.
pub fn short_name(bus: &str) -> String {
    let rest = bus.strip_prefix(PREFIX).unwrap_or(bus);
    let name = rest.split('.').next().unwrap_or(rest);
    let mut name = name.to_string();
    if let Some(first) = name.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    name
}

/// Which player a card shows: one that plays before one that does not, in the order the
/// bus lists them.
pub fn pick(players: &[Player]) -> Option<&Player> {
    players.iter().find(|player| player.playing).or(players.first())
}

fn property(bus: &Connection, player: &str, interface: &str, name: &str) -> Option<OwnedValue> {
    bus.call_method(
        Some(player),
        PATH,
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &(interface, name),
    )
    .ok()?
    .body()
    .deserialize()
    .ok()
}

/// A text out of a value that is a text, or the first of a list of texts.
fn words(value: &Value<'_>) -> String {
    match value {
        Value::Str(text) => text.to_string(),
        Value::Array(list) => list
            .iter()
            .filter_map(|each| match each {
                Value::Str(text) => Some(text.to_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(", "),
        Value::Value(inner) => words(inner),
        _ => String::new(),
    }
}

fn read(bus: &Connection, name: &str) -> Player {
    let mut player = Player {
        bus: name.to_string(),
        name: property(bus, name, "org.mpris.MediaPlayer2", "Identity")
            .map(|value| words(&value))
            .filter(|said| !said.is_empty())
            .unwrap_or_else(|| short_name(name)),
        playing: property(bus, name, PLAYER, "PlaybackStatus")
            .is_some_and(|value| words(&value) == "Playing"),
        ..Player::default()
    };
    if let Some(metadata) = property(bus, name, PLAYER, "Metadata")
        && let Value::Dict(fields) = &*metadata
    {
        for (key, value) in fields.iter() {
            match words(key).as_str() {
                "xesam:title" => player.title = words(value),
                "xesam:artist" => player.artist = words(value),
                "mpris:artUrl" => player.art = words(value),
                _ => {}
            }
        }
    }
    player
}

/// The players that are there now.
pub fn players(bus: &Connection) -> Vec<Player> {
    let names: Vec<String> = bus
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "ListNames",
            &(),
        )
        .ok()
        .and_then(|reply| reply.body().deserialize().ok())
        .unwrap_or_default();
    names
        .iter()
        .filter(|name| name.starts_with(PREFIX))
        .map(|name| read(bus, name))
        .collect()
}

/// Tells a player something, apart from the drawing.
pub fn tell(player: &str, what: Do) {
    let player = player.to_string();
    std::thread::spawn(move || {
        let method = match what {
            Do::PlayPause => "PlayPause",
            Do::Next => "Next",
            Do::Previous => "Previous",
        };
        if let Ok(bus) = Connection::session() {
            let _ = bus.call_method(Some(player.as_str()), PATH, Some(PLAYER), method, &());
        }
    });
}

/// The players, looked at once a second for as long as it is listened to, and said
/// whenever something about them is different.
pub fn watch() -> impl Stream<Item = Vec<Player>> {
    let (to, from) = unbounded();
    std::thread::spawn(move || {
        let Ok(bus) = Connection::session() else {
            return;
        };
        let mut last = None;
        loop {
            let now = players(&bus);
            if last.as_ref() != Some(&now) {
                if to.unbounded_send(now.clone()).is_err() {
                    return;
                }
                last = Some(now);
            } else if to.is_closed() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
    from
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_has_a_name_even_if_it_says_none() {
        assert_eq!(short_name("org.mpris.MediaPlayer2.spotify"), "Spotify");
        assert_eq!(
            short_name("org.mpris.MediaPlayer2.firefox.instance_1_42"),
            "Firefox"
        );
        assert_eq!(short_name("mpv"), "Mpv");
    }

    #[test]
    fn the_one_that_plays_is_the_one_shown() {
        let player = |name: &str, playing: bool| Player {
            name: name.to_string(),
            playing,
            ..Player::default()
        };
        let players = [player("a", false), player("b", true), player("c", true)];
        assert_eq!(pick(&players).unwrap().name, "b");
        assert_eq!(pick(&players[..1]).unwrap().name, "a");
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn what_a_player_says_is_read_as_text() {
        assert_eq!(words(&Value::from("Song")), "Song");
        let artists = Value::from(vec!["One", "Two"]);
        assert_eq!(words(&artists), "One, Two");
        assert_eq!(words(&Value::from(7u32)), "");
    }
}
