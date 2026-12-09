use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The processes that listen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Endpoint {
    Daemon,
    Shell,
    Canvas,
    Battery,
    Goxlr,
    Spotify,
    Discord,
    Steam,
}

impl Endpoint {
    pub fn name(self) -> &'static str {
        match self {
            Endpoint::Daemon => "daemon",
            Endpoint::Shell => "shell",
            Endpoint::Canvas => "canvas",
            Endpoint::Battery => "battery",
            Endpoint::Goxlr => "goxlr",
            Endpoint::Spotify => "spotify",
            Endpoint::Discord => "discord",
            Endpoint::Steam => "steam",
        }
    }

    /// `$XDG_RUNTIME_DIR/tau/<name>.sock`. Without a runtime dir (no session) there is
    /// nowhere safe to put a socket.
    pub fn socket(self) -> Result<PathBuf, Error> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or(Error::NoRuntimeDir)?;
        Ok(PathBuf::from(runtime)
            .join("tau")
            .join(format!("{}.sock", self.name())))
    }
}

/// A call as it goes over the socket. The id comes back in the reply.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Call<C> {
    pub id: u64,
    pub call: C,
}

/// What a listening process sends: the answer to a call, or an event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Frame<R, E> {
    Ok { id: u64, ok: R },
    Err { id: u64, err: String },
    Event { event: E },
}

#[derive(Debug)]
pub enum Error {
    NoRuntimeDir,
    /// Nobody listens there: the process is not running.
    NotRunning(Endpoint),
    Io(std::io::Error),
    /// A line that is not what was expected there.
    Protocol(String),
    /// The other side answered the call with an error.
    Refused(String),
    /// The other side closed the connection.
    Closed,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoRuntimeDir => write!(f, "XDG_RUNTIME_DIR is not set"),
            Error::NotRunning(endpoint) => write!(f, "the {} is not running", endpoint.name()),
            Error::Io(err) => write!(f, "{err}"),
            Error::Protocol(what) => write!(f, "unexpected message: {what}"),
            Error::Refused(why) => write!(f, "{why}"),
            Error::Closed => write!(f, "the connection was closed"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Error {
        Error::Io(err)
    }
}

/// One message as one line. serde_json never puts a newline into a compact value, so a
/// line is always one whole message.
pub(crate) fn encode<T: Serialize>(message: &T) -> Result<String, Error> {
    let mut line = serde_json::to_string(message).map_err(|err| Error::Protocol(err.to_string()))?;
    line.push('\n');
    Ok(line)
}

pub(crate) fn decode<T: for<'de> Deserialize<'de>>(line: &str) -> Result<T, Error> {
    serde_json::from_str(line.trim_end())
        .map_err(|err| Error::Protocol(format!("{err}: {}", line.trim_end())))
}
