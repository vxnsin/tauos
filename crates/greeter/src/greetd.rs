//! Talking to greetd, the daemon that logs people in. One request, one answer, each a
//! length in the machine's byte order followed by that many bytes of JSON.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;

use serde::{Deserialize, Serialize};

/// What the greeter asks of the daemon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    CreateSession { username: String },
    PostAuthMessageResponse { response: Option<String> },
    StartSession { cmd: Vec<String>, env: Vec<String> },
    CancelSession,
}

/// What kind of thing the daemon wants to know or say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Asking {
    /// An answer that may show while it is typed.
    Visible,
    /// A password.
    Secret,
    /// Nothing to answer, only to read.
    Info,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    /// The password was wrong.
    AuthError,
    Error,
}

/// What the daemon says back.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Success,
    Error {
        error_type: Failure,
        description: String,
    },
    AuthMessage {
        auth_message_type: Asking,
        auth_message: String,
    },
}

/// A request as it goes over the socket.
pub fn encode(request: &Request) -> Vec<u8> {
    let json = serde_json::to_vec(request).unwrap_or_default();
    let mut bytes = (json.len() as u32).to_ne_bytes().to_vec();
    bytes.extend(json);
    bytes
}

/// Sends one request and waits for its answer.
pub fn ask(socket: &mut UnixStream, request: &Request) -> std::io::Result<Response> {
    socket.write_all(&encode(request))?;
    let mut length = [0u8; 4];
    socket.read_exact(&mut length)?;
    let mut json = vec![0u8; u32::from_ne_bytes(length) as usize];
    socket.read_exact(&mut json)?;
    serde_json::from_slice(&json).map_err(std::io::Error::other)
}

/// The daemon's socket, which it names in the environment of the greeter it starts.
pub fn connect() -> std::io::Result<UnixStream> {
    let path = std::env::var_os("GREETD_SOCK")
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "greetd is not running here"))?;
    UnixStream::connect(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_the_json_greetd_reads() {
        let bytes = encode(&Request::CreateSession {
            username: "luis".into(),
        });
        assert_eq!(
            u32::from_ne_bytes(bytes[..4].try_into().unwrap()) as usize,
            bytes.len() - 4
        );
        assert_eq!(
            std::str::from_utf8(&bytes[4..]).unwrap(),
            r#"{"type":"create_session","username":"luis"}"#
        );
        let json = |request: &Request| serde_json::to_string(request).unwrap();
        assert_eq!(
            json(&Request::PostAuthMessageResponse {
                response: Some("secret".into())
            }),
            r#"{"type":"post_auth_message_response","response":"secret"}"#
        );
        assert_eq!(
            json(&Request::StartSession {
                cmd: vec!["tau-session".into()],
                env: vec![]
            }),
            r#"{"type":"start_session","cmd":["tau-session"],"env":[]}"#
        );
        assert_eq!(json(&Request::CancelSession), r#"{"type":"cancel_session"}"#);
    }

    #[test]
    fn answers_are_read_as_greetd_writes_them() {
        let read = |json: &str| serde_json::from_str::<Response>(json).unwrap();
        assert_eq!(read(r#"{"type":"success"}"#), Response::Success);
        assert_eq!(
            read(r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password: "}"#),
            Response::AuthMessage {
                auth_message_type: Asking::Secret,
                auth_message: "Password: ".into()
            }
        );
        assert_eq!(
            read(r#"{"type":"error","error_type":"auth_error","description":"pam_authenticate: AUTH_ERR"}"#),
            Response::Error {
                error_type: Failure::AuthError,
                description: "pam_authenticate: AUTH_ERR".into()
            }
        );
    }

    #[test]
    fn a_request_gets_its_answer_over_a_socket() {
        let (mut ours, mut theirs) = UnixStream::pair().unwrap();
        let daemon = std::thread::spawn(move || {
            let mut length = [0u8; 4];
            theirs.read_exact(&mut length).unwrap();
            let mut json = vec![0u8; u32::from_ne_bytes(length) as usize];
            theirs.read_exact(&mut json).unwrap();
            let answer = br#"{"type":"success"}"#;
            theirs.write_all(&(answer.len() as u32).to_ne_bytes()).unwrap();
            theirs.write_all(answer).unwrap();
            String::from_utf8(json).unwrap()
        });
        let answer = ask(&mut ours, &Request::CancelSession).unwrap();
        assert_eq!(answer, Response::Success);
        assert_eq!(daemon.join().unwrap(), r#"{"type":"cancel_session"}"#);
    }
}
