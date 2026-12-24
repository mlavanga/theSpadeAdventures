//! Living bodies: many round pieces that melt into each other, as muscles do under a skin.
//!
//! The pieces form a field of distances. Its surface becomes a mesh, with finer cells where a face or a hand needs them. Shade in
//! folds and the bones of every point follow from the same field.

use bevy::prelude::*;

use crate::maths;
use crate::shape::{Hold, Look, Point, Shape};

#[derive(Clone, Copy, Debug)]
enum Form {
    /// From one ball to another.
    Limb { a: Vec3, b: Vec3, ra: f32, rb: f32 },
    /// An ellipsoid.
    Egg { center: Vec3, half: Vec3, back: Quat },
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    form: Form,
    bone: u16,
    /// How softly it melts into what is there already, in metres.
    melt: f32,
    is_hole: bool,
}

/// What the painter of a surface gets to know.
pub struct Spot {
    pub at: Vec3,
    pub normal: Vec3,
    /// From 0 in deep folds to 1 in the open.
    pub open: f32,
    /// The bone that holds it most.
    pub bone: usize,
}

#[derive(Default)]
pub struct Clay {
    pieces: Vec<Piece>,
    melt: f32,
    /// Unevenness of the skin.
    rough: Option<fn(Vec3) -> f32>,
}

/// Samples along the side of a block. Blocks far from the surface are skipped.
const BLOCK: usize = 8;

impl Clay {
    /// `melt` is the usual softness, `rough` moves the skin outwards by some millimetres or centimetres.
    pub fn new(melt: f32, rough: fn(Vec3) -> f32) -> Self {
        Self {
            pieces: Vec::new(),
            melt,
            rough: Some(rough),
        }
    }

    fn push(&mut self, bone: usize, form: Form) -> &mut Self {
        self.pieces.push(Piece {
            form,
            bone: bone as u16,
            melt: self.melt,
            is_hole: false,
        });
        self
    }

    pub fn limb(&mut self, bone: usize, a: Vec3, b: Vec3, ra: f32, rb: f32) -> &mut Self {
        self.push(bone, Form::Limb { a, b, ra, rb })
    }

    /// A muscle: thickest at `at` of its length.
    pub fn muscle(&mut self, bone: usize, a: Vec3, b: Vec3, [ra, rm, rb]: [f32; 3], at: f32) -> &mut Self {
        let middle = a.lerp(b, at);
        self.limb(bone, a, middle, ra, rm).limb(bone, middle, b, rm, rb)
    }

    pub fn egg(&mut self, bone: usize, center: Vec3, half: Vec3, turn: Quat) -> &mut Self {
        let back = turn.inverse();
        self.push(bone, Form::Egg { center, half, back })
    }

    /// Changes the last piece: how softly it melts.
    pub fn melting(&mut self, melt: f32) -> &mut Self {
        if let Some(piece) = self.pieces.last_mut() {
            piece.melt = melt;
        }
        self
    }

    /// Turns the last piece into a hole.
    pub fn as_hole(&mut self) -> &mut Self {
        if let Some(piece) = self.pieces.last_mut() {
            piece.is_hole = true;
        }
        self
    }

    fn field(&self, chosen: &[u16], at: Vec3) -> f32 {
        let mut distance = 1e3;
        for index in chosen {
            let piece = &self.pieces[usize::from(*index)];
            let own = piece.form.distance(at);
            distance = if piece.is_hole {
                -melt(-distance, own, piece.melt)
            } else {
                melt(distance, own, piece.melt)
            };
        }
        maths::rounded(distance - self.rough.map_or(0.0, |rough| rough(at)))
    }

    fn slope(&self, chosen: &[u16], at: Vec3, eps: f32) -> Vec3 {
        // Four corners of a tetrahedron are enough.
        let corners = [
            vec3(1.0, -1.0, -1.0),
            vec3(-1.0, -1.0, 1.0),
            vec3(-1.0, 1.0, -1.0),
            Vec3::ONE,
        ];
        corners
            .iter()
            .map(|corner| *corner * self.field(chosen, at + *corner * eps))
            .sum::<Vec3>()
    }

    /// Bones by nearness. `soft` is the width of the skin that two bones share, in metres.
    fn hold(&self, chosen: &[u16], at: Vec3, soft: f32) -> Hold {
        let mut near: [(f32, u16); 6] = [(f32::MAX, 0); 6];
        for index in chosen {
            let piece = &self.pieces[usize::from(*index)];
            if piece.is_hole {
                continue;
            }
            let distance = piece.form.distance(at);
            if let Some(same) = near
                .iter_mut()
                .find(|(known, bone)| *known < f32::MAX && *bone == piece.bone)
            {
                same.0 = same.0.min(distance);
            } else if let Some(far) = near
                .iter_mut()
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .filter(|far| far.0 > distance)
            {
                *far = (distance, piece.bone);
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut hold = Hold::default();
        for i in 0..4 {
            let share = 1.0 - (near[i].0 - near[0].0) / soft;
            if near[i].0 < f32::MAX && share > 0.0 {
                hold.bones[i] = near[i].1;
                hold.shares[i] = share * share;
            }
        }
        let sum: f32 = hold.shares.iter().sum();
        hold.shares = hold.shares.map(|share| share / sum.max(1e-6));
        hold
    }

    /// Adds the surface between two corners to a shape, in cells of this size. It reaches a little beyond the corners, so that
    /// pieces with a common side close.
    pub fn cast(&self, shape: &mut Shape, low: Vec3, high: Vec3, cell: f32, soft: f32, paint: impl Fn(&Spot) -> Look) {
        let (low, high) = (low - cell, high + cell);
        let size = ((high - low) / cell).ceil().as_uvec3() + 1;
        let (nx, ny, nz) = (size.x as usize, size.y as usize, size.z as usize);
        let place = |x: usize, y: usize, z: usize| low + vec3(x as f32, y as f32, z as f32) * cell;
        let index = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
        let mut values = vec![1.0_f32; nx * ny * nz];

        // Blocks with the pieces that matter in them.
        let blocks = [nx, ny, nz].map(|n| n.div_ceil(BLOCK));
        let block = |x: usize, y: usize, z: usize| (z / BLOCK * blocks[1] + y / BLOCK) * blocks[0] + x / BLOCK;
        let everything: Vec<u16> = (0..self.pieces.len() as u16).collect();
        let mut chosen: Vec<Vec<u16>> = vec![Vec::new(); blocks.iter().product()];
        let reach = 0.5 * (BLOCK as f32 + 1.0) * cell * 3.0_f32.sqrt();
        for bz in 0..blocks[2] {
            for by in 0..blocks[1] {
                for bx in 0..blocks[0] {
                    let (x, y, z) = (bx * BLOCK, by * BLOCK, bz * BLOCK);
                    let middle = place(x, y, z) + Vec3::splat(0.5 * (BLOCK as f32 - 1.0) * cell);
                    let distance = self.field(&everything, middle);
                    let is_near = distance.abs() < 1.5 * reach + 0.1;
                    if is_near {
                        let list = &mut chosen[block(x, y, z)];
                        // Shade looks a little farther than the block.
                        let limit = 2.0 * reach + 0.25 + 2.0 * self.melt;
                        list.extend(
                            everything
                                .iter()
                                .filter(|i| self.pieces[usize::from(**i)].form.distance(middle) < limit),
                        );
                    }
                    for z in z..(z + BLOCK).min(nz) {
                        for y in y..(y + BLOCK).min(ny) {
                            for x in x..(x + BLOCK).min(nx) {
                                values[index(x, y, z)] = if is_near {
                                    self.field(&chosen[block(x, y, z)], place(x, y, z))
                                } else {
                                    distance
                                };
                            }
                        }
                    }
                }
            }
        }

        // One point in every cell that the surface passes through.
        let mut ids = vec![u32::MAX; nx * ny * nz];
        for z in 0..nz - 1 {
            for y in 0..ny - 1 {
                for x in 0..nx - 1 {
                    let corner = |i: usize| (x + (i & 1), y + (i >> 1 & 1), z + (i >> 2));
                    let value = |i: usize| {
                        let (x, y, z) = corner(i);
                        values[index(x, y, z)]
                    };
                    let inside = (0..8).filter(|i| value(*i) < 0.0).count();
                    if inside == 0 || inside == 8 {
                        continue;
                    }
                    let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                    for (a, b) in EDGES {
                        let (from, to) = (value(a), value(b));
                        if (from < 0.0) != (to < 0.0) {
                            let ((ax, ay, az), (bx, by, bz)) = (corner(a), corner(b));
                            sum += place(ax, ay, az).lerp(place(bx, by, bz), from / (from - to));
                            count += 1.0;
                        }
                    }
                    let list = &chosen[block(x, y, z)];
                    let mut at = sum / count;
                    let start = at;
                    for _ in 0..2 {
                        let slope = self.slope(list, at, 0.3 * cell).normalize_or_zero();
                        at -= slope * self.field(list, at).clamp(-0.5 * cell, 0.5 * cell);
                    }
                    at = start + (at - start).clamp_length_max(0.6 * cell);
                    let normal = self.slope(list, at, 0.004).normalize_or(Vec3::Y);
                    let open = [(0.03, 0.4), (0.08, 0.35), (0.2, 0.25)]
                        .iter()
                        .map(|(far, weight)| weight * (self.field(list, at + normal * *far) / far).clamp(0.0, 1.0))
                        .sum();
                    let hold = self.hold(list, at, soft);
                    let bone = usize::from(hold.bones[0]);
                    let look = paint(&Spot { at, normal, open, bone });
                    ids[index(x, y, z)] = shape.point(Point { at, normal, look, hold });
                }
            }
        }

        // One square around every edge that the surface cuts.
        for z in 1..nz - 1 {
            for y in 1..ny - 1 {
                for x in 1..nx - 1 {
                    let here = values[index(x, y, z)] < 0.0;
                    let around = [
                        (values[index(x + 1, y, z)], [(0, 0, 0), (0, 1, 0), (0, 1, 1), (0, 0, 1)]),
                        (values[index(x, y + 1, z)], [(0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)]),
                        (values[index(x, y, z + 1)], [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)]),
                    ];
                    for (there, cells) in around {
                        if here != (there < 0.0) {
                            let corners = cells.map(|(dx, dy, dz)| ids[index(x - dx, y - dy, z - dz)]);
                            if corners.iter().all(|id| *id != u32::MAX) {
                                shape.quad(corners);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The point of the surface below or beside a place, for things that are put on: eyes, moss, mushrooms.
    pub fn surface(&self, from: Vec3, toward: Vec3) -> (Vec3, Vec3) {
        let everything: Vec<u16> = (0..self.pieces.len() as u16).collect();
        let way = toward.normalize_or(Vec3::NEG_Y);
        let mut at = from;
        for _ in 0..40 {
            at += way * self.field(&everything, at).clamp(-0.1, 0.1) * 0.8;
        }
        (at, self.slope(&everything, at, 0.01).normalize_or(-way))
    }
}

#[cfg(test)]
impl Clay {
    /// Holes in a mesh of this clay: places that it leaves out, and borders of its pieces that no other piece covers.
    pub fn holes(&self, mesh: &Shape) -> Vec<Vec3> {
        use std::collections::BTreeMap;
        // Which piece every point belongs to: the lowest point that it is joined to.
        let mut piece: Vec<usize> = (0..mesh.points.len()).collect();
        fn first(piece: &mut [usize], mut i: usize) -> usize {
            while piece[i] != i {
                piece[i] = piece[piece[i]];
                i = piece[i];
            }
            i
        }
        let mut edges: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for [a, b, c] in &mesh.triangles {
            for (a, b) in [(*a, *b), (*b, *c), (*c, *a)] {
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
                let (a, b) = (first(&mut piece, a as usize), first(&mut piece, b as usize));
                piece[a.max(b)] = a.min(b);
            }
        }
        let at = |i: u32| mesh.points[i as usize].at;
        // Points all over the triangles.
        const N: usize = 5;
        let mut skin: Vec<(Vec3, usize)> = Vec::new();
        for [a, b, c] in &mesh.triangles {
            let own = first(&mut piece, *a as usize);
            for i in 0..=N {
                for k in 0..=N - i {
                    let (u, v) = (i as f32 / N as f32, k as f32 / N as f32);
                    skin.push((at(*a) * (1.0 - u - v) + at(*b) * u + at(*c) * v, own));
                }
            }
        }
        let mut whole = Shape::default();
        self.cast(
            &mut whole,
            vec3(-2.0, -0.5, -1.5),
            vec3(2.0, 3.0, 1.6),
            0.07,
            0.1,
            |_| Look::new([0; 3], 1.0, 0.0),
        );
        let is_covered = |from: Vec3, reach: f32, other_than: usize| {
            skin.iter()
                .any(|(at, own)| *own != other_than && at.distance_squared(from) < reach * reach)
        };
        let mut holes: Vec<Vec3> = whole.points.iter().map(|point| point.at).collect();
        holes.retain(|at| !is_covered(*at, 0.11, usize::MAX));
        for ((a, b), _) in edges.iter().filter(|(_, count)| **count == 1) {
            let middle = at(*a).midpoint(at(*b));
            // Beside triangles without an area, which are left out, there are tiny ones.
            if at(*a).distance(at(*b)) > 0.01 && !is_covered(middle, 0.045, first(&mut piece, *a as usize)) {
                holes.push(middle);
            }
        }
        holes
    }
}

/// Corners of a cell that are joined by its edges, numbered by their bits: x, y, z.
const EDGES: [(usize, usize); 12] = [
    (0, 1),
    (2, 3),
    (4, 5),
    (6, 7),
    (0, 2),
    (1, 3),
    (4, 6),
    (5, 7),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

impl Form {
    fn distance(&self, at: Vec3) -> f32 {
        match *self {
            Self::Limb { a, b, ra, rb } => {
                let along = b - a;
                let share = ((at - a).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0);
                at.distance(a + along * share) - ra.lerp(rb, share)
            }
            Self::Egg { center, half, back } => {
                let at = back * (at - center);
                let (near, far) = ((at / half).length(), (at / (half * half)).length());
                if far < 1e-6 {
                    -half.min_element()
                } else {
                    near * (near - 1.0) / far
                }
            }
        }
    }
}

/// The smaller of two distances with a soft transition.
fn melt(a: f32, b: f32, soft: f32) -> f32 {
    let share = (soft - (a - b).abs()).max(0.0) / soft;
    a.min(b) - share * share * soft * 0.25
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_becomes_a_closed_round_mesh() {
        let mut clay = Clay::new(0.05, |_| 0.0);
        // Not a multiple of the cells, so no point lies exactly on the surface.
        clay.limb(3, Vec3::ZERO, Vec3::Y * 1e-4, 0.47, 0.47);
        let mut shape = Shape::default();
        clay.cast(&mut shape, Vec3::splat(-0.7), Vec3::splat(0.7), 0.1, 0.1, |spot| {
            assert!(spot.open > 0.9 && spot.bone == 3);
            Look::new([255; 3], 1.0, 0.0)
        });
        for point in &shape.points {
            assert!((point.at.length() - 0.47).abs() < 0.01, "{}", point.at);
            assert!(point.normal.dot(point.at.normalize()) > 0.98);
        }
        // Euler: a closed surface without holes has two more points and faces than edges.
        let (points, faces) = (shape.points.len() as i64, shape.triangles.len() as i64);
        assert_eq!(points - 3 * faces / 2 + faces, 2);
        for [a, b, c] in &shape.triangles {
            let [a, b, c] = [a, b, c].map(|i| shape.points[*i as usize].at);
            assert!((b - a).cross(c - a).dot(a + b + c) > 0.0, "turned inside out");
        }
    }

    #[test]
    fn two_bones_share_the_skin_between_them() {
        let mut clay = Clay::new(0.1, |_| 0.0);
        clay.limb(1, Vec3::ZERO, Vec3::X, 0.2, 0.2)
            .limb(2, Vec3::X, Vec3::X * 2.0, 0.2, 0.2);
        let all = [0, 1];
        assert_eq!(clay.hold(&all, vec3(0.2, 0.2, 0.0), 0.2).shares[0], 1.0);
        let middle = clay.hold(&all, vec3(1.0, 0.2, 0.0), 0.2);
        assert!((middle.shares[0] - 0.5).abs() < 0.01 && middle.bones[0] != middle.bones[1]);
    }
}
