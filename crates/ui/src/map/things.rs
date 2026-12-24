//! How the pen draws each thing. Lengths are in pixels, light comes from the upper left.

use std::f32::consts::{PI, TAU};

use bevy::math::{Vec2, vec2};

use super::sheet::{Sheet, ink};
use super::style::{Paint, Sketch, Style};
use super::survey::{Kind, Thing};

impl Thing {
    /// `fine` is the size of what would be too small to see on a map of a large land, from 0 to 1.
    pub fn draw(&self, sheet: &mut Sheet, style: &Style, fine: f32) {
        let mut pen = Pen {
            sheet,
            style,
            at: self.at,
        };
        match self.kind {
            Kind::Tree(radius) => pen.tree(radius, self.whim),
            Kind::Peak(width) => pen.peak(width, self.whim),
            Kind::Wave => pen.wave(self.whim),
            Kind::Grass => pen.grass(self.whim),
            Kind::Platform(radius) => pen.platform(radius, self.whim),
            Kind::Way(to) => pen.way(to - self.at, self.whim, fine),
            Kind::Ladder => pen.ladder(fine),
            Kind::Sketch(sketch) => pen.sketch(sketch),
            Kind::Compass(part) => pen.compass(part),
        }
    }
}

/// Draws around one point.
struct Pen<'a> {
    sheet: &'a mut Sheet,
    style: &'a Style,
    at: Vec2,
}

pub fn mix(a: Paint, b: Paint, share: f32) -> Paint {
    let part = |a: f32, b: f32| a + (b - a) * share;
    (part(a.0, b.0), part(a.1, b.1), part(a.2, b.2))
}

impl Pen<'_> {
    fn line(&mut self, points: &[(f32, f32)], width: f32, alpha: f32) {
        self.stroke(points, width, self.style.ink, alpha);
    }

    fn stroke(&mut self, points: &[(f32, f32)], width: f32, color: Paint, alpha: f32) {
        let mut corners = [Vec2::ZERO; 12];
        for (corner, (x, y)) in corners.iter_mut().zip(points) {
            *corner = self.at + vec2(*x, *y);
        }
        self.sheet.stroke(&corners[..points.len().min(12)], width, color, alpha);
    }

    fn area(&mut self, points: &[(f32, f32)], color: Paint, alpha: f32) {
        let mut corners = [Vec2::ZERO; 12];
        for (corner, (x, y)) in corners.iter_mut().zip(points) {
            *corner = self.at + vec2(*x, *y);
        }
        self.sheet.area(&corners[..points.len().min(12)], color, alpha);
    }

    /// Filled and with an outline of ink.
    fn shape(&mut self, points: &[(f32, f32)], color: Paint) {
        self.area(points, color, 1.0);
        for index in 0..points.len() {
            self.line(&[points[index], points[(index + 1) % points.len()]], 1.3, 0.9);
        }
    }

    /// A crown of a few round puffs, dark at the lower right.
    fn crown(&mut self, middle: Vec2, radius: f32, whim: f32) {
        let puffs: [(Vec2, f32); 5] = std::array::from_fn(|index| {
            let angle = TAU * (index as f32 / 5.0 + whim);
            let size = 0.52 + 0.1 * (angle * 2.0 + 9.0 * whim).sin();
            (
                middle + vec2(angle.cos(), 0.82 * angle.sin()) * (0.52 * radius),
                size * radius,
            )
        });
        let (light, dark) = self.style.leaves;
        let pen = self.style.ink;
        // Every fourth tree is a little more yellow.
        let light = if whim > 0.75 {
            mix(light, self.style.wood, 0.35)
        } else {
            light
        };
        let reach = Vec2::splat(radius * 1.25 + 2.0);
        self.sheet.paint([middle - reach, middle + reach], puffs.len(), |at| {
            // The nearest puff, and how far this point lies on its shady side.
            let (mut edge, mut shade) = (f32::MAX, 0.0);
            for (center, size) in &puffs {
                let distance = at.distance(*center) - size;
                if distance < edge {
                    edge = distance;
                    shade = (at - *center).dot(vec2(0.62, 0.78)) / size;
                }
            }
            let whole = (at - middle).dot(vec2(0.62, 0.78)) / radius;
            let tone = (0.42 + 0.32 * shade + 0.4 * whole).clamp(0.0, 1.0);
            let line = ink((edge + 0.4).abs() - 0.55);
            (mix(mix(light, dark, tone), pen, 0.85 * line), ink(edge - 0.3))
        });
    }

    fn tree(&mut self, radius: f32, whim: f32) {
        let foot = self.at;
        let shade = vec2(1.0, 0.36) * radius;
        let middle = foot + vec2(0.45 * radius, 0.05 * radius);
        self.sheet
            .lay([middle - shade, middle + shade], 1, self.style.ink, |at| {
                0.26 * (1.0 - ((at - middle) / shade).length_squared()).clamp(0.0, 1.0)
            });
        self.line(&[(0.0, 0.0), (0.0, -0.6 * radius)], 0.24 * radius, 0.95);
        self.crown(foot - vec2(0.0, 1.0 * radius), radius, whim);
    }

    fn peak(&mut self, width: f32, whim: f32) {
        let (half, high) = (0.5 * width, width * (0.7 + 0.25 * whim));
        let aside = (whim - 0.5) * 0.3 * width;
        let top = (aside, -high);
        let left = [
            (-half, 0.0),
            (-0.62 * half + 0.2 * aside, -0.42 * high),
            (-0.26 * half + 0.6 * aside, -0.68 * high),
            top,
        ];
        let right = [
            top,
            (0.22 * half + 0.6 * aside, -0.7 * high),
            (0.52 * half + 0.2 * aside, -0.34 * high),
            (half, 0.0),
        ];
        // Down its middle runs the ridge between light and shade.
        let ridge = [
            top,
            (aside + 0.1 * half, -0.66 * high),
            (aside - 0.08 * half, -0.36 * high),
            (aside + 0.16 * half, 0.0),
        ];
        let (light, dark) = (self.style.mountains, self.style.slopes);
        let whole = [left[0], left[1], left[2], top, right[1], right[2], right[3]];
        self.area(&whole, light, 1.0);
        let shady = [top, right[1], right[2], right[3], ridge[3], ridge[2], ridge[1]];
        self.area(&shady, dark, 0.75);
        for share in [0.3f32, 0.52, 0.74] {
            let from = (aside + share * 0.8 * (half - aside), -high * (1.0 - share) * 0.92);
            let to = (from.0 - 0.1 * half, from.1 * 0.35);
            self.line(&[from, to], 1.0, 0.45);
        }
        self.line(&left, 1.5, 0.9);
        self.line(&right, 1.7, 0.95);
        self.line(&ridge[..3], 1.0, 0.5);
    }

    fn wave(&mut self, whim: f32) {
        let size = 4.2 + 1.5 * whim;
        let points: [(f32, f32); 9] = std::array::from_fn(|index| {
            let share = index as f32 / 8.0;
            let angle = 2.0 * PI * share;
            ((2.0 * share - 1.0) * size, -1.5 * angle.sin().abs())
        });
        self.line(&points, 1.1, 0.5);
    }

    fn platform(&mut self, radius: f32, whim: f32) {
        self.sheet
            .disc(self.at + vec2(1.4, 1.8), radius + 0.6, self.style.ink, 0.3);
        self.sheet.disc(self.at, radius + 1.1, self.style.ink, 0.95);
        self.sheet.disc(self.at, radius, self.style.wood, 1.0);
        if radius > 5.0 {
            // Boards
            let turn = PI * whim;
            let (along, across) = (vec2(turn.cos(), turn.sin()), vec2(-turn.sin(), turn.cos()));
            for share in [-0.45f32, 0.0, 0.45] {
                let half = radius * (1.0 - share * share).sqrt() - 0.8;
                let [from, to] = [-half, half].map(|end| along * end + across * share * radius);
                self.line(&[from.into(), to.into()], 0.9, 0.5);
            }
        }
    }

    fn grass(&mut self, whim: f32) {
        let size = 3.4 + 2.4 * whim;
        let lean = whim - 0.5;
        let green = mix(self.style.leaves.1, self.style.ink, 0.35);
        for (x, y) in [(-0.7, -0.75), (0.1 + lean, -1.1), (0.8, -0.65)] {
            self.stroke(&[(0.25 * x * size, 0.0), (x * size, y * size)], 1.0, green, 0.6);
        }
    }

    /// A rope that hangs through a little, in dashes over a pale trail.
    fn way(&mut self, to: Vec2, whim: f32, fine: f32) {
        let length = to.length();
        let sag = vec2(0.0, 0.07 + 0.05 * whim) * length;
        let place = |share: f32| -> (f32, f32) { (to * share + sag * 4.0 * share * (1.0 - share)).into() };
        let trail: [(f32, f32); 5] = std::array::from_fn(|index| place(0.25 * index as f32));
        self.stroke(&trail, 8.0 * fine, self.style.paper, 0.5);
        let count = (length / (8.0 * fine)).round().max(1.0);
        for index in 0..count as usize {
            let from = (index as f32 + 0.18) / count;
            let ends = [from, from + 0.32 / count, from + 0.64 / count].map(place);
            self.stroke(&ends, 2.2 * fine, self.style.vines, 1.0);
        }
    }

    fn ladder(&mut self, fine: f32) {
        let at = |x: f32, y: f32| (x * fine, y * fine);
        self.area(
            &[at(-4.5, -8.0), at(4.5, -8.0), at(4.5, 8.0), at(-4.5, 8.0)],
            self.style.paper,
            0.6,
        );
        for side in [-2.6, 2.6] {
            self.line(&[at(side, -7.0), at(side, 7.0)], 1.4 * fine, 0.95);
        }
        for rung in [-4.5, -1.5, 1.5, 4.5] {
            self.line(&[at(-2.6, rung), at(2.6, rung)], 1.2 * fine, 0.9);
        }
    }

    fn sketch(&mut self, sketch: Sketch) {
        match sketch {
            Sketch::Huts => {
                for (x, y, size) in [(-17.0, -3.0, 0.85), (15.0, -6.0, 0.8), (-1.0, 9.0, 1.1)] {
                    self.hut(vec2(x, y), size);
                }
            }
            Sketch::Reeds => {
                for (x, y, high) in [
                    (-21.0, 2.0, 21.0),
                    (-15.0, 6.0, 28.0),
                    (-9.0, 4.0, 19.0),
                    (10.0, 8.0, 24.0),
                    (16.0, 4.0, 31.0),
                    (22.0, 7.0, 20.0),
                ] {
                    let lean = x * 0.12;
                    self.line(
                        &[(x, y), (x + 0.4 * lean, y - 0.6 * high), (x + lean, y - high)],
                        1.4,
                        0.95,
                    );
                    self.line(&[(x, y), (x - 4.5, y - 0.45 * high)], 1.1, 0.8);
                    let head = [(x + 0.85 * lean, y - 0.8 * high), (x + 1.05 * lean, y - high - 3.0)];
                    self.stroke(&head, 4.4, self.style.ink, 1.0);
                    self.stroke(&head, 2.2, self.style.slopes, 1.0);
                }
            }
            Sketch::Gear => self.gear(),
            Sketch::Web => self.web(),
            Sketch::Giant => self.giant(),
        }
    }

    fn hut(&mut self, foot: Vec2, size: f32) {
        let before = self.at;
        self.at += foot;
        let at = |x: f32, y: f32| (x * size, y * size);
        for x in [-6.0, 6.0] {
            self.line(&[at(x, 0.0), at(x, 6.0)], 1.6, 0.95);
        }
        self.shape(
            &[at(-8.0, 0.0), at(8.0, 0.0), at(7.0, -9.0), at(-7.0, -9.0)],
            self.style.wood,
        );
        self.area(
            &[at(-2.4, 0.0), at(2.4, 0.0), at(2.4, -6.0), at(-2.4, -6.0)],
            self.style.ink,
            0.9,
        );
        self.shape(&[at(-11.0, -8.0), at(11.0, -8.0), at(1.0, -20.0)], self.style.slopes);
        for share in [-0.4, 0.1, 0.6] {
            self.line(&[at(1.0 + 3.0 * share, -17.0), at(1.0 + 12.0 * share, -9.0)], 0.9, 0.55);
        }
        self.at = before;
    }

    fn gear(&mut self) {
        let (middle, radius) = (self.at - vec2(0.0, 4.0), 17.0);
        let (iron, pen) = (mix(self.style.slopes, self.style.paper, 0.25), self.style.ink);
        let reach = Vec2::splat(radius + 7.0);
        // Teeth, spokes, ring and hub
        self.sheet.paint([middle - reach, middle + reach], 4, |at| {
            let way = at - middle;
            let far = way.length();
            let tooth = (9.0 * way.y.atan2(way.x)).cos();
            let edge = (far - radius - 4.5 * (2.2 * tooth).clamp(0.0, 1.0)).max(6.0 - far);
            let spokes = (3.0 * way.y.atan2(way.x)).cos();
            let holes = (far - 12.0).max(8.5 - far).max(5.0 * (spokes - 0.45));
            let edge = edge.max(-holes);
            let tone = (0.5 + way.dot(vec2(0.62, 0.78)) / (2.4 * radius)).clamp(0.0, 1.0);
            let line = ink((edge + 0.6).abs() - 0.7);
            (mix(mix(iron, pen, 0.35 * tone), pen, line), ink(edge - 0.3))
        });
    }

    fn web(&mut self) {
        // The mouth of the den, and the web across it.
        let (dark, stone) = (mix(self.style.ink, self.style.slopes, 0.15), self.style.mountains);
        let arch = |size: f32| -> [(f32, f32); 11] {
            std::array::from_fn(|index| {
                let angle = PI * (index as f32 / 10.0);
                (-angle.cos() * size, 12.0 - angle.sin() * size * 1.12)
            })
        };
        self.shape(&arch(25.0), stone);
        self.area(&arch(18.5), dark, 1.0);
        let thread = mix(self.style.paper, (255.0, 255.0, 255.0), 0.4);
        let middle = vec2(2.0, 1.0);
        let end = |index: usize| {
            let angle = PI * (index as f32 / 6.0);
            vec2(-angle.cos() * 18.5, 12.0 - angle.sin() * 20.5)
        };
        for index in 0..7 {
            self.stroke(&[middle.into(), end(index).into()], 0.9, thread, 0.85);
        }
        for share in [0.35, 0.62, 0.88] {
            for index in 0..6 {
                let [from, to] = [index, index + 1].map(|end_of| middle.lerp(end(end_of), share));
                let sag = (0.5 * (from + to)).lerp(middle, 0.12);
                self.stroke(&[from.into(), sag.into(), to.into()], 0.8, thread, 0.75);
            }
        }
    }

    fn giant(&mut self) {
        let trunk = [
            (-15.0, 17.0),
            (-6.0, 6.0),
            (-4.5, -14.0),
            (4.5, -14.0),
            (6.0, 6.0),
            (16.0, 16.0),
            (5.0, 13.0),
            (0.0, 19.0),
            (-5.0, 13.0),
        ];
        self.shape(&trunk, self.style.slopes);
        for x in [-1.8, 1.6] {
            self.line(&[(x, 10.0), (x * 0.8, -10.0)], 0.9, 0.5);
        }
        for (x, y, size, whim) in [
            (-17.0, -14.0, 13.0, 0.13),
            (18.0, -13.0, 12.5, 0.42),
            (-8.0, -26.0, 13.5, 0.61),
            (10.0, -25.0, 13.0, 0.3),
            (0.0, -15.0, 12.0, 0.05),
        ] {
            self.crown(self.at + vec2(x, y), size, whim);
        }
    }

    /// One part after the other: a ring, a star with eight points, and an N at its upper end.
    fn compass(&mut self, part: usize) {
        const POINTS: usize = 8;
        let (light, dark) = (self.style.paper, self.style.ink);
        let middle = self.at + vec2(0.0, 6.0);
        self.at = middle;
        match part {
            0 => {
                let reach = Vec2::splat(48.0);
                self.sheet.paint([middle - reach, middle + reach], 1, |at| {
                    let far = at.distance(middle);
                    let ring = 0.85 * ink((far - 30.0).abs().min((far - 33.5).abs()) - 0.6);
                    if ring > 0.0 {
                        (dark, ring)
                    } else {
                        (light, 0.55 * ink(far - 47.0))
                    }
                });
            }
            1..=POINTS => {
                // The four short ones lie under the others.
                let (first, long, waist) = if part <= 4 {
                    (0.125, 25.0, 7.0)
                } else {
                    (0.0, 41.0, 8.5)
                };
                let way = |turn: f32| vec2((TAU * turn).sin(), -(TAU * turn).cos());
                let turn = first + 0.25 * ((part - 1) % 4) as f32;
                let tip = way(turn) * long;
                for (side, color) in [(-0.125, light), (0.125, dark)] {
                    let hip = way(turn + side) * waist;
                    self.shape(&[(0.0, 0.0), tip.into(), hip.into()], color);
                }
            }
            _ => {
                let red = (150.0, 44.0, 32.0);
                self.area(&[(0.0, -41.0), (-6.0, -6.0), (0.0, 0.0), (6.0, -6.0)], red, 0.55);
                // Nord
                for piece in [
                    [(-5.0, -45.0), (-5.0, -58.0)],
                    [(-5.0, -58.0), (5.0, -45.0)],
                    [(5.0, -45.0), (5.0, -58.0)],
                ] {
                    self.line(&piece, 2.4, 1.0);
                }
            }
        }
    }
}
