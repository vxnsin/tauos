use serde::Deserialize;
use tau_ipc::Battery;

/// The devices that are asked directly, from `devices.toml`.
#[derive(Debug, Deserialize)]
pub struct Table {
    #[serde(rename = "device", default)]
    pub devices: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub vendor: u16,
    pub products: Vec<u16>,
    /// The USB interface that answers; the others ignore the request or break on it.
    pub interface: Option<u8>,
    pub request: Vec<u8>,
    /// The report size the device expects, the request padded with zeros to it.
    pub size: usize,
    /// What the answer starts with. Other reports on the same interface are skipped.
    #[serde(default)]
    pub reply: Vec<u8>,
    pub level: Level,
    pub offline: Option<Flag>,
    pub charging: Option<Flag>,
    /// A second battery charging in the base, empty at nothing and charged at `max`.
    pub spare: Option<Level>,
}

/// Where the level is: `byte` masked with `mask`, `min` empty and `max` full.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub byte: usize,
    #[serde(default)]
    pub min: u8,
    pub max: u8,
    #[serde(default = "every_bit")]
    pub mask: u8,
}

/// A byte of the answer that says yes or no: one of `is`, or any bit of `mask` set when
/// `is` is empty.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flag {
    pub byte: usize,
    #[serde(default)]
    pub is: Vec<u8>,
    #[serde(default = "every_bit")]
    pub mask: u8,
}

fn every_bit() -> u8 {
    0xff
}

impl Level {
    fn raw(&self, answer: &[u8]) -> Option<u8> {
        Some(answer.get(self.byte)? & self.mask)
    }

    fn percent(&self, raw: u8) -> u8 {
        let raw = raw.clamp(self.min, self.max.max(self.min));
        let span = u32::from(self.max.saturating_sub(self.min).max(1));
        (u32::from(raw - self.min) * 100 / span).min(100) as u8
    }
}

impl Flag {
    fn set(&self, answer: &[u8]) -> Option<bool> {
        let value = answer.get(self.byte)? & self.mask;
        Some(if self.is.is_empty() {
            value != 0
        } else {
            self.is.contains(&value)
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Reading {
    /// The receiver answered, the device itself is off or out of reach.
    Offline,
    /// The device's battery first, then a spare where it has one.
    Batteries(Vec<Battery>),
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

    /// Whether a report read from the device is the answer, not something it sent unasked.
    pub fn answers(&self, report: &[u8]) -> bool {
        report.starts_with(&self.reply)
    }

    /// What an answer says, or `None` when it is too short to say it.
    pub fn read(&self, answer: &[u8]) -> Option<Reading> {
        let spare = match &self.spare {
            Some(level) => {
                let raw = level.raw(answer)?;
                // nothing in the slot reads as empty; it charges until it is full
                (raw > 0).then(|| Battery {
                    label: Some("Spare".to_string()),
                    percent: level.percent(raw),
                    charging: raw < level.max,
                })
            }
            None => None,
        };
        if let Some(offline) = &self.offline
            && offline.set(answer)?
        {
            // the base still knows the spare while the headset is off
            return Some(match spare {
                Some(spare) => Reading::Batteries(vec![spare]),
                None => Reading::Offline,
            });
        }
        let charging = match &self.charging {
            Some(flag) => flag.set(answer)?,
            None => false,
        };
        let mut batteries = vec![Battery {
            label: spare.as_ref().map(|_| "Headset".to_string()),
            percent: self.level.percent(self.level.raw(answer)?),
            charging,
        }];
        batteries.extend(spare);
        Some(Reading::Batteries(batteries))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battery(percent: u8, charging: bool) -> Option<Reading> {
        Some(Reading::Batteries(vec![Battery {
            label: None,
            percent,
            charging,
        }]))
    }

    fn labelled(label: &str, percent: u8, charging: bool) -> Battery {
        Battery {
            label: Some(label.into()),
            percent,
            charging,
        }
    }

    #[test]
    fn the_nova_pro_base_reports_the_spare_in_its_slot() {
        let table = Table::builtin();
        let nova = table.find(0x1038, 0x12e0, Some(4)).unwrap();
        // what a real base station answered: headset at step 3, spare full, on battery
        let live = [
            0x06, 0xb0, 0x00, 0x00, 0x01, 0x00, 0x03, 0x08, 0x08, 0x01, 0x02, 0x0a, 0x05, 0x00, 0x08, 0x08,
        ];
        assert_eq!(
            nova.read(&live),
            Some(Reading::Batteries(vec![
                labelled("Headset", 37, false),
                labelled("Spare", 100, false),
            ]))
        );
        let charging_spare = at(128, &[(6, 8), (7, 4), (15, 0x02)]);
        assert_eq!(
            nova.read(&charging_spare),
            Some(Reading::Batteries(vec![
                labelled("Headset", 100, true),
                labelled("Spare", 50, true),
            ]))
        );
        // headset off, the spare still in the base
        assert_eq!(
            nova.read(&at(128, &[(7, 6), (15, 0x01)])),
            Some(Reading::Batteries(vec![labelled("Spare", 75, true)]))
        );
        // an empty slot is no spare
        assert_eq!(nova.read(&at(128, &[(6, 4), (15, 0x08)])), battery(50, false));

        let elite = table.find(0x1038, 0x2244, Some(3)).unwrap();
        assert_eq!(
            elite.read(&at(64, &[(0, 1), (1, 0xb0), (6, 81), (7, 100), (15, 0x08)])),
            Some(Reading::Batteries(vec![
                labelled("Headset", 81, false),
                labelled("Spare", 100, false),
            ]))
        );
    }

    fn at(len: usize, bytes: &[(usize, u8)]) -> Vec<u8> {
        let mut answer = vec![0; len];
        for &(index, value) in bytes {
            answer[index] = value;
        }
        answer
    }

    #[test]
    fn the_builtin_table_loads_and_finds_devices_on_their_interface() {
        let table = Table::builtin();
        assert!(table.find(0x1038, 0x12e0, Some(4)).is_some());
        assert!(table.find(0x1038, 0x12e5, Some(4)).is_some());
        assert!(table.find(0x1038, 0x12e0, Some(0)).is_none());
        assert!(table.find(0x1038, 0x12e0, None).is_none());
        assert!(table.find(0x046d, 0x12e0, Some(4)).is_none());
        // a product id is in one entry only
        let mut seen = std::collections::HashSet::new();
        for entry in &table.devices {
            for product in &entry.products {
                assert!(seen.insert((entry.vendor, *product)), "{product:#06x} twice");
            }
        }
        assert!(seen.len() > 40, "{}", seen.len());
    }

    #[test]
    fn the_request_is_padded_to_the_report_size() {
        let table = Table::builtin();
        let packet = table.find(0x1038, 0x12e0, Some(4)).unwrap().packet();
        assert_eq!(packet.len(), 31);
        assert_eq!(&packet[..3], &[0x06, 0xb0, 0x00]);
        let packet = table.find(0x1038, 0x1852, Some(3)).unwrap().packet();
        assert_eq!((packet.len(), &packet[..2]), (65, &[0x00, 0xd2][..]));
    }

    #[test]
    fn the_nova_pro_says_level_charging_or_offline() {
        let table = Table::builtin();
        let nova = table.find(0x1038, 0x12e0, Some(4)).unwrap();
        assert_eq!(nova.read(&at(128, &[(6, 6), (15, 0x08)])), battery(75, false));
        assert_eq!(nova.read(&at(128, &[(6, 8), (15, 0x02)])), battery(100, true));
        // more than full is full
        assert_eq!(nova.read(&at(128, &[(6, 200), (15, 0x08)])), battery(100, false));
        assert_eq!(nova.read(&at(128, &[(6, 6), (15, 0x01)])), Some(Reading::Offline));
        assert_eq!(nova.read(&[0; 10]), None);
    }

    #[test]
    fn the_rival_3_gen_2_answers_in_percent() {
        let table = Table::builtin();
        let rival = table.find(0x1038, 0x1872, Some(3)).unwrap();
        assert!(table.find(0x1038, 0x1872, Some(2)).is_none());
        let packet = rival.packet();
        assert_eq!((packet.len(), &packet[..3]), (65, &[0x00, 0xaa, 0x01][..]));
        // what the mouse answered on a real dongle
        assert_eq!(rival.read(&[0x49, 0x00, 0x00]), battery(73, false));
        assert_eq!(rival.read(&[0x64, 0x00, 0x01]), battery(100, true));
    }

    #[test]
    fn the_aerox_packs_charging_and_steps_into_one_byte() {
        let table = Table::builtin();
        let aerox = table.find(0x1038, 0x1852, Some(3)).unwrap();
        assert_eq!(aerox.read(&[0xd2, 21]), battery(100, false));
        assert_eq!(aerox.read(&[0xd2, 0x80 | 11]), battery(50, true));
        assert_eq!(aerox.read(&[0xd2, 1]), battery(0, false));
        assert_eq!(aerox.read(&[0xd2, 0xff]), Some(Reading::Offline));
        assert!(aerox.answers(&[0xd2, 5]) && !aerox.answers(&[0x40, 5]));
    }

    #[test]
    fn levels_in_a_range_and_separate_state_bytes() {
        let table = Table::builtin();
        let arctis_9 = table.find(0x1038, 0x12c2, Some(0)).unwrap();
        assert_eq!(arctis_9.read(&at(12, &[(3, 0x64)])), battery(0, false));
        assert_eq!(arctis_9.read(&at(12, &[(3, 0x9a), (4, 1)])), battery(100, true));
        assert_eq!(arctis_9.read(&at(12, &[(3, 0x10)])), battery(0, false));

        let nova_5 = table.find(0x1038, 0x2232, Some(3)).unwrap();
        assert_eq!(nova_5.read(&at(16, &[(0, 0xb0), (3, 64)])), battery(64, false));
        assert_eq!(
            nova_5.read(&at(16, &[(0, 0xb0), (3, 64), (4, 1)])),
            battery(64, true)
        );
        assert_eq!(nova_5.read(&at(16, &[(0, 0xb0), (1, 2)])), Some(Reading::Offline));

        let nova_7 = table.find(0x1038, 0x2202, Some(3)).unwrap();
        assert_eq!(nova_7.read(&at(8, &[(2, 3), (3, 0x02)])), battery(75, true));
        assert_eq!(nova_7.read(&at(8, &[(2, 3), (3, 0x00)])), Some(Reading::Offline));
    }

    #[test]
    fn the_8bitdo_is_not_asked_and_reads_from_its_input_report() {
        let table = Table::builtin();
        let pad = table.find(0x2dc8, 0x6012, Some(0)).unwrap();
        assert!(pad.packet().is_empty());
        assert_eq!(pad.read(&at(34, &[(0, 1), (14, 0x80 | 57)])), battery(57, true));
        assert_eq!(pad.read(&at(34, &[(0, 1), (14, 88)])), battery(88, false));
        assert!(!pad.answers(&at(34, &[(0, 3)])));
        // older firmware sends 12 bytes without the battery
        assert_eq!(pad.read(&at(12, &[(0, 1)])), None);
    }

    #[test]
    fn a_broken_table_says_why() {
        assert!(Table::parse("[[device]]\nname = \"x\"").is_err());
        assert!(Table::parse("").unwrap().devices.is_empty());
        let unknown = "[[device]]\nname = \"x\"\nvendor = 1\nproducts = [1]\nrequest = [1]\nsize = 1\nlevel = { byte = 0, max = 1 }\nstate = { byte = 1 }";
        assert!(Table::parse(unknown).is_err());
    }
}
