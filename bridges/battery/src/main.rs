// tau-bridge-battery: answers on $XDG_RUNTIME_DIR/tau/battery.sock and tells every
// client when a level, a charger or a device changes.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tau_bridge_battery::{Table, bluez, scan};
use tau_ipc::{BatteryCall, BatteryEvent, Connection, Endpoint, Peripheral, Sender};

const EVERY: Duration = Duration::from_secs(60);

type Clients = Arc<Mutex<Vec<Sender<BatteryEvent>>>>;

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("tau-bridge-battery: {message}");
    std::process::exit(1)
}

fn main() {
    let socket = Endpoint::Battery.socket().unwrap_or_else(|err| fail(err));
    let listener = tau_ipc::listen(&socket).unwrap_or_else(|err| fail(err));
    let peripherals: Arc<Mutex<Vec<Peripheral>>> = Arc::default();
    let clients: Clients = Arc::default();

    {
        let (peripherals, clients) = (Arc::clone(&peripherals), Arc::clone(&clients));
        std::thread::spawn(move || watch(peripherals, clients));
    }

    for stream in listener.incoming() {
        let Ok(stream) = stream else { break };
        let Ok(mut connection) = Connection::<BatteryCall, BatteryEvent>::new(stream) else {
            continue;
        };
        lock(&clients).push(connection.sender());
        let peripherals = Arc::clone(&peripherals);
        std::thread::spawn(move || {
            while let Ok(Some(call)) = connection.next_call() {
                let reply = match call.call {
                    BatteryCall::Peripherals => Ok(lock(&peripherals).clone()),
                };
                if connection.reply(call.id, reply).is_err() {
                    break;
                }
            }
        });
    }
}

fn watch(peripherals: Arc<Mutex<Vec<Peripheral>>>, clients: Clients) {
    let table = Table::builtin();
    let mut told = HashSet::new();
    loop {
        let (bluetooth, bluez_problem) = match bluez::read() {
            Ok(devices) => (devices, None),
            Err(err) => (Vec::new(), Some(format!("BlueZ: {err}"))),
        };
        let found = scan(Path::new("/"), &table, bluetooth);
        for problem in found.problems.into_iter().chain(bluez_problem) {
            if told.insert(problem.clone()) {
                eprintln!("tau-bridge-battery: {problem}");
            }
        }
        let changed = {
            let mut known = lock(&peripherals);
            let changed = *known != found.peripherals;
            *known = found.peripherals.clone();
            changed
        };
        if changed {
            lock(&clients).retain(|client| {
                client
                    .event(BatteryEvent::Changed(found.peripherals.clone()))
                    .is_ok()
            });
        }
        std::thread::sleep(EVERY);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
