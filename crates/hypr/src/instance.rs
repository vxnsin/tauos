use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

use serde::de::DeserializeOwned;

use crate::{Bind, Client, Event, Monitor, Workspace};

#[derive(Debug)]
pub enum Error {
    /// `HYPRLAND_INSTANCE_SIGNATURE` or `XDG_RUNTIME_DIR` is missing: not inside a session.
    NoSession,
    Io(std::io::Error),
    /// The answer was not the JSON that was asked for.
    Json {
        command: String,
        source: serde_json::Error,
    },
    /// Hyprland answered a command with something other than `ok`.
    Refused {
        command: String,
        answer: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoSession => write!(f, "not inside a Hyprland session"),
            Error::Io(err) => write!(f, "Hyprland's socket: {err}"),
            Error::Json { command, source } => write!(f, "Hyprland's answer to {command}: {source}"),
            Error::Refused { command, answer } => write!(f, "Hyprland refused {command}: {answer}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Error {
        Error::Io(err)
    }
}

/// A running Hyprland, found by the folder its sockets are in.
#[derive(Clone, Debug)]
pub struct Instance {
    dir: PathBuf,
}

impl Instance {
    /// The Hyprland this process runs under.
    pub fn from_env() -> Result<Instance, Error> {
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").ok_or(Error::NoSession)?;
        let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").ok_or(Error::NoSession)?;
        Ok(Instance {
            dir: PathBuf::from(runtime).join("hypr").join(signature),
        })
    }

    pub fn at(dir: PathBuf) -> Instance {
        Instance { dir }
    }

    /// Sends one command and returns the whole answer. Each command is a connection of
    /// its own, and Hyprland waits for it: never keep one open.
    pub fn request(&self, command: &str) -> Result<String, Error> {
        let mut stream = UnixStream::connect(self.dir.join(".socket.sock"))?;
        stream.write_all(command.as_bytes())?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    }

    fn json<T: DeserializeOwned>(&self, what: &str) -> Result<T, Error> {
        let command = format!("j/{what}");
        let answer = self.request(&command)?;
        serde_json::from_str(&answer).map_err(|source| Error::Json { command, source })
    }

    pub fn clients(&self) -> Result<Vec<Client>, Error> {
        self.json("clients")
    }

    pub fn monitors(&self) -> Result<Vec<Monitor>, Error> {
        self.json("monitors")
    }

    pub fn workspaces(&self) -> Result<Vec<Workspace>, Error> {
        self.json("workspaces")
    }

    pub fn binds(&self) -> Result<Vec<Bind>, Error> {
        self.json("binds")
    }

    /// The focused window, if there is one.
    pub fn active_window(&self) -> Result<Option<Client>, Error> {
        let client: Client = self.json("activewindow")?;
        Ok((!client.address.is_empty()).then_some(client))
    }

    /// Runs Lua inside Hyprland. Build the source with [`crate::lua`].
    pub fn eval(&self, lua: &str) -> Result<(), Error> {
        let command = format!("eval {lua}");
        let answer = self.request(&command)?;
        if answer.trim() == "ok" {
            Ok(())
        } else {
            Err(Error::Refused {
                command,
                answer: answer.trim().to_string(),
            })
        }
    }

    /// Everything that happens from now on. The reader must keep up: Hyprland drops a
    /// listener that falls 64 events behind.
    pub fn events(&self) -> Result<Events, Error> {
        let stream = UnixStream::connect(self.dir.join(".socket2.sock"))?;
        Ok(Events {
            reader: BufReader::new(stream),
        })
    }
}

pub struct Events {
    reader: BufReader<UnixStream>,
}

impl Iterator for Events {
    type Item = Result<Event, Error>;

    fn next(&mut self) -> Option<Result<Event, Error>> {
        loop {
            let mut line = String::new();
            match self.reader.read_line(&mut line) {
                Ok(0) => return None,
                Ok(_) => {
                    if let Some(event) = Event::parse(&line) {
                        return Some(Ok(event));
                    }
                }
                Err(err) => return Some(Err(Error::Io(err))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixListener;

    use super::*;
    use crate::lua;

    // A Hyprland that answers each request with what `answer` makes of it
    fn fake(name: &str, answer: fn(&str) -> String) -> (Instance, PathBuf) {
        let dir = std::env::temp_dir().join(format!("tau-hypr-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let listener = UnixListener::bind(dir.join(".socket.sock")).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut buffer = [0u8; 4096];
                let n = stream.read(&mut buffer).unwrap();
                let request = String::from_utf8_lossy(&buffer[..n]).into_owned();
                stream.write_all(answer(&request).as_bytes()).unwrap();
            }
        });
        (Instance::at(dir.clone()), dir)
    }

    #[test]
    fn asks_for_json_and_reads_it() {
        let (hypr, dir) = fake("json", |request| match request {
            "j/clients" => r#"[{"address":"0xabc","floating":true,"at":[10,20],"size":[300,200]}]"#.into(),
            "j/activewindow" => "{}".into(),
            "j/monitors" => "not json".into(),
            other => format!("unknown request {other}"),
        });
        let clients = hypr.clients().unwrap();
        assert_eq!(clients.len(), 1);
        assert_eq!(clients[0].size, (300, 200));
        assert_eq!(hypr.active_window().unwrap(), None);
        assert!(matches!(hypr.monitors(), Err(Error::Json { .. })));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn eval_sends_lua_and_reports_a_refusal() {
        let (hypr, dir) = fake("eval", |request| {
            if request
                == "eval hl.dispatch(hl.dsp.window.move({ x = 5, y = -5, relative = true, window = \"address:0xabc\" }))"
            {
                "ok".into()
            } else {
                "error: attempt to call a nil value".into()
            }
        });
        hypr.eval(&lua::move_window("0xabc", 5, -5, true)).unwrap();
        let err = hypr.eval("nope()").unwrap_err();
        assert_eq!(
            err.to_string(),
            "Hyprland refused eval nope(): error: attempt to call a nil value"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn events_arrive_in_order_and_end_with_the_socket() {
        let dir = std::env::temp_dir().join(format!("tau-hypr-{}-events", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let listener = UnixListener::bind(dir.join(".socket2.sock")).unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .write_all(b"openwindow>>abc,1,zen,Zen\nnoise\nclosewindow>>abc\n")
                .unwrap();
        });
        let events: Vec<Event> = Instance::at(dir.clone())
            .events()
            .unwrap()
            .map(Result::unwrap)
            .collect();
        server.join().unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(
            events[1],
            Event::CloseWindow {
                address: "0xabc".into()
            }
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn outside_a_session_there_is_no_instance() {
        // the test runner is not a Hyprland session
        if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
            assert!(matches!(Instance::from_env(), Err(Error::NoSession)));
        }
    }
}
