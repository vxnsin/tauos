/// A point or a step, in layout pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    /// Whole pixels, the way Hyprland takes positions.
    pub fn floor(self) -> (i32, i32) {
        (self.x.floor() as i32, self.y.floor() as i32)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn center(&self) -> Point {
        Point::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn at(&self, p: Point) -> Rect {
        Rect::new(p.x, p.y, self.w, self.h)
    }

    /// Whether the two come closer than `gap` to each other.
    pub fn overlaps(&self, other: &Rect, gap: f64) -> bool {
        self.x < other.x + other.w + gap
            && other.x < self.x + self.w + gap
            && self.y < other.y + other.h + gap
            && other.y < self.y + self.h + gap
    }

    /// Whether all of `inner` lies inside.
    pub fn contains(&self, inner: &Rect) -> bool {
        inner.x >= self.x
            && inner.y >= self.y
            && inner.x + inner.w <= self.x + self.w
            && inner.y + inner.h <= self.y + self.h
    }

    pub fn contains_point(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.x + self.w && p.y >= self.y && p.y < self.y + self.h
    }

    /// Squared distance from `p` to the nearest point of the rectangle, 0 inside it.
    pub fn distance_sq(&self, p: Point) -> f64 {
        let dx = (self.x - p.x).max(0.0).max(p.x - (self.x + self.w));
        let dy = (self.y - p.y).max(0.0).max(p.y - (self.y + self.h));
        dx * dx + dy * dy
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    pub fn unit(self) -> Point {
        match self {
            Direction::Left => Point::new(-1.0, 0.0),
            Direction::Right => Point::new(1.0, 0.0),
            Direction::Up => Point::new(0.0, -1.0),
            Direction::Down => Point::new(0.0, 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlap_counts_the_gap() {
        let a = Rect::new(0.0, 0.0, 100.0, 100.0);
        let near = Rect::new(110.0, 0.0, 100.0, 100.0);
        assert!(a.overlaps(&near, 24.0));
        assert!(!a.overlaps(&near, 5.0));
        assert!(!a.overlaps(&Rect::new(124.0, 0.0, 10.0, 10.0), 24.0));
    }

    #[test]
    fn contains_needs_every_edge_inside() {
        let view = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        assert!(view.contains(&Rect::new(0.0, 0.0, 1920.0, 1080.0)));
        assert!(!view.contains(&Rect::new(1900.0, 10.0, 100.0, 100.0)));
        assert!(!view.contains(&Rect::new(-1.0, 10.0, 100.0, 100.0)));
    }

    #[test]
    fn distance_is_zero_inside() {
        let r = Rect::new(10.0, 10.0, 10.0, 10.0);
        assert_eq!(r.distance_sq(Point::new(15.0, 15.0)), 0.0);
        assert_eq!(r.distance_sq(Point::new(0.0, 15.0)), 100.0);
        assert_eq!(r.distance_sq(Point::new(23.0, 24.0)), 9.0 + 16.0);
    }

    #[test]
    fn floor_goes_down_for_negatives_too() {
        assert_eq!(Point::new(1.9, -1.1).floor(), (1, -2));
    }
}
