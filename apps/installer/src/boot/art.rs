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
        let mut stem = vec![(239.0, 85.0), (239.0, 341.0)];
        stem.extend((1..=12).map(|step| {
            quad(
                [(239.0, 341.0), (239.0, 410.0), (324.0, 397.0)],
                step as f32 / 12.0,
            )
        }));
        let left = x.floor().max(0.0) as u32;
        let top = y.floor().max(0.0) as u32;
        let right = ((x + size).ceil() as u32).min(self.width);
        let bottom = ((y + size).ceil() as u32).min(self.height);
        let gradient = |point: (f32, f32)| {
            let along = ((point.0 + point.1 - 170.0) / 684.0).clamp(0.0, 1.0);
            [0, 1, 2].map(|c| from[c] + (to[c] - from[c]) * along)
        };
        // half a pixel of soft edge on either side of a line
        let cover = |outside: f32| (0.5 - outside * scale).clamp(0.0, 1.0);
        // the orbit's back half under the t, the t, then the front half and the planet over it
        for layer in 0..3 {
            for row in top..bottom {
                for column in left..right {
                    let point = ((column as f32 + 0.5 - x) / scale, (row as f32 + 0.5 - y) / scale);
                    let (orbit, behind) = orbit(point);
                    let amount = match layer {
                        0 | 2 if behind == (layer == 0) => cover(orbit - 11.0) * 0.6,
                        1 => {
                            let bar = segment(point, (145.0, 188.0), (341.0, 188.0));
                            let stroke = stem
                                .windows(2)
                                .map(|pair| segment(point, pair[0], pair[1]))
                                .fold(bar, f32::min);
                            cover(stroke - 32.0)
                        }
                        _ => 0.0,
                    };
                    if amount > 0.0 {
                        self.paint(column, row, gradient(point), amount);
                    }
                    if layer == 2 {
                        let planet = cover(distance(point, (432.0, 175.0)) - 30.0);
                        if planet > 0.0 {
                            self.paint(column, row, to, planet);
                        }
                    }
                }
            }
        }
    }
}

/// How far `point` is from the mark's orbit, a tilted ellipse, and whether it lies on the
/// half that runs behind the t.
fn orbit(point: (f32, f32)) -> (f32, bool) {
    let (rx, ry) = (213.0_f32, 72.5_f32);
    let (sin, cos) = 22.0_f32.to_radians().sin_cos();
    let (dx, dy) = (point.0 - 256.0, point.1 - 273.0);
    // into the ellipse's own frame, where it lies flat
    let (lx, ly) = (dx * cos - dy * sin, dx * sin + dy * cos);
    let f = (lx / rx).powi(2) + (ly / ry).powi(2) - 1.0;
    let slope = ((2.0 * lx / (rx * rx)).powi(2) + (2.0 * ly / (ry * ry)).powi(2)).sqrt();
    let near = if slope > 0.0 { f.abs() / slope } else { f32::MAX };
    (near, ly < 0.0)
}

fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// The point at `t` on a quadratic Bézier curve.
fn quad(points: [(f32, f32); 3], t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let weights = [u * u, 2.0 * u * t, t * t];
    points
        .iter()
        .zip(weights)
        .fold((0.0, 0.0), |(x, y), (point, weight)| {
            (x + point.0 * weight, y + point.1 * weight)
        })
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
        assert_eq!(distance((0.0, 0.0), (3.0, 4.0)), 5.0);
        assert_eq!(quad([(0.0, 0.0), (0.0, 1.0), (1.0, 1.0)], 0.0), (0.0, 0.0));
        assert_eq!(quad([(0.0, 0.0), (0.0, 1.0), (1.0, 1.0)], 1.0), (1.0, 1.0));
        // the planet sits on the orbit, on its back half; its lowest point is in front
        let (near, behind) = orbit((432.0, 175.0));
        assert!(near < 1.0 && behind, "{near}");
        let (near, behind) = orbit((283.2, 340.2));
        assert!(near < 1.0 && !behind, "{near}");
        assert!(orbit((256.0, 273.0)).0 > 60.0, "the middle is far from it");
    }

    #[test]
    fn the_mark_has_its_t_orbit_and_planet_and_nothing_around_them() {
        let tones = nebula();
        let picture = mark(&tones, 512);
        // the bar, the stem, the stem's foot, the planet
        for (x, y) in [(200, 188), (239, 250), (310, 399), (432, 175)] {
            assert_eq!(picture.at(x, y)[3], 255, "({x}, {y}) is drawn");
        }
        // the orbit, see-through
        assert!(picture.at(58, 353)[3] > 100);
        // inside the orbit beside the stem, the corners, above the t
        for (x, y) in [(150, 300), (0, 0), (511, 511), (256, 40)] {
            assert_eq!(picture.at(x, y)[3], 0, "({x}, {y}) is empty");
        }
        // the edges are soft
        let small = mark(&tones, 112);
        assert!((0..112).any(|x| (1..255).contains(&small.at(x, 41)[3])));
        // the planet in the tertiary tone, the bar's left end nearer the primary
        let [r, g, b, _] = picture.at(432, 175);
        let [tr, tg, tb] = rgb(tones.tertiary);
        assert!(r.abs_diff(tr) < 4 && g.abs_diff(tg) < 4 && b.abs_diff(tb) < 4);
        let [r, _, _, _] = picture.at(150, 188);
        let [pr, ..] = rgb(tones.primary);
        assert!(r.abs_diff(pr) < r.abs_diff(tr) + 1);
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
