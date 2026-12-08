use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex};

use tau_ipc::{Connection, DaemonCall, DaemonEvent, Sender};

use crate::State;

type Clients = Arc<Mutex<Vec<Sender<DaemonEvent>>>>;

/// Sends an event to every client and forgets the ones that are gone.
pub fn broadcast(clients: &Clients, event: DaemonEvent) {
    let mut clients = clients.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    clients.retain(|client| client.event(event.clone()).is_ok());
}

/// Answers clients until the listener fails: a thread per client, one state behind a lock.
pub fn serve(listener: UnixListener, state: Arc<Mutex<State>>, clients: Clients) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { break };
        let Ok(mut connection) = Connection::<DaemonCall, DaemonEvent>::new(stream) else {
            continue;
        };
        clients
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(connection.sender());
        let (state, clients) = (Arc::clone(&state), Arc::clone(&clients));
        std::thread::spawn(move || {
            // a line that is no call ends the conversation with that client, not the daemon
            while let Ok(Some(call)) = connection.next_call() {
                let (reply, event) = state
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .handle(call.call);
                // the event first: who asked for the change has it before the reply says it is done
                if let Some(event) = event {
                    broadcast(&clients, event);
                }
                if connection.reply(call.id, reply).is_err() {
                    break;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use tau_config::{Layout, Paths};
    use tau_ipc::{Client, listen};

    use super::*;

    #[test]
    fn two_clients_one_changes_the_layout_both_hear_it() {
        let root = std::env::temp_dir().join(format!("taud-{}-serve", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::under(&root);
        let themes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes");
        std::fs::create_dir_all(paths.data.join("themes")).unwrap();
        std::fs::copy(themes.join("nebula.json"), paths.data.join("themes/nebula.json")).unwrap();

        let socket = root.join("run/tau/daemon.sock");
        let listener = listen(&socket).unwrap();
        let state = Arc::new(Mutex::new(State::load(paths).unwrap()));
        let clients: Clients = Arc::default();
        {
            let (state, clients) = (Arc::clone(&state), Arc::clone(&clients));
            std::thread::spawn(move || serve(listener, state, clients));
        }

        let mut one: Client<DaemonCall, DaemonEvent> = Client::connect_to(&socket).unwrap();
        let mut two: Client<DaemonCall, DaemonEvent> = Client::connect_to(&socket).unwrap();
        // a call from each, so the daemon has taken both in before anything changes
        assert_eq!(one.call::<Layout>(DaemonCall::Layout).unwrap(), Layout::Canvas);
        assert_eq!(two.call::<Layout>(DaemonCall::Layout).unwrap(), Layout::Canvas);

        one.call::<()>(DaemonCall::SetLayout(Layout::Desk)).unwrap();
        assert_eq!(one.event().unwrap(), DaemonEvent::LayoutChanged(Layout::Desk));
        assert_eq!(two.event().unwrap(), DaemonEvent::LayoutChanged(Layout::Desk));
        assert_eq!(two.call::<Layout>(DaemonCall::Layout).unwrap(), Layout::Desk);

        // a game opening is told to everyone too
        let event = state.lock().unwrap().window_opened("0x1", "steam_app_1", "");
        broadcast(&clients, event.unwrap());
        assert_eq!(two.event().unwrap(), DaemonEvent::GameModeChanged(true));

        // a client that left is dropped at the next event
        drop(one);
        broadcast(&clients, DaemonEvent::GameModeChanged(false));
        broadcast(&clients, DaemonEvent::GameModeChanged(true));
        assert_eq!(clients.lock().unwrap().len(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }
}
