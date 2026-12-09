//! What the Spicetify extension inside Spotify says, and what MPRIS says while it is not
//! there. Nothing here opens a socket: it only reads and writes the messages.

use serde_json::{Value, json};
use tau_ipc::{Control, Item, Playback, Repeat, Track};

/// The port the extension connects to, on 127.0.0.1 only. The same number is in tau.js.
pub const PORT: u16 = 48931;

/// One message from the extension.
#[derive(Debug, PartialEq)]
pub enum FromClient {
    /// The first message: the token it read from tau-token.js.
    Hello { token: String },
    /// The answer to a request, by its id.
    Reply { id: u64, result: Result<Value, String> },
    /// What plays changed.
    Playback(Playback),
}

/// Reads a message of the extension. One that is none of the above is None.
pub fn from_client(text: &str) -> Option<FromClient> {
    let value: Value = serde_json::from_str(text).ok()?;
    if value.get("hello").and_then(Value::as_str) == Some("tau") {
        let token = value.get("token")?.as_str()?.to_string();
        return Some(FromClient::Hello { token });
    }
    if value.get("event").and_then(Value::as_str) == Some("playback") {
        let playback = serde_json::from_value(value.get("playback")?.clone()).ok()?;
        return Some(FromClient::Playback(playback));
    }
    let id = value.get("id")?.as_u64()?;
    let result = if value.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(value.get("data").cloned().unwrap_or(Value::Null))
    } else {
        Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("the extension said no")
            .to_string())
    };
    Some(FromClient::Reply { id, result })
}

/// A request for the extension, with its id.
pub fn request(id: u64, call: &Request) -> String {
    let mut value = match call {
        Request::Search(query) => json!({ "cmd": "search", "query": query }),
        Request::Play { uri, queue } => json!({ "cmd": "play", "uri": uri, "queue": queue }),
        Request::Control(control) => json!({ "cmd": "control", "action": control_name(*control) }),
    };
    value["id"] = json!(id);
    value.to_string()
}

/// What the extension is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Search(String),
    Play { uri: String, queue: bool },
    Control(Control),
}

pub fn control_name(control: Control) -> &'static str {
    match control {
        Control::PlayPause => "play-pause",
        Control::Next => "next",
        Control::Previous => "previous",
        Control::Shuffle => "shuffle",
        Control::Repeat => "repeat",
        Control::Like => "like",
    }
}

/// The search results out of the extension's answer, the ones that do not read skipped.
pub fn items(data: &Value) -> Vec<Item> {
    data.as_array()
        .map(|list| {
            list.iter()
                .filter_map(|each| serde_json::from_value(each.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// A `spotify:` link from what MPRIS names a track: Spotify says `spotify:track:…` or
/// `/com/spotify/track/…`.
pub fn uri_from_track_id(id: &str) -> String {
    if id.starts_with("spotify:") {
        return id.to_string();
    }
    match id.strip_prefix("/com/spotify/") {
        Some(rest) => format!("spotify:{}", rest.replace('/', ":")),
        None => String::new(),
    }
}

/// MPRIS's loop status as the player's repeat, and the one after it, the way Spotify's
/// button goes: off, the whole list, this track.
pub fn repeat_of(status: &str) -> Repeat {
    match status {
        "Playlist" => Repeat::Context,
        "Track" => Repeat::Track,
        _ => Repeat::Off,
    }
}

pub fn next_loop(repeat: Repeat) -> &'static str {
    match repeat {
        Repeat::Off => "Playlist",
        Repeat::Context => "Track",
        Repeat::Track => "None",
    }
}

/// What MPRIS says, as far as it says it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mpris {
    pub status: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art: String,
    pub track_id: String,
    /// Microseconds.
    pub length: i64,
    pub shuffle: bool,
    pub loop_status: String,
}

pub fn playback_of(mpris: &Mpris) -> Playback {
    let track = (!mpris.title.is_empty()).then(|| Track {
        title: mpris.title.clone(),
        artist: mpris.artist.clone(),
        album: mpris.album.clone(),
        art: mpris.art.clone(),
        uri: uri_from_track_id(&mpris.track_id),
        length: u32::try_from(mpris.length.max(0) / 1_000_000).unwrap_or(0),
    });
    Playback {
        playing: mpris.status == "Playing",
        track,
        shuffle: mpris.shuffle,
        repeat: repeat_of(&mpris.loop_status),
        liked: false,
        client: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_extension_says_is_read() {
        assert_eq!(
            from_client(r#"{"hello":"tau","version":1,"token":"abc"}"#),
            Some(FromClient::Hello { token: "abc".into() })
        );
        assert_eq!(
            from_client(r#"{"id":4,"ok":true,"data":"queued"}"#),
            Some(FromClient::Reply {
                id: 4,
                result: Ok(json!("queued"))
            })
        );
        assert_eq!(
            from_client(r#"{"id":5,"ok":false,"error":"no device"}"#),
            Some(FromClient::Reply {
                id: 5,
                result: Err("no device".into())
            })
        );
        let Some(FromClient::Playback(playback)) = from_client(
            r#"{"event":"playback","playback":{"playing":true,"track":{"title":"Song","artist":"A","album":"B","art":"","uri":"spotify:track:1","length":200},"shuffle":false,"repeat":"track","liked":true,"client":true}}"#,
        ) else {
            panic!("a playback");
        };
        assert!(playback.playing && playback.liked);
        assert_eq!(playback.repeat, Repeat::Track);
        assert_eq!(playback.track.unwrap().length, 200);
        assert_eq!(from_client("not json"), None);
        assert_eq!(from_client(r#"{"what":1}"#), None);
    }

    #[test]
    fn requests_carry_their_id() {
        let line = request(7, &Request::Control(Control::PlayPause));
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value, json!({"cmd": "control", "action": "play-pause", "id": 7}));
        let line = request(
            8,
            &Request::Play {
                uri: "spotify:album:2".into(),
                queue: false,
            },
        );
        assert!(line.contains(r#""uri":"spotify:album:2""#), "{line}");
        let found = items(&json!([
            {"kind": "track", "uri": "spotify:track:1", "title": "a", "subtitle": "b", "image": "", "length": 3},
            {"kind": "podcast", "uri": "x"}
        ]));
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn mpris_says_less_but_enough() {
        assert_eq!(
            uri_from_track_id("/com/spotify/track/4uLU6hMC"),
            "spotify:track:4uLU6hMC"
        );
        assert_eq!(uri_from_track_id("spotify:track:x"), "spotify:track:x");
        assert_eq!(uri_from_track_id("/org/mpris/MediaPlayer2/TrackList/NoTrack"), "");
        assert_eq!(next_loop(repeat_of("None")), "Playlist");
        assert_eq!(next_loop(repeat_of("Playlist")), "Track");
        assert_eq!(next_loop(repeat_of("Track")), "None");
        let playback = playback_of(&Mpris {
            status: "Paused".into(),
            title: "Song".into(),
            length: 215_000_000,
            loop_status: "Playlist".into(),
            ..Mpris::default()
        });
        assert!(!playback.playing && !playback.client);
        assert_eq!(playback.repeat, Repeat::Context);
        assert_eq!(playback.track.unwrap().length, 215);
        assert_eq!(playback_of(&Mpris::default()).track, None);
    }
}
