//! The conversation with greetd, kept off the window's thread: the window says what the
//! person did, this says what the daemon made of it.

use std::sync::mpsc::{Receiver, Sender, channel};

use iced::futures::Stream;
use iced::futures::channel::mpsc::{UnboundedSender, unbounded};

use crate::greetd::{self, Asking, Failure, Request, Response};

/// What the window tells the conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tell {
    /// Start over for this user.
    Begin(String),
    Answer(String),
    /// Log in and run this.
    Launch(Vec<String>),
}

/// What the conversation tells the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// The daemon wants an answer. `secret` is a password.
    Asked {
        secret: bool,
        message: String,
    },
    /// Something to read, with nothing to answer.
    Said(String),
    /// The answers were right: the session can start.
    Ready,
    WrongPassword,
    /// Anything else that went wrong, in the daemon's words.
    Failed(String),
    /// The session runs; the greeter's work is done.
    Launched,
}

/// What a response means for the window. `launching` says the request was the one that
/// starts the session.
pub fn hear(response: Response, launching: bool) -> Heard {
    match response {
        Response::Success if launching => Heard::Launched,
        Response::Success => Heard::Ready,
        Response::Error {
            error_type: Failure::AuthError,
            ..
        } => Heard::WrongPassword,
        Response::Error { description, .. } => Heard::Failed(description),
        Response::AuthMessage {
            auth_message_type: Asking::Secret,
            auth_message,
        } => Heard::Asked {
            secret: true,
            message: auth_message,
        },
        Response::AuthMessage {
            auth_message_type: Asking::Visible,
            auth_message,
        } => Heard::Asked {
            secret: false,
            message: auth_message,
        },
        Response::AuthMessage { auth_message, .. } => Heard::Said(auth_message),
    }
}

fn talk(told: &Receiver<Tell>, heard: &UnboundedSender<Heard>) {
    let mut socket = None;
    for tell in told {
        let (request, launching) = match tell {
            Tell::Begin(username) => {
                // a new conversation: whatever the old one was at is over
                socket = None;
                (Request::CreateSession { username }, false)
            }
            Tell::Answer(answer) => (
                Request::PostAuthMessageResponse {
                    response: Some(answer),
                },
                false,
            ),
            Tell::Launch(cmd) => (Request::StartSession { cmd, env: Vec::new() }, true),
        };
        if socket.is_none() {
            socket = greetd::connect().ok();
        }
        let answer = match &mut socket {
            Some(socket) => greetd::ask(socket, &request).map_err(|err| err.to_string()),
            None => Err("greetd is not running here".to_string()),
        };
        let mut said = match answer {
            Ok(response) => hear(response, launching),
            Err(err) => {
                socket = None;
                Heard::Failed(err)
            }
        };
        // something to read is acknowledged at once, and what comes after it is what counts
        while let (Heard::Said(message), Some(open)) = (&said, &mut socket) {
            let _ = heard.unbounded_send(Heard::Said(message.clone()));
            said = match greetd::ask(open, &Request::PostAuthMessageResponse { response: None }) {
                Ok(response) => hear(response, false),
                Err(err) => Heard::Failed(err.to_string()),
            };
        }
        // a failed try ends the daemon's side of it
        if matches!(said, Heard::WrongPassword | Heard::Failed(_)) {
            if let Some(open) = &mut socket {
                let _ = greetd::ask(open, &Request::CancelSession);
            }
            socket = None;
        }
        if heard.unbounded_send(said).is_err() {
            return;
        }
    }
}

/// Starts the conversation. What the window tells goes into the sender; what the daemon
/// made of it comes out of the stream.
pub fn start() -> (Sender<Tell>, impl Stream<Item = Heard>) {
    let (tell, told) = channel();
    let (heard, hearing) = unbounded();
    std::thread::spawn(move || talk(&told, &heard));
    (tell, hearing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_daemon_says_becomes_what_the_window_does() {
        let asks = |kind: Asking| Response::AuthMessage {
            auth_message_type: kind,
            auth_message: "Password: ".into(),
        };
        assert_eq!(
            hear(asks(Asking::Secret), false),
            Heard::Asked {
                secret: true,
                message: "Password: ".into()
            }
        );
        assert_eq!(hear(asks(Asking::Info), false), Heard::Said("Password: ".into()));
        assert_eq!(hear(Response::Success, false), Heard::Ready);
        assert_eq!(hear(Response::Success, true), Heard::Launched);
        let error = |kind: Failure| Response::Error {
            error_type: kind,
            description: "no such user".into(),
        };
        assert_eq!(hear(error(Failure::AuthError), false), Heard::WrongPassword);
        assert_eq!(
            hear(error(Failure::Error), false),
            Heard::Failed("no such user".into())
        );
    }
}
