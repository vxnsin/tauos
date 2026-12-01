use serde::Deserialize;
use tau_ipc::Battery;

/// The devices that are asked directly, from `devices.toml`.
#[derive(Debug, Deserialize)]
pub struct Table {
    #[serde(rename = "device", default)]
    pub devices: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
pub struct Entry {
    pub name: String,
    pub vendor: u16,
    pub products: Vec<u16>,
    /// The USB interface that answers; the others ignore the request or break on it.
    pub interface: Option<u8>,
    pub request: Vec<u8>,
    /// The report size the device expects, the request padded with zeros to it.
    pub size: usize,
    pub level: Level,
    pub state: Option<State>,
}

#[derive(Debug, Deserialize)]
pub struct Level {
    pub byte: usize,
    pub max: u8,
}

#[derive(Debug, Deserialize)]
pub struct State {
    pub byte: usize,
    #[serde(default)]
    pub offline: Vec<u8>,
    #[serde(default)]
    pub charging: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Reading {
    /// The receiver answered, the device itself is off or out of reach.
    Offline,
    Battery(Battery),
}

impl Table {
    pub fn builtin() -> Table {
        Table::parse(include_str!("../devices.toml")).expect("devices.toml is valid")
    }

    pub fn parse(text: &str) -> Result<Table, String> {
        toml::from_str(text).map_err(|err| err.to_string())
    }

    pub fn find(&self, vendor: u16, product: u16, interface: Option<u8>) -> Option<&Entry> {
        self.devices.iter().find(|entry| {
            entry.vendor == vendor
                && entry.products.contains(&product)
                && (entry.interface.is_none() || entry.interface == interface)
        })
    }
}

impl Entry {
    pub fn packet(&self) -> Vec<u8> {
        let mut packet = self.request.clone();
        packet.resize(self.size.max(packet.len()), 0);
        packet
    }

    /// What an answer says, or `None` when it is too short to say it.
    pub fn read(&self, answer: &[u8]) -> Option<Reading> {
        let level = *answer.get(self.level.byte)?;
        let mut charging = false;
        if let Some(state) = &self.state {
            let state_byte = *answer.get(state.byte)?;
            if state.offline.contains(&state_byte) {
                return Some(Reading::Offline);
            }
            charging = state.charging.contains(&state_byte);
        }
        let max = u32::from(self.level.max.max(1));
        let percent = u32::from(level.min(self.level.max)) * 100 / max;
        Some(Reading::Battery(Battery {
            label: None,
            percent: percent as u8,
            charging,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nova_pro_answer(level: u8, state: u8) -> Vec<u8> {
        let mut answer = vec![0; 128];
        answer[6] = level;
        answer[15] = state;
        answer
    }

    #[test]
    fn the_builtin_table_loads_and_finds_the_nova_pro_on_its_interface() {
        let table = Table::builtin();
        assert!(table.find(0x1038, 0x12e0, Some(4)).is_some());
        assert!(table.find(0x1038, 0x12e5, Some(4)).is_some());
        assert!(table.find(0x1038, 0x12e0, Some(0)).is_none());
        assert!(table.find(0x1038, 0x12e0, None).is_none());
        assert!(table.find(0x046d, 0x12e0, Some(4)).is_none());
    }

    #[test]
    fn the_request_is_padded_to_the_report_size() {
        let table = Table::builtin();
        let packet = table.find(0x1038, 0x12e0, Some(4)).unwrap().packet();
        assert_eq!(packet.len(), 31);
        assert_eq!(&packet[..3], &[0x06, 0xb0, 0x00]);
    }

    #[test]
    fn answers_become_levels_charging_or_offline() {
        let table = Table::builtin();
        let nova = table.find(0x1038, 0x12e0, Some(4)).unwrap();
        let battery = |percent, charging| {
            Some(Reading::Battery(Battery {
                label: None,
                percent,
                charging,
            }))
        };
        assert_eq!(nova.read(&nova_pro_answer(6, 0x08)), battery(75, false));
        assert_eq!(nova.read(&nova_pro_answer(8, 0x02)), battery(100, true));
        // more than full is full
        assert_eq!(nova.read(&nova_pro_answer(200, 0x08)), battery(100, false));
        assert_eq!(nova.read(&nova_pro_answer(6, 0x01)), Some(Reading::Offline));
        assert_eq!(nova.read(&[0; 10]), None);
    }

    #[test]
    fn the_rival_3_gen_2_answers_in_percent() {
        let table = Table::builtin();
        let rival = table.find(0x1038, 0x1872, Some(3)).unwrap();
        assert!(table.find(0x1038, 0x1872, Some(2)).is_none());
        let packet = rival.packet();
        assert_eq!((packet.len(), &packet[..3]), (65, &[0x00, 0xaa, 0x01][..]));
        let battery = |percent, charging| {
            Some(Reading::Battery(Battery {
                label: None,
                percent,
                charging,
            }))
        };
        // what the mouse answered on a real dongle
        assert_eq!(rival.read(&[0x49, 0x00, 0x00]), battery(73, false));
        assert_eq!(rival.read(&[0x64, 0x00, 0x01]), battery(100, true));
    }

    #[test]
    fn a_broken_table_says_why() {
        assert!(Table::parse("[[device]]\nname = \"x\"").is_err());
        assert!(Table::parse("").unwrap().devices.is_empty());
    }
}
