use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use crate::{Point, Rect};

/// Where each workspace's view is on its canvas, in whole pixels. A workspace that was
/// never moved is at 0, 0.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cameras(BTreeMap<String, (i64, i64)>);

impl Cameras {
    pub fn get(&self, workspace: &str) -> (i64, i64) {
        self.0.get(workspace).copied().unwrap_or((0, 0))
    }

    /// Moves the camera of `workspace` and returns the whole-pixel step every window of it
    /// has to move by, which is the same step the other way. `None` when it rounds to nothing.
    pub fn pan(&mut self, workspace: &str, by: Point) -> Option<(i64, i64)> {
        let (dx, dy) = ((by.x + 0.5).floor() as i64, (by.y + 0.5).floor() as i64);
        if dx == 0 && dy == 0 {
            return None;
        }
        let camera = self.0.entry(workspace.to_string()).or_insert((0, 0));
        *camera = (camera.0 + dx, camera.1 + dy);
        Some((-dx, -dy))
    }

    /// The step that puts canvas point `target` in the middle of `view`.
    pub fn step_to(&self, workspace: &str, view: Rect, target: Point) -> Point {
        let (cx, cy) = self.get(workspace);
        let middle = view.center();
        Point::new(
            target.x - (middle.x + cx as f64),
            target.y - (middle.y + cy as f64),
        )
    }

    /// The step back to where the canvas started.
    pub fn step_home(&self, workspace: &str) -> Point {
        let (cx, cy) = self.get(workspace);
        Point::new(-(cx as f64), -(cy as f64))
    }

    /// A screen position on that workspace as a point on its canvas.
    pub fn to_canvas(&self, workspace: &str, on_screen: Point) -> Point {
        let (cx, cy) = self.get(workspace);
        Point::new(on_screen.x + cx as f64, on_screen.y + cy as f64)
    }

    pub fn forget(&mut self, workspace: &str) {
        self.0.remove(workspace);
    }

    /// One `workspace x y` line per camera; lines that are anything else are skipped.
    pub fn parse(text: &str) -> Cameras {
        let cameras = text
            .lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let (id, x, y) = (parts.next()?, parts.next()?, parts.next()?);
                parts.next().is_none().then_some(())?;
                Some((id.to_string(), (x.parse().ok()?, y.parse().ok()?)))
            })
            .collect();
        Cameras(cameras)
    }

    pub fn to_text(&self) -> String {
        self.0
            .iter()
            .map(|(id, (x, y))| format!("{id} {x} {y}\n"))
            .collect()
    }

    /// The saved cameras, or none when the file is not there yet.
    pub fn load(path: &Path) -> io::Result<Cameras> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(Cameras::parse(&text)),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Cameras::default()),
            Err(err) => Err(err),
        }
    }

    /// Written to a file next to it first and renamed, so a crash never leaves half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.to_text())?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panning_moves_the_windows_the_other_way() {
        let mut cameras = Cameras::default();
        assert_eq!(cameras.pan("1", Point::new(960.0, 0.0)), Some((-960, 0)));
        assert_eq!(cameras.pan("1", Point::new(-10.4, 20.5)), Some((10, -21)));
        assert_eq!(cameras.get("1"), (950, 21));
        assert_eq!(cameras.get("2"), (0, 0));
        assert_eq!(cameras.pan("1", Point::new(0.4, -0.4)), None);
    }

    #[test]
    fn steps_to_a_point_and_home() {
        let mut cameras = Cameras::default();
        let view = Rect::new(1920.0, 0.0, 1920.0, 1080.0);
        cameras.pan("3", Point::new(500.0, 100.0));

        let step = cameras.step_to("3", view, Point::new(5000.0, 2000.0));
        cameras.pan("3", step);
        // the middle of the screen now shows that canvas point
        assert_eq!(cameras.to_canvas("3", view.center()), Point::new(5000.0, 2000.0));

        let home = cameras.step_home("3");
        cameras.pan("3", home);
        assert_eq!(cameras.get("3"), (0, 0));
    }

    #[test]
    fn the_state_file_round_trips() {
        let mut cameras = Cameras::default();
        cameras.pan("1", Point::new(-300.0, 40.0));
        cameras.pan("gaming", Point::new(7.0, 0.0));
        let text = cameras.to_text();
        assert_eq!(text, "1 -300 40\ngaming 7 0\n");
        assert_eq!(Cameras::parse(&text), cameras);
        assert_eq!(
            Cameras::parse("garbage\n1 2\n1 2 3 4\n5 x 0\n2 10 -10\n").to_text(),
            "2 10 -10\n"
        );
    }

    #[test]
    fn saves_and_loads() {
        let dir = std::env::temp_dir().join(format!("tau-canvas-test-{}", std::process::id()));
        let path = dir.join("state/canvas");
        assert_eq!(Cameras::load(&path).unwrap(), Cameras::default());
        let mut cameras = Cameras::default();
        cameras.pan("1", Point::new(12.0, -34.0));
        cameras.save(&path).unwrap();
        assert_eq!(Cameras::load(&path).unwrap(), cameras);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
