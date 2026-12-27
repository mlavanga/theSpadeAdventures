//! Things that stand or lie around: how large they are and what of them is solid. `props.rs` draws them.

use std::f32::consts::PI;

use glam::{Vec2, Vec3, vec2};
use ts_collision::Capsule;
use ts_core::Rng;
use ts_worldgen::{Kind, Size};

use crate::geometry::Ring;

/// How high the lower side of the tracks of an engine is above its middle.
pub(crate) const TRACK: f32 = 0.045;

/// Points from one end of a rib or a tusk to the other.
pub(crate) const BENDS: usize = 7;

/// Ribs on each side of a chest.
const PAIRS: usize = 6;

/// A bent bone: where its middle is and how thick it is there, relative to the thing.
pub(crate) type Bend = (Vec3, f32);

#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub kind: Kind,
    /// Its middle on the ground.
    pub at: Vec3,
    /// Direction in which it points. What is long follows the slope of the ground.
    pub ahead: Vec3,
    /// Upwards for whoever stands on it. At a right angle to `ahead`, except for round things, whose top is wherever it is.
    pub up: Vec3,
    /// Radius of what is round, or half of its height.
    pub size: f32,
    pub length: f32,
    /// For whatever else is random about it.
    pub seed: u64,
}

impl Thing {
    /// Draws the size of a new thing.
    pub fn new(kind: Kind, Size { size, length }: Size, rng: &mut Rng) -> Self {
        Self {
            kind,
            at: Vec3::ZERO,
            ahead: rng.heading(),
            up: Vec3::Y,
            size: rng.range(size.0, size.1),
            length: rng.range(length.0, length.1),
            seed: rng.bits(),
        }
    }

    /// Radius of the circle on the ground that it needs for itself.
    pub fn footprint(&self) -> f32 {
        match self.kind {
            Kind::Log | Kind::Pile | Kind::Pipe | Kind::Engine | Kind::Ribs => 0.5 * self.length + 0.5,
            Kind::Skull => 1.6 * self.size,
            Kind::Bone => 0.5 * self.length,
            Kind::Stump => 1.4 * self.size,
            Kind::Web => 0.3,
            Kind::Mushroom | Kind::Glowcap => 0.4,
            Kind::TreeFern => 0.25,
            Kind::Shrub => 0.4 * self.size,
            _ => self.size,
        }
    }

    /// Distance between a place and the wood or stone of it, seen from above. Negative inside.
    pub fn away(&self, from: Vec2) -> f32 {
        let (half, wide) = match self.kind {
            Kind::Log | Kind::Pipe => (0.5 * self.length, self.size),
            Kind::Pile => (0.5 * self.length, 3.0 * self.size),
            Kind::Engine => (0.5 * self.length, 1.8),
            Kind::Gear | Kind::Blade => (0.6 * self.size, 0.5),
            Kind::Ribs => (0.5 * self.length, 0.45 * self.size),
            Kind::Bone => (0.5 * self.length, 2.0 * self.size),
            _ => (0.0, self.footprint()),
        };
        let offset = from - self.place();
        let ahead = vec2(self.ahead.x, self.ahead.z).normalize_or(Vec2::X);
        let along = offset.dot(ahead).clamp(-half, half);
        (offset - ahead * along).length() - wide
    }

    /// Whether somebody has to walk around it.
    pub fn is_solid(&self) -> bool {
        !matches!(
            self.kind,
            Kind::Web | Kind::Mushroom | Kind::Glowcap | Kind::Shrub | Kind::Snag | Kind::Bone | Kind::WaterLily
        )
    }

    /// To the right of `ahead`.
    pub fn aside(&self) -> Vec3 {
        self.ahead.cross(self.up)
    }

    pub fn place(&self) -> Vec2 {
        vec2(self.at.x, self.at.z)
    }

    /// Middle, normal and upward direction of a wheel that leans on the ground, half buried.
    pub fn wheel(&self) -> (Vec3, Vec3, Vec3) {
        let up = (Vec3::Y * 0.93 + self.aside() * 0.36).normalize();
        (self.at + up * (0.42 * self.size), self.ahead.cross(up), up)
    }

    /// Where the fronds of a tree fern begin.
    pub fn top(&self) -> Vec3 {
        self.at + Vec3::Y * self.size + self.ahead * (0.05 * self.size)
    }

    /// The stem of a tree fern: straight and fibrous, thicker at its foot and where the old fronds have broken off.
    pub(crate) fn stem(&self) -> [Ring; 4] {
        let (foot, top) = (self.at - Vec3::Y * 0.3, self.top());
        [(0.0, 0.22), (0.25, 0.12), (0.75, 0.10), (1.0, 0.15)].map(|(share, radius)| Ring {
            center: foot.lerp(top, share) + self.aside() * (0.05 * libm::sinf(5.0 * share)),
            radius,
            v: 0.5 * self.size * share,
        })
    }

    /// Axes of the logs of a pile: three below, two on them, one on top. All relative to `at`.
    pub fn logs(&self) -> [Vec3; 6] {
        let (step, rise) = (2.04 * self.size, 1.77 * self.size);
        let log = |across: f32, layer: f32| self.aside() * (across * step) + self.up * (self.size * 0.9 + layer * rise);
        [
            log(-1.0, 0.0),
            log(0.0, 0.0),
            log(1.0, 0.0),
            log(-0.5, 1.0),
            log(0.5, 1.0),
            log(0.0, 2.0),
        ]
    }

    /// Joint and tip of the arm of an engine, relative to `at`.
    pub fn arm(&self) -> [Vec3; 2] {
        let start = self.ahead * (0.28 * self.length) + self.up * 2.3;
        [start, start + self.ahead * 4.2 + self.aside() * 0.8 + self.up * 1.6]
    }

    /// The ribs of a chest that lies on its back, from the spine in the ground to their tips, left and right in turn. Some have broken off.
    pub(crate) fn ribs(&self) -> impl Iterator<Item = [Bend; BENDS]> + use<> {
        /// Directions in the round of a rib at which it begins, below the ground, and at which it ends.
        const ROUND: (f32, f32) = (-1.35, 1.15);
        let mut rng = Rng::new(self.seed, "ribs");
        let (thing, aside) = (*self, self.aside());
        (0..2 * PAIRS).map(move |index| {
            let (foot, high) = thing.pair(index / 2);
            let side = if index % 2 == 0 { 1.0 } else { -1.0 };
            let high = high * rng.range(0.88, 1.0);
            let end = if rng.chance(0.25) {
                rng.range(-0.3, 0.3)
            } else {
                ROUND.1
            };
            let lean = rng.range(0.16, 0.32);
            std::array::from_fn(|bend| {
                let way = bend as f32 / (BENDS - 1) as f32;
                let (sin, cos) = libm::sincosf(ROUND.0 + (end - ROUND.0) * way);
                let up = high * (0.44 + 0.56 * sin);
                let place = foot + aside * (side * 0.42 * high * cos) + Vec3::Y * up - thing.ahead * (lean * up);
                (place, high * (0.052 - 0.027 * way))
            })
        })
    }

    /// Where a pair of ribs begins at the spine, and how high it can be: the middle ones are the highest.
    fn pair(&self, index: usize) -> (Vec3, f32) {
        let share = (index as f32 + 0.5) / PAIRS as f32;
        let high = self.size * libm::sinf(PI * (0.2 + 0.62 * share));
        (self.ahead * ((0.5 - share) * self.length), high)
    }

    /// The room between two pairs of ribs, up to their tips: a round body in the middle of each, inside of the ribs, and how thick it is.
    fn chest(&self) -> [(Vec3, f32); PAIRS] {
        std::array::from_fn(|index| {
            let (foot, high) = self.pair(index);
            let (middle, radius) = (0.54 * high, 0.34 * high);
            // The ribs lean back by a quarter of their height.
            (foot + Vec3::Y * middle - self.ahead * (0.24 * middle), radius)
        })
    }

    /// Both tusks of a skull, from its jaw to their tips.
    pub(crate) fn tusks(&self) -> [[Bend; BENDS]; 2] {
        [-1.0, 1.0].map(|side| {
            std::array::from_fn(|bend| {
                let way = bend as f32 / (BENDS - 1) as f32;
                let out = side * (0.20 + 0.38 * libm::sinf(0.75 * PI * way));
                let place = self.ahead * (0.70 + 1.55 * way) + self.aside() * out + Vec3::Y * (0.10 + 0.95 * way * way);
                (place * self.size, self.size * (0.105 - 0.075 * way))
            })
        })
    }

    /// Lines on which something heavy lies on the ground, relative to `at`: the lower edges of both tracks of an engine, and the lower sides of
    /// the logs of a pile. Nothing else is so heavy that it sinks in.
    pub fn soles(&self) -> Option<[[Vec3; 2]; 4]> {
        let (half, lines) = match self.kind {
            Kind::Engine => {
                let edge = |aside: f32| self.aside() * aside + self.up * TRACK;
                (0.33 * self.length, [-1.46, -0.84, 0.84, 1.46].map(edge))
            }
            Kind::Pile => {
                let [left, middle, right, ..] = self.logs().map(|log| log - self.up * self.size);
                // They slip a little when they are drawn.
                (0.44 * self.length, [left, middle, middle, right])
            }
            _ => return None,
        };
        let long = self.ahead * half;
        Some(lines.map(|line| [line - long, line + long]))
    }

    pub fn solids(&self, solids: &mut Vec<Capsule>) {
        let mut add = |a: Vec3, b: Vec3, radius: f32| solids.push(Capsule::new(self.at + a, self.at + b, radius));
        let half = self.ahead * (0.5 * self.length - self.size).max(0.0);
        match self.kind {
            Kind::Rock if self.size > 0.3 => {
                let flat = self.ahead * (0.35 * self.size);
                add(-flat, flat, 0.82 * self.size);
            }
            Kind::Log | Kind::Pipe => add(
                half + Vec3::Y * (0.72 * self.size),
                -half + Vec3::Y * (0.72 * self.size),
                self.size,
            ),
            Kind::Stump => {
                // A flat top from a few round ones.
                let (inner, low) = (0.55 * self.size, Vec3::NEG_Y * 0.5);
                let top = Vec3::Y * (self.length - 0.45 * self.size);
                for way in [self.ahead, -self.ahead, self.aside(), -self.aside()] {
                    add(way * inner + low, way * inner + top, 0.47 * self.size);
                }
                add(low, top, 0.6 * self.size);
            }
            Kind::Pile => {
                for log in self.logs() {
                    add(log + half, log - half, self.size);
                }
            }
            Kind::Gear | Kind::Blade => {
                let (middle, _, up) = self.wheel();
                let middle = middle - self.at;
                for height in [-0.1f32, 0.4, 0.78] {
                    let wide = self.ahead * (self.size * (0.95 - height * height).max(0.05).sqrt());
                    let at = middle + up * (height * self.size);
                    add(at - wide, at + wide, 0.5 * self.length + 0.12);
                }
            }
            Kind::Engine => {
                let (long, up) = (self.ahead * (0.5 * self.length - 0.7), self.up);
                for side in [-1.0, 1.0] {
                    let track = self.aside() * (side * 1.15) + up * 0.55;
                    add(track - long, track + long, 0.62);
                }
                add(up * 1.35 - long, up * 1.35 + long * 0.8, 1.0);
                let cabin = self.ahead * (-0.24 * self.length);
                add(cabin + up * 1.6, cabin + up * 2.5, 0.95);
                let [joint, tip] = self.arm();
                add(joint, tip, 0.24);
            }
            Kind::Cocoon => add(Vec3::ZERO, Vec3::Y * (1.1 * self.size), 0.85 * self.size),
            Kind::TreeFern => add(Vec3::NEG_Y * 0.4, Vec3::Y * self.size, 0.15),
            // Two straight pieces for each rib and one for each tusk: whoever comes close stops at the bone, not beside it.
            Kind::Ribs => {
                for rib in self.ribs() {
                    let [from, middle, to] = [0, BENDS / 2, BENDS - 1].map(|bend| rib[bend]);
                    add(from.0, middle.0, 1.6 * middle.1);
                    add(middle.0, to.0, 1.6 * middle.1);
                }
                // Nobody is slim enough to walk through it. Whoever leaps onto it must not fall in between either: he would never get out.
                for pairs in self.chest().windows(2) {
                    let [(from, one), (to, other)] = [pairs[0], pairs[1]];
                    add(from, to, one.min(other));
                }
            }
            Kind::Skull => {
                let along = self.ahead * self.size;
                let up = Vec3::Y * (0.20 * self.size);
                add(up - along * 0.45, up + along * 0.55, 0.40 * self.size);
                for tusk in self.tusks() {
                    add(tusk[0].0, tusk[BENDS - 1].0, 1.6 * tusk[BENDS / 2].1);
                }
            }
            // As thick as it is nearly up to its end. Whoever could get up there finds a round top.
            Kind::Pillar => add(Vec3::NEG_Y * 0.6, Vec3::Y * (self.length - 0.3 * self.size), self.size),
            _ => {}
        }
    }
}
