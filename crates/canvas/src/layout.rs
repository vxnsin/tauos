use crate::{Direction, Point, Rect};

/// Space kept between windows that are placed or tidied automatically.
pub const GAP: f64 = 24.0;

/// A window on the canvas: Hyprland's address and where it is on the screen right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub address: String,
    pub rect: Rect,
}

/// Where a new window of `size` goes in `view`, given the windows already there.
///
/// The middle of the screen if it is free, otherwise the nearest free spot in rings
/// around it, but only inside the view: the view never moves for a new window. With no
/// free spot it is stacked slightly offset in the middle. One bigger than the screen goes
/// to the top left corner.
pub fn place_new(view: Rect, size: (f64, f64), others: &[Rect]) -> Point {
    let (w, h) = size;
    if w >= view.w || h >= view.h {
        return Point::new(view.x, view.y);
    }
    let middle = Point::new(view.x + (view.w - w) / 2.0, view.y + (view.h - h) / 2.0);

    let mut candidates = vec![(0.0, middle)];
    for ring in 1..=4i32 {
        for i in -ring..=ring {
            for j in -ring..=ring {
                if i.abs().max(j.abs()) != ring {
                    continue;
                }
                // Screens are wide: right first, then left, then below and above
                let (fi, fj) = (f64::from(i), f64::from(j));
                let cost =
                    fi * fi + fj * fj * 1.6 + if i < 0 { 0.1 } else { 0.0 } + if j < 0 { 0.2 } else { 0.0 };
                candidates.push((
                    cost,
                    Point::new(middle.x + fi * (w + GAP), middle.y + fj * (h + GAP)),
                ));
            }
        }
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));

    let free = candidates.iter().map(|(_, spot)| *spot).find(|spot| {
        let rect = Rect::new(spot.x, spot.y, w, h);
        view.contains(&rect) && !others.iter().any(|other| rect.overlaps(other, GAP))
    });
    free.unwrap_or_else(|| {
        let step = 32.0 * (others.len() % 8) as f64;
        Point::new(
            (middle.x + step).min(view.x + view.w - w),
            (middle.y + step).min(view.y + view.h - h),
        )
    })
}

/// The middle of the view, or its top left corner for a window bigger than the screen.
pub fn into_view(view: Rect, size: (f64, f64)) -> Point {
    let (w, h) = size;
    if w >= view.w || h >= view.h {
        Point::new(view.x, view.y)
    } else {
        Point::new(view.x + (view.w - w) / 2.0, view.y + (view.h - h) / 2.0)
    }
}

/// Every window in a grid around the middle of the view, in reading order of where they
/// were. Returns the new top left corner of each.
pub fn tidy(view: Rect, windows: &[Window]) -> Vec<(String, Point)> {
    if windows.is_empty() {
        return Vec::new();
    }
    let mut list: Vec<&Window> = windows.iter().collect();
    list.sort_by(|a, b| (a.rect.y + a.rect.x * 0.001).total_cmp(&(b.rect.y + b.rect.x * 0.001)));

    let cols = (list.len() as f64).sqrt().ceil() as usize;
    let rows = list.len().div_ceil(cols);
    let cell_w = list.iter().map(|w| w.rect.w).fold(0.0, f64::max) + GAP;
    let cell_h = list.iter().map(|w| w.rect.h).fold(0.0, f64::max) + GAP;
    let left = view.x + view.w / 2.0 - cols as f64 * cell_w / 2.0;
    let top = view.y + view.h / 2.0 - rows as f64 * cell_h / 2.0;

    list.iter()
        .enumerate()
        .map(|(i, window)| {
            let (col, row) = ((i % cols) as f64, (i / cols) as f64);
            let x = left + col * cell_w + (cell_w - window.rect.w) / 2.0;
            let y = top + row * cell_h + (cell_h - window.rect.h) / 2.0;
            (window.address.clone(), Point::new(x, y))
        })
        .collect()
}

/// The nearest window from `from` in that direction. One straight ahead beats a closer
/// one off to the side.
pub fn nearest(from: Point, windows: &[Window], direction: Direction) -> Option<&Window> {
    let d = direction.unit();
    windows
        .iter()
        .filter_map(|window| {
            let c = window.rect.center();
            let (dx, dy) = (c.x - from.x, c.y - from.y);
            let along = dx * d.x + dy * d.y;
            let across = (dx * d.y).abs() + (dy * d.x).abs();
            (along > 1.0).then_some((along + 2.0 * across, window))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, window)| window)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Rect = Rect::new(0.0, 0.0, 1920.0, 1080.0);
    const SIZE: (f64, f64) = (600.0, 400.0);

    fn window(address: &str, x: f64, y: f64, w: f64, h: f64) -> Window {
        Window {
            address: address.to_string(),
            rect: Rect::new(x, y, w, h),
        }
    }

    #[test]
    fn the_first_window_goes_to_the_middle() {
        assert_eq!(place_new(VIEW, SIZE, &[]), Point::new(660.0, 340.0));
    }

    #[test]
    fn the_second_goes_to_the_right_then_left() {
        let first = Rect::new(660.0, 340.0, 600.0, 400.0);
        let second = place_new(VIEW, SIZE, &[first]);
        assert_eq!(second, Point::new(660.0 + 624.0, 340.0));
        let third = place_new(VIEW, SIZE, &[first, first.at(second)]);
        assert_eq!(third, Point::new(660.0 - 624.0, 340.0));
    }

    #[test]
    fn a_new_window_never_lands_outside_the_view_or_on_another() {
        let mut others: Vec<Rect> = Vec::new();
        let size = (500.0, 300.0);
        for _ in 0..6 {
            let spot = place_new(VIEW, size, &others);
            let rect = Rect::new(spot.x, spot.y, size.0, size.1);
            assert!(VIEW.contains(&rect), "{rect:?}");
            assert!(!others.iter().any(|o| rect.overlaps(o, GAP)), "{rect:?}");
            others.push(rect);
        }
    }

    #[test]
    fn a_crowded_view_stacks_in_the_middle() {
        let others = vec![VIEW; 3];
        let spot = place_new(VIEW, SIZE, &others);
        assert_eq!(spot, Point::new(660.0 + 96.0, 340.0 + 96.0));
    }

    #[test]
    fn one_bigger_than_the_screen_goes_to_the_corner() {
        let view = Rect::new(1920.0, 0.0, 1280.0, 720.0);
        assert_eq!(place_new(view, (1280.0, 500.0), &[]), Point::new(1920.0, 0.0));
        assert_eq!(into_view(view, (2000.0, 500.0)), Point::new(1920.0, 0.0));
        assert_eq!(into_view(view, (1000.0, 500.0)), Point::new(2060.0, 110.0));
    }

    #[test]
    fn tidy_makes_a_centered_grid_in_reading_order() {
        let windows = [
            window("d", 5000.0, 900.0, 400.0, 300.0),
            window("a", -300.0, -200.0, 400.0, 300.0),
            window("c", 0.0, 800.0, 200.0, 100.0),
            window("b", 900.0, -200.0, 400.0, 300.0),
        ];
        let placed = tidy(VIEW, &windows);
        let order: Vec<&str> = placed.iter().map(|(address, _)| address.as_str()).collect();
        assert_eq!(order, ["a", "b", "c", "d"]);
        // two columns of 424, two rows of 324, centered on 960, 540
        assert_eq!(
            placed[0].1,
            Point::new(960.0 - 424.0 + 12.0, 540.0 - 324.0 + 12.0)
        );
        assert_eq!(placed[1].1, Point::new(960.0 + 12.0, 540.0 - 324.0 + 12.0));
        // the small one sits in the middle of its cell
        assert_eq!(placed[2].1, Point::new(960.0 - 424.0 + 112.0, 540.0 + 112.0));
        assert!(tidy(VIEW, &[]).is_empty());
    }

    #[test]
    fn nearest_prefers_straight_ahead() {
        let windows = [
            window("far-right", 2000.0, 490.0, 100.0, 100.0),
            window("near-but-high", 1200.0, -400.0, 100.0, 100.0),
            window("left", 0.0, 490.0, 100.0, 100.0),
        ];
        let from = Point::new(960.0, 540.0);
        assert_eq!(
            nearest(from, &windows, Direction::Right).unwrap().address,
            "far-right"
        );
        assert_eq!(nearest(from, &windows, Direction::Left).unwrap().address, "left");
        assert_eq!(
            nearest(from, &windows, Direction::Up).unwrap().address,
            "near-but-high"
        );
        assert!(nearest(from, &windows, Direction::Down).is_none());
    }
}
