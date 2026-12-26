//! How trees grow: around the ways of the heroes, which their trunks, branches and leaves leave free.

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use glam::{Vec2, Vec3, vec2};
use ts_core::Rng;
use ts_routes::{Stop, Swing};
use ts_worldgen::{HEART_ROOTS, Land, Look};

use super::leaves::{Bough, Twig, Twigs, is_clear};
use super::{Branch, Hut, MOST_ROOTS, Tree, aside, heading};
use crate::ways::{Around, Paths};

/// Free space between a solid branch and whoever swings past it. The rule asks for 1.2 m.
const FREE: f32 = 1.45;
/// Where only bodies count, and no vine.
const NO_VINE: f32 = f32::MIN;

/// So far from its foot a tree looks for ways: as far as its longest leaves can hang, with the free space around them. A test measures
/// whether that is enough. A small one looks as far as this share of its height, and a bit.
const HEART: f32 = 34.0;
const GIANT: f32 = 20.0;
const SMALL: (f32, f32) = (0.6, 1.8);
const SNAG: f32 = 10.0;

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

/// A tree while it grows.
pub(crate) struct Sapling {
    tree: Tree,
    branches: Vec<Branch>,
    boughs: Vec<Bough>,
    /// The shoots that do not grow out of a bough.
    twigs: Vec<Twig>,
    around: Around,
}

impl Hut {
    /// Whether it leaves the ways free: the round ends of its solid as well.
    fn is_clear(&self, around: &Around) -> bool {
        let free = self.radius + 1.0;
        around.is_empty() || (-3..=5).all(|step| around.is_clear(self.floor + Vec3::Y * step as f32, free + FREE, free))
    }
}

impl Branch {
    /// Whether nobody on a way touches it, and no vine that swings, and whether it leaves the arenas free.
    fn is_clear(&self, around: &Around) -> bool {
        (0..=10).all(|i| {
            let share = i as f32 / 10.0;
            let (point, radius) = (self.point(share), self.radius_at(share));
            around.is_beside_arenas(point, radius) && (around.is_empty() || around.is_clear(point, FREE + radius, 0.4))
        })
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
            branches: Arc::default(),
            twigs: Twigs::default(),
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

    /// Turns the roots so that a direction lies in the middle between two of them.
    fn keep_free(&mut self, direction: Vec2) {
        self.turn = libm::atan2f(direction.y, direction.x) + PI / self.roots.max(1) as f32;
    }

    /// Leans as given, unless the trunk would come too close to a way then: its foot has enough room, so it stands upright.
    fn lean_by(&mut self, lean: Vec2, around: &Around) {
        self.lean = lean;
        let is_clear = around.is_empty()
            || (0..=16).all(|i| {
                let share = i as f32 / 16.0;
                around.is_clear(self.point(share), FREE + self.radius_at(share), NO_VINE)
            });
        if !is_clear {
            self.lean = Vec2::ZERO;
        }
    }

    /// The tree that carries a platform. It stands upright, and its branches leave the ways free. The vines that it has to
    /// [hold](Sapling::hold) come later.
    pub(crate) fn carrier(
        land: &Land,
        paths: &Paths,
        index: usize,
        heart_height: Option<f32>,
        look: &Look,
        rng: &mut Rng,
    ) -> Sapling {
        let stop: &Stop = &paths.routes.stops[index];
        let at = vec2(stop.foot.x, stop.foot.z);
        let (low, high) = land.data.trees.carrier;
        let height = heart_height.unwrap_or_else(|| rng.range(low, high));
        // The trunk has its agreed radius below the platform.
        let mut tree = Self::trunk(land, at, stop.trunk * 1.04, height, look, rng);
        tree.lean *= 0.15;
        let ladder = paths.routes.ladders.iter().find(|ladder| ladder.stop == index);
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
        let around = paths.around(at, if tree.is_walled { HEART } else { GIANT });
        let mut sapling = Sapling::new(tree, around);
        sapling.grow_branches(lowest, look, rng);
        sapling
    }

    pub(crate) fn giant(land: &Land, paths: &Paths, at: Vec2, look: &Look, rng: &mut Rng) -> Self {
        let around = paths.around(at, GIANT);
        let radius = rng.range(0.8, 1.5) * look.stout;
        let (low, high) = land.data.trees.giant;
        let height = rng.range(low, high);
        let mut tree = Self::trunk(land, at, radius, height, look, rng);
        tree.lean_by(tree.lean, &around);
        tree.take_root(4 + rng.below(3), rng);
        if rng.chance(look.huts) {
            let hut = Hut {
                floor: tree.point(rng.range(5.6, 9.0) / height),
                radius: radius + rng.range(1.2, 1.6),
                height: 2.3,
                turn: rng.range(0.0, TAU),
            };
            tree.hut = Some(hut).filter(|hut| hut.is_clear(&around));
        }
        let lowest = rng.range(6.5, 10.0);
        let lowest = tree
            .hut
            .map_or(lowest, |hut| hut.floor.y - tree.foot.y + hut.height + Hut::ROOF + 0.8);
        let mut sapling = Sapling::new(tree, around);
        sapling.grow_branches(lowest, look, rng);
        sapling.grown()
    }

    /// Something between a sapling and a tree of the second storey: a thin trunk with many branches, the longest of them below the middle
    /// of its crown.
    pub(crate) fn small(land: &Land, paths: &Paths, at: Vec2, look: &Look, rng: &mut Rng) -> Self {
        let (low, high) = land.data.trees.small;
        let height = rng.range(low, high);
        let around = paths.around(at, SMALL.0 * height + SMALL.1);
        let mut tree = Self::trunk(land, at, height * rng.range(0.012, 0.019), height, look, rng);
        tree.lean_by(tree.lean * 2.0, &around);
        tree.flare = 0.4;
        let mut sapling = Sapling::new(tree, around);
        let count = 8 + (0.4 * height) as usize;
        let (first, spread) = (rng.range(0.2, 0.42), height * rng.range(0.17, 0.27));
        let mut turn = rng.range(0.0, TAU);
        for i in 0..count {
            turn += 2.4 + rng.range(-0.5, 0.5);
            let way = (i as f32 + rng.range(0.0, 0.8)) / count as f32;
            let share = first + (0.97 - first) * way;
            let length = spread * libm::sinf(PI * (0.22 + 0.68 * way)) * rng.range(0.65, 1.2);
            let branch = Branch {
                from: sapling.tree.point(share),
                direction: heading(turn),
                length,
                rise: length * (0.1 + 0.75 * way + rng.range(-0.1, 0.3)),
                bend: length * rng.range(-0.25, 0.25),
                radius: 0.45 * sapling.tree.radius_at(share),
                winding: vec2(0.05 * length, rng.range(0.0, TAU)),
                on: None,
            };
            let leafy = Leafy {
                shoot: look.leafy * (0.75 + 0.022 * height),
                bare: rng.range(0.2, 0.4),
                forks: usize::from(length > 2.4),
            };
            sapling.add_branch(branch, Some(leafy), rng);
        }
        sapling.close_top(4, look.leafy * 1.1, rng);
        sapling.grown()
    }

    /// A dead trunk with a few stumps of branches.
    pub(crate) fn snag(land: &Land, paths: &Paths, at: Vec2, look: &Look, rng: &mut Rng) -> Self {
        let around = paths.around(at, SNAG);
        let (low, high) = land.data.trees.snag;
        let height = rng.range(low, high);
        let mut tree = Self::trunk(land, at, rng.range(0.28, 0.55), height, look, rng);
        tree.lean_by(tree.lean * 2.6, &around);
        tree.bark = tree.bark.lerp(Vec3::new(0.62, 0.58, 0.52), 0.55);
        let mut sapling = Sapling::new(tree, around);
        for _ in 0..3 + rng.below(4) {
            let direction = rng.heading();
            let share = rng.range(0.35, 0.95);
            let length = rng.range(1.0, 3.4);
            let branch = Branch {
                from: sapling.tree.point(share),
                direction,
                length,
                rise: rng.range(0.4, 2.2),
                bend: rng.range(-0.9, 0.9),
                radius: sapling.tree.radius_at(share) * rng.range(0.25, 0.42),
                winding: vec2(0.05 * length, rng.range(0.0, TAU)),
                on: None,
            };
            sapling.add_branch(branch, None, rng);
        }
        sapling.grown()
    }
}

impl Sapling {
    fn new(tree: Tree, around: Around) -> Self {
        Self {
            tree,
            branches: Vec::new(),
            boughs: Vec::new(),
            twigs: Vec::new(),
            around,
        }
    }

    /// The finished tree.
    pub fn grown(self) -> Tree {
        let Self {
            tree,
            branches,
            boughs,
            twigs,
            around,
        } = self;
        let branches: Arc<[Branch]> = branches.into();
        Tree {
            twigs: Twigs::new(branches.clone(), boughs, twigs, around, tree.foot.y),
            branches,
            ..tree
        }
    }

    /// Long branches from the lowest height upwards, and steep limbs that spread the crown.
    fn grow_branches(&mut self, lowest: f32, look: &Look, rng: &mut Rng) {
        let is_heart = self.tree.is_walled;
        let count = if is_heart { 17 } else { 9 };
        let first = (lowest / self.tree.height).max(if is_heart { 0.36 } else { 0.0 });
        let mut turn = rng.range(0.0, TAU);
        for i in 0..count {
            let share = first + (0.76 - first) * (i as f32 + rng.range(0.0, 0.7)) / count as f32;
            // Another direction may be free where this one is not.
            for _ in 0..4 {
                turn += 2.4 + rng.range(-0.5, 0.5);
                let (length, rise, radius) = if is_heart {
                    (rng.range(14.0, 23.0), rng.range(2.5, 7.0), rng.range(0.55, 0.95))
                } else {
                    let radius = self.tree.radius_at(share).min(1.3) * rng.range(0.20, 0.30);
                    (rng.range(4.5, 9.5), rng.range(0.6, 3.6), radius)
                };
                let branch = Branch {
                    from: self.tree.point(share),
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
                if self.add_branch(branch, Some(leafy), rng) {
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
                from: self.tree.point(share),
                direction: heading(turn),
                length,
                rise: length * rng.range(0.4, 1.0),
                bend: length * rng.range(-0.2, 0.2),
                radius: 0.5 * self.tree.radius_at(share),
                winding: vec2(0.05 * length, rng.range(0.0, TAU)),
                on: None,
            };
            let leafy = Leafy {
                shoot: look.leafy * if is_heart { 3.4 } else { 2.3 },
                bare: rng.range(0.2, 0.4),
                forks: 2,
            };
            self.add_branch(branch, Some(leafy), rng);
        }
        self.close_top(6, look.leafy * if is_heart { 3.4 } else { 2.3 }, rng);
    }

    /// The branch from which a vine hangs.
    pub fn hold(&mut self, swing: &Swing, look: &Look, rng: &mut Rng) {
        /// Where along the branch the vine is tied.
        const TIED: f32 = 0.9;
        let tree = &self.tree;
        let way = (swing.anchor - tree.foot).with_y(0.0);
        let mut branch = Branch {
            from: tree.foot,
            direction: way.normalize_or(Vec3::X),
            length: way.length() / TIED,
            rise: rng.range(1.4, 2.4),
            bend: 0.0,
            radius: 0.34,
            winding: Vec2::ZERO,
            on: None,
        };
        let height = swing.anchor.y - (branch.rise * TIED - branch.droop() * TIED * TIED) - tree.foot.y;
        branch.from = tree.point(height / tree.height);
        let way = way - (branch.from - tree.foot).with_y(0.0);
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
                light: u8::MAX,
            });
        }
        self.branches.push(branch);
    }

    /// Adds a branch with its side branches and leaves, unless it is in the way of somebody.
    fn add_branch(&mut self, branch: Branch, leafy: Option<Leafy>, rng: &mut Rng) -> bool {
        if !branch.is_clear(&self.around) {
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
            if fork.length > 0.8 * leafy.shoot && fork.is_clear(&self.around) {
                let fork_index = self.branches.len();
                self.boughs.push(Bough::new(fork_index, &fork, leafy.shoot, 0.12, rng));
                self.branches.push(fork);
            }
        }
        self.boughs
            .push(Bough::new(index, &branch, leafy.shoot, leafy.bare, rng));
        true
    }

    /// Hides the end of the trunk in leaves.
    fn close_top(&mut self, count: usize, shoot: f32, rng: &mut Rng) {
        for _ in 0..count {
            let way = rng.heading() * rng.range(0.2, 1.0) + Vec3::Y * rng.range(0.5, 1.0);
            let from = self.tree.point(rng.range(0.94, 1.0));
            let way = way.normalize() * (shoot * rng.range(0.8, 1.15));
            if is_clear(from, way, &self.around) {
                self.twigs.push(Twig::new(from, way, self.tree.foot.y));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ts_worldgen::WorldData;

    use crate::forest::Forest;

    use super::*;

    /// Whoever looks for ways only as far as here must not grow farther. Trees that stand far from all ways show how far they grow.
    #[test]
    fn no_tree_grows_farther_than_it_has_looked() {
        let forest = Forest::grow(WorldData::of_the_game());
        let mut most = [0.0f32; 4];
        for tree in forest.cells.iter().flat_map(|cell| &cell.trees) {
            let from_foot = |point: Vec3| (point - tree.foot).with_y(0.0).length();
            let trunk = (0..=16).map(|i| i as f32 / 16.0);
            let trunk = trunk.map(|share| from_foot(tree.point(share)) + FREE + tree.radius_at(share));
            // Those that hold a vine have been given their place.
            let branches = tree.branches.iter().filter(|branch| branch.winding != Vec2::ZERO);
            let wood = branches.flat_map(|branch| {
                let shares = (0..=10).map(|i| i as f32 / 10.0);
                shares.map(|share| from_foot(branch.point(share)) + FREE + branch.radius_at(share))
            });
            let leaves = tree.twigs.iter().filter(|twig| {
                let holds = |branch: &&Branch| branch.winding == Vec2::ZERO;
                !tree
                    .branches
                    .iter()
                    .filter(holds)
                    .any(|branch| (0..=60).any(|i| branch.point(i as f32 / 60.0).distance(twig.from) < 0.2))
            });
            let leaves = leaves.map(|twig| {
                let radius = 0.55 * twig.way.length();
                from_foot(twig.from + twig.way * 0.55) + radius + 1.0
            });
            let needed = trunk.chain(wood).chain(leaves).fold(0.0, f32::max);
            let (kind, looked) = match tree {
                tree if tree.is_walled => (0, HEART),
                tree if tree.is_giant() => (1, GIANT),
                tree if tree.twigs.is_green() => (2, SMALL.0 * tree.height + SMALL.1),
                _ => (3, SNAG),
            };
            most[kind] = most[kind].max(needed / looked);
        }
        println!("shares of what they have looked at: great tree, giants, small ones, dead ones: {most:?}");
        assert!(most.iter().all(|share| (0.5..0.97).contains(share)), "{most:?}");
    }
}
