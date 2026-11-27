// taud: started by the session, answers on $XDG_RUNTIME_DIR/tau/daemon.sock.

use std::sync::{Arc, Mutex};

use tau_config::Paths;
use tau_daemon::{State, serve};
use tau_hypr::{Event, Instance};
use tau_ipc::Endpoint;

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("taud: {message}");
    std::process::exit(1)
}

fn main() {
    let paths = Paths::from_env().unwrap_or_else(|| fail("HOME is not set"));
    let state = Arc::new(Mutex::new(State::load(paths).unwrap_or_else(|err| fail(err))));
    let socket = Endpoint::Daemon.socket().unwrap_or_else(|err| fail(err));
    let listener = tau_ipc::listen(&socket).unwrap_or_else(|err| fail(err));
    let clients = Arc::default();

    // Game mode follows the windows Hyprland reports. Without Hyprland there is nothing
    // to follow and the switch still works.
    match Instance::from_env() {
        Ok(hypr) => {
            let (state, clients) = (Arc::clone(&state), Arc::clone(&clients));
            std::thread::spawn(move || watch_windows(hypr, state, clients));
        }
        Err(err) => eprintln!("taud: {err}, game mode will not switch itself on"),
    }

    serve(listener, state, clients);
}

fn watch_windows(
    hypr: Instance,
    state: Arc<Mutex<State>>,
    clients: Arc<Mutex<Vec<tau_ipc::Sender<tau_ipc::DaemonEvent>>>>,
) {
    let tell = |event: Option<tau_ipc::DaemonEvent>| {
        if let Some(event) = event {
            tau_daemon::broadcast(&clients, event);
        }
    };
    // the events first, then what is open already: a window opening in between is seen twice, not missed
    let events = match hypr.events() {
        Ok(events) => events,
        Err(err) => return eprintln!("taud: {err}"),
    };
    for client in hypr.clients().unwrap_or_default() {
        tell(
            state
                .lock()
                .unwrap()
                .window_opened(&client.address, &client.class, &client.title),
        );
    }
    for event in events.flatten() {
        match event {
            Event::OpenWindow {
                address,
                class,
                title,
                ..
            } => tell(state.lock().unwrap().window_opened(&address, &class, &title)),
            Event::CloseWindow { address } => tell(state.lock().unwrap().window_closed(&address)),
            _ => {}
        }
    }
    eprintln!("taud: Hyprland's event socket closed");
}
