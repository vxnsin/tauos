use std::io::{BufRead, BufReader, Write};
use std::marker::PhantomData;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::wire::{Call, Error, Frame, decode, encode};

/// Binds the socket, with its folder made first and a socket file an earlier run left
/// behind removed. A socket somebody still answers on is left alone.
pub fn listen(socket: &Path) -> Result<UnixListener, Error> {
    if let Some(dir) = socket.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if socket.exists() {
        if UnixStream::connect(socket).is_ok() {
            return Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                format!("{} is in use, is it running already?", socket.display()),
            )));
        }
        std::fs::remove_file(socket)?;
    }
    Ok(UnixListener::bind(socket)?)
}

/// One client, seen from the listening side. `C` is what it may call, `E` what it is told.
pub struct Connection<C, E> {
    reader: BufReader<UnixStream>,
    types: PhantomData<(C, E)>,
}

impl<C: for<'de> Deserialize<'de>, E: Serialize> Connection<C, E> {
    pub fn new(stream: UnixStream) -> Connection<C, E> {
        Connection {
            reader: BufReader::new(stream),
            types: PhantomData,
        }
    }

    /// The next call, or `None` when the client is gone.
    pub fn next_call(&mut self) -> Result<Option<Call<C>>, Error> {
        let mut line = String::new();
        if self.reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        decode(&line).map(Some)
    }

    pub fn reply<R: Serialize>(&mut self, id: u64, result: Result<R, String>) -> Result<(), Error> {
        let frame: Frame<R, E> = match result {
            Ok(ok) => Frame::Ok { id, ok },
            Err(err) => Frame::Err { id, err },
        };
        self.send(&frame)
    }

    pub fn event(&mut self, event: E) -> Result<(), Error> {
        self.send(&Frame::<(), E>::Event { event })
    }

    fn send<R: Serialize>(&mut self, frame: &Frame<R, E>) -> Result<(), Error> {
        Ok(self.reader.get_mut().write_all(encode(frame)?.as_bytes())?)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::{Client, DaemonCall, DaemonEvent, Layout};

    fn socket(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("tau-ipc-{}-{name}/tau/daemon.sock", std::process::id()))
    }

    // A daemon that knows one thing, the layout, and tells everyone when it changes
    fn serve_one(listener: UnixListener) {
        let (stream, _) = listener.accept().unwrap();
        let mut connection: Connection<DaemonCall, DaemonEvent> = Connection::new(stream);
        let mut layout = Layout::Tile;
        while let Some(Call { id, call }) = connection.next_call().unwrap() {
            match call {
                DaemonCall::Layout => connection.reply(id, Ok(layout)).unwrap(),
                DaemonCall::SetLayout(new) => {
                    layout = new;
                    connection.event(DaemonEvent::LayoutChanged(new)).unwrap();
                    connection.reply(id, Ok(())).unwrap();
                }
                _ => connection
                    .reply::<()>(id, Err("not in this test".into()))
                    .unwrap(),
            }
        }
    }

    #[test]
    fn calls_replies_and_events() {
        let path = socket("talk");
        let listener = listen(&path).unwrap();
        let server = std::thread::spawn(move || serve_one(listener));

        let mut client: Client<DaemonCall, DaemonEvent> = Client::connect_to(&path).unwrap();
        assert_eq!(client.call::<Layout>(DaemonCall::Layout).unwrap(), Layout::Tile);
        client.call::<()>(DaemonCall::SetLayout(Layout::Canvas)).unwrap();
        assert_eq!(client.call::<Layout>(DaemonCall::Layout).unwrap(), Layout::Canvas);
        // the event came before the reply and was kept
        assert_eq!(
            client.event().unwrap(),
            DaemonEvent::LayoutChanged(Layout::Canvas)
        );

        let err = client.call::<bool>(DaemonCall::GameMode).unwrap_err();
        assert!(matches!(err, Error::Refused(why) if why == "not in this test"));

        drop(client);
        server.join().unwrap();
        std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn a_stale_socket_is_replaced_and_a_live_one_kept() {
        let path = socket("stale");
        let first = listen(&path).unwrap();
        // somebody answers: binding again must fail
        assert!(listen(&path).is_err());
        drop(first);
        // the file is still there but nobody answers
        assert!(path.exists());
        let second = listen(&path).unwrap();
        drop(second);
        std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn a_closed_connection_is_reported() {
        let path = socket("closed");
        let listener = listen(&path).unwrap();
        let server = std::thread::spawn(move || drop(listener.accept().unwrap()));
        let mut client: Client<DaemonCall, DaemonEvent> = Client::connect_to(&path).unwrap();
        server.join().unwrap();
        assert!(matches!(
            client.call::<Layout>(DaemonCall::Layout),
            Err(Error::Closed | Error::Io(_))
        ));
        std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }
}
