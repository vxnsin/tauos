use serde::Deserialize;

// Only what the desktop uses, and every field optional on the wire: Hyprland adds and
// renames fields between versions, and a missing one should not take the whole list down.

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct WorkspaceRef {
    pub id: i64,
    pub name: String,
}

/// A window, from `j/clients`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Client {
    pub address: String,
    pub mapped: bool,
    pub hidden: bool,
    pub at: (i64, i64),
    pub size: (i64, i64),
    pub workspace: WorkspaceRef,
    pub floating: bool,
    pub pinned: bool,
    /// 0 is not fullscreen, 1 maximized, 2 fullscreen.
    pub fullscreen: i64,
    pub monitor: i64,
    pub class: String,
    pub title: String,
    pub pid: i64,
    /// 0 is the focused window, 1 the one before it, and so on.
    #[serde(rename = "focusHistoryID")]
    pub focus_history: i64,
}

/// A screen, from `j/monitors`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Monitor {
    pub id: i64,
    pub name: String,
    /// The mode in pixels; what windows see is this divided by `scale`.
    pub width: i64,
    pub height: i64,
    pub x: i64,
    pub y: i64,
    pub scale: f64,
    /// 1, 3, 5 and 7 are turned by a quarter.
    pub transform: i64,
    pub focused: bool,
    #[serde(rename = "activeWorkspace")]
    pub active_workspace: WorkspaceRef,
}

impl Default for Monitor {
    fn default() -> Monitor {
        Monitor {
            id: 0,
            name: String::new(),
            width: 0,
            height: 0,
            x: 0,
            y: 0,
            scale: 1.0,
            transform: 0,
            focused: false,
            active_workspace: WorkspaceRef::default(),
        }
    }
}

impl Monitor {
    /// Position and size in layout coordinates: scaled, and turned if the screen is.
    pub fn layout(&self) -> (f64, f64, f64, f64) {
        let scale = if self.scale > 0.0 { self.scale } else { 1.0 };
        let (mut w, mut h) = (self.width as f64 / scale, self.height as f64 / scale);
        if self.transform % 2 == 1 {
            std::mem::swap(&mut w, &mut h);
        }
        (self.x as f64, self.y as f64, w, h)
    }
}

/// A workspace, from `j/workspaces`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Workspace {
    pub id: i64,
    pub name: String,
    pub monitor: String,
    pub windows: i64,
    #[serde(rename = "hasfullscreen")]
    pub has_fullscreen: bool,
}

/// A key bind, from `j/binds`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Bind {
    pub modmask: u32,
    pub key: String,
    pub keycode: i64,
    pub description: String,
    pub dispatcher: String,
    pub arg: String,
    pub mouse: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_clients_and_ignores_what_it_does_not_know() {
        let json = r#"[{
            "address": "0x55d0c0", "mapped": true, "hidden": false,
            "at": [100, -50], "size": [1400, 900],
            "workspace": {"id": 1, "name": "1"},
            "floating": true, "pinned": false, "fullscreen": 0, "monitor": 0,
            "class": "zen", "title": "a, b", "pid": 4242, "focusHistoryID": 0,
            "somethingNew": {"nested": [1, 2, 3]}
        }, {"address": "0x1"}]"#;
        let clients: Vec<Client> = serde_json::from_str(json).unwrap();
        assert_eq!(clients[0].at, (100, -50));
        assert_eq!(clients[0].workspace.id, 1);
        assert_eq!(clients[0].title, "a, b");
        assert_eq!(
            clients[1],
            Client {
                address: "0x1".into(),
                ..Client::default()
            }
        );
    }

    #[test]
    fn a_monitors_layout_size_counts_scale_and_turn() {
        let json = r#"{"id":0,"name":"DP-1","width":3840,"height":2160,"x":1920,"y":0,"scale":1.5,
                       "transform":0,"focused":true,"activeWorkspace":{"id":3,"name":"3"}}"#;
        let mut monitor: Monitor = serde_json::from_str(json).unwrap();
        assert_eq!(monitor.layout(), (1920.0, 0.0, 2560.0, 1440.0));
        monitor.transform = 1;
        assert_eq!(monitor.layout(), (1920.0, 0.0, 1440.0, 2560.0));
        assert_eq!(serde_json::from_str::<Monitor>("{}").unwrap().scale, 1.0);
    }
}
