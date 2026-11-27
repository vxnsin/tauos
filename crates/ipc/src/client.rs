use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::marker::PhantomData;
use std::os::unix::net::UnixStream;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::wire::{Call, Endpoint, Error, Frame, decode, encode};

/// A connection to a listening process. `C` is what it takes, `E` what it reports.
pub struct Client<C, E> {
    reader: BufReader<UnixStream>,
    next_id: u64,
    events: VecDeque<E>,
    calls: PhantomData<C>,
}

impl<C: Serialize, E: for<'de> Deserialize<'de>> Client<C, E> {
    pub fn connect(endpoint: Endpoint) -> Result<Client<C, E>, Error> {
        Client::connect_to(&endpoint.socket()?).map_err(|err| match err {
            // no socket file, or one left behind by a process that is gone
            Error::Io(io)
                if matches!(
                    io.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
                ) =>
            {
                Error::NotRunning(endpoint)
            }
            other => other,
        })
    }

    pub fn connect_to(socket: &Path) -> Result<Client<C, E>, Error> {
        let stream = UnixStream::connect(socket)?;
        Ok(Client {
            reader: BufReader::new(stream),
            next_id: 1,
            events: VecDeque::new(),
            calls: PhantomData,
        })
    }

    /// Sends a call and waits for its reply. Events that arrive first are kept for
    /// [`Client::event`].
    pub fn call<R: for<'de> Deserialize<'de>>(&mut self, call: C) -> Result<R, Error> {
        let id = self.next_id;
        self.next_id += 1;
        self.reader
            .get_mut()
            .write_all(encode(&Call { id, call })?.as_bytes())?;

        loop {
            match self.read::<serde_json::Value>()? {
                Frame::Event { event } => self.events.push_back(event),
                Frame::Ok { id: got, ok } if got == id => {
                    return serde_json::from_value(ok).map_err(|err| Error::Protocol(err.to_string()));
                }
                Frame::Err { id: got, err } if got == id => return Err(Error::Refused(err)),
                Frame::Ok { id: got, .. } | Frame::Err { id: got, .. } => {
                    return Err(Error::Protocol(format!("reply to call {got}, expected {id}")));
                }
            }
        }
    }

    /// The next event, waiting for one if none is there yet.
    pub fn event(&mut self) -> Result<E, Error> {
        if let Some(event) = self.events.pop_front() {
            return Ok(event);
        }
        match self.read::<serde_json::Value>()? {
            Frame::Event { event } => Ok(event),
            Frame::Ok { id, .. } | Frame::Err { id, .. } => {
                Err(Error::Protocol(format!("reply to call {id} nobody made")))
            }
        }
    }

    fn read<R: for<'de> Deserialize<'de>>(&mut self) -> Result<Frame<R, E>, Error> {
        let mut line = String::new();
        if self.reader.read_line(&mut line)? == 0 {
            return Err(Error::Closed);
        }
        decode(&line)
    }
}
