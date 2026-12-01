//! tau-bridge-goxlr: the GoXLR's faders in the shell, from the web API of the GoXLR
//! Utility on this machine.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{Value, json};
use tau_ipc::{Fader, Mixer};

/// Where the utility listens unless its settings say otherwise.
pub const ADDRESS: &str = "127.0.0.1:14564";
const FADERS: [&str; 4] = ["A", "B", "C", "D"];

/// The first mixer in what `GET /api/get-devices` answered, or `None` without one.
pub fn mixer(status: &Value) -> Option<Mixer> {
    let (serial, mixer) = status.get("mixers")?.as_object()?.iter().next()?;
    let volumes: BTreeMap<String, u8> = mixer
        .pointer("/levels/volumes")?
        .as_object()?
        .iter()
        .filter_map(|(channel, raw)| Some((channel.clone(), percent(raw.as_u64()?))))
        .collect();
    let faders = FADERS
        .iter()
        .filter_map(|name| {
            let fader = mixer.get("fader_status")?.get(*name)?;
            let channel = fader.get("channel")?.as_str()?.to_string();
            Some(Fader {
                name: (*name).to_string(),
                percent: volumes.get(&channel).copied().unwrap_or(0),
                // muted to the stream only counts too: the fader's light says muted
                muted: fader.get("mute_state")?.as_str()? != "Unmuted",
                channel,
            })
        })
        .collect();
    Some(Mixer {
        serial: serial.clone(),
        mini: mixer.pointer("/hardware/device_type").and_then(Value::as_str) == Some("Mini"),
        faders,
        volumes,
    })
}

/// The utility's 0 to 255 as 0 to 100.
fn percent(raw: u64) -> u8 {
    ((raw.min(255) * 100 + 127) / 255) as u8
}

/// 0 to 100 as the utility's 0 to 255.
pub fn raw(percent: u8) -> u8 {
    ((u32::from(percent.min(100)) * 255 + 50) / 100) as u8
}

pub fn set_mute(serial: &str, fader: &str, muted: bool) -> Value {
    let state = if muted { "MutedToAll" } else { "Unmuted" };
    json!({ "Command": [serial, { "SetFaderMuteState": [fader, state] }] })
}

pub fn set_volume(serial: &str, channel: &str, percent: u8) -> Value {
    json!({ "Command": [serial, { "SetVolume": [channel, raw(percent)] }] })
}

/// The utility keeps volumes after a restart only once they are saved to the profile.
pub fn save_profile(serial: &str) -> Value {
    json!({ "Command": [serial, { "SaveProfile": [] }] })
}

/// Why the utility refused a command. It answers `"Ok"` or `{"Error": …}`, both as 200.
pub fn refused(answer: &Value) -> Option<String> {
    answer
        .get("Error")
        .map(|why| why.as_str().unwrap_or("refused").to_string())
}

/// The body of an HTTP response, put together again where it came in chunks.
pub fn body(response: &[u8]) -> Result<Vec<u8>, String> {
    let split = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or("no end to the headers")?;
    let head = String::from_utf8_lossy(&response[..split]).to_lowercase();
    let status = head.lines().next().unwrap_or_default();
    if !status.split_whitespace().nth(1).is_some_and(|code| code == "200") {
        return Err(format!("the utility said {status}"));
    }
    let mut rest = &response[split + 4..];
    if !head.contains("transfer-encoding: chunked") {
        return Ok(rest.to_vec());
    }
    let mut whole = Vec::new();
    loop {
        let line = rest
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or("a chunk without its size")?;
        let size = usize::from_str_radix(String::from_utf8_lossy(&rest[..line]).trim(), 16)
            .map_err(|err| format!("a chunk size: {err}"))?;
        if size == 0 {
            return Ok(whole);
        }
        let start = line + 2;
        let chunk = rest.get(start..start + size).ok_or("a chunk cut short")?;
        whole.extend_from_slice(chunk);
        rest = rest.get(start + size + 2..).unwrap_or_default();
    }
}

fn exchange(request: &str) -> Result<Value, String> {
    let address = ADDRESS.parse().map_err(|_| "a wrong address")?;
    let mut stream =
        TcpStream::connect_timeout(&address, Duration::from_secs(1)).map_err(|err| err.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|err| err.to_string())?;
    stream
        .write_all(request.as_bytes())
        .map_err(|err| err.to_string())?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response).map_err(|err| err.to_string())?;
    serde_json::from_slice(&body(&response)?).map_err(|err| err.to_string())
}

pub fn get(path: &str) -> Result<Value, String> {
    exchange(&format!(
        "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
    ))
}

pub fn post(path: &str, body: &Value) -> Result<Value, String> {
    let body = body.to_string();
    exchange(&format!(
        "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS: &str = r#"{"config":{},"mixers":{"S220202153DI7":{
        "hardware":{"serial_number":"S220202153DI7","device_type":"Mini"},
        "fader_status":{
          "A":{"channel":"Mic","mute_type":"All","scribble":null,"mute_state":"Unmuted"},
          "B":{"channel":"Music","mute_type":"All","scribble":null,"mute_state":"MutedToAll"},
          "C":{"channel":"Chat","mute_type":"All","scribble":null,"mute_state":"MutedToX"},
          "D":{"channel":"Game","mute_type":"All","scribble":null,"mute_state":"Unmuted"}},
        "levels":{"volumes":{"Mic":255,"System":191,"Game":204,"Chat":230,"Music":128,"Headphones":200}},
        "cough_button":{"mute_type":"All","state":"Unmuted"}}}}"#;

    #[test]
    fn the_status_becomes_a_mixer() {
        let mixer = mixer(&serde_json::from_str(STATUS).unwrap()).unwrap();
        assert_eq!(mixer.serial, "S220202153DI7");
        assert!(mixer.mini);
        let faders: Vec<(&str, &str, u8, bool)> = mixer
            .faders
            .iter()
            .map(|fader| {
                (
                    fader.name.as_str(),
                    fader.channel.as_str(),
                    fader.percent,
                    fader.muted,
                )
            })
            .collect();
        assert_eq!(
            faders,
            [
                ("A", "Mic", 100, false),
                ("B", "Music", 50, true),
                ("C", "Chat", 90, true),
                ("D", "Game", 80, false),
            ]
        );
        assert_eq!(mixer.volumes["System"], 75);
        assert_eq!(super::mixer(&json!({"mixers": {}})), None);
        assert_eq!(super::mixer(&json!({})), None);
    }

    #[test]
    fn commands_as_the_utility_reads_them() {
        assert_eq!(
            set_mute("S1", "A", true).to_string(),
            r#"{"Command":["S1",{"SetFaderMuteState":["A","MutedToAll"]}]}"#
        );
        assert_eq!(
            set_mute("S1", "A", false).to_string(),
            r#"{"Command":["S1",{"SetFaderMuteState":["A","Unmuted"]}]}"#
        );
        assert_eq!(
            set_volume("S1", "System", 50).to_string(),
            r#"{"Command":["S1",{"SetVolume":["System",128]}]}"#
        );
        assert_eq!(
            save_profile("S1").to_string(),
            r#"{"Command":["S1",{"SaveProfile":[]}]}"#
        );
        assert_eq!((raw(0), raw(100), percent(255), percent(0)), (0, 255, 100, 0));
        assert_eq!(refused(&json!("Ok")), None);
        assert_eq!(
            refused(&json!({"Error": "no such device"})).as_deref(),
            Some("no such device")
        );
    }

    #[test]
    fn bodies_whole_and_in_chunks() {
        let plain = b"HTTP/1.1 200 OK\r\ncontent-length: 4\r\n\r\n\"Ok\"";
        assert_eq!(body(plain).unwrap(), b"\"Ok\"");
        let chunked =
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n{\"a\r\n4\r\n\":1}\r\n0\r\n\r\n";
        assert_eq!(body(chunked).unwrap(), b"{\"a\":1}");
        assert!(body(b"HTTP/1.1 500 Internal Server Error\r\n\r\n").is_err());
        assert!(body(b"HTTP/1.1 200 OK\r\n").is_err());
    }
}
