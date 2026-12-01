use std::fs::OpenOptions;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tau_ipc::{Kind, Peripheral};

use crate::table::{Entry, Reading, Table};

// O_NONBLOCK on x86-64 and ARM, the architectures TauOS runs on
const O_NONBLOCK: i32 = 0o4000;
const WAIT: Duration = Duration::from_millis(500);

struct Node {
    dev: PathBuf,
    vendor: u16,
    product: u16,
    interface: Option<u8>,
}

/// Asks every device in the table that is plugged in. Problems come back as text, so the
/// caller can say each one once instead of every minute.
pub fn read_hidraw(root: &Path, table: &Table) -> (Vec<Peripheral>, Vec<String>) {
    let mut found: Vec<Peripheral> = Vec::new();
    let mut problems = Vec::new();
    for node in nodes(root) {
        let Some(entry) = table.find(node.vendor, node.product, node.interface) else {
            continue;
        };
        let id = format!("{:04x}:{:04x}", node.vendor, node.product);
        if found.iter().any(|known| known.id == id) {
            continue;
        }
        match ask(&node.dev, entry) {
            Ok(Some(Reading::Batteries(batteries))) => found.push(Peripheral {
                id,
                name: entry.name.clone(),
                kind: Kind::guess(&entry.name),
                batteries,
            }),
            Ok(Some(Reading::Offline)) => {}
            Ok(None) => problems.push(format!("{}: answer too short", node.dev.display())),
            Err(err) => problems.push(format!("{}: {err}", node.dev.display())),
        }
    }
    (found, problems)
}

fn nodes(root: &Path) -> Vec<Node> {
    let Ok(entries) = std::fs::read_dir(root.join("sys/class/hidraw")) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let device = entry.path().join("device");
            // a kernel driver reports this one already, and asking beside it can confuse it
            if has_entries(&device.join("power_supply")) {
                return None;
            }
            let uevent = std::fs::read_to_string(device.join("uevent")).ok()?;
            let (vendor, product) = hid_id(&uevent)?;
            let interface = std::fs::canonicalize(&device)
                .ok()
                .and_then(|path| interface_of(&path));
            Some(Node {
                dev: root.join("dev").join(entry.file_name()),
                vendor,
                product,
                interface,
            })
        })
        .collect()
}

fn ask(dev: &Path, entry: &Entry) -> std::io::Result<Option<Reading>> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(O_NONBLOCK)
        .open(dev)?;
    let packet = entry.packet();
    // without a request the device tells its battery in what it sends anyway
    if !packet.is_empty() {
        file.write_all(&packet)?;
    }
    let mut answer = [0u8; 128];
    let start = Instant::now();
    loop {
        match file.read(&mut answer) {
            Ok(n) if entry.answers(&answer[..n]) => return Ok(entry.read(&answer[..n])),
            // something the device sent unasked, or nothing yet
            Ok(_) if start.elapsed() < WAIT => {}
            Err(err) if err.kind() == ErrorKind::WouldBlock && start.elapsed() < WAIT => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(_) => return Err(std::io::Error::new(ErrorKind::TimedOut, "no answer")),
            Err(err) if err.kind() == ErrorKind::WouldBlock => {
                return Err(std::io::Error::new(ErrorKind::TimedOut, "no answer"));
            }
            Err(err) => return Err(err),
        }
    }
}

fn has_entries(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_some())
}

/// `HID_ID=0003:00001038:000012E0` from a uevent file.
fn hid_id(uevent: &str) -> Option<(u16, u16)> {
    let id = uevent.lines().find_map(|line| line.strip_prefix("HID_ID="))?;
    let mut parts = id.split(':').skip(1);
    let vendor = u32::from_str_radix(parts.next()?, 16).ok()?;
    let product = u32::from_str_radix(parts.next()?, 16).ok()?;
    Some((u16::try_from(vendor).ok()?, u16::try_from(product).ok()?))
}

/// The HID device folder `0003:1038:12E0.0005` somewhere up a sysfs path.
pub fn hid_ids_in(path: &Path) -> Option<(u16, u16)> {
    path.ancestors().find_map(|dir| {
        let name = dir.file_name()?.to_str()?;
        let (ids, instance) = name.split_once('.')?;
        let mut parts = ids.split(':');
        let (bus, vendor, product) = (parts.next()?, parts.next()?, parts.next()?);
        // four hex digits each: a PCI address like 0000:00:14.0 has the same shape otherwise
        if parts.next().is_some()
            || [bus, vendor, product, instance]
                .iter()
                .any(|part| part.len() != 4)
        {
            return None;
        }
        Some((
            u16::from_str_radix(vendor, 16).ok()?,
            u16::from_str_radix(product, 16).ok()?,
        ))
    })
}

/// The USB interface from a folder like `1-2:1.4` up a sysfs path.
fn interface_of(path: &Path) -> Option<u8> {
    path.ancestors().find_map(|dir| {
        let name = dir.file_name()?.to_str()?;
        let (port, rest) = name.split_once(':')?;
        if !port.contains('-') || rest.contains(':') {
            return None;
        }
        rest.split_once('.')?.1.parse().ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOVA: &str = "/sys/devices/pci0000:00/0000:00:14.0/usb1/1-2/1-2:1.4/0003:1038:12E0.0005";

    #[test]
    fn ids_come_from_the_uevent() {
        let uevent = "DRIVER=hid-generic\nHID_ID=0003:00001038:000012E0\nHID_NAME=SteelSeries Arctis\n";
        assert_eq!(hid_id(uevent), Some((0x1038, 0x12e0)));
        assert_eq!(hid_id("DRIVER=hid-generic\n"), None);
    }

    #[test]
    fn the_interface_and_ids_come_from_the_path() {
        let hidraw = Path::new(NOVA).join("hidraw/hidraw3");
        assert_eq!(interface_of(&hidraw), Some(4));
        assert_eq!(hid_ids_in(&hidraw), Some((0x1038, 0x12e0)));
        assert_eq!(interface_of(Path::new("/sys/devices/virtual/misc/uhid")), None);
        assert_eq!(
            hid_ids_in(Path::new("/sys/devices/pci0000:00/0000:00:14.0")),
            None
        );
    }

    #[test]
    fn nothing_found_without_sysfs() {
        let root = std::env::temp_dir().join(format!("tau-battery-{}-empty", std::process::id()));
        let (found, problems) = read_hidraw(&root, &Table::builtin());
        assert!(found.is_empty() && problems.is_empty());
    }
}
