//! Builders for meshes. They use scalar arithmetic and `libm` only, so every machine gets the same bits.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};
use ts_worldgen::Leaf;

/// Colour times baked shade. Everything is opaque, so on cards the last number says which picture they show: see [`Leaf`].
pub type Tint = [u8; 4];

pub fn tint(color: Vec3, light: f32) -> Tint {
    let byte = |value: f32| (value * light * 255.0).clamp(0.0, 255.0) as u8;
    [byte(color.x), byte(color.y), byte(color.z), 255]
}

/// A colour for a card with this picture: the vertex colours carry its number as alpha.
fn dye(leaf: Leaf, [red, green, blue, _]: Tint) -> Tint {
    [red, green, blue, leaf as u8]
}

/// Leafy shoots and plants grow from here in their pictures: a little above the lower edge, in the middle.
const FOOT: f32 = 0.945;

/// Where the drawn part of a picture begins, as a share of its height from above.
fn top(leaf: Leaf) -> f32 {
    match leaf {
        Leaf::Ficus | Leaf::Nettle => 0.05,
        Leaf::Fern => 0.165,
        Leaf::Calathea => 0.15,
        Leaf::Grass => 0.04,
        Leaf::RoundTwig => 0.115,
        Leaf::FeatherTwig => 0.06,
        Leaf::LongTwig => 0.16,
        Leaf::HandTwig | Leaf::Seedling => 0.005,
        Leaf::Bracken => 0.25,
        Leaf::Rosette => 0.095,
        Leaf::Dock => 0.26,
        Leaf::Clover => 0.565,
        Leaf::Reed => 0.18,
        Leaf::Tall => 0.19,
    }
}

/// Triangles with positions, normals, texture coordinates and vertex colours. Builders take places in the forest and store them
/// relative to `origin`.
#[derive(Clone, Default)]
pub struct Geometry {
    pub origin: Vec3,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<Tint>,
    pub indices: Vec<u32>,
}

/// One cross-section of a tube.
#[derive(Clone, Copy, Default)]
pub struct Ring {
    pub center: Vec3,
    pub radius: f32,
    /// Texture coordinate along the tube.
    pub v: f32,
}

/// Most sides of anything round.
const MOST_SIDES: usize = 64;

/// Cosine and sine of evenly spread angles, the first one repeated at the end.
pub(crate) fn circle(sides: usize) -> ([Vec2; MOST_SIDES + 1], usize) {
    let sides = sides.clamp(3, MOST_SIDES);
    let mut points = [Vec2::X; MOST_SIDES + 1];
    for (i, point) in points.iter_mut().enumerate().take(sides).skip(1) {
        let angle = TAU * i as f32 / sides as f32;
        *point = vec2(libm::cosf(angle), libm::sinf(angle));
    }
    (points, sides)
}

/// Two directions across a third one.
pub(crate) fn across(axis: Vec3) -> (Vec3, Vec3) {
    let helper = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let side = axis.cross(helper).normalize_or(Vec3::Z);
    (side, axis.cross(side))
}

impl Geometry {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Size of the mesh in bytes.
    pub fn bytes(&self) -> usize {
        Self::bytes_of(self.end())
    }

    /// Size of a mesh with so many vertices and indices.
    pub fn bytes_of((vertices, indices): (usize, usize)) -> usize {
        let index = if vertices > usize::from(u16::MAX) { 4 } else { 2 };
        vertices * 36 + indices * index
    }

    /// Empties it and keeps its memory for the next mesh.
    pub fn clear(&mut self, origin: Vec3) {
        self.origin = origin;
        self.positions.clear();
        self.normals.clear();
        self.uvs.clear();
        self.colors.clear();
        self.indices.clear();
    }

    /// How many vertices and indices there are so far.
    pub fn end(&self) -> (usize, usize) {
        (self.positions.len(), self.indices.len())
    }

    /// Takes away what came before an [`end`](Self::end) between two steps of drawing.
    pub fn drop_first(&mut self, (vertices, indices): (usize, usize)) {
        self.positions.drain(..vertices);
        self.normals.drain(..vertices);
        self.uvs.drain(..vertices);
        self.colors.drain(..vertices);
        self.indices.drain(..indices);
        self.indices.iter_mut().for_each(|index| *index -= vertices as u32);
    }

    /// Adds everything that another geometry with the same origin got since `start`.
    pub(crate) fn append(&mut self, other: &Self, (vertices, indices): (usize, usize)) {
        let moved = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions[vertices..]);
        self.normals.extend_from_slice(&other.normals[vertices..]);
        self.uvs.extend_from_slice(&other.uvs[vertices..]);
        self.colors.extend_from_slice(&other.colors[vertices..]);
        let indices = other.indices[indices..].iter();
        self.indices
            .extend(indices.map(|index| index - vertices as u32 + moved));
    }

    pub fn vertex(&mut self, position: Vec3, normal: Vec3, uv: Vec2, color: Tint) -> u32 {
        let index = self.positions.len() as u32;
        self.positions.push((position - self.origin).to_array());
        self.normals.push(normal.to_array());
        self.uvs.push(uv.to_array());
        self.colors.push(color);
        index
    }

    /// Joins rows of `width` vertices, the first of which is `first`. Seen from the front, columns run to the right and rows
    /// upwards.
    pub fn weave(&mut self, first: u32, width: u32, rows: u32) {
        for row in 0..rows.saturating_sub(1) {
            for column in 0..width - 1 {
                let a = first + row * width + column;
                let d = a + width;
                self.indices.extend([a, a + 1, d + 1, a, d + 1, d]);
            }
        }
    }

    /// A round tube through `rings`. `color` tints by position and normal.
    pub fn tube(&mut self, rings: &[Ring], sides: usize, repeat_u: f32, color: impl Fn(Vec3, Vec3) -> Tint) {
        let corner = |ring: usize, out: Vec3| (rings[ring].center + out * rings[ring].radius, out);
        self.limb(rings, sides, repeat_u, corner, |_, position, normal| {
            color(position, normal)
        });
    }

    /// A tube of any form: `corner` says where a corner of a ring is and which way the surface looks there, from the number of the ring
    /// and a direction across the tube. `color` tints by the number of the ring, the position and the normal.
    pub(crate) fn limb(
        &mut self,
        rings: &[Ring],
        sides: usize,
        repeat_u: f32,
        corner: impl Fn(usize, Vec3) -> (Vec3, Vec3),
        color: impl Fn(usize, Vec3, Vec3) -> Tint,
    ) {
        let along = |i: usize| {
            let way = rings[(i + 1).min(rings.len() - 1)].center - rings[i.saturating_sub(1)].center;
            way.normalize_or(Vec3::Y)
        };
        let (points, sides) = circle(sides);
        let first = self.positions.len() as u32;
        let mut side = across(along(0)).0;
        for (i, ring) in rings.iter().enumerate() {
            let axis = along(i);
            side = (side - axis * side.dot(axis)).normalize_or(side);
            let other = axis.cross(side);
            for (k, point) in points[..=sides].iter().enumerate() {
                let (position, normal) = corner(i, side * point.x + other * point.y);
                let uv = vec2(k as f32 / sides as f32 * repeat_u, ring.v);
                self.vertex(position, normal, uv, color(i, position, normal));
            }
        }
        self.weave(first, sides as u32 + 1, rings.len() as u32);
    }

    /// A round face, seen from where `normal` points to.
    pub fn disc(&mut self, center: Vec3, normal: Vec3, radius: f32, sides: usize, color: Tint) {
        let (points, sides) = circle(sides);
        let (side, other) = across(normal);
        let middle = self.vertex(center, normal, vec2(0.5, 0.5), color);
        for point in &points[..=sides] {
            let offset = side * point.x + other * point.y;
            let uv = vec2(0.5, 0.5) + 0.5 * *point;
            self.vertex(center + offset * radius, normal, uv, color);
        }
        for k in 0..sides as u32 {
            self.indices.extend([middle, middle + 1 + k, middle + 2 + k]);
        }
    }

    /// A round face like a disc, whose picture runs around its middle: `look` says the place in the texture and the colour at a share of
    /// the radius and at a share of the way around.
    pub fn rings(
        &mut self,
        center: Vec3,
        normal: Vec3,
        radius: f32,
        sides: usize,
        look: impl Fn(f32, f32) -> (Vec2, Tint),
    ) {
        const SHARES: [f32; 5] = [1.0, 0.95, 0.94, 0.3, 0.0];
        let (points, sides) = circle(sides);
        let (side, other) = across(normal);
        let first = self.positions.len() as u32;
        for share in SHARES {
            for (k, point) in points[..=sides].iter().enumerate() {
                let (uv, color) = look(share, k as f32 / sides as f32);
                let offset = side * point.x + other * point.y;
                self.vertex(center + offset * (radius * share), normal, uv, color);
            }
        }
        self.weave(first, sides as u32 + 1, SHARES.len() as u32);
    }

    /// Another vertex like an earlier one, moved by `offset`.
    pub fn repeat(&mut self, index: usize, offset: Vec3) -> u32 {
        let position = Vec3::from(self.positions[index]) + offset;
        self.positions.push(position.to_array());
        self.normals.push(self.normals[index]);
        self.uvs.push(self.uvs[index]);
        self.colors.push(self.colors[index]);
        self.positions.len() as u32 - 1
    }

    /// A flat face with four corners, counted anticlockwise as seen from the front.
    pub fn quad(&mut self, corners: [Vec3; 4], size: Vec2, color: Tint) {
        self.picture(corners, [Vec2::ZERO, size], color);
    }

    /// The same with a certain part of the texture, given by its upper left and its lower right corner.
    pub(crate) fn picture(&mut self, corners: [Vec3; 4], [low, high]: [Vec2; 2], color: Tint) {
        let normal = (corners[1] - corners[0])
            .cross(corners[3] - corners[0])
            .normalize_or(Vec3::Y);
        let uvs = [vec2(low.x, high.y), high, vec2(high.x, low.y), low];
        let [a, b, c, d] = [0, 1, 2, 3].map(|i| self.vertex(corners[i], normal, uvs[i], color));
        self.indices.extend([a, b, c, a, c, d]);
    }

    /// A box from its middle and its three half axes, which form a right hand. The texture repeats once per metre along the first
    /// one.
    pub fn slab(&mut self, center: Vec3, half: [Vec3; 3], color: impl Fn(Vec3) -> Tint) {
        let [x, y, z] = half;
        for (out, right, up) in [(x, y, z), (-x, z, y), (y, z, x), (-y, x, z), (z, x, y), (-z, y, x)] {
            let middle = center + out;
            let corners = [
                middle - right - up,
                middle + right - up,
                middle + right + up,
                middle - right + up,
            ];
            // The grain runs along the longer side.
            let size = vec2(2.0 * right.length(), 2.0 * up.length());
            self.quad(corners, size, color(out.normalize_or(Vec3::Y)));
        }
    }

    /// A lumpy ball. `shape` moves a point of the unit ball without mirroring it, `color` tints by position and normal.
    pub fn blob(
        &mut self,
        center: Vec3,
        rings: usize,
        sides: usize,
        shape: impl Fn(Vec3) -> Vec3,
        color: impl Fn(Vec3, Vec3) -> Tint,
    ) {
        let (points, sides) = circle(sides);
        let first = self.positions.len() as u32;
        let rings = rings.max(2);
        // The texture repeats about once per metre, and a whole number of times around the ball.
        let [wide, tall, deep] = Vec3::AXES.map(|axis| (shape(axis) - shape(-axis)).length());
        let around = (0.25 * TAU * (wide + deep)).round().max(1.0);
        let up = 0.25 * TAU * tall;
        for ring in 0..=rings {
            let angle = 0.5 * TAU * ring as f32 / rings as f32;
            let (radius, height) = (libm::sinf(angle), -libm::cosf(angle));
            for (k, point) in points[..=sides].iter().enumerate() {
                let unit = vec3(point.x * radius, height, -point.y * radius);
                let position = shape(unit);
                // The slope of the surface, from two steps along it, as wide as the faces are.
                let step = 0.25 * TAU / rings as f32;
                let east = vec3(point.y, 0.0, point.x) * -step;
                let north = vec3(-point.x * height, radius, point.y * height) * step;
                let place = |offset: Vec3| shape((unit + offset).normalize_or(unit));
                let normal = (place(east) - place(-east)).cross(place(north) - place(-north));
                let normal = if normal.dot(position) < 0.0 { -normal } else { normal }.normalize_or(unit);
                let uv = vec2(k as f32 / sides as f32 * around, ring as f32 / rings as f32 * up);
                self.vertex(center + position, normal, uv, color(position, normal));
            }
        }
        self.weave(first, sides as u32 + 1, rings as u32 + 1);
    }

    /// A flat card from its centre and half axes. `look` says the normal and the colour of a corner from its place relative to the
    /// centre. The normal is only for lighting: leaves are lit as part of their clump.
    pub fn card(&mut self, center: Vec3, right: Vec3, up: Vec3, leaf: Leaf, look: impl Fn(Vec3) -> (Vec3, Tint)) {
        let mut corner = |across: f32, upwards: f32| {
            let offset = right * across + up * upwards;
            let (normal, color) = look(offset);
            let uv = vec2(0.5 + 0.5 * across, 0.5 - 0.5 * upwards);
            self.vertex(center + offset, normal, uv, dye(leaf, color))
        };
        let [a, b, c, d] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| corner(x, y));
        self.indices.extend([a, b, c, a, c, d]);
    }

    /// The drawn part of a picture along a line of two or three points, from the foot of the plant to its tips. `aside` is a unit vector
    /// across it, and `width` compares the width with that of the picture. `look` says the normal and the colour at a share of the way
    /// and at a side, -1 or 1.
    pub fn shoot(
        &mut self,
        spine: &[Vec3],
        aside: Vec3,
        width: f32,
        leaf: Leaf,
        look: impl Fn(f32, f32) -> (Vec3, Tint),
    ) {
        let long: f32 = spine.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        let (top, first) = (top(leaf), self.positions.len() as u32);
        // As wide as the picture is, if it is as high as the line is long.
        let half = aside * (0.5 * width * long / (FOOT - top));
        for (row, point) in spine.iter().enumerate() {
            let share = row as f32 / (spine.len() - 1) as f32;
            for side in [-1.0, 1.0] {
                let (normal, color) = look(share, side);
                let uv = vec2(0.5 + 0.5 * side, FOOT + (top - FOOT) * share);
                self.vertex(*point + half * side, normal, uv, dye(leaf, color));
            }
        }
        self.weave(first, 2, spine.len() as u32);
    }

    /// A single feathered frond along a line of points, from its stem to its tip: one of those that the picture of the bracken consists
    /// of. `aside` is a unit vector across it, and `width` is half of its greatest width.
    pub fn frond(&mut self, spine: &[Vec3], aside: Vec3, width: f32, look: impl Fn(f32) -> (Vec3, Tint)) {
        let first = self.positions.len() as u32;
        for (row, point) in spine.iter().enumerate() {
            let share = row as f32 / (spine.len() - 1) as f32;
            // Where its stem is in the picture, and how far its leaves reach to both sides.
            let stem = vec2(0.487, 0.93).lerp(vec2(0.355, 0.265), share);
            let reach = 0.2 + 3.2 * share * (1.0 - 0.75 * share);
            let (normal, color) = look(share);
            for side in [-1.0, 1.0] {
                let uv = stem + vec2(0.98, -0.2) * (0.15 * reach.min(1.0) * side);
                self.vertex(
                    *point + aside * (width * reach.min(1.0) * side),
                    normal,
                    uv,
                    dye(Leaf::Bracken, color),
                );
            }
        }
        self.weave(first, 2, spine.len() as u32);
    }

    /// Feeds every bit of the mesh into an FNV-1a hash.
    pub fn hash_into(&self, hash: &mut u64) {
        let mut word = |value: u32| *hash = (*hash ^ u64::from(value)).wrapping_mul(0x0000_0100_0000_01b3);
        let vectors = self.positions.iter().chain(&self.normals).flatten();
        vectors
            .chain(self.uvs.iter().flatten())
            .for_each(|value| word(value.to_bits()));
        self.colors.iter().for_each(|&color| word(u32::from_le_bytes(color)));
        self.indices.iter().for_each(|&index| word(index));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Tint = [255; 4];

    /// Front faces run anticlockwise. The others would be invisible.
    fn assert_faces_outwards(geometry: &Geometry, name: &str) {
        assert!(geometry.triangles() > 0, "{name}");
        for corners in geometry.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(geometry.positions[corners[i] as usize]));
            let face = (b - a).cross(c - a);
            let normal: Vec3 = corners.iter().map(|i| Vec3::from(geometry.normals[*i as usize])).sum();
            assert!(
                face.length() < 1e-5 || face.dot(normal) > 0.0,
                "{name}: {corners:?} at {a}"
            );
        }
    }

    #[test]
    fn all_shapes_face_outwards() {
        for direction in [Vec3::Y, vec3(1.0, 0.3, -0.4), Vec3::NEG_Y] {
            let rings: Vec<Ring> = (0..4)
                .map(|i| Ring {
                    center: direction * i as f32,
                    radius: 0.5,
                    v: i as f32,
                })
                .collect();
            let mut geometry = Geometry::default();
            geometry.tube(&rings, 8, 1.0, |_, _| WHITE);
            assert_eq!(geometry.triangles(), 3 * 8 * 2);
            assert_faces_outwards(&geometry, "tube");
        }
        let mut geometry = Geometry::default();
        geometry.disc(Vec3::ONE, vec3(0.2, 0.9, 0.1).normalize(), 2.0, 9, WHITE);
        assert_faces_outwards(&geometry, "disc");
        geometry.clear(Vec3::ZERO);
        geometry.slab(Vec3::ONE, [Vec3::X * 2.0, Vec3::Y, Vec3::Z * 0.5], |_| WHITE);
        assert_eq!(geometry.triangles(), 12);
        assert_faces_outwards(&geometry, "slab");
        for corners in geometry.indices.chunks(3) {
            let at = Vec3::from(geometry.positions[corners[0] as usize]) - Vec3::ONE;
            assert!(
                at.dot(Vec3::from(geometry.normals[corners[0] as usize])) > 0.0,
                "a slab turned inside out"
            );
        }
        geometry.clear(Vec3::ZERO);
        geometry.blob(Vec3::ZERO, 6, 9, |unit| unit * vec3(1.0, 0.6, 1.4), |_, _| WHITE);
        assert_faces_outwards(&geometry, "blob");
    }

    #[test]
    fn cards_carry_their_plant_as_alpha() {
        let mut geometry = Geometry::default();
        geometry.card(Vec3::ZERO, Vec3::X, Vec3::Y, Leaf::Nettle, |corner| {
            let shade = if corner.y < 0.0 { 0.5 } else { 1.0 };
            (Vec3::Z, tint(Vec3::ONE, shade))
        });
        assert_eq!(geometry.uvs, [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
        assert_eq!(geometry.colors[0], [127, 127, 127, 11]);
        assert_eq!(geometry.colors[2], [255, 255, 255, 11]);
    }

    /// What is drawn in the picture stands on the ground and is as high as wanted, without an empty border that costs time.
    #[test]
    fn a_shoot_grows_from_its_foot_to_its_tips() {
        let mut geometry = Geometry::default();
        let spine = [Vec3::ONE, Vec3::ONE + Vec3::Y, Vec3::ONE + Vec3::Y + Vec3::X];
        geometry.shoot(&spine, Vec3::Z, 1.0, Leaf::Clover, |share, _| {
            (Vec3::Y, tint(Vec3::ONE, share))
        });
        assert_eq!(geometry.triangles(), 4);
        let place = |index: usize| Vec3::from(geometry.positions[index]);
        assert!(place(0).midpoint(place(1)).distance(spine[0]) < 1e-5);
        assert!(place(4).midpoint(place(5)).distance(spine[2]) < 1e-5);
        assert!(geometry.uvs[0][1] > 0.93 && (0.5..0.58).contains(&geometry.uvs[4][1]));
        // The cushion is much wider than high.
        assert!(place(0).distance(place(1)) > 4.0);
    }
}
