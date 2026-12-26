//! Trees: their shape, and what of them is solid. `tree/growth.rs` makes them grow around the ways of the heroes, `tree/leaves.rs` gives
//! them their leaves, and `tree/wood.rs` draws their wood.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use glam::{Vec2, Vec3, vec2, vec3};
use ts_collision::Capsule;
use ts_worldgen::{Land, Leaf};

mod growth;
mod leaves;
mod wood;

pub(crate) use growth::Sapling;
pub use leaves::{Twig, Twigs};

/// Depth of the lowest ring of a trunk in the ground, which may fall away from its foot.
const BURIED: f32 = 0.6;
/// How much a trunk swells at its foot between the roots, as a share of its radius.
const SWELL: f32 = 0.18;
/// How far the solid wood of a buttress may lie inside of the visible one, in metres. It stands out by half as much at most.
const SPARE: f32 = 0.1;
/// How far the ribs of a giant stand out at the height of a body, in metres. So little that the solid trunk can be round: nobody is
/// caught between two of them.
const RIBS: f32 = 0.27;
/// Height in metres in which the roots of a giant fall by two thirds. They run out over the ground, too low to be solid.
const ROOTS: f32 = 0.065;
/// Most roots around a trunk.
const MOST_ROOTS: usize = 8;

#[derive(Clone, Copy, Debug)]
pub struct Branch {
    pub from: Vec3,
    /// Horizontal.
    pub direction: Vec3,
    pub length: f32,
    pub rise: f32,
    pub bend: f32,
    pub radius: f32,
    /// How far it winds to both sides, in metres, and where on its way.
    pub winding: Vec2,
    /// The branch out of which it grows, by its index in the tree, and at which share of the length of that one. All others grow out of
    /// the trunk. `from` lies on the axis of the wood below.
    pub on: Option<(usize, f32)>,
}

/// A round hut around a trunk, high above the ground.
#[derive(Clone, Copy, Debug)]
pub struct Hut {
    /// Middle of its floor.
    pub floor: Vec3,
    pub radius: f32,
    pub height: f32,
    /// Direction of the door.
    pub turn: f32,
}

#[derive(Clone, Debug)]
pub struct Tree {
    /// Where the trunk meets the ground.
    pub foot: Vec3,
    pub height: f32,
    pub radius: f32,
    /// How far the top is out of the vertical.
    pub lean: Vec2,
    pub bark: Vec3,
    pub fresh: Vec3,
    /// All of its leaves look like this.
    pub leaf: Leaf,
    pub branches: Arc<[Branch]>,
    pub twigs: Twigs,
    /// Number of roots, the direction of the first one, and how far they reach beyond the trunk as a share of its radius.
    pub roots: usize,
    pub turn: f32,
    pub flare: f32,
    /// Exponent of the roots: the higher, the thinner they are.
    pub blades: i32,
    /// How far each root reaches compared with the longest one.
    reaches: [f32; MOST_ROOTS],
    /// The great tree: its roots are walls higher than a man, with rooms between them. Those of all others are low.
    pub is_walled: bool,
    pub hut: Option<Hut>,
}

/// Distance from a point to a line between two others.
fn beside([a, b]: [Vec2; 2], point: Vec2) -> f32 {
    let share = ((point - a).dot(b - a) / a.distance_squared(b).max(1e-6)).clamp(0.0, 1.0);
    a.lerp(b, share).distance(point)
}

/// A horizontal direction.
fn heading(angle: f32) -> Vec3 {
    vec3(libm::cosf(angle), 0.0, libm::sinf(angle))
}

/// Horizontal and across a direction.
fn aside(way: Vec3) -> Vec3 {
    vec3(-way.z, 0.0, way.x).normalize_or(Vec3::X)
}

impl Hut {
    /// How far the roof rises above the wall.
    pub const ROOF: f32 = 1.7;

    fn solid(&self) -> Capsule {
        let middle = self.floor + Vec3::Y * (0.5 * self.height);
        let half = Vec3::Y * (0.5 * self.height - 0.3);
        Capsule::new(middle - half, middle + half, self.radius)
    }
}

impl Branch {
    pub fn point(&self, share: f32) -> Vec3 {
        // Wood that has always looked for light is not straight.
        let winding = self.winding.x * share * libm::sinf(6.5 * share + self.winding.y);
        self.from
            + self.direction * (self.length * share)
            + aside(self.direction) * (self.bend * share * share + winding)
            + Vec3::Y * (self.rise * share - self.droop() * share * share + 0.5 * winding)
    }

    /// No point of it is higher.
    fn highest(&self) -> f32 {
        let (rise, droop) = (self.rise.max(0.0), self.droop());
        let climbed = if rise > 2.0 * droop {
            rise - droop
        } else {
            0.25 * rise * rise / droop
        };
        self.from.y + climbed + 0.5 * self.winding.x
    }

    /// How far its own weight pulls its end down.
    fn droop(&self) -> f32 {
        (0.13 * self.length).min(0.9)
    }

    /// How much thinner it is at its end, as a share of its radius.
    const TAPER: f32 = 0.82;

    pub fn radius_at(&self, share: f32) -> f32 {
        self.radius * (1.0 - Self::TAPER * share)
    }

    /// The share of its length up to which it is thicker than this, and at most 1. Negative if it is thinner everywhere.
    fn thicker_than(&self, radius: f32) -> f32 {
        ((1.0 - radius / self.radius) / Self::TAPER).min(1.0)
    }

    /// The way it takes at a share of its length.
    fn along(&self, share: f32) -> Vec3 {
        (self.point(share + 0.04) - self.point(share - 0.04)).normalize_or(self.direction)
    }

    /// The part thicker than 25 cm, as straight pieces.
    fn solids(&self, solids: &mut Vec<Capsule>) {
        const THICK: f32 = 0.125;
        let end = self.thicker_than(THICK);
        if end <= 0.05 {
            return;
        }
        let pieces = if self.length * end > 5.0 { 3 } else { 2 };
        let share = |i: usize| end * i as f32 / pieces as f32;
        solids.extend((0..pieces).map(|i| {
            let radius = self.radius_at(0.5 * (share(i) + share(i + 1)));
            Capsule::new(self.point(share(i)), self.point(share(i + 1)), radius)
        }));
    }
}

impl Tree {
    pub fn is_giant(&self) -> bool {
        self.radius > 0.6
    }

    pub fn point(&self, share: f32) -> Vec3 {
        let bow = share * share;
        self.foot + vec3(self.lean.x * bow, self.height * share, self.lean.y * bow)
    }

    /// Radius without the roots. The last metres end in a point.
    pub fn radius_at(&self, share: f32) -> f32 {
        self.radius * (1.0 - 0.6 * share - 0.35 * share.powi(9))
    }

    /// Height in metres in which the swelling of the foot fades by two thirds.
    fn root_height(&self) -> f32 {
        if self.is_walled {
            0.85 * self.radius
        } else {
            1.3 * self.radius
        }
    }

    /// How far the bark stands out at a height above the foot, as shares of the radius: everywhere, and on the crest of the longest root
    /// in addition.
    fn relief(&self, above: f32) -> (f32, f32) {
        let above = above.max(0.0);
        let near = libm::expf(-above / self.root_height());
        if self.is_walled || !self.is_giant() {
            return (SWELL * near, self.flare * near);
        }
        let ribs = RIBS / self.radius;
        let low = libm::expf(-above / ROOTS);
        (0.6 * SWELL * near, ribs * near + (self.flare - ribs) * low)
    }

    /// Distance from the axis to the bark at a height above the foot. `bulge` is 0 between two roots and 1 on the crest of the longest.
    fn reach(&self, above: f32, bulge: f32) -> f32 {
        let (swell, root) = self.relief(above);
        self.radius_at((above / self.height).max(0.0)) * (1.0 + swell + root * bulge)
    }

    /// The bark at a height above the foot, in a horizontal direction from the axis.
    pub(crate) fn bark(&self, above: f32, out: Vec3) -> Vec3 {
        let turned = (libm::atan2f(out.z, out.x) - self.turn).rem_euclid(TAU) / TAU * self.roots as f32;
        let nearest = libm::roundf(turned);
        let long = self.reaches[nearest as usize % self.roots.clamp(1, MOST_ROOTS)];
        let bulge = long * self.bulge(TAU * (turned - nearest)).0;
        self.point(above / self.height) + out * self.reach(above, bulge)
    }

    /// Direction of one of the roots.
    fn root(&self, index: usize) -> Vec2 {
        let angle = self.turn + TAU * index as f32 / self.roots as f32;
        vec2(libm::cosf(angle), libm::sinf(angle))
    }

    pub fn solids(&self, land: &Land, solids: &mut Vec<Capsule>) {
        let mut trunk = |from: f32, to: f32| {
            let radius = self.radius_at(0.5 * (from + to));
            solids.push(Capsule::new(self.point(from), self.point(to), radius));
        };
        // The first piece goes into the ground, so that nobody stands on its round end.
        let pieces: &[f32] = if self.is_giant() {
            &[-0.03, 0.28, 0.6, 0.95]
        } else {
            &[-0.12, 0.2, 0.55, 0.97]
        };
        for ends in pieces.windows(2) {
            trunk(ends[0], ends[1]);
        }
        let axis = |above: f32| self.point(above / self.height);
        if self.is_walled {
            // Around the foot it swells. These end so far above the ground, in heights of the roots.
            for end in [0.1, 0.4, 0.9, 1.6] {
                let top = end * self.root_height();
                solids.push(Capsule::new(axis(-BURIED), axis(top), self.reach(top, 0.0)));
            }
            // Below the foot the roots do not grow any more, so a slanted piece from farther down would cut their edge off.
            let mut low = -0.5 * BURIED;
            for end in [0.1, 0.3, 0.6, 1.1, 1.9] {
                let high = end * self.root_height();
                self.root_solids(low, high, self.mesh_size(&land.data.levels[0]).0, solids);
                low = high;
            }
        } else if self.is_giant() {
            // The solid trunk is round, halfway between the ribs and what lies between them. So whoever runs against it slides past it.
            for (top, bulge) in [(0.1, 0.3), (0.5, 0.45), (1.0, 0.4), (1.7, 0.4), (2.8, 0.4), (4.5, 0.4)] {
                solids.push(Capsule::new(axis(-BURIED), axis(top), self.reach(top, bulge)));
            }
        } else {
            // The roots of small trees are not solid by themselves.
            let top = 0.4 * self.root_height();
            solids.push(Capsule::new(axis(-BURIED), axis(top), self.reach(top, 0.5)));
        }
        solids.extend(self.hut.map(|hut| hut.solid()));
        for branch in self.branches.iter() {
            branch.solids(solids);
        }
    }

    /// Makes one piece of every wall solid, between two heights above the foot: a row of capsules from the crest inwards. They
    /// lean against the trunk as the bark does, and each one is as thick as the root that is drawn with so many `sides`.
    fn root_solids(&self, low: f32, high: f32, sides: usize, solids: &mut Vec<Capsule>) {
        /// Points on every drawn side of a root that have to be solid.
        const POINTS: usize = 5;
        /// How exactly the capsules are placed, in metres.
        const STEP: f32 = 0.03;
        // Everything happens in the horizontal cross-section halfway up, with the crest along x.
        let halfway = |bulge: f32| 0.5 * (self.reach(low, bulge) + self.reach(high, bulge));
        let (bay, crest) = (halfway(0.0), halfway(1.0));
        // The corners of one side, from the crest to the middle of the bay.
        let corners = sides / (2 * self.roots);
        let corner = |index: usize| {
            let phase = PI * index as f32 / corners as f32;
            let angle = phase / self.roots as f32;
            halfway(self.bulge(phase).0) * vec2(libm::cosf(angle), libm::sinf(angle))
        };
        // A capsule goes up along the line of the bark that bulges by this share. The more it leans, the closer it is to its sides.
        let bulge = |at: f32| (at - bay) / (crest - bay);
        let steepness = |at: f32| {
            let slant = self.reach(low, bulge(at)) - self.reach(high, bulge(at));
            (high - low) / libm::hypotf(high - low, slant)
        };
        let part = libm::sinf(PI / self.roots as f32);
        // How thick it can be without leaving its part of the trunk, and how much of it is missing at a point of the bark.
        let capsule = |at: f32, point: Vec2| {
            let steep = steepness(at);
            let seen = |point: Vec2| vec2((point.x - at) * steep, point.y);
            let flanks = (0..corners).map(|index| beside([seen(corner(index)), seen(corner(index + 1))], Vec2::ZERO));
            let radius = flanks.fold(at * part, f32::min) + 0.5 * SPARE;
            (radius, seen(point).length() - radius)
        };
        let mut last = None;
        for index in 0..=corners * POINTS {
            let side = (index / POINTS).min(corners - 1);
            let point = corner(side).lerp(corner(side + 1), index as f32 / POINTS as f32 - side as f32);
            let is_solid = |at: &f32| capsule(*at, point).1 < SPARE;
            if point.length() < bay + SPARE || last.as_ref().is_some_and(is_solid) {
                continue;
            }
            // The next capsule lies as far inwards as it can without leaving this point bare.
            let outermost = last.unwrap_or(crest);
            let places = (0..)
                .map(|step| outermost - STEP * step as f32)
                .take_while(|at| *at > 0.0);
            let Some(at) = places.skip_while(|at| !is_solid(at)).take_while(is_solid).last() else {
                continue;
            };
            last = Some(at);
            let (radius, _) = capsule(at, point);
            // The wood gets thinner upwards, and the round end would stick out of it. The next piece begins below that.
            let length = 1.0 - (0.3 * radius / (high - low)).min(1.0);
            for index in 0..self.roots {
                let out = self.root(index);
                let [foot, end] = [low, high].map(|above| {
                    self.point(above / self.height) + vec3(out.x, 0.0, out.y) * self.reach(above, bulge(at))
                });
                solids.push(Capsule::new(foot, foot.lerp(end, length), radius));
            }
        }
    }

    /// How far a root stands out, from 0 to 1, and how this changes with the angle around the trunk. The phase runs from the crest
    /// of one root to that of the next in a full turn.
    fn bulge(&self, phase: f32) -> (f32, f32) {
        let wave = 0.5 + 0.5 * libm::cosf(phase);
        let (mut bulge, mut slope) = (1.0, -0.5 * libm::sinf(phase) * self.roots as f32);
        for _ in 0..self.blades - 1 {
            bulge *= wave;
        }
        slope *= bulge * self.blades as f32;
        (bulge * wave, slope)
    }
}
