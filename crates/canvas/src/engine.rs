use std::path::PathBuf;

use tau_ipc::CanvasCall;

use crate::{
    Cameras, Point, Rect, Snapshot, SnapshotMonitor, SnapshotWindow, Window, into_view, place_new, tidy,
};

/// A monitor and the workspace it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub name: String,
    pub workspace: String,
    /// Where the monitor is, in layout pixels.
    pub view: Rect,
    pub focused: bool,
}

/// A window that is on a canvas: floating, mapped, not pinned.
#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub address: String,
    pub workspace: String,
    /// Where it is on the screen right now.
    pub rect: Rect,
    pub class: String,
    pub title: String,
    pub pid: i64,
}

/// What the canvas needs from the compositor. Hyprland in real life, a list in the tests.
pub trait Desk {
    fn screens(&mut self) -> Result<Vec<Screen>, String>;
    fn windows(&mut self) -> Result<Vec<Win>, String>;
    /// The address of the focused window.
    fn active(&mut self) -> Result<Option<String>, String>;
    /// Moves every canvas window of a workspace by the same step, in one go.
    fn shift_all(&mut self, workspace: &str, dx: i64, dy: i64) -> Result<(), String>;
    /// Puts a window's top left corner at a place on the screen.
    fn place(&mut self, address: &str, x: i64, y: i64) -> Result<(), String>;
    fn focus(&mut self, address: &str) -> Result<(), String>;
}

/// The canvas itself: it knows where every view is and turns calls into moves.
pub struct Engine<D: Desk> {
    pub desk: D,
    cameras: Cameras,
    /// Where the cameras are kept across restarts.
    state: Option<PathBuf>,
}

impl<D: Desk> Engine<D> {
    pub fn new(desk: D, state: Option<PathBuf>) -> Engine<D> {
        let cameras = state
            .as_deref()
            .and_then(|path| Cameras::load(path).ok())
            .unwrap_or_default();
        Engine { desk, cameras, state }
    }

    pub fn camera(&self, workspace: &str) -> (i64, i64) {
        self.cameras.get(workspace)
    }

    fn screen(&mut self, monitor: Option<&str>) -> Result<Screen, String> {
        let screens = self.desk.screens()?;
        let found = match monitor {
            Some(name) => screens.iter().find(|screen| screen.name == name),
            None => screens.iter().find(|screen| screen.focused).or(screens.first()),
        };
        found.cloned().ok_or_else(|| match monitor {
            Some(name) => format!("no monitor {name}"),
            None => "no monitor".to_string(),
        })
    }

    fn pan(&mut self, workspace: &str, by: Point) -> Result<(), String> {
        if let Some((dx, dy)) = self.cameras.pan(workspace, by) {
            self.desk.shift_all(workspace, dx, dy)?;
            if let Some(path) = &self.state {
                self.cameras
                    .save(path)
                    .map_err(|err| format!("{}: {err}", path.display()))?;
            }
        }
        Ok(())
    }

    fn window(&mut self, address: &str) -> Result<(Win, Screen), String> {
        let window = self
            .desk
            .windows()?
            .into_iter()
            .find(|window| window.address == address);
        let window = window.ok_or_else(|| format!("no window {address} on a canvas"))?;
        let screen = self
            .desk
            .screens()?
            .into_iter()
            .find(|screen| screen.workspace == window.workspace);
        let screen = screen.ok_or_else(|| format!("window {address} is on a workspace no monitor shows"))?;
        Ok((window, screen))
    }

    /// Carries out a call from the shell or the command line.
    pub fn call(&mut self, call: CanvasCall) -> Result<(), String> {
        match call {
            CanvasCall::Pan { dx, dy, monitor } => {
                let screen = self.screen(monitor.as_deref())?;
                self.pan(&screen.workspace, Point::new(dx, dy))
            }
            CanvasCall::LookAt { x, y, monitor } => {
                let screen = self.screen(monitor.as_deref())?;
                let step = self
                    .cameras
                    .step_to(&screen.workspace, screen.view, Point::new(x, y));
                self.pan(&screen.workspace, step)
            }
            CanvasCall::Home => {
                let screen = self.screen(None)?;
                let step = self.cameras.step_home(&screen.workspace);
                self.pan(&screen.workspace, step)
            }
            CanvasCall::Select { address } => {
                let (window, screen) = self.window(&address)?;
                self.desk.focus(&address)?;
                // the window's middle to the screen's middle
                let (from, to) = (window.rect.center(), screen.view.center());
                self.pan(&screen.workspace, Point::new(from.x - to.x, from.y - to.y))
            }
            CanvasCall::Summon { address } => {
                let screen = self.screen(None)?;
                let window = self
                    .desk
                    .windows()?
                    .into_iter()
                    .find(|window| window.address == address);
                let window = window.ok_or_else(|| format!("no window {address} on a canvas"))?;
                if window.workspace != screen.workspace {
                    return Err("bringing a window over from another monitor is not built yet".to_string());
                }
                if !screen.view.contains(&window.rect) {
                    let (x, y) = into_view(screen.view, (window.rect.w, window.rect.h)).floor();
                    self.desk.place(&address, x.into(), y.into())?;
                }
                self.desk.focus(&address)
            }
            CanvasCall::MoveTo { address, x, y, .. } => {
                let (window, _) = self.window(&address)?;
                let (cx, cy) = self.cameras.get(&window.workspace);
                self.desk
                    .place(&address, x.floor() as i64 - cx, y.floor() as i64 - cy)
            }
            CanvasCall::Tidy => {
                let screen = self.screen(None)?;
                let windows: Vec<Window> = self
                    .desk
                    .windows()?
                    .into_iter()
                    .filter(|window| window.workspace == screen.workspace)
                    .map(|window| Window {
                        address: window.address,
                        rect: window.rect,
                    })
                    .collect();
                for (address, spot) in tidy(screen.view, &windows) {
                    let (x, y) = spot.floor();
                    self.desk.place(&address, x.into(), y.into())?;
                }
                Ok(())
            }
            CanvasCall::ResizeTo { .. } | CanvasCall::Fullscreen { .. } | CanvasCall::Close { .. } => {
                Err("not built yet".to_string())
            }
        }
    }

    /// A window opened: it gets a free spot in view. A second window of a program that has
    /// one open already is a dialog and stays where its program put it.
    pub fn window_opened(&mut self, address: &str) -> Result<(), String> {
        let windows = self.desk.windows()?;
        let Some(new) = windows.iter().find(|window| window.address == address) else {
            // not floating, or gone again already
            return Ok(());
        };
        if windows
            .iter()
            .any(|other| other.address != new.address && other.pid == new.pid)
        {
            return Ok(());
        }
        let Some(screen) = self
            .desk
            .screens()?
            .into_iter()
            .find(|screen| screen.workspace == new.workspace)
        else {
            return Ok(());
        };
        let others: Vec<Rect> = windows
            .iter()
            .filter(|other| other.address != new.address && other.workspace == new.workspace)
            .map(|other| other.rect)
            .collect();
        let (x, y) = place_new(screen.view, (new.rect.w, new.rect.h), &others).floor();
        self.desk.place(address, x.into(), y.into())
    }

    /// Every screen and window in canvas coordinates, for the minimap and the overview.
    pub fn snapshot(&mut self) -> Result<Snapshot, String> {
        let screens = self.desk.screens()?;
        let windows = self.desk.windows()?;
        let active = self.desk.active()?;
        let monitors = screens
            .iter()
            .map(|screen| SnapshotMonitor {
                name: screen.name.clone(),
                focused: screen.focused,
                workspace: screen.workspace.clone(),
                x: screen.view.x.floor() as i64,
                y: screen.view.y.floor() as i64,
                w: screen.view.w.floor() as i64,
                h: screen.view.h.floor() as i64,
                camera: self.cameras.get(&screen.workspace),
            })
            .collect();
        let windows = windows
            .into_iter()
            .filter_map(|window| {
                let screen = screens
                    .iter()
                    .find(|screen| screen.workspace == window.workspace)?;
                let at = self
                    .cameras
                    .to_canvas(&window.workspace, Point::new(window.rect.x, window.rect.y));
                Some(SnapshotWindow {
                    active: active.as_deref() == Some(window.address.as_str()),
                    address: window.address,
                    monitor: screen.name.clone(),
                    x: at.x.floor() as i64,
                    y: at.y.floor() as i64,
                    w: window.rect.w.floor() as i64,
                    h: window.rect.h.floor() as i64,
                    class: window.class,
                    title: window.title,
                })
            })
            .collect();
        Ok(Snapshot { monitors, windows })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A desk that does what Hyprland would: it really moves its windows
    #[derive(Default)]
    struct Fake {
        screens: Vec<Screen>,
        windows: Vec<Win>,
        active: Option<String>,
        shifts: usize,
    }

    impl Desk for Fake {
        fn screens(&mut self) -> Result<Vec<Screen>, String> {
            Ok(self.screens.clone())
        }
        fn windows(&mut self) -> Result<Vec<Win>, String> {
            Ok(self.windows.clone())
        }
        fn active(&mut self) -> Result<Option<String>, String> {
            Ok(self.active.clone())
        }
        fn shift_all(&mut self, workspace: &str, dx: i64, dy: i64) -> Result<(), String> {
            self.shifts += 1;
            for window in self
                .windows
                .iter_mut()
                .filter(|window| window.workspace == workspace)
            {
                window.rect.x += dx as f64;
                window.rect.y += dy as f64;
            }
            Ok(())
        }
        fn place(&mut self, address: &str, x: i64, y: i64) -> Result<(), String> {
            let window = self
                .windows
                .iter_mut()
                .find(|window| window.address == address)
                .ok_or("gone")?;
            (window.rect.x, window.rect.y) = (x as f64, y as f64);
            Ok(())
        }
        fn focus(&mut self, address: &str) -> Result<(), String> {
            self.active = Some(address.to_string());
            Ok(())
        }
    }

    fn win(address: &str, workspace: &str, x: f64, y: f64, pid: i64) -> Win {
        Win {
            address: address.into(),
            workspace: workspace.into(),
            rect: Rect::new(x, y, 800.0, 600.0),
            class: "app".into(),
            title: address.into(),
            pid,
        }
    }

    fn engine() -> Engine<Fake> {
        let desk = Fake {
            screens: vec![
                Screen {
                    name: "DP-1".into(),
                    workspace: "1".into(),
                    view: Rect::new(0.0, 0.0, 1920.0, 1080.0),
                    focused: true,
                },
                Screen {
                    name: "DP-2".into(),
                    workspace: "2".into(),
                    view: Rect::new(1920.0, 0.0, 1920.0, 1080.0),
                    focused: false,
                },
            ],
            windows: vec![
                win("a", "1", 100.0, 100.0, 1),
                win("b", "1", 5000.0, 3000.0, 2),
                win("c", "2", 2000.0, 100.0, 3),
            ],
            ..Fake::default()
        };
        Engine::new(desk, None)
    }

    fn at(engine: &Engine<Fake>, address: &str) -> (f64, f64) {
        let window = engine
            .desk
            .windows
            .iter()
            .find(|window| window.address == address)
            .unwrap();
        (window.rect.x, window.rect.y)
    }

    #[test]
    fn panning_moves_only_that_workspace_and_home_undoes_it() {
        let mut engine = engine();
        engine
            .call(CanvasCall::Pan {
                dx: 960.0,
                dy: -40.0,
                monitor: None,
            })
            .unwrap();
        assert_eq!(at(&engine, "a"), (-860.0, 140.0));
        assert_eq!(at(&engine, "c"), (2000.0, 100.0));
        assert_eq!(engine.camera("1"), (960, -40));

        engine
            .call(CanvasCall::Pan {
                dx: 10.0,
                dy: 0.0,
                monitor: Some("DP-2".into()),
            })
            .unwrap();
        assert_eq!(at(&engine, "c"), (1990.0, 100.0));

        engine.call(CanvasCall::Home).unwrap();
        assert_eq!(at(&engine, "a"), (100.0, 100.0));
        assert_eq!(engine.camera("1"), (0, 0));
        // a step that rounds to nothing does not bother the compositor
        let before = engine.desk.shifts;
        engine
            .call(CanvasCall::Pan {
                dx: 0.2,
                dy: 0.0,
                monitor: None,
            })
            .unwrap();
        assert_eq!(engine.desk.shifts, before);
        assert!(
            engine
                .call(CanvasCall::Pan {
                    dx: 1.0,
                    dy: 0.0,
                    monitor: Some("HDMI-9".into())
                })
                .is_err()
        );
    }

    #[test]
    fn selecting_a_far_window_brings_it_to_the_middle() {
        let mut engine = engine();
        engine.call(CanvasCall::Select { address: "b".into() }).unwrap();
        // 800x600 centered on a 1920x1080 screen
        assert_eq!(at(&engine, "b"), (560.0, 240.0));
        assert_eq!(engine.desk.active.as_deref(), Some("b"));
        // its place on the canvas did not change, the view did
        let snapshot = engine.snapshot().unwrap();
        let b = snapshot
            .windows
            .iter()
            .find(|window| window.address == "b")
            .unwrap();
        assert_eq!((b.x, b.y, b.active), (5000, 3000, true));
        assert_eq!(snapshot.monitors[0].camera, (4440, 2760));
        assert!(
            engine
                .call(CanvasCall::Select {
                    address: "zzz".into()
                })
                .is_err()
        );
    }

    #[test]
    fn looking_at_a_point_puts_it_mid_screen() {
        let mut engine = engine();
        engine
            .call(CanvasCall::LookAt {
                x: 5400.0,
                y: 3300.0,
                monitor: None,
            })
            .unwrap();
        // b's middle is that point
        assert_eq!(at(&engine, "b"), (560.0, 240.0));
    }

    #[test]
    fn move_to_takes_canvas_coordinates() {
        let mut engine = engine();
        engine
            .call(CanvasCall::Pan {
                dx: 1000.0,
                dy: 0.0,
                monitor: None,
            })
            .unwrap();
        engine
            .call(CanvasCall::MoveTo {
                address: "a".into(),
                x: 1500.0,
                y: 200.0,
                monitor: None,
                drop: true,
            })
            .unwrap();
        assert_eq!(at(&engine, "a"), (500.0, 200.0));
        let snapshot = engine.snapshot().unwrap();
        assert_eq!(snapshot.windows[0].x, 1500);
    }

    #[test]
    fn a_new_window_gets_a_free_spot_and_a_dialog_is_left_alone() {
        let mut engine = engine();
        // two windows of 500x300 fit next to each other on the screen
        let small = |address: &str, x: f64, y: f64, pid: i64| Win {
            rect: Rect::new(x, y, 500.0, 300.0),
            ..win(address, "1", x, y, pid)
        };
        engine.desk.windows = vec![small("a", 710.0, 390.0, 1), small("new", 0.0, 0.0, 7)];
        engine.window_opened("new").unwrap();
        // the middle is taken by a: the spot to its right
        assert_eq!(at(&engine, "new"), (710.0 + 524.0, 390.0));

        // with no room left in view it is stacked a little off the middle
        engine.desk.windows = vec![win("a", "1", 560.0, 240.0, 1), win("big", "1", 0.0, 0.0, 8)];
        engine.window_opened("big").unwrap();
        assert_eq!(at(&engine, "big"), (592.0, 272.0));

        engine.desk.windows.push(win("dialog", "1", 33.0, 44.0, 8));
        engine.window_opened("dialog").unwrap();
        assert_eq!(at(&engine, "dialog"), (33.0, 44.0));
        // a window that is not on a canvas (tiled, or gone) is nothing to do
        engine.window_opened("ghost").unwrap();
    }

    #[test]
    fn summon_and_tidy() {
        let mut engine = engine();
        engine.call(CanvasCall::Summon { address: "b".into() }).unwrap();
        assert_eq!(at(&engine, "b"), (560.0, 240.0));
        assert_eq!(engine.camera("1"), (0, 0));
        // one that is in view already only takes focus
        engine.call(CanvasCall::Summon { address: "a".into() }).unwrap();
        assert_eq!(at(&engine, "a"), (100.0, 100.0));
        assert_eq!(engine.desk.active.as_deref(), Some("a"));

        engine.call(CanvasCall::Tidy).unwrap();
        // two windows of 800x600 side by side around the middle, a first
        assert_eq!(at(&engine, "a"), (960.0 - 824.0 + 12.0, 540.0 - 312.0 + 12.0));
        assert_eq!(at(&engine, "b"), (960.0 + 12.0, 540.0 - 312.0 + 12.0));
        assert_eq!(at(&engine, "c"), (2000.0, 100.0));
    }

    #[test]
    fn cameras_survive_a_restart() {
        let path = std::env::temp_dir().join(format!("tau-canvas-engine-{}/canvas", std::process::id()));
        let mut engine = Engine::new(
            Fake {
                screens: engine().desk.screens,
                ..Fake::default()
            },
            Some(path.clone()),
        );
        engine
            .call(CanvasCall::Pan {
                dx: -300.0,
                dy: 50.0,
                monitor: None,
            })
            .unwrap();
        let again = Engine::new(Fake::default(), Some(path.clone()));
        assert_eq!(again.camera("1"), (-300, 50));
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
