//! The leaves of a tree. A forest has hundreds of thousands of leafy shoots, and most of them are never seen. So a tree only remembers which
//! of its branches bear leaves. They come out when somebody asks for them first, and they are the same whoever asks and when.

use std::ops::Deref;
use std::sync::{Arc, OnceLock};

use glam::Vec3;
use ts_core::Rng;

use super::{Branch, aside};
use crate::ways::Around;

/// Above this height a tree has fewer and larger leaves, because nobody comes close to them.
const CROWN: f32 = 24.0;
/// How far apart the shoots on a branch are, as a share of their length.
const APART: f32 = 0.42;
/// Length of the longest shoot, compared with the usual one: see `leaf_out`.
const LONGEST: f32 = 1.3 * 1.05;

/// A leafy shoot: where it grows out of the wood, and which way and how far it reaches.
#[derive(Clone, Copy, Debug)]
pub struct Twig {
    pub from: Vec3,
    pub way: Vec3,
    /// Belongs to a crown high above, where fewer and larger cards do.
    pub is_crown: bool,
    /// How much light the leaves above leave to it: 255 is all.
    pub light: u8,
}

impl Twig {
    /// A shoot of a tree whose foot is at this height.
    pub(super) fn new(from: Vec3, way: Vec3, foot: f32) -> Self {
        Self {
            from,
            way,
            is_crown: from.y - foot > CROWN,
            light: u8::MAX,
        }
    }
}

/// How steeply a shoot rises, from one random number between 0 and 1: one in three points upwards, and some hang. If all of them pointed to
/// the side, the leaves of a branch would be a flat pad.
fn rise(chance: f32) -> f32 {
    match chance {
        ..0.16 => -0.95 + 3.0 * chance,
        ..0.66 => -0.2 + 1.2 * (chance - 0.16),
        _ => 0.85 + 2.4 * (chance - 0.66),
    }
}

/// Lets the light into a crown from above: every shoot takes some of it from all that are below. So it is dark between and under the leaves,
/// and bright on top and outside: in the whole crown, and also in the bush of leaves on a single branch.
fn light_up(twigs: &mut [Twig]) {
    /// How much one shoot takes from those below it.
    const TAKES: f32 = 0.12;
    let size = twigs.iter().map(|twig| twig.way.length()).sum::<f32>() / twigs.len().max(1) as f32;
    let middle = |twig: &Twig| twig.from + twig.way * 0.6;
    let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
    for at in twigs.iter().map(middle) {
        (low, high) = (low.min(at), high.max(at));
    }
    // Columns as wide as a shoot is long, with an empty one on every side.
    let columns = |length: f32| (length / size.max(0.1)) as usize;
    let row = columns(high.x - low.x) + 3;
    let mut shoots = vec![0.0_f32; row * (columns(high.z - low.z) + 3)];
    // Millimetres from the top, and the number of the shoot.
    let below = |twig: &Twig| ((high.y - middle(twig).y) * 1000.0) as u64;
    let mut order: Vec<u64> = twigs
        .iter()
        .zip(0..)
        .map(|(twig, index)| below(twig) << 32 | index)
        .collect();
    order.sort_unstable();
    for number in order {
        let twig = &mut twigs[number as u32 as usize];
        let at = middle(twig) - low;
        let column = (columns(at.z) + 1) * row + columns(at.x) + 1;
        let beside = shoots[column - 1] + shoots[column + 1] + shoots[column - row] + shoots[column + row];
        twig.light = (255.0 / (1.0 + TAKES * (shoots[column] + 0.25 * beside))) as u8;
        shoots[column] += 1.0;
    }
}

/// A branch that bears leaves.
#[derive(Clone, Debug)]
pub(super) struct Bough {
    /// Its index in the tree.
    branch: usize,
    /// Length of a shoot.
    shoot: f32,
    /// Share of the branch that is bare.
    bare: f32,
    /// From here on the numbers of its leaves come out of the stream of the tree.
    rng: Rng,
}

impl Bough {
    /// Passes over the numbers of its leaves in the stream of the tree, so that the wood grows on as if they were out.
    pub fn new(index: usize, branch: &Branch, shoot: f32, bare: f32, rng: &mut Rng) -> Self {
        let bough = Self {
            branch: index,
            shoot,
            bare,
            rng: rng.clone(),
        };
        // One for the side on which they begin, five for each shoot, and three for the one at the end: see `leaf_out`.
        for _ in 0..5 * bough.count(branch) + 4 {
            rng.bits();
        }
        bough
    }

    /// Shoots along the branch. One more grows at its end.
    fn count(&self, branch: &Branch) -> usize {
        libm::ceilf(branch.length * (1.0 - self.bare) / (APART * self.shoot)).max(2.0) as usize
    }

    /// Covers the branch with shoots: alternately on both sides, closer together than they are long, and one at its end. Returns what is left
    /// of the stream.
    fn leaf_out(&self, branch: &Branch, mut add: impl FnMut(Vec3, Vec3)) -> Rng {
        let (count, bare, mut rng) = (self.count(branch), self.bare, self.rng.clone());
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
                    + Vec3::Y * rise(rng.unit())
            };
            side = -side;
            // Those near the trunk are older and longer.
            let length = self.shoot * rng.range(0.7, 1.3) * (1.05 - 0.32 * share);
            add(branch.point(share), way.normalize_or(along) * length);
        }
        rng
    }

    /// Nothing of its leaves is higher.
    fn top(&self, branch: &Branch) -> f32 {
        branch.highest() + LONGEST * self.shoot
    }
}

/// Whether leaves here would hang into a way.
pub(super) fn is_clear(from: Vec3, way: Vec3, around: &Around) -> bool {
    let (middle, radius) = (from + way * 0.55, 0.55 * way.length());
    around.is_clear(middle, radius + 1.0, radius + 0.3)
}

/// All leafy shoots of a tree, as a list. Whoever looks into it for the first time makes them come out, which takes a while:
/// [`Forest::leaf_out`](crate::Forest::leaf_out) does it when it suits, and [`Forest::top`](crate::Forest::top) says how high they are without.
#[derive(Clone, Debug, Default)]
pub struct Twigs {
    branches: Arc<[Branch]>,
    boughs: Box<[Bough]>,
    /// Those that are there from the beginning.
    first: Box<[Twig]>,
    around: Around,
    /// Height of the foot of the tree.
    foot: f32,
    top: f32,
    out: OnceLock<Box<[Twig]>>,
}

impl Twigs {
    pub(super) fn new(
        branches: Arc<[Branch]>,
        boughs: Vec<Bough>,
        first: Vec<Twig>,
        around: Around,
        foot: f32,
    ) -> Self {
        let mut twigs = Self {
            branches,
            boughs: boughs.into(),
            first: first.into(),
            around,
            foot,
            ..Self::default()
        };
        let boughs = twigs
            .boughs
            .iter()
            .map(|bough| bough.top(&twigs.branches[bough.branch]));
        let first = twigs.first.iter().map(|twig| twig.from.y + twig.way.length());
        twigs.top = boughs.chain(first).fold(f32::MIN, f32::max);
        twigs
    }

    /// Whether somebody has already looked at them.
    pub fn are_out(&self) -> bool {
        self.out.get().is_some()
    }

    /// Whether the tree is alive.
    pub fn is_green(&self) -> bool {
        self.boughs.len() + self.first.len() > 0
    }

    /// No leaf is higher. The lowest number if there is none.
    pub fn top(&self) -> f32 {
        self.top
    }

    /// How many are still to come out. A few less will, because they would hang into a way.
    pub(crate) fn to_come(&self) -> usize {
        if self.are_out() {
            return 0;
        }
        let of_boughs = self
            .boughs
            .iter()
            .map(|bough| bough.count(&self.branches[bough.branch]) + 1);
        of_boughs.sum::<usize>() + self.first.len()
    }

    fn come_out(&self) -> Box<[Twig]> {
        let mut twigs = Vec::with_capacity(self.to_come());
        for bough in &self.boughs {
            bough.leaf_out(&self.branches[bough.branch], |from, way| {
                if is_clear(from, way, &self.around) {
                    twigs.push(Twig::new(from, way, self.foot));
                }
            });
        }
        twigs.extend_from_slice(&self.first);
        light_up(&mut twigs);
        twigs.into()
    }
}

impl Deref for Twigs {
    type Target = [Twig];

    fn deref(&self) -> &[Twig] {
        self.out.get_or_init(|| self.come_out())
    }
}

impl<'a> IntoIterator for &'a Twigs {
    type Item = &'a Twig;
    type IntoIter = std::slice::Iter<'a, Twig>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;

    /// If it passed over more or fewer numbers than the leaves take, every tree would change with its leaves.
    #[test]
    fn a_bough_passes_over_exactly_the_numbers_of_its_leaves() {
        let mut rng = Rng::new(9, "test");
        for index in 0..500 {
            let branch = Branch {
                from: Vec3::ZERO,
                direction: rng.heading(),
                length: rng.range(0.4, 20.0),
                rise: rng.range(-1.0, 6.0),
                bend: rng.range(-1.0, 1.0),
                radius: 0.2,
                winding: Vec2::new(rng.range(0.0, 0.5), rng.range(0.0, 6.0)),
                on: None,
            };
            let mut stream = rng.clone();
            let bough = Bough::new(index, &branch, rng.range(0.5, 3.5), rng.range(0.1, 0.45), &mut stream);
            let (mut shoots, mut highest) = (0, f32::MIN);
            let left = bough.leaf_out(&branch, |from, way| {
                (shoots, highest) = (shoots + 1, highest.max(from.y + way.length()));
            });
            assert_eq!(left, stream, "{shoots} shoots");
            assert_eq!(shoots, bough.count(&branch) + 1);
            assert!(bough.top(&branch) >= highest);
        }
    }
}
