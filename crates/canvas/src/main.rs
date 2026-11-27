// tau-canvas: runs while the layout is canvas. Takes calls on canvas.sock and places the
// windows Hyprland reports as new.

use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex};

use tau_canvas::{Engine, Hypr};
use tau_config::Paths;
use tau_hypr::{Event, Instance};
use tau_ipc::{CanvasCall, Connection, Endpoint};

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("tau-canvas: {message}");
    std::process::exit(1)
}

fn main() {
    let paths = Paths::from_env().unwrap_or_else(|| fail("HOME is not set"));
    let hypr = Instance::from_env().unwrap_or_else(|err| fail(err));
    let engine = Arc::new(Mutex::new(Engine::new(
        Hypr(hypr.clone()),
        Some(paths.state.join("canvas")),
    )));
    let socket = Endpoint::Canvas.socket().unwrap_or_else(|err| fail(err));
    let listener = tau_ipc::listen(&socket).unwrap_or_else(|err| fail(err));

    {
        let engine = Arc::clone(&engine);
        std::thread::spawn(move || {
            let events = hypr.events().unwrap_or_else(|err| fail(err));
            for event in events.flatten() {
                if let Event::OpenWindow { address, .. } = event
                    && let Err(err) = engine.lock().unwrap().window_opened(&address)
                {
                    eprintln!("tau-canvas: {err}");
                }
            }
            fail("Hyprland's event socket closed");
        });
    }
    serve(listener, engine);
}

fn serve(listener: UnixListener, engine: Arc<Mutex<Engine<Hypr>>>) {
    for stream in listener.incoming().flatten() {
        let Ok(mut connection) = Connection::<CanvasCall, ()>::new(stream) else {
            continue;
        };
        let engine = Arc::clone(&engine);
        std::thread::spawn(move || {
            while let Ok(Some(call)) = connection.next_call() {
                let result = engine.lock().unwrap().call(call.call);
                if connection.reply(call.id, result).is_err() {
                    break;
                }
            }
        });
    }
}
