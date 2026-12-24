//! Trees: how they grow around the ways of the heroes, and what of them is solid. `tree/wood.rs` draws their wood.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use ts_collision::Capsule;
use ts_core::Rng;
use ts_routes::{Routes, Stop, Swing};
use ts_worldgen::{HEART_ROOTS, Land, Leaf, Look};

mod wood;

/// Free space between a solid branch and whoever swings past it. The rule asks for 1.2 m.
const FREE: f32 = 1.45;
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
/// Above this height a tree has fewer and larger leaves, because nobody comes close to them.
const CROWN: f32 = 24.0;
/// How far apart the shoots on a branch are, as a share of their length.
const APART: f32 = 0.42;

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

/// A leafy shoot: where it grows out of the wood, and which way and how far it reaches.
#[derive(Clone, Copy, Debug)]
pub struct Twig {
    pub from: Vec3,
    pub way: Vec3,
    /// Belongs to a crown high above, where fewer and larger cards do.
    pub is_crown: bool,
}

/// How a branch is covered with leaves.
#[derive(Clone, Copy)]
struct Leafy {
    /// Length of a shoot.
    shoot: f32,
    /// Share of the branch that is bare.
    bare: f32,
    /// Side branches.
    forks: usize,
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
    pub branches: Vec<Branch>,
    pub twigs: Vec<Twig>,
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

    /// Whether it leaves the ways free: the round ends of its solid as well.
    fn is_clear(&self, routes: &Routes) -> bool {
        (-3..=5).all(|step| {
            let point = self.floor + Vec3::Y * step as f32;
            routes.clearance(point) > self.radius + 1.0 + FREE && routes.rope_clearance(point) > self.radius + 1.0
        })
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

    /// How far its own weight pulls its end down.
    fn droop(&self) -> f32 {
        (0.13 * self.length).min(0.9)
    }

    pub fn radius_at(&self, share: f32) -> f32 {
        self.radius * (1.0 - 0.82 * share)
    }

    /// The way it takes at a share of its length.
    fn along(&self, share: f32) -> Vec3 {
        (self.point(share + 0.04) - self.point(share - 0.04)).normalize_or(self.direction)
    }

    /// Whether nobody on a way touches it, and no vine that swings.
    fn is_clear(&self, routes: &Routes) -> bool {
        (0..=10).all(|i| {
            let share = i as f32 / 10.0;
            let point = self.point(share);
            routes.clearance(point) > FREE + self.radius_at(share) && routes.rope_clearance(point) > 0.4
        })
    }

    /// The part thicker than 25 cm, as straight pieces.
    fn solids(&self, solids: &mut Vec<Capsule>) {
        const THICK: f32 = 0.125;
        let end = ((1.0 - THICK / self.radius) / 0.82).min(1.0);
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

    /// A side branch that grows out of it.
    fn fork(&self, share: f32, side: f32, rng: &mut Rng) -> Self {
        let along = self.along(share);
        let flat = along.with_y(0.0).normalize_or(self.direction);
        let length = self.length * (1.05 - share) * rng.range(0.6, 0.95);
        Self {
            from: self.point(share),
            direction: (flat * rng.range(0.5, 0.95) + aside(flat) * (side * rng.range(0.45, 0.9))).normalize_or(flat),
            length,
            rise: length * (along.y + rng.range(0.0, 0.35)),
            bend: length * rng.range(-0.14, 0.14),
            radius: 0.62 * self.radius_at(share),
            winding: vec2(0.04 * length, rng.range(0.0, TAU)),
            on: None,
        }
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

    /// Turns the roots so that a direction lies in the middle between two of them.
    fn keep_free(&mut self, direction: Vec2) {
        self.turn = libm::atan2f(direction.y, direction.x) + PI / self.roots.max(1) as f32;
    }

    /// A trunk without branches at a given place.
    fn trunk(land: &Land, at: Vec2, radius: f32, height: f32, look: &Look, rng: &mut Rng) -> Self {
        let mix = |(a, b): (ts_worldgen::Color, ts_worldgen::Color), share: f32| Vec3::from(a).lerp(b.into(), share);
        Self {
            foot: land.on(at),
            height,
            radius,
            lean: vec2(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * (0.05 * height),
            bark: Vec3::from(look.bark) * rng.range(0.82, 1.12),
            fresh: mix(look.leaves, rng.unit()),
            leaf: look.twigs[rng.below(look.twigs.len())],
            branches: Vec::new(),
            twigs: Vec::new(),
            roots: 5,
            turn: rng.range(0.0, TAU),
            flare: 0.8,
            blades: 1,
            reaches: [1.0; MOST_ROOTS],
            is_walled: false,
            hut: None,
        }
    }

    /// Gives a giant its roots, each one longer or shorter than the others.
    fn take_root(&mut self, count: usize, rng: &mut Rng) {
        self.roots = count.min(MOST_ROOTS);
        self.flare = 0.95;
        self.blades = 2;
        self.reaches = std::array::from_fn(|_| rng.range(0.5, 1.0));
    }

    /// Leans as given, unless the trunk would come too close to a way then: its foot has enough room, so it stands upright.
    fn lean_by(&mut self, lean: Vec2, routes: &Routes) {
        self.lean = lean;
        let is_clear = (0..=16).all(|i| {
            let share = i as f32 / 16.0;
            routes.clearance(self.point(share)) > FREE + self.radius_at(share)
        });
        if !is_clear {
            self.lean = Vec2::ZERO;
        }
    }

    /// The tree that carries a platform. It stands upright, and its branches leave the ways free.
    pub fn carrier(
        land: &Land,
        routes: &Routes,
        index: usize,
        heart_height: Option<f32>,
        look: &Look,
        rng: &mut Rng,
    ) -> Self {
        let stop: &Stop = &routes.stops[index];
        let at = vec2(stop.foot.x, stop.foot.z);
        let (low, high) = land.data.trees.carrier;
        let height = heart_height.unwrap_or_else(|| rng.range(low, high));
        // The trunk has its agreed radius below the platform.
        let mut tree = Self::trunk(land, at, stop.trunk * 1.04, height, look, rng);
        tree.lean *= 0.15;
        let ladder = routes.ladders.iter().find(|ladder| ladder.stop == index);
        if heart_height.is_some() {
            tree.is_walled = true;
            tree.roots = HEART_ROOTS;
            tree.flare = 1.0;
            tree.blades = 3;
            // The seeds are planted between two roots. The ladder hangs between two others, see `ts_routes`.
            tree.keep_free(land.to_heart_spot());
        } else {
            tree.take_root(5, rng);
            if let Some(ladder) = ladder {
                tree.keep_free(ladder.out);
            }
        }
        let lowest = stop.center.y + 4.6 - tree.foot.y;
        tree.grow_branches(routes, lowest, look, rng);
        tree
    }

    pub fn giant(land: &Land, routes: &Routes, at: Vec2, look: &Look, rng: &mut Rng) -> Self {
        let radius = rng.range(0.8, 1.5) * look.stout;
        let (low, high) = land.data.trees.giant;
        let height = rng.range(low, high);
        let mut tree = Self::trunk(land, at, radius, height, look, rng);
        tree.lean_by(tree.lean, routes);
        tree.take_root(4 + rng.below(3), rng);
        if rng.chance(look.huts) {
            let hut = Hut {
                floor: tree.point(rng.range(5.6, 9.0) / height),
                radius: radius + rng.range(1.2, 1.6),
                height: 2.3,
                turn: rng.range(0.0, TAU),
            };
            tree.hut = Some(hut).filter(|hut| hut.is_clear(routes));
        }
        let lowest = rng.range(6.5, 10.0);
        let lowest = tree
            .hut
            .map_or(lowest, |hut| hut.floor.y - tree.foot.y + hut.height + Hut::ROOF + 0.8);
        tree.grow_branches(routes, lowest, look, rng);
        tree
    }

    /// Something between a sapling and a tree of the second storey: a thin trunk with many branches, the longest of them below the middle
    /// of its crown.
    pub fn small(land: &Land, routes: &Routes, at: Vec2, look: &Look, rng: &mut Rng) -> Self {
        let (low, high) = land.data.trees.small;
        let height = rng.range(low, high);
        let mut tree = Self::trunk(land, at, height * rng.range(0.012, 0.019), height, look, rng);
        tree.lean_by(tree.lean * 2.0, routes);
        tree.flare = 0.4;
        let count = 8 + (0.4 * height) as usize;
        let (first, spread) = (rng.range(0.2, 0.42), height * rng.range(0.17, 0.27));
        let mut turn = rng.range(0.0, TAU);
        for i in 0..count {
            turn += 2.4 + rng.range(-0.5, 0.5);
            let way = (i as f32 + rng.range(0.0, 0.8)) / count as f32;
            let share = first + (0.97 - first) * way;
            let length = spread * libm::sinf(PI * (0.22 + 0.68 * way)) * rng.range(0.65, 1.2);
            let branch = Branch {
                from: tree.point(share),
                direction: heading(turn),
                length,
                rise: length * (0.1 + 0.75 * way + rng.range(-0.1, 0.3)),
                bend: length * rng.range(-0.25, 0.25),
                radius: 0.45 * tree.radius_at(share),
                winding: vec2(0.05 * length, rng.range(0.0, TAU)),
                on: None,
            };
            let leafy = Leafy {
                shoot: look.leafy * (0.75 + 0.022 * height),
                bare: rng.range(0.2, 0.4),
                forks: usize::from(length > 2.4),
            };
            tree.add_branch(branch, Some(leafy), routes, rng);
        }
        tree.close_top(4, look.leafy * 1.1, routes, rng);
        tree
    }

    /// A dead trunk with a few stumps of branches.
    pub fn snag(land: &Land, routes: &Routes, at: Vec2, look: &Look, rng: &mut Rng) -> Self {
        let (low, high) = land.data.trees.snag;
        let height = rng.range(low, high);
        let mut tree = Self::trunk(land, at, rng.range(0.28, 0.55), height, look, rng);
        tree.lean_by(tree.lean * 2.6, routes);
        tree.bark = tree.bark.lerp(Vec3::new(0.62, 0.58, 0.52), 0.55);
        for _ in 0..3 + rng.below(4) {
            let direction = rng.heading();
            let share = rng.range(0.35, 0.95);
            let length = rng.range(1.0, 3.4);
            let branch = Branch {
                from: tree.point(share),
                direction,
                length,
                rise: rng.range(0.4, 2.2),
                bend: rng.range(-0.9, 0.9),
                radius: tree.radius_at(share) * rng.range(0.25, 0.42),
                winding: vec2(0.05 * length, rng.range(0.0, TAU)),
                on: None,
            };
            tree.add_branch(branch, None, routes, rng);
        }
        tree
    }

    /// Long branches from the lowest height upwards, and steep limbs that spread the crown.
    fn grow_branches(&mut self, routes: &Routes, lowest: f32, look: &Look, rng: &mut Rng) {
        let is_heart = self.is_walled;
        let count = if is_heart { 17 } else { 9 };
        let first = (lowest / self.height).max(if is_heart { 0.36 } else { 0.0 });
        let mut turn = rng.range(0.0, TAU);
        for i in 0..count {
            let share = first + (0.76 - first) * (i as f32 + rng.range(0.0, 0.7)) / count as f32;
            // Another direction may be free where this one is not.
            for _ in 0..4 {
                turn += 2.4 + rng.range(-0.5, 0.5);
                let (length, rise, radius) = if is_heart {
                    (rng.range(14.0, 23.0), rng.range(2.5, 7.0), rng.range(0.55, 0.95))
                } else {
                    let radius = self.radius_at(share).min(1.3) * rng.range(0.20, 0.30);
                    (rng.range(4.5, 9.5), rng.range(0.6, 3.6), radius)
                };
                let branch = Branch {
                    from: self.point(share),
                    direction: heading(turn),
                    length,
                    rise,
                    bend: rng.range(-1.6, 1.6),
                    radius,
                    winding: vec2(0.035 * length, rng.range(0.0, TAU)),
                    on: None,
                };
                let leafy = Leafy {
                    shoot: look.leafy * if is_heart { 2.8 } else { 1.5 },
                    bare: rng.range(0.25, 0.42),
                    forks: if is_heart { 5 } else { 3 },
                };
                if self.add_branch(branch, Some(leafy), routes, rng) {
                    break;
                }
            }
        }
        let limbs = if is_heart { 11 } else { 7 };
        for i in 0..limbs {
            turn += 2.4 + rng.range(-0.5, 0.5);
            let way = (i as f32 + rng.range(0.0, 0.9)) / limbs as f32;
            let share = 0.77 + 0.2 * way;
            let length = (1.2 - 0.5 * way)
                * if is_heart {
                    rng.range(11.0, 16.0)
                } else {
                    rng.range(4.5, 7.5)
                };
            let branch = Branch {
                from: self.point(share),
                direction: heading(turn),
                length,
                rise: length * rng.range(0.4, 1.0),
                bend: length * rng.range(-0.2, 0.2),
                radius: 0.5 * self.radius_at(share),
                winding: vec2(0.05 * length, rng.range(0.0, TAU)),
                on: None,
            };
            let leafy = Leafy {
                shoot: look.leafy * if is_heart { 3.4 } else { 2.3 },
                bare: rng.range(0.2, 0.4),
                forks: 2,
            };
            self.add_branch(branch, Some(leafy), routes, rng);
        }
        self.close_top(6, look.leafy * if is_heart { 3.4 } else { 2.3 }, routes, rng);
    }

    /// The branch from which a vine hangs.
    pub fn hold(&mut self, swing: &Swing, look: &Look, rng: &mut Rng) {
        /// Where along the branch the vine is tied.
        const TIED: f32 = 0.9;
        let way = (swing.anchor - self.foot).with_y(0.0);
        let mut branch = Branch {
            from: self.foot,
            direction: way.normalize_or(Vec3::X),
            length: way.length() / TIED,
            rise: rng.range(1.4, 2.4),
            bend: 0.0,
            radius: 0.34,
            winding: Vec2::ZERO,
            on: None,
        };
        let height = swing.anchor.y - (branch.rise * TIED - branch.droop() * TIED * TIED) - self.foot.y;
        branch.from = self.point(height / self.height);
        let way = way - (branch.from - self.foot).with_y(0.0);
        branch.direction = way.normalize_or(Vec3::X);
        branch.length = way.length() / TIED;
        // All of its leaves are above it, so that the vine is seen up to where it is tied.
        let shoot = 1.15 * look.leafy;
        for i in 0..7 {
            let share = 0.3 + 0.1 * i as f32 + rng.range(-0.04, 0.04);
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let along = branch.along(share);
            let way = along * rng.range(0.3, 0.8)
                + aside(along) * (side * rng.range(0.4, 0.8))
                + Vec3::Y * rng.range(0.5, 0.9);
            self.twigs.push(Twig {
                from: branch.point(share),
                way: way.normalize_or(Vec3::Y) * (shoot * rng.range(0.75, 1.1)),
                is_crown: false,
            });
        }
        self.branches.push(branch);
    }

    /// Adds a branch with its side branches and leaves, unless it is in the way of somebody.
    fn add_branch(&mut self, branch: Branch, leafy: Option<Leafy>, routes: &Routes, rng: &mut Rng) -> bool {
        if !branch.is_clear(routes) {
            return false;
        }
        let index = self.branches.len();
        self.branches.push(branch);
        let Some(leafy) = leafy else {
            return true;
        };
        let mut side = if rng.chance(0.5) { 1.0 } else { -1.0 };
        for i in 0..leafy.forks {
            let share = leafy.bare + (0.85 - leafy.bare) * (i as f32 + rng.range(0.0, 0.8)) / leafy.forks as f32;
            let fork = Branch {
                on: Some((index, share)),
                ..branch.fork(share, side, rng)
            };
            side = -side;
            if fork.length > 0.8 * leafy.shoot && fork.is_clear(routes) {
                self.leaf_out(&fork, leafy.shoot, 0.12, routes, rng);
                self.branches.push(fork);
            }
        }
        self.leaf_out(&branch, leafy.shoot, leafy.bare, routes, rng);
        true
    }

    /// Covers a branch with shoots: alternately on both sides, closer together than they are long, and one at its end.
    fn leaf_out(&mut self, branch: &Branch, shoot: f32, bare: f32, routes: &Routes, rng: &mut Rng) {
        let count = libm::ceilf(branch.length * (1.0 - bare) / (APART * shoot)).max(2.0) as usize;
        let mut side = if rng.chance(0.5) { 1.0 } else { -1.0 };
        for i in 0..=count {
            let is_end = i == count;
            let share = if is_end {
                0.97
            } else {
                bare + (1.0 - bare) * (i as f32 + rng.range(0.1, 0.9)) / count as f32
            };
            let along = branch.along(share);
            let way = if is_end {
                along + aside(along) * rng.range(-0.25, 0.25) + Vec3::Y * rng.range(-0.1, 0.25)
            } else {
                along * rng.range(0.35, 0.85)
                    + aside(along) * (side * rng.range(0.55, 1.0))
                    + Vec3::Y * rng.range(-0.2, 0.5)
            };
            side = -side;
            // Those near the trunk are older and longer.
            let length = shoot * rng.range(0.7, 1.15) * (1.15 - 0.35 * share);
            self.add_twig(branch.point(share), way.normalize_or(along) * length, routes);
        }
    }

    /// Hides the end of the trunk in leaves.
    fn close_top(&mut self, count: usize, shoot: f32, routes: &Routes, rng: &mut Rng) {
        for _ in 0..count {
            let way = rng.heading() * rng.range(0.2, 1.0) + Vec3::Y * rng.range(0.5, 1.0);
            let from = self.point(rng.range(0.94, 1.0));
            self.add_twig(from, way.normalize() * (shoot * rng.range(0.8, 1.15)), routes);
        }
    }

    fn add_twig(&mut self, from: Vec3, way: Vec3, routes: &Routes) {
        let (middle, radius) = (from + way * 0.55, 0.55 * way.length());
        if routes.clearance(middle) > radius + 1.0 && routes.rope_clearance(middle) > radius + 0.3 {
            self.twigs.push(Twig {
                from,
                way,
                is_crown: from.y - self.foot.y > CROWN,
            });
        }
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
        for branch in &self.branches {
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
