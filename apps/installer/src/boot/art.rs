//! The boot menus' pictures, drawn from the theme's tones: the TauOS mark, and a soft glow
//! of the primary color on the page behind it.

use tau_theme::{Color, Tones};

/// Pixels as red, green, blue and alpha from 0 to 1, row after row.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pixels: Vec<[f32; 4]>,
}

impl Picture {
    /// A picture filled with one color, opaque, or see-through where `color` is `None`.
    pub fn new(width: u32, height: u32, color: Option<Color>) -> Picture {
        let fill = color.map_or([0.0; 4], |color| {
            let [r, g, b] = channels(color);
            [r, g, b, 1.0]
        });
        Picture {
            width,
            height,
            pixels: vec![fill; (width * height) as usize],
        }
    }

    /// `color` laid over the pixel at (x, y), `amount` of it from 0 to 1.
    fn paint(&mut self, x: u32, y: u32, color: [f32; 3], amount: f32) {
        let pixel = &mut self.pixels[(y * self.width + x) as usize];
        let under = pixel[3] * (1.0 - amount);
        let alpha = amount + under;
        if alpha > 0.0 {
            for channel in 0..3 {
                pixel[channel] = (color[channel] * amount + pixel[channel] * under) / alpha;
            }
        }
        pixel[3] = alpha;
    }

    /// The pixel at (x, y) as red, green, blue, alpha.
    #[cfg(test)]
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        self.pixels[(y * self.width + x) as usize].map(|value| (value * 255.0).round() as u8)
    }

    pub fn rgba(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|pixel| pixel.map(|value| (value * 255.0).round() as u8))
            .collect()
    }

    /// A glow of `color` around (x, y), `strength` of it at the middle and nothing at
    /// `radius` and beyond.
    pub fn glow(&mut self, x: f32, y: f32, radius: f32, color: Color, strength: f32) {
        let color = channels(color);
        for row in 0..self.height {
            for column in 0..self.width {
                let dx = column as f32 + 0.5 - x;
                let dy = row as f32 + 0.5 - y;
                let near = (1.0 - (dx * dx + dy * dy) / (radius * radius)).max(0.0);
                if near > 0.0 {
                    self.paint(column, row, color, strength * near * near * near);
                }
            }
        }
    }

    /// The TauOS mark, `size` pixels wide and tall with its top left corner at (x, y), in a
    /// gradient from `from` at the top left to `to` at the bottom right.
    pub fn mark(&mut self, x: f32, y: f32, size: f32, from: Color, to: Color) {
        // drawn in the units of brand/mark.svg, which is 512 wide
        let scale = size / 512.0;
        let (from, to) = (channels(from), channels(to));
        let mut stem = vec![(256.0, 192.0), (256.0, 296.0)];
        stem.extend((1..=12).map(|step| {
            curve(
                [(256.0, 296.0), (256.0, 326.0), (276.0, 342.0), (310.0, 338.0)],
                step as f32 / 12.0,
            )
        }));
        let left = x.floor().max(0.0) as u32;
        let top = y.floor().max(0.0) as u32;
        let right = ((x + size).ceil() as u32).min(self.width);
        let bottom = ((y + size).ceil() as u32).min(self.height);
        for row in top..bottom {
            for column in left..right {
                let point = ((column as f32 + 0.5 - x) / scale, (row as f32 + 0.5 - y) / scale);
                let frame = rounded_square(point, (256.0, 256.0), 192.0, 104.0).abs() - 15.0;
                let bar = segment(point, (172.0, 192.0), (340.0, 192.0)) - 19.0;
                let stroke = stem
                    .windows(2)
                    .map(|pair| segment(point, pair[0], pair[1]))
                    .fold(f32::MAX, f32::min)
                    - 19.0;
                let outside = frame.min(bar).min(stroke) * scale;
                // half a pixel of soft edge on either side of the line
                let amount = (0.5 - outside).clamp(0.0, 1.0);
                if amount > 0.0 {
                    let along = ((point.0 + point.1 - 128.0) / 768.0).clamp(0.0, 1.0);
                    let color = [0, 1, 2].map(|c| from[c] + (to[c] - from[c]) * along);
                    self.paint(column, row, color, amount);
                }
            }
        }
    }
}

fn channels(color: Color) -> [f32; 3] {
    [color.r, color.g, color.b].map(|value| f32::from(value) / 255.0)
}

/// How far `point` is from the line between `a` and `b`.
fn segment(point: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (along_x, along_y) = (b.0 - a.0, b.1 - a.1);
    let (to_x, to_y) = (point.0 - a.0, point.1 - a.1);
    let length = along_x * along_x + along_y * along_y;
    let t = if length == 0.0 {
        0.0
    } else {
        ((to_x * along_x + to_y * along_y) / length).clamp(0.0, 1.0)
    };
    let (dx, dy) = (to_x - along_x * t, to_y - along_y * t);
    (dx * dx + dy * dy).sqrt()
}

/// How far `point` is outside the edge of a square with rounded corners, negative inside.
fn rounded_square(point: (f32, f32), center: (f32, f32), half: f32, radius: f32) -> f32 {
    let qx = (point.0 - center.0).abs() - (half - radius);
    let qy = (point.1 - center.1).abs() - (half - radius);
    let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    out + qx.max(qy).min(0.0) - radius
}

/// The point at `t` on a cubic Bézier curve.
fn curve(points: [(f32, f32); 4], t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    points
        .iter()
        .zip(weights)
        .fold((0.0, 0.0), |(x, y), (point, weight)| {
            (x + point.0 * weight, y + point.1 * weight)
        })
}

/// The mark alone on nothing, `size` pixels square, for a menu to lay over its own
/// background.
pub fn mark(tones: &Tones, size: u32) -> Picture {
    let mut picture = Picture::new(size, size, None);
    picture.mark(0.0, 0.0, size as f32, tones.primary, tones.tertiary);
    picture
}

/// The page with a faint glow high in the middle, small: a menu stretches it to the
/// screen, and a glow has nothing in it that stretching spoils.
pub fn backdrop(tones: &Tones) -> Picture {
    let (width, height) = (480, 270);
    let mut picture = Picture::new(width, height, Some(tones.page));
    picture.glow(240.0, 82.0, 300.0, tones.primary, 0.10);
    picture
}

/// The mark in the middle of a glow that fades into the page at the picture's edges, so
/// that it sits on a screen filled with the page color without a seam.
pub fn emblem(tones: &Tones) -> Picture {
    let size = 360;
    let middle = size as f32 / 2.0;
    let mut picture = Picture::new(size, size, Some(tones.page));
    picture.glow(middle, middle, middle, tones.primary, 0.12);
    picture.mark(middle - 72.0, middle - 72.0, 144.0, tones.primary, tones.tertiary);
    picture
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nebula() -> Tones {
        tau_theme::Theme::custom(&tau_theme::Picks::default()).tones
    }

    fn rgb(color: Color) -> [u8; 3] {
        [color.r, color.g, color.b]
    }

    #[test]
    fn distances() {
        assert_eq!(segment((5.0, 3.0), (0.0, 0.0), (10.0, 0.0)), 3.0);
        assert_eq!(segment((-4.0, 3.0), (0.0, 0.0), (10.0, 0.0)), 5.0);
        assert_eq!(rounded_square((0.0, 0.0), (0.0, 0.0), 10.0, 2.0), -10.0);
        assert_eq!(rounded_square((12.0, 0.0), (0.0, 0.0), 10.0, 2.0), 2.0);
        assert_eq!(
            curve([(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)], 0.0),
            (0.0, 0.0)
        );
        assert_eq!(
            curve([(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)], 1.0),
            (1.0, 0.0)
        );
    }

    #[test]
    fn the_mark_has_its_frame_bar_and_stem_and_nothing_around_them() {
        let tones = nebula();
        let picture = mark(&tones, 512);
        // the frame's left side, the bar, the stem, the hook at the stem's foot
        for (x, y) in [(64, 256), (200, 192), (256, 250), (305, 338)] {
            assert_eq!(picture.at(x, y)[3], 255, "({x}, {y}) is drawn");
        }
        // inside the frame beside the stem, the corners, the middle of the top edge's gap
        for (x, y) in [(150, 300), (0, 0), (511, 511), (20, 256), (256, 120)] {
            assert_eq!(picture.at(x, y)[3], 0, "({x}, {y}) is empty");
        }
        // the edges are soft
        let small = mark(&tones, 112);
        assert!((0..112).any(|x| (1..255).contains(&small.at(x, 56)[3])));
        // primary at the top left, the tertiary tone at the bottom right
        let [r, g, b, _] = picture.at(70, 170);
        let [pr, pg, pb] = rgb(tones.primary);
        assert!(r.abs_diff(pr) < 12 && g.abs_diff(pg) < 12 && b.abs_diff(pb) < 12);
        let [r, g, b, _] = picture.at(440, 344);
        let [tr, tg, tb] = rgb(tones.tertiary);
        assert!(r.abs_diff(tr) < 12 && g.abs_diff(tg) < 12 && b.abs_diff(tb) < 12);
    }

    #[test]
    fn the_glow_fades_into_the_page() {
        let tones = nebula();
        let page = rgb(tones.page);
        let emblem = emblem(&tones);
        assert_eq!((emblem.width, emblem.height), (360, 360));
        for (x, y) in [(0, 0), (359, 0), (0, 180), (180, 359)] {
            assert_eq!(emblem.at(x, y), [page[0], page[1], page[2], 255]);
        }
        let lit = emblem.at(180, 100);
        assert!(lit[2] > page[2] + 8, "the glow is there: {lit:?}");
        assert!(emblem.rgba().chunks(4).all(|pixel| pixel[3] == 255));

        let backdrop = backdrop(&tones);
        assert_eq!(backdrop.rgba().len(), 480 * 270 * 4);
        assert_eq!(backdrop.at(0, 269), [page[0], page[1], page[2], 255]);
        assert!(backdrop.at(240, 82)[0] > page[0]);
    }
}
