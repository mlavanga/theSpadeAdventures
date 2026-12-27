//! Builders for meshes. They use scalar arithmetic and `libm` only, so every machine gets the same bits.

mod outlines;

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};
use ts_worldgen::Leaf;

use outlines::{FOOT, OUTLINES};

/// Colour times baked shade. Everything is opaque, so on cards the last number says which picture they show: see [`Leaf`].
pub type Tint = [u8; 4];

pub fn tint(color: Vec3, light: f32) -> Tint {
    let byte = |value: f32| (value * light * 255.0).clamp(0.0, 255.0) as u8;
    [byte(color.x), byte(color.y), byte(color.z), 255]
}

/// Added to the number of a picture: it lies still, no light comes through it, and its colour is that of its corners and not a green of the
/// forest. `surface.wesl` of ts_materials knows both numbers.
pub(crate) const DYED: u8 = 32;
/// Like [`DYED`], and it glows in this colour.
pub(crate) const GLOWS: u8 = 48;
/// The same picture on a leaf that has fallen or floats: only still, and dark from below.
pub(crate) const LIES: u8 = 16;

/// A spot of a picture for something that is made like a leaf and is none: the picture, a corner of the spot, and its size.
pub(crate) struct Grain(Leaf, Vec2, Vec2);

/// Nearly even: between the rib and the rim of the highest leaf of the rosette.
pub(crate) const EVEN: Grain = Grain(Leaf::Rosette, vec2(0.556, 0.33), vec2(0.072, 0.34));
/// The smoothest part of it, only a few points of the picture.
pub(crate) const SMOOTH: Grain = Grain(Leaf::Rosette, vec2(0.612, 0.490), vec2(0.012, 0.025));
/// Upright fibres: the feet of the grass.
pub(crate) const FIBRES: Grain = Grain(Leaf::Grass, vec2(0.37, 0.64), vec2(0.30, 0.30));

/// A colour for a card with this picture: the vertex colours carry its number as alpha.
fn dye(leaf: Leaf, [red, green, blue, _]: Tint) -> Tint {
    [red, green, blue, leaf as u8]
}

/// Where a card lies on the picture of a leaf, and the smallest cards that still hold every pixel of its leaves: the graphics card works on
/// every pixel of a card, also where there is no leaf. Corners are given on the whole card, across it and from its foot to its tips, both
/// from 0 to 1.
struct Outline {
    /// Where the whole card ends, as a share of the height of the picture from above. It begins at [`FOOT`].
    top: f32,
    /// Flat ones, anticlockwise. All triangles share the first corner.
    four: [[f32; 2]; 4],
    five: [[f32; 2]; 5],
    /// One with a knee in the middle: its corners at the foot, at the knee and at the tips, the left one first.
    bent: [[f32; 2]; 6],
}

/// How closely a flat card follows its leaves. A bent one always has six corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cut {
    /// Four corners: no more triangles than the whole card, and a tenth less of it.
    Plain,
    /// Five corners: one triangle more, and a quarter less of it. For what fills many pixels.
    Close,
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

/// How a picture lies on a ball.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spread {
    /// Wound around it, for what is taller than wide. In its highest point it runs together in a star.
    Around,
    /// Laid over it from the top like a cloth, for what one looks down at. Only towards its foot it gets a little narrower.
    Over,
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

/// Two directions across a tube at each of its rings, which turn around it as little as they can.
fn crosswise(rings: &[Ring]) -> impl Iterator<Item = [Vec3; 2]> {
    let along = |i: usize| {
        let way = rings[(i + 1).min(rings.len() - 1)].center - rings[i.saturating_sub(1)].center;
        way.normalize_or(Vec3::Y)
    };
    let mut side = across(along(0)).0;
    (0..rings.len()).map(move |i| {
        let axis = along(i);
        side = (side - axis * side.dot(axis)).normalize_or(side);
        [side, axis.cross(side)]
    })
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
        let (points, sides) = circle(sides);
        let first = self.positions.len() as u32;
        for (i, (ring, [side, other])) in rings.iter().zip(crosswise(rings)).enumerate() {
            for (k, point) in points[..=sides].iter().enumerate() {
                let (position, normal) = corner(i, side * point.x + other * point.y);
                let uv = vec2(k as f32 / sides as f32 * repeat_u, ring.v);
                self.vertex(position, normal, uv, color(i, position, normal));
            }
        }
        self.weave(first, sides as u32 + 1, rings.len() as u32);
    }

    /// A tube of nothing but places and triangles, for what throws shade and is never seen.
    pub(crate) fn stem(&mut self, rings: &[Ring], sides: usize) {
        let (points, sides) = circle(sides);
        let first = self.positions.len() as u32;
        for (ring, [side, other]) in rings.iter().zip(crosswise(rings)) {
            let origin = self.origin;
            self.positions.extend(points[..sides].iter().map(|point| {
                let out = side * point.x + other * point.y;
                (ring.center + out * ring.radius - origin).to_array()
            }));
        }
        let sides = sides as u32;
        for row in 0..rings.len().saturating_sub(1) as u32 {
            for column in 0..sides {
                // Like in a weave, only that the last side ends where the first one begins.
                let [a, b] = [column, (column + 1) % sides].map(|corner| first + row * sides + corner);
                self.indices.extend([a, b, b + sides, a, b + sides, a + sides]);
            }
        }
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
        [rings, sides]: [usize; 2],
        spread: Spread,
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
        // How far it is from the top along the surface, to the east and to the south, for every radian
        let away = vec2(wide + tall, deep + tall) * 0.25;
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
                let uv = match spread {
                    Spread::Around => vec2(k as f32 / sides as f32 * around, ring as f32 / rings as f32 * up),
                    Spread::Over => vec2(point.x, -point.y) * away * (0.5 * TAU - angle),
                };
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

    /// The drawn part of a picture along a line of two points, from the foot of the plant to its tips, or of three with a knee halfway.
    /// `aside` is a unit vector across it, and `width` compares the width with that of the picture. `look` says the normal and the colour at
    /// a share of the way and at a side, from -1 to 1. Between the corners both change evenly, and where the corners are depends on the leaf
    /// and on `cut`. So a flat card looks the same with every cut only if `look` changes evenly along it.
    pub(crate) fn shoot(
        &mut self,
        spine: &[Vec3],
        aside: Vec3,
        width: f32,
        leaf: Leaf,
        cut: Cut,
        look: impl Fn(f32, f32) -> (Vec3, Tint),
    ) {
        let outline = &OUTLINES[leaf as usize];
        let long: f32 = spine.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        // As wide as the picture is, if it is as high as the line is long.
        let half = aside * (0.5 * width * long / (FOOT - outline.top));
        let is_bent = spine.len() > 2;
        let corners: &[[f32; 2]] = match cut {
            _ if is_bent => &outline.bent,
            Cut::Plain => &outline.four,
            Cut::Close => &outline.five,
        };
        let first = self.positions.len() as u32;
        for &[across, up] in corners {
            let (piece, share) = match up {
                _ if !is_bent => (0, up),
                _ if up > 0.5 => (1, 2.0 * up - 1.0),
                _ => (0, 2.0 * up),
            };
            let side = 2.0 * across - 1.0;
            let place = spine[piece].lerp(spine[piece + 1], share) + half * side;
            let (normal, color) = look(up, side);
            let uv = vec2(across, FOOT + (outline.top - FOOT) * up);
            self.vertex(place, normal, uv, dye(leaf, color));
        }
        if is_bent {
            self.weave(first, 2, 3);
        } else {
            for corner in first + 1..first + corners.len() as u32 - 1 {
                self.indices.extend([first, corner, corner + 1]);
            }
        }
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

    /// Makes leaves of everything since vertex `first`, with the spot of a picture where its texture was. Beyond 1 the spot goes back again, so
    /// a corner has to lie wherever it turns. `kind`: [`DYED`] or [`GLOWS`].
    pub(crate) fn dye(&mut self, first: usize, kind: u8, Grain(leaf, corner, size): Grain) {
        for (uv, color) in self.uvs[first..].iter_mut().zip(&mut self.colors[first..]) {
            let there = uv.map(|share| 1.0 - (share.rem_euclid(2.0) - 1.0).abs());
            *uv = (corner + size * Vec2::from(there)).to_array();
            color[3] = kind + leaf as u8;
        }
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
    use super::outlines::{LEAVES, PICTURE};
    use super::*;

    const WHITE: Tint = [255; 4];

    /// All pictures, in the order in which the table lists them.
    const KINDS: [Leaf; 16] = [
        Leaf::Ficus,
        Leaf::Fern,
        Leaf::Calathea,
        Leaf::Grass,
        Leaf::RoundTwig,
        Leaf::FeatherTwig,
        Leaf::LongTwig,
        Leaf::HandTwig,
        Leaf::Bracken,
        Leaf::Rosette,
        Leaf::Dock,
        Leaf::Nettle,
        Leaf::Seedling,
        Leaf::Clover,
        Leaf::Reed,
        Leaf::Tall,
    ];

    /// Cards of every kind, straight ones and one with a knee, with the line along which each of them grows.
    fn cards(look: impl Fn(f32, f32) -> (Vec3, Tint)) -> Vec<(Leaf, Vec<Vec3>, Geometry)> {
        let straight = vec![Vec3::ONE, Vec3::ONE + 2.0 * Vec3::Y];
        let bent = vec![Vec3::ONE, Vec3::ONE + Vec3::Y, Vec3::ONE + Vec3::Y + Vec3::X];
        let cuts = [(&straight, Cut::Plain), (&straight, Cut::Close), (&bent, Cut::Plain)];
        let all = KINDS
            .into_iter()
            .flat_map(|leaf| cuts.map(|(spine, cut)| (leaf, spine.clone(), cut)));
        all.map(|(leaf, spine, cut)| {
            let mut geometry = Geometry::default();
            geometry.shoot(&spine, Vec3::Z, 0.9, leaf, cut, &look);
            (leaf, spine, geometry)
        })
        .collect()
    }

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
        let shape = |unit: Vec3| unit * vec3(1.0, 0.6, 1.4);
        geometry.blob(Vec3::ZERO, [6, 9], Spread::Around, shape, |_, _| WHITE);
        assert_faces_outwards(&geometry, "blob");
    }

    /// Wound around a rock its picture ran together in a star right where one looks at it.
    #[test]
    fn a_picture_spread_over_a_rock_is_as_large_everywhere_that_one_sees() {
        let mut geometry = Geometry::default();
        let shape = |unit: Vec3| unit * vec3(1.2, 0.8, 0.95);
        geometry.blob(Vec3::ZERO, [12, 24], Spread::Over, shape, |_, _| WHITE);
        let mut seen = 0;
        for corners in geometry.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| corners[i] as usize);
            let [p, q, r] = [a, b, c].map(|i| Vec3::from(geometry.positions[i]));
            let [s, t, u] = [a, b, c].map(|i| Vec2::from(geometry.uvs[i]));
            let area = (q - p).cross(r - p).length();
            // What lies lower is in the ground.
            if p.min(q).min(r).y < -0.15 || area < 1e-6 {
                continue;
            }
            let share = (t - s).perp_dot(u - s).abs() / area;
            assert!((0.6..2.0).contains(&share), "{share} m² of the picture on 1 m² at {p}");
            seen += 1;
        }
        assert!(seen > 24 * 10, "{seen} faces");
    }

    /// The shader and this file have to count the same way, or a flower would be green and a mushroom dark.
    #[test]
    fn the_shader_knows_what_is_made_like_a_leaf() {
        let shader = include_str!("../../materials/src/surface.wesl");
        for (name, kind) in [("DYED", DYED), ("GLOWS", GLOWS)] {
            let line = format!("const {name}: f32 = {kind}.0;");
            assert!(shader.contains(&line), "no `{line}` in surface.wesl");
        }
        // Sixteen pictures, and each of these numbers shows them once more.
        assert!([LIES, DYED, GLOWS].iter().all(|kind| kind % 16 == 0));
        let mut geometry = Geometry::default();
        geometry.disc(Vec3::ZERO, Vec3::Y, 1.0, 9, WHITE);
        geometry.dye(0, GLOWS, EVEN);
        for ([u, v], color) in geometry.uvs.iter().zip(&geometry.colors) {
            assert!((0.55..0.64).contains(u) && (0.32..0.68).contains(v), "{u}, {v}");
            assert_eq!(*color, [255, 255, 255, 48 + Leaf::Rosette as u8]);
        }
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

    /// What is drawn in the picture stands on the ground, and its card ends where its highest leaf ends: an empty border would cost time.
    #[test]
    fn a_shoot_grows_from_its_foot_to_its_tips() {
        for (leaf, _, geometry) in cards(|_, _| (Vec3::Y, WHITE)) {
            let top = OUTLINES[leaf as usize].top;
            let ups = geometry.uvs.iter().map(|[_, v]| (FOOT - v) / (FOOT - top));
            let (low, high) = ups.fold((1.0, 0.0), |(low, high), up| (up.min(low), up.max(high)));
            let leaves = LEAVES[leaf as usize].iter().map(|[_, up]| *up).fold(0.0, f32::max);
            assert!(low < 0.01, "{leaf:?} begins at {low}");
            // A slanted side ends a little above the leaf that it touches.
            assert!(
                (leaves - 1e-3..leaves + 0.05).contains(&high),
                "{leaf:?}: {high}, its leaves {leaves}"
            );
        }
        // The cushion is much wider than high.
        let mut cushion = Geometry::default();
        let spine = [Vec3::ZERO, Vec3::Y];
        cushion.shoot(&spine, Vec3::Z, 1.0, Leaf::Clover, Cut::Plain, |_, _| (Vec3::Y, WHITE));
        let wide = |side: f32| {
            cushion
                .positions
                .iter()
                .map(|place| side * place[2])
                .fold(0.0, f32::max)
        };
        assert!(wide(1.0) + wide(-1.0) > 2.0);
    }

    /// Beside a picture lies that of another plant. And wherever a card is cut, what is left of it shows the same as before.
    #[test]
    fn a_cut_card_is_a_part_of_the_whole_one() {
        for (leaf, spine, geometry) in cards(|_, _| (Vec3::Y, WHITE)) {
            let top = OUTLINES[leaf as usize].top;
            let half = 0.5 * 0.9 * 2.0 / (FOOT - top);
            for (place, [u, v]) in geometry.positions.iter().zip(&geometry.uvs) {
                assert!(
                    (0.0..=1.0).contains(u) && (top - 1e-6..=FOOT).contains(v),
                    "{leaf:?}: {u}, {v} is not on the whole card"
                );
                let up = (FOOT - v) / (FOOT - top) * 2.0;
                let along = match spine[..] {
                    [_, knee, tips] if up > 1.0 => knee + (up - 1.0) * (tips - knee),
                    _ => spine[0] + up * Vec3::Y,
                };
                let whole = along + Vec3::Z * (half * (2.0 * u - 1.0));
                assert!(
                    whole.distance((*place).into()) < 1e-4,
                    "{leaf:?}: {place:?}, but on the whole card {whole}"
                );
            }
        }
    }

    /// `tools/surfaces/bake.py` has looked at every pixel. These are the outermost ones.
    #[test]
    fn no_leaf_is_cut_off() {
        for (leaf, _, geometry) in cards(|_, _| (Vec3::Y, WHITE)) {
            let top = OUTLINES[leaf as usize].top;
            let corner = |index: u32| Vec2::from(geometry.uvs[index as usize]);
            for &[across, up] in LEAVES[leaf as usize] {
                let at = vec2(across, FOOT + (top - FOOT) * up);
                let is_drawn = geometry.indices.chunks(3).any(|face| {
                    let [a, b, c] = [corner(face[0]), corner(face[1]), corner(face[2])];
                    // Upwards in the picture is downwards in its coordinates.
                    [(a, b), (b, c), (c, a)]
                        .iter()
                        .all(|(from, to)| (to - from).perp_dot(at - from) <= 1e-6)
                });
                assert!(is_drawn, "{leaf:?} with {} corners: {at}", geometry.positions.len());
            }
        }
    }

    /// The graphics card works on every pixel of a card, also where there is no leaf.
    #[test]
    fn cutting_takes_away_what_is_empty_and_costs_few_triangles() {
        let mut shares = [0.0; 3];
        for (index, (leaf, _, geometry)) in cards(|_, _| (Vec3::Y, WHITE)).iter().enumerate() {
            let place = |index: u32| Vec3::from(geometry.positions[index as usize]);
            let sizes = geometry.indices.chunks(3).map(|face| {
                0.5 * (place(face[1]) - place(face[0]))
                    .cross(place(face[2]) - place(face[0]))
                    .length()
            });
            let whole = 2.0 * 2.0 * 0.9 / (FOOT - OUTLINES[*leaf as usize].top);
            let share = sizes.sum::<f32>() / whole;
            assert!(share < 0.97, "{leaf:?}: {share} of the whole card");
            shares[index % 3] += share / KINDS.len() as f32;
            assert_eq!(geometry.triangles(), [2, 3, 4][index % 3], "{leaf:?}");
        }
        println!("share of the whole cards with four corners, five corners and a knee: {shares:.3?}");
        assert!(shares[0] < 0.90 && shares[1] < 0.79 && shares[2] < 0.80, "{shares:?}");
    }

    /// Light and colour of a place on a card are those that the whole card would have there.
    #[test]
    fn cutting_changes_nothing_of_how_leaves_look() {
        let look = |share: f32, side: f32| {
            let normal = vec3(0.4 * side, 1.0, share).normalize();
            (normal, tint(vec3(1.0, 0.5 + 0.2 * side, 0.4), 0.2 + 0.7 * share))
        };
        for (leaf, _, geometry) in cards(look) {
            let top = OUTLINES[leaf as usize].top;
            for ((normal, color), [u, v]) in geometry.normals.iter().zip(&geometry.colors).zip(&geometry.uvs) {
                let (share, side) = ((FOOT - v) / (FOOT - top), 2.0 * u - 1.0);
                let (wanted, light) = look(share, side);
                assert!(
                    Vec3::from(*normal).dot(wanted) > 0.995,
                    "{leaf:?}: {normal:?} instead of {wanted}"
                );
                let red = f32::from(color[0].abs_diff(light[0]));
                let green = f32::from(color[1].abs_diff(light[1]));
                assert!(red <= 1.0 && green <= 1.0, "{leaf:?}: {color:?} instead of {light:?}");
                assert_eq!(color[3], leaf as u8);
            }
        }
    }

    /// Whoever paints the plants anew has to let the tool cut their cards anew, or leaves would be missing.
    #[test]
    fn the_outlines_belong_to_the_picture() {
        let file = format!("{}/../../assets/textures/plants.jpg", env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(file).unwrap();
        let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        assert_eq!(
            hash, PICTURE,
            "run `python3 -I tools/surfaces/bake.py assets/vendor/surfaces assets/textures outlines`"
        );
    }
}
