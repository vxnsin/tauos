use serde::{Deserialize, Serialize};

/// What the bar's minimap and the overview draw from: every screen and every window in
/// canvas coordinates, so each monitor's canvas lies where the monitor is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub monitors: Vec<SnapshotMonitor>,
    pub windows: Vec<SnapshotWindow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotMonitor {
    pub name: String,
    pub focused: bool,
    pub workspace: String,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub camera: (i64, i64),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotWindow {
    pub address: String,
    pub monitor: String,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub active: bool,
    pub class: String,
    pub title: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_as_json() {
        let snapshot = Snapshot {
            monitors: vec![SnapshotMonitor {
                name: "DP-1".into(),
                focused: true,
                workspace: "1".into(),
                x: 0,
                y: 0,
                w: 2560,
                h: 1440,
                camera: (-400, 120),
            }],
            windows: vec![SnapshotWindow {
                address: "0x55d0c0".into(),
                monitor: "DP-1".into(),
                x: -1200,
                y: 300,
                w: 1400,
                h: 900,
                active: false,
                class: "zen".into(),
                title: "a \"quoted\" title".into(),
            }],
        };
        let json = serde_json::to_string(&snapshot).unwrap();
        assert_eq!(serde_json::from_str::<Snapshot>(&json).unwrap(), snapshot);
    }
}
