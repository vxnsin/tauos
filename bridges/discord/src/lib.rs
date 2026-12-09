//! What the tauBridge plugin inside Vesktop says, and what it is told. One JSON object per
//! line in both directions; the plugin's side is `vencord/tauBridge`.
//!
//! ```text
//! plugin -> bridge  {"type":"self","muted":true,"deafened":false}
//!                   {"type":"voice","channelId":"1","channel":"General","guild":"Home","members":[…]}
//!                   {"type":"call","state":"ringing","caller":"Ana","avatar":"…","group":false,"channelId":"2"}
//!                   {"type":"message","kind":"dm","author":"Ana","channel":"","guild":"","content":"hi","channelId":"2"}
//!                   {"type":"reply","id":3,"ok":true,"data":[…]}
//! bridge -> plugin  {"cmd":"contacts","id":3}  {"cmd":"toggle_mute"}  {"cmd":"accept_call","channelId":"2"} …
//! ```

use serde::Deserialize;
use serde_json::{Value, json};
use tau_ipc::{Discord, DiscordCall, Member, Ringing, Voice};

/// A message that mentions one or came as a direct message.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Note {
    /// `dm`, `group` or `server`.
    pub kind: String,
    pub author: String,
    pub channel: String,
    pub guild: String,
    pub content: String,
    pub channel_id: String,
    pub guild_id: Option<String>,
}

impl Note {
    /// The notification's title and text.
    pub fn words(&self) -> (String, String) {
        let title = match self.kind.as_str() {
            "server" if !self.guild.is_empty() => {
                format!("{} · #{} · {}", self.author, self.channel, self.guild)
            }
            "group" if !self.channel.is_empty() => format!("{} · {}", self.author, self.channel),
            _ => self.author.clone(),
        };
        (title, self.content.clone())
    }
}

/// One line of the plugin.
#[derive(Clone, Debug, PartialEq)]
pub enum FromPlugin {
    Me {
        muted: bool,
        deafened: bool,
    },
    /// The voice channel one is in now, None when in none.
    Voice(Option<Voice>),
    Ringing(Ringing),
    /// A call stopped ringing: `accepted`, `declined` or `missed`.
    Ended {
        channel_id: String,
        caller: String,
        reason: String,
    },
    Message(Note),
    Reply {
        id: u64,
        result: Result<Value, String>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMember {
    name: String,
    #[serde(default)]
    avatar: String,
    #[serde(default)]
    you: bool,
    #[serde(default)]
    muted: bool,
    #[serde(default)]
    deafened: bool,
    #[serde(default)]
    speaking: bool,
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

pub fn from_plugin(line: &str) -> Option<FromPlugin> {
    let value: Value = serde_json::from_str(line).ok()?;
    Some(match value.get("type")?.as_str()? {
        "self" => FromPlugin::Me {
            muted: flag(&value, "muted"),
            deafened: flag(&value, "deafened"),
        },
        "voice" => {
            let channel_id = text(&value, "channelId");
            if channel_id.is_empty() {
                FromPlugin::Voice(None)
            } else {
                let members: Vec<RawMember> = value
                    .get("members")
                    .cloned()
                    .and_then(|members| serde_json::from_value(members).ok())
                    .unwrap_or_default();
                FromPlugin::Voice(Some(Voice {
                    channel_id,
                    channel: text(&value, "channel"),
                    guild: text(&value, "guild"),
                    members: members
                        .into_iter()
                        .map(|m| Member {
                            name: m.name,
                            avatar: m.avatar,
                            you: m.you,
                            muted: m.muted,
                            deafened: m.deafened,
                            speaking: m.speaking,
                        })
                        .collect(),
                }))
            }
        }
        "call" if text(&value, "state") == "ringing" => FromPlugin::Ringing(Ringing {
            channel_id: text(&value, "channelId"),
            caller: text(&value, "caller"),
            avatar: text(&value, "avatar"),
            group: flag(&value, "group"),
        }),
        "call" => FromPlugin::Ended {
            channel_id: text(&value, "channelId"),
            caller: text(&value, "caller"),
            reason: text(&value, "reason"),
        },
        "message" => FromPlugin::Message(serde_json::from_value(value).ok()?),
        "reply" => FromPlugin::Reply {
            id: value.get("id")?.as_u64()?,
            result: if flag(&value, "ok") {
                Ok(value.get("data").cloned().unwrap_or(Value::Null))
            } else {
                Err(value
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("Discord said no")
                    .to_string())
            },
        },
        _ => return None,
    })
}

/// Takes a line into what the shell shows. Says whether that changed.
pub fn take(state: &mut Discord, event: &FromPlugin) -> bool {
    let before = state.clone();
    match event {
        FromPlugin::Me { muted, deafened } => {
            state.muted = *muted;
            state.deafened = *deafened;
        }
        FromPlugin::Voice(voice) => state.voice = voice.clone(),
        FromPlugin::Ringing(ringing) => state.ringing = Some(ringing.clone()),
        FromPlugin::Ended { channel_id, .. } => {
            if state
                .ringing
                .as_ref()
                .is_some_and(|ringing| &ringing.channel_id == channel_id)
            {
                state.ringing = None;
            }
        }
        FromPlugin::Message(_) | FromPlugin::Reply { .. } => {}
    }
    *state != before
}

/// The line that tells the plugin to do what was called, with an id where an answer is
/// wanted. `State` is the bridge's own to answer.
pub fn command(id: u64, call: &DiscordCall) -> Option<String> {
    let value = match call {
        DiscordCall::State => return None,
        DiscordCall::Contacts => json!({ "cmd": "contacts" }),
        DiscordCall::OpenDm { user_id, channel_id } => {
            json!({ "cmd": "open_dm", "userId": user_id, "channelId": channel_id })
        }
        DiscordCall::Call { user_id, channel_id } => {
            json!({ "cmd": "call_user", "userId": user_id, "channelId": channel_id })
        }
        DiscordCall::SendDm {
            user_id,
            channel_id,
            text,
        } => json!({ "cmd": "send_dm", "userId": user_id, "channelId": channel_id, "content": text }),
        DiscordCall::Accept(channel_id) => json!({ "cmd": "accept_call", "channelId": channel_id }),
        DiscordCall::Decline(channel_id) => json!({ "cmd": "decline_call", "channelId": channel_id }),
        DiscordCall::ToggleMute => json!({ "cmd": "toggle_mute" }),
        DiscordCall::ToggleDeafen => json!({ "cmd": "toggle_deafen" }),
        DiscordCall::LeaveVoice => json!({ "cmd": "leave_voice" }),
    };
    let mut value = value;
    value["id"] = json!(id);
    Some(value.to_string())
}

/// The line that opens a channel in Vesktop, for a click on a message's notification.
pub fn open_channel(channel_id: &str, guild_id: Option<&str>) -> String {
    json!({ "cmd": "open_channel", "channelId": channel_id, "guildId": guild_id }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plugins_lines_are_read() {
        let voice = from_plugin(
            r#"{"type":"voice","channelId":"1","channel":"General","guild":"Home","members":[{"name":"Ana","you":true,"muted":true},{"name":"Bo","speaking":true,"userId":"9"}]}"#,
        )
        .unwrap();
        let FromPlugin::Voice(Some(found)) = &voice else {
            panic!("a voice channel");
        };
        assert_eq!(found.members.len(), 2);
        assert!(found.members[0].you && found.members[0].muted && found.members[1].speaking);
        assert_eq!(
            from_plugin(r#"{"type":"voice","channelId":""}"#),
            Some(FromPlugin::Voice(None))
        );

        let mut state = Discord::default();
        assert!(take(&mut state, &voice));
        assert!(!take(&mut state, &voice), "the same again changes nothing");
        let ring =
            from_plugin(r#"{"type":"call","state":"ringing","caller":"Ana","channelId":"2"}"#).unwrap();
        assert!(take(&mut state, &ring));
        assert_eq!(state.ringing.as_ref().unwrap().caller, "Ana");
        let other =
            from_plugin(r#"{"type":"call","state":"ended","reason":"missed","channelId":"3"}"#).unwrap();
        assert!(
            !take(&mut state, &other),
            "another call's end leaves this one ringing"
        );
        let ended =
            from_plugin(r#"{"type":"call","state":"ended","reason":"accepted","channelId":"2"}"#).unwrap();
        assert!(take(&mut state, &ended));
        assert!(state.ringing.is_none());
        assert!(take(
            &mut state,
            &from_plugin(r#"{"type":"self","muted":true}"#).unwrap()
        ));
        assert!(state.muted && !state.deafened);

        assert_eq!(
            from_plugin(r#"{"type":"reply","id":3,"ok":false,"error":"no"}"#),
            Some(FromPlugin::Reply {
                id: 3,
                result: Err("no".into())
            })
        );
        assert_eq!(from_plugin(r#"{"type":"stream"}"#), None);
        assert_eq!(from_plugin("{"), None);
    }

    #[test]
    fn messages_become_notifications() {
        let Some(FromPlugin::Message(note)) = from_plugin(
            r#"{"type":"message","kind":"server","author":"Ana","channel":"general","guild":"Home","content":"@you look","channelId":"5","guildId":"6"}"#,
        ) else {
            panic!("a message");
        };
        assert_eq!(
            note.words(),
            ("Ana · #general · Home".to_string(), "@you look".to_string())
        );
        assert_eq!(note.guild_id.as_deref(), Some("6"));
        let dm = Note {
            kind: "dm".into(),
            author: "Bo".into(),
            content: "hi".into(),
            ..Note::default()
        };
        assert_eq!(dm.words().0, "Bo");
    }

    #[test]
    fn calls_become_commands() {
        assert_eq!(command(1, &DiscordCall::State), None);
        let line = command(2, &DiscordCall::Accept("7".into())).unwrap();
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value, json!({"cmd": "accept_call", "channelId": "7", "id": 2}));
        let line = command(
            3,
            &DiscordCall::SendDm {
                user_id: "1".into(),
                channel_id: None,
                text: "on my way".into(),
            },
        )
        .unwrap();
        assert!(line.contains(r#""content":"on my way""#), "{line}");
        assert!(open_channel("5", None).contains(r#""guildId":null"#));
    }
}
