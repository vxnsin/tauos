//! The launcher's rows for the app bridges: Spotify (`sp `), Discord (`dc `) and the
//! Steam library (`game `, and among the programs). What a row asks of a bridge is an
//! [`Ask`]; it is sent apart from the drawing, and a bridge that does not run just misses it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tau_ipc::{
    Client, Contact, Control, Discord, DiscordCall, DiscordEvent, Endpoint, Game, Item, ItemKind, Playback,
    Repeat, SpotifyCall, SpotifyEvent, SteamCall, SteamEvent,
};

use super::fuzzy::fuzzy;
use super::rows::{Act, Lead, Row, Tint};

/// A call for one of the bridges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Spotify(SpotifyCall),
    Discord(DiscordCall),
    Steam(SteamCall),
}

impl Ask {
    /// Sends it and waits for the answer. Not from the thread that draws.
    pub fn send(self) -> Result<serde_json::Value, String> {
        fn call<C: serde::Serialize, E: serde::de::DeserializeOwned>(
            endpoint: Endpoint,
            call: C,
        ) -> Result<serde_json::Value, String> {
            let mut client = Client::<C, E>::connect(endpoint).map_err(|err| err.to_string())?;
            client.call(call).map_err(|err| err.to_string())
        }
        match self {
            Ask::Spotify(asked) => call::<_, SpotifyEvent>(Endpoint::Spotify, asked),
            Ask::Discord(asked) => call::<_, DiscordEvent>(Endpoint::Discord, asked),
            Ask::Steam(asked) => call::<_, SteamEvent>(Endpoint::Steam, asked),
        }
    }
}

/// What the bridges say when the launcher opens. None for a bridge that does not run.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extras {
    pub playback: Option<Option<Playback>>,
    pub discord: Option<Discord>,
    pub contacts: Vec<Contact>,
    pub games: Option<Vec<Game>>,
}

fn answer<T: serde::de::DeserializeOwned>(ask: Ask) -> Option<T> {
    ask.send()
        .ok()
        .and_then(|value| serde_json::from_value(value).ok())
}

/// Asks every bridge what the launcher shows of it. Not from the thread that draws.
pub fn extras() -> Extras {
    let discord: Option<Discord> = answer(Ask::Discord(DiscordCall::State));
    let contacts = match &discord {
        Some(discord) if discord.connected => answer(Ask::Discord(DiscordCall::Contacts)).unwrap_or_default(),
        _ => Vec::new(),
    };
    Extras {
        playback: answer(Ask::Spotify(SpotifyCall::Playback)),
        discord,
        contacts,
        games: answer(Ask::Steam(SteamCall::Games)),
    }
}

/// The number of the search that was typed last: an older one is not sent at all.
static LATEST: AtomicU64 = AtomicU64::new(0);

/// Searches Spotify, a moment after the typing stopped. None when more was typed since.
/// Not from the thread that draws.
pub fn search(number: u64, query: String) -> Option<Result<Vec<Item>, String>> {
    LATEST.store(number, Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(250));
    if LATEST.load(Ordering::Relaxed) != number {
        return None;
    }
    Some(
        Ask::Spotify(SpotifyCall::Search(query))
            .send()
            .and_then(|value| serde_json::from_value(value).map_err(|err| err.to_string())),
    )
}

fn bridge(ask: Ask) -> Act {
    Act::Bridge(ask)
}

fn control(control: Control) -> Act {
    bridge(Ask::Spotify(SpotifyCall::Control(control)))
}

/// What a search for music found, or the player when nothing is typed.
pub fn spotify(
    rest: &str,
    playback: Option<&Option<Playback>>,
    found: &Result<Vec<Item>, String>,
    searching: bool,
) -> Vec<Row> {
    let Some(playback) = playback else {
        return vec![Row::info(
            "music_off",
            "Spotify is not connected",
            "tau apps on spotify sets it up · then start Spotify",
        )];
    };
    if rest.is_empty() {
        let Some(now) = playback else {
            return vec![Row::info("music_note", "nothing plays", "type to search Spotify")];
        };
        let mut rows = Vec::new();
        if let Some(track) = &now.track {
            let (icon, verb) = if now.playing {
                ("pause", "pause")
            } else {
                ("play_arrow", "play")
            };
            rows.push(Row {
                hint: "enter play or pause · type to search",
                ..Row::new(
                    Lead::Symbol(icon, Tint::Primary),
                    format!("{} · {}", track.title, track.artist),
                    control(Control::PlayPause),
                )
                .about(format!("{verb} · {}", track.album))
                .filed("spotify")
            });
        }
        let repeat = match now.repeat {
            Repeat::Off => "repeat: off",
            Repeat::Context => "repeat: all",
            Repeat::Track => "repeat: this track",
        };
        rows.push(Row::new(
            Lead::Symbol("skip_next", Tint::Secondary),
            "next",
            control(Control::Next),
        ));
        rows.push(Row::new(
            Lead::Symbol("skip_previous", Tint::Secondary),
            "previous",
            control(Control::Previous),
        ));
        rows.push(
            Row::new(
                Lead::Symbol("shuffle", Tint::Dim),
                "shuffle",
                control(Control::Shuffle),
            )
            .about(if now.shuffle { "on" } else { "off" }),
        );
        rows.push(Row::new(
            Lead::Symbol("repeat", Tint::Dim),
            repeat,
            control(Control::Repeat),
        ));
        if now.client {
            let liked = if now.liked { "liked" } else { "like" };
            rows.push(Row::new(
                Lead::Symbol("favorite", Tint::Tertiary),
                liked,
                control(Control::Like),
            ));
        }
        return rows;
    }
    match found {
        _ if searching => vec![Row::info("hourglass_top", "searching Spotify", rest.to_string())],
        Err(err) => vec![Row::info("error", "Spotify cannot search", err.clone())],
        Ok(items) if items.is_empty() => vec![Row::info("search_off", "nothing found on Spotify", "")],
        Ok(items) => items
            .iter()
            .map(|item| {
                let (icon, kind) = match item.kind {
                    ItemKind::Track => ("music_note", "track"),
                    ItemKind::Artist => ("person", "artist"),
                    ItemKind::Album => ("album", "album"),
                    ItemKind::Playlist => ("queue_music", "playlist"),
                };
                let play = |queue| {
                    bridge(Ask::Spotify(SpotifyCall::Play {
                        uri: item.uri.clone(),
                        queue,
                    }))
                };
                let queues = item.kind == ItemKind::Track;
                Row {
                    shift: queues.then(|| play(true)),
                    hint: if queues {
                        "enter play · shift+enter queue"
                    } else {
                        "enter play"
                    },
                    ..Row::new(Lead::Symbol(icon, Tint::Primary), &item.title, play(false))
                        .about(&item.subtitle)
                        .filed(kind)
                }
            })
            .collect(),
    }
}

/// People to write to or call: `name` finds them, `name: words` sends the words. In a
/// voice channel, its buttons come first.
pub fn discord(rest: &str, discord: Option<&Discord>, contacts: &[Contact]) -> Vec<Row> {
    let Some(discord) = discord.filter(|discord| discord.connected) else {
        return vec![Row::info(
            "forum",
            "Discord is not connected",
            "tau apps plugin sets it up · then start Vesktop",
        )];
    };
    let (who, words) = match rest.split_once(':') {
        Some((who, words)) => (who.trim(), words.trim()),
        None => (rest, ""),
    };
    let mut rows = Vec::new();
    if rest.is_empty()
        && let Some(voice) = &discord.voice
    {
        let ask = |call| bridge(Ask::Discord(call));
        rows.push(
            Row::new(
                Lead::Symbol(if discord.muted { "mic_off" } else { "mic" }, Tint::Primary),
                if discord.muted { "unmute" } else { "mute" },
                ask(DiscordCall::ToggleMute),
            )
            .about(format!("{} · {} in it", voice.channel, voice.members.len()))
            .filed("voice"),
        );
        rows.push(
            Row::new(
                Lead::Symbol(
                    if discord.deafened {
                        "headset_off"
                    } else {
                        "headset"
                    },
                    Tint::Secondary,
                ),
                if discord.deafened { "undeafen" } else { "deafen" },
                ask(DiscordCall::ToggleDeafen),
            )
            .filed("voice"),
        );
        rows.push(
            Row::new(
                Lead::Symbol("call_end", Tint::Error),
                "leave the channel",
                ask(DiscordCall::LeaveVoice),
            )
            .filed("voice"),
        );
    }
    let mut found: Vec<(f32, &Contact, Vec<usize>)> = contacts
        .iter()
        .filter_map(|contact| {
            if who.is_empty() {
                return Some((0.0, contact, Vec::new()));
            }
            match fuzzy(who, &contact.name) {
                Some((score, matched)) => Some((score, contact, matched)),
                None => Some((fuzzy(who, &contact.username)?.0 - 2.0, contact, Vec::new())),
            }
        })
        .collect();
    if !who.is_empty() {
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    rows.extend(found.into_iter().take(40).map(|(_, contact, matched)| {
        let user_id = contact.user_id.clone();
        let channel_id = contact.channel_id.clone();
        let about = match (contact.mentions, contact.unread) {
            (0, true) => format!("{} · unread", contact.username),
            (0, false) => contact.username.clone(),
            (mentions, _) => format!("{} · {mentions} for you", contact.username),
        };
        let mut row = if words.is_empty() {
            Row {
                shift: Some(bridge(Ask::Discord(DiscordCall::Call {
                    user_id: user_id.clone(),
                    channel_id: channel_id.clone(),
                }))),
                hint: "enter opens the chat · shift+enter calls · name: text sends",
                ..Row::new(
                    Lead::App(contact.name.clone()),
                    &contact.name,
                    bridge(Ask::Discord(DiscordCall::OpenDm { user_id, channel_id })),
                )
                .about(about)
            }
        } else {
            Row {
                hint: "enter sends",
                ..Row::new(
                    Lead::App(contact.name.clone()),
                    format!("send to {}: {words}", contact.name),
                    bridge(Ask::Discord(DiscordCall::SendDm {
                        user_id,
                        channel_id,
                        text: words.to_string(),
                    })),
                )
                .about(about)
            }
        };
        row.matched = if words.is_empty() { matched } else { Vec::new() };
        let category = if contact.group { "group" } else { "discord" };
        row.category = category.to_string();
        row
    }));
    if rows.is_empty() {
        rows.push(Row::info(
            "person_search",
            "nobody by that name",
            "the chats and friends of Discord",
        ));
    }
    rows
}

/// The games of the Steam library that fit what is typed; the one played last first.
pub fn games(rest: &str, games: &[Game]) -> Vec<Row> {
    let mut found: Vec<(f32, &Game, Vec<usize>)> = games
        .iter()
        .filter_map(|game| {
            let (score, matched) = fuzzy(rest, &game.name)?;
            Some((score, game, matched))
        })
        .collect();
    if !rest.is_empty() {
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    found
        .into_iter()
        .map(|(_, game, matched)| {
            let mut row = Row {
                hint: "enter plays it through Steam",
                ..Row::new(
                    Lead::App(game.name.clone()),
                    &game.name,
                    bridge(Ask::Steam(SteamCall::Play(game.app_id))),
                )
                .about("Steam")
                .filed("game")
            };
            row.matched = matched;
            row
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tau_ipc::Track;

    fn playing() -> Playback {
        Playback {
            playing: true,
            track: Some(Track {
                title: "Song".into(),
                artist: "Band".into(),
                ..Track::default()
            }),
            client: true,
            ..Playback::default()
        }
    }

    #[test]
    fn spotify_shows_the_player_or_what_was_found() {
        let none = Ok(Vec::new());
        assert!(spotify("", None, &none, false)[0].info, "no bridge");
        let now = Some(playing());
        let rows = spotify("", Some(&now), &none, false);
        assert_eq!(rows[0].title, "Song · Band");
        assert_eq!(rows[0].act, control(Control::PlayPause));
        assert!(rows.iter().any(|row| row.act == control(Control::Like)));
        assert!(spotify("lo", Some(&now), &none, true)[0].info, "still searching");
        let found = Ok(vec![
            Item {
                kind: ItemKind::Track,
                uri: "spotify:track:1".into(),
                title: "Lo".into(),
                subtitle: "Band".into(),
                image: String::new(),
                length: 0,
            },
            Item {
                kind: ItemKind::Album,
                uri: "spotify:album:2".into(),
                title: "Lo album".into(),
                subtitle: String::new(),
                image: String::new(),
                length: 0,
            },
        ]);
        let rows = spotify("lo", Some(&now), &found, false);
        assert_eq!(
            rows[0].shift,
            Some(bridge(Ask::Spotify(SpotifyCall::Play {
                uri: "spotify:track:1".into(),
                queue: true
            })))
        );
        assert_eq!(rows[1].shift, None, "only tracks queue");
    }

    #[test]
    fn discord_finds_people_and_sends_after_a_colon() {
        let contacts = vec![
            Contact {
                user_id: "1".into(),
                name: "Ana".into(),
                username: "ana".into(),
                ..Contact::default()
            },
            Contact {
                user_id: "2".into(),
                channel_id: Some("9".into()),
                name: "Bo".into(),
                username: "bobo".into(),
                mentions: 2,
                ..Contact::default()
            },
        ];
        assert!(discord("", None, &contacts)[0].info, "no plugin");
        let state = Discord {
            connected: true,
            ..Discord::default()
        };
        assert_eq!(discord("", Some(&state), &contacts).len(), 2);
        let rows = discord("bo", Some(&state), &contacts);
        assert_eq!(rows[0].title, "Bo");
        assert_eq!(rows[0].description, "bobo · 2 for you");
        let rows = discord("ana: on my way", Some(&state), &contacts);
        assert_eq!(
            rows[0].act,
            bridge(Ask::Discord(DiscordCall::SendDm {
                user_id: "1".into(),
                channel_id: None,
                text: "on my way".into()
            }))
        );
        let in_voice = Discord {
            voice: Some(tau_ipc::Voice::default()),
            ..state
        };
        assert_eq!(
            discord("", Some(&in_voice), &contacts)[0].act,
            bridge(Ask::Discord(DiscordCall::ToggleMute))
        );
    }

    #[test]
    fn games_start_through_steam() {
        let library = vec![
            Game {
                app_id: 570,
                name: "Dota 2".into(),
                last_played: 2,
            },
            Game {
                app_id: 413150,
                name: "Stardew Valley".into(),
                last_played: 1,
            },
        ];
        assert_eq!(games("", &library).len(), 2);
        let rows = games("stard", &library);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].act, bridge(Ask::Steam(SteamCall::Play(413150))));
    }
}
