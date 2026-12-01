use std::collections::HashMap;

use zbus::blocking::Connection;
use zbus::blocking::fdo::ObjectManagerProxy;
use zbus::zvariant::OwnedValue;

use tau_ipc::Kind;

use crate::Bluetooth;

/// The connected Bluetooth devices that tell BlueZ their battery: headphones, and mice and
/// keyboards over Bluetooth Low Energy.
pub fn read() -> Result<Vec<Bluetooth>, String> {
    let connection = Connection::system().map_err(|err| err.to_string())?;
    let manager = ObjectManagerProxy::builder(&connection)
        .destination("org.bluez")
        .and_then(|builder| builder.path("/"))
        .and_then(|builder| builder.build())
        .map_err(|err| err.to_string())?;
    let objects = manager.get_managed_objects().map_err(|err| err.to_string())?;
    Ok(objects
        .values()
        .filter_map(|interfaces| {
            let find = |name: &str| {
                interfaces
                    .iter()
                    .find(|(interface, _)| interface.as_str() == name)
                    .map(|(_, properties)| properties)
            };
            let (device, battery) = (find("org.bluez.Device1")?, find("org.bluez.Battery1")?);
            if !get::<bool>(device, "Connected").unwrap_or(false) {
                return None;
            }
            let address = get::<String>(device, "Address")?;
            let name = get::<String>(device, "Alias")
                .or_else(|| get(device, "Name"))
                .unwrap_or_else(|| address.clone());
            Some(Bluetooth {
                kind: get::<String>(device, "Icon")
                    .and_then(|icon| kind_of_icon(&icon))
                    .unwrap_or_else(|| Kind::guess(&name)),
                name,
                address,
                percent: get::<u8>(battery, "Percentage")?.min(100),
            })
        })
        .collect())
}

/// The kind from the freedesktop icon name BlueZ gives a device.
pub fn kind_of_icon(icon: &str) -> Option<Kind> {
    Some(match icon {
        "audio-headset" | "audio-headphones" => Kind::Headset,
        "input-mouse" => Kind::Mouse,
        "input-keyboard" => Kind::Keyboard,
        "input-gaming" => Kind::Controller,
        _ => return None,
    })
}

fn get<T: TryFrom<OwnedValue>>(properties: &HashMap<String, OwnedValue>, key: &str) -> Option<T> {
    let value = properties.get(key)?.try_clone().ok()?;
    T::try_from(value).ok()
}
