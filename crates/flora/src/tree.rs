//! Trees: how they grow around the ways of the heroes, what of them is solid, and how their wood is drawn.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use ts_collision::Capsule;
use ts_core::Rng;
use ts_routes::{Routes, Stop, Swing};
use ts_worldgen::{Land, Level, Look};

use crate::geometry::{Geometry, Ring, circle, tint};

/// Free space between a solid branch and whoever swings past it. The rule asks for 1.2 m.
const FREE: f32 = 1.45;

#[derive(Clone, Copy, Debug)]
pub struct Branch {
    pub from: Vec3,
    /// Horizontal.
    pub direction: Vec3,
    pub length: f32,
    pub rise: f32,
    pub bend: f32,
    pub radius: f32,
}

/// An ellipsoid full of leaves.
#[derive(Clone, Copy, Debug)]
pub struct Clump {
    pub center: Vec3,
    pub radius: f32,
    /// Belongs to a crown high above, where larger cards do.
    pub is_crown: bool,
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
    pub branches: Vec<Branch>,
    pub clumps: Vec<Clump>,
    /// Number of buttress roots, the direction of the first one, and how far they reach beyond the trunk as a share of its radius.
    pub roots: usize,
    pub turn: f32,
    pub flare: f32,
    /// Exponent of the buttresses: the higher, the thinner they are.
    pub blades: i32,
    pub hut: Option<Hut>,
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
        let sideways = vec3(-self.direction.z, 0.0, self.direction.x);
        self.from
            + self.direction * (self.length * share)
            + sideways * (self.bend * share * share)
            + Vec3::Y * (self.rise * share - 0.9 * share * share)
    }

    pub fn radius_at(&self, share: f32) -> f32 {
        self.radius * (1.0 - 0.82 * share)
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
}

impl Tree {
    pub fn is_giant(&self) -> bool {
        self.radius > 0.6
    }

    pub fn point(&self, share: f32) -> Vec3 {
        let bow = share * share;
        self.foot + vec3(self.lean.x * bow, self.height * share, self.lean.y * bow)
    }

    /// Radius without the buttresses. The last metres end in a point.
    pub fn radius_at(&self, share: f32) -> f32 {
        self.radius * (1.0 - 0.6 * share - 0.35 * share.powi(9))
    }

    /// Height in metres in which the buttresses fade by two thirds.
    fn root_height(&self) -> f32 {
        if self.blades > 1 {
            0.85 * self.radius
        } else {
            1.3 * self.radius
        }
    }

    /// Direction of one of the buttress roots.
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
            branches: Vec::new(),
            clumps: Vec::new(),
            roots: 5,
            turn: rng.range(0.0, TAU),
            flare: 0.8,
            blades: 1,
            hut: None,
        }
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
        let height = heart_height.unwrap_or_else(|| rng.range(44.0, 56.0));
        // The trunk has its agreed radius below the platform.
        let mut tree = Self::trunk(land, at, stop.trunk * 1.04, height, look, rng);
        tree.lean *= 0.15;
        if heart_height.is_some() {
            tree.roots = 8;
            tree.flare = 1.0;
            tree.blades = 3;
        }
        if let Some(ladder) = routes.ladders.iter().find(|ladder| ladder.stop == index) {
            tree.keep_free(ladder.out);
        }
        let lowest = stop.center.y + 4.6 - tree.foot.y;
        tree.grow_branches(routes, lowest, look, rng);
        tree
    }

    pub fn giant(land: &Land, routes: &Routes, at: Vec2, look: &Look, rng: &mut Rng) -> Self {
        let radius = rng.range(0.8, 1.5) * look.stout;
        let height = rng.range(42.0, 56.0);
        let mut tree = Self::trunk(land, at, radius, height, look, rng);
        tree.lean_by(tree.lean, routes);
        tree.roots = 4 + rng.below(3);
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

    /// Something between a sapling and a tree of the second storey.
    pub fn small(land: &Land, routes: &Routes, at: Vec2, look: &Look, rng: &mut Rng) -> Self {
        let height = rng.range(8.0, 19.0);
        let mut tree = Self::trunk(land, at, height * rng.range(0.014, 0.021), height, look, rng);
        tree.lean_by(tree.lean * 2.0, routes);
        tree.flare = 0.4;
        let count = 5;
        let mut turn = rng.range(0.0, TAU);
        for i in 0..count {
            turn += 2.4 + rng.range(-0.4, 0.4);
            let share = 0.38 + 0.55 * i as f32 / count as f32;
            let branch = Branch {
                from: tree.point(share),
                direction: vec3(libm::cosf(turn), 0.0, libm::sinf(turn)),
                length: height * rng.range(0.13, 0.22) * (1.2 - 0.6 * share),
                rise: rng.range(0.6, 1.8),
                bend: rng.range(-0.8, 0.8),
                radius: tree.radius_at(share) * 0.4,
            };
            let radius = rng.range(0.75, 1.25) * look.leafy;
            tree.add_branch(branch, &[(0.7, radius), (1.05, radius * 0.9)], routes);
        }
        for _ in 0..3 {
            let offset = vec3(rng.range(-0.8, 0.8), rng.range(-1.0, 0.8), rng.range(-0.8, 0.8));
            let clump = Clump {
                center: tree.point(1.0) + offset,
                radius: rng.range(1.0, 1.6) * look.leafy,
                is_crown: false,
            };
            tree.add_clump(clump, routes);
        }
        tree
    }

    /// A dead trunk with a few stumps of branches.
    pub fn snag(land: &Land, routes: &Routes, at: Vec2, look: &Look, rng: &mut Rng) -> Self {
        let height = rng.range(6.0, 17.0);
        let mut tree = Self::trunk(land, at, rng.range(0.28, 0.55), height, look, rng);
        tree.lean_by(tree.lean * 2.6, routes);
        tree.bark = tree.bark.lerp(Vec3::new(0.62, 0.58, 0.52), 0.55);
        for _ in 0..3 + rng.below(4) {
            let heading = rng.heading();
            let share = rng.range(0.35, 0.95);
            let branch = Branch {
                from: tree.point(share),
                direction: heading,
                length: rng.range(1.0, 3.4),
                rise: rng.range(0.4, 2.2),
                bend: rng.range(-0.9, 0.9),
                radius: tree.radius_at(share) * rng.range(0.25, 0.42),
            };
            tree.add_branch(branch, &[], routes);
        }
        tree
    }

    /// Branches from the lowest height up to the crown.
    fn grow_branches(&mut self, routes: &Routes, lowest: f32, look: &Look, rng: &mut Rng) {
        let is_heart = self.radius > 3.0;
        let count = if is_heart { 19 } else { 10 };
        let first = (lowest / self.height).max(if is_heart { 0.36 } else { 0.0 });
        let mut turn = rng.range(0.0, TAU);
        for i in 0..count {
            let share = first + (0.93 - first) * (i as f32 + rng.range(0.0, 0.5)) / count as f32;
            // Another direction may be free where this one is not.
            for _ in 0..4 {
                turn += 2.4 + rng.range(-0.4, 0.4);
                let (length, rise, radius) = if is_heart {
                    (rng.range(14.0, 23.0), rng.range(2.5, 7.0), rng.range(0.55, 0.95))
                } else {
                    let radius = self.radius_at(share).min(1.3) * rng.range(0.22, 0.32);
                    (rng.range(5.0, 9.5), rng.range(0.6, 3.6), radius)
                };
                let branch = Branch {
                    from: self.point(share),
                    direction: vec3(libm::cosf(turn), 0.0, libm::sinf(turn)),
                    length,
                    rise,
                    bend: rng.range(-1.6, 1.6),
                    radius,
                };
                let grown = look.leafy * if is_heart { 2.3 } else { 1.0 };
                let mut leaf = || rng.range(1.15, 2.05) * grown;
                let leaves = [(0.6, leaf()), (0.84, leaf()), (1.05, leaf())];
                if self.add_branch(branch, &leaves, routes) {
                    break;
                }
            }
        }
        let (count, spread) = if is_heart { (24, 15.0) } else { (11, 6.0) };
        for i in 0..count {
            // The first one hides the end of the trunk.
            let (out, share) = if i == 0 {
                (0.0, 1.0)
            } else {
                (rng.range(0.0, spread), rng.range(0.82, 1.0))
            };
            let center = self.point(share) + rng.heading() * out + Vec3::Y * rng.range(0.0, 2.0) * out.min(1.0);
            let radius = rng.range(1.9, 3.1) * look.leafy * if is_heart { 1.6 } else { 1.0 };
            self.add_clump(
                Clump {
                    center,
                    radius,
                    is_crown: true,
                },
                routes,
            );
        }
    }

    /// The branch from which a vine hangs.
    pub fn hold(&mut self, swing: &Swing, look: &Look, rng: &mut Rng) {
        /// Where along the branch the vine is tied.
        const TIED: f32 = 0.9;
        let way = (swing.anchor - self.foot).with_y(0.0);
        let rise = rng.range(1.4, 2.4);
        let height = swing.anchor.y - (rise * TIED - 0.9 * TIED * TIED) - self.foot.y;
        let from = self.point(height / self.height);
        let way = way - (from - self.foot).with_y(0.0);
        let branch = Branch {
            from,
            direction: way.normalize_or(Vec3::X),
            length: way.length() / TIED,
            rise,
            bend: 0.0,
            radius: 0.34,
        };
        self.branches.push(branch);
        for share in [0.45, 1.0] {
            self.clumps.push(Clump {
                center: branch.point(share) + Vec3::Y * 0.9,
                radius: rng.range(1.0, 1.4) * look.leafy,
                is_crown: false,
            });
        }
    }

    /// Adds a branch and its leaves, unless it is in the way of somebody.
    fn add_branch(&mut self, branch: Branch, leaves: &[(f32, f32)], routes: &Routes) -> bool {
        let is_clear = branch.is_clear(routes);
        if is_clear {
            for (share, radius) in leaves {
                let center = branch.point(*share) + Vec3::Y * (0.25 * radius);
                let is_crown = center.y - self.foot.y > 26.0;
                self.add_clump(
                    Clump {
                        center,
                        radius: *radius,
                        is_crown,
                    },
                    routes,
                );
            }
            self.branches.push(branch);
        }
        is_clear
    }

    fn add_clump(&mut self, clump: Clump, routes: &Routes) {
        if routes.clearance(clump.center) > clump.radius + 1.0
            && routes.rope_clearance(clump.center) > clump.radius + 0.3
        {
            self.clumps.push(clump);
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
            &[-0.12, 0.5, 0.97]
        };
        for ends in pieces.windows(2) {
            trunk(ends[0], ends[1]);
        }
        if self.is_giant() {
            for index in 0..self.roots {
                let out = self.root(index);
                let out = vec3(out.x, 0.0, out.y);
                let end = self.radius * (1.0 + 0.85 * self.flare);
                let low = land.on(vec2(self.foot.x + out.x * end, self.foot.z + out.z * end));
                if self.blades > 1 {
                    // A wall, thin and tall, from two pieces above each other.
                    let near = self.foot + out * (0.85 * self.radius);
                    solids.push(Capsule::new(near + Vec3::Y * 4.4, low + Vec3::Y * 0.2, 0.5));
                    solids.push(Capsule::new(
                        near + Vec3::Y * 1.3,
                        low.lerp(near, 0.15) + Vec3::Y * 0.2,
                        0.6,
                    ));
                } else {
                    let near = self.foot + out * (0.7 * self.radius) + Vec3::Y * (0.75 * self.radius);
                    solids.push(Capsule::new(near, low - Vec3::Y * 0.05, 0.19 * self.radius));
                }
            }
        }
        solids.extend(self.hut.map(|hut| hut.solid()));
        for branch in &self.branches {
            branch.solids(solids);
        }
    }

    /// Draws trunk and roots.
    pub fn draw_trunk(&self, geometry: &mut Geometry, moss: (Vec3, f32), light: impl Fn(f32) -> f32, level: &Level) {
        let is_heart = self.blades > 1;
        let (sides, rings) = match (self.is_giant(), is_heart) {
            (_, true) => (level.trunk.0 * 3, level.trunk.1 + 5),
            (true, _) => level.trunk,
            _ => (level.trunk.0 / 3 + 1, level.trunk.1 / 3 + 1),
        };
        let (points, sides) = circle(sides);
        let first = geometry.positions.len() as u32;
        let fade = self.root_height();
        let around = libm::roundf(TAU * self.radius / 2.4).max(1.0);
        for i in 0..rings {
            // More rings near the foot, where the buttresses are. The first one is below the ground.
            let step = i as f32 / (rings - 1) as f32;
            let share = step * (0.16 + 0.84 * step * step) - if i == 0 { 0.6 / self.height } else { 0.0 };
            let (center, radius) = (self.point(share), self.radius_at(share.max(0.0)));
            let above = center.y - self.foot.y;
            let near = libm::expf(-above.max(0.0) / fade);
            for (k, point) in points[..=sides].iter().enumerate() {
                // Counted backwards, because the angle runs clockwise as seen from above.
                let direction = vec2(point.x, -point.y);
                let (bulge, slope) = self.bulge(direction);
                let relief = 1.0 + near * (0.18 + self.flare * bulge);
                let out = vec3(direction.x, 0.0, direction.y);
                let sideways = vec3(-direction.y, 0.0, direction.x);
                let normal = (out * relief - sideways * (near * self.flare * slope)).normalize_or(out);
                let normal = (normal + Vec3::Y * (near * (0.18 + self.flare * bulge) * self.radius / fade * 0.5))
                    .normalize_or(out);
                let position = center + out * (radius * relief);
                // Hollows between the buttresses are dark, and so is the foot.
                let hollow = 1.0 - 0.45 * near * (1.0 - bulge);
                let mossy = moss.1 * (1.0 - above / (6.0 + 2.0 * self.radius)).clamp(0.0, 1.0);
                let color = self.bark.lerp(moss.0, mossy);
                let uv = vec2(k as f32 / sides as f32 * around, share * self.height / 3.4);
                geometry.vertex(position, normal, uv, tint(color, light(position.y) * hollow));
            }
        }
        geometry.weave(first, sides as u32 + 1, rings as u32);
    }

    /// How far a buttress stands out in a direction, from 0 to 1, and how this changes with the angle.
    fn bulge(&self, direction: Vec2) -> (f32, f32) {
        let angle = (libm::atan2f(direction.y, direction.x) - self.turn) * self.roots as f32;
        let wave = 0.5 + 0.5 * libm::cosf(angle);
        let (mut bulge, mut slope) = (1.0, -0.5 * libm::sinf(angle) * self.roots as f32);
        for _ in 0..self.blades - 1 {
            bulge *= wave;
        }
        slope *= bulge * self.blades as f32;
        (bulge * wave, slope)
    }

    /// Draws one branch.
    pub fn draw_branch(
        &self,
        branch: &Branch,
        geometry: &mut Geometry,
        moss: (Vec3, f32),
        light: impl Fn(f32) -> f32,
        level: &Level,
    ) {
        let (sides, rings) = level.branch;
        let large = usize::from(branch.radius > 0.5);
        let ring = |i: usize| {
            let share = i as f32 / (rings - 1) as f32;
            Ring {
                center: branch.point(share),
                radius: branch.radius_at(share),
                v: share * branch.length / 2.5,
            }
        };
        let mut points = [ring(0); 16];
        let rings = rings.min(points.len());
        for (i, point) in points.iter_mut().enumerate().take(rings) {
            *point = ring(i);
        }
        geometry.tube(
            &points[..rings],
            sides + 3 * large,
            1.0 + large as f32,
            |position, normal| {
                let mossy = moss.1 * (0.15 + normal.y).clamp(0.0, 1.0);
                tint(
                    self.bark.lerp(moss.0, mossy),
                    light(position.y) * (0.68 + 0.3 * normal.y),
                )
            },
        );
    }
}
