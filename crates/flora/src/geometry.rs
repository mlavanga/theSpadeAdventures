//! Builders for meshes. They use scalar arithmetic and `libm` only, so every machine gets the same bits.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};

/// Colour times baked shade. Everything is opaque, so on cards the last number says which picture they show: see [`Leaf`].
pub type Tint = [u8; 4];

pub fn tint(color: Vec3, light: f32) -> Tint {
    let byte = |value: f32| (value * light * 255.0).clamp(0.0, 255.0) as u8;
    [byte(color.x), byte(color.y), byte(color.z), 255]
}

/// Which plant a card with holes shows. The vertex colours of the card carry its number as alpha, and the texture has all of them, four
/// in a row, in this order. `tools/surfaces/bake.py` makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    /// Twigs are seen from above, with the branch in the middle. All others grow from the lower edge.
    Ficus,
    Fern,
    /// Large round leaves with stripes.
    Calathea,
    Grass,
    RoundTwig,
    FeatherTwig,
    LongTwig,
    /// Its leaves are like hands.
    HandTwig,
    Bracken,
    Rosette,
    Dock,
    Nettle,
    Seedling,
    /// A low cushion.
    Clover,
    Reed,
    /// Stalks with one large leaf each.
    Tall,
}

impl Leaf {
    pub const TWIGS: [Self; 5] = [
        Self::Ficus,
        Self::RoundTwig,
        Self::FeatherTwig,
        Self::LongTwig,
        Self::HandTwig,
    ];

    /// A colour for a card with this picture.
    pub(crate) fn dye(self, [red, green, blue, _]: Tint) -> Tint {
        [red, green, blue, self as u8]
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
#[derive(Clone, Copy)]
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
        let index = if self.positions.len() > usize::from(u16::MAX) {
            4
        } else {
            2
        };
        self.positions.len() * 36 + self.indices.len() * index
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
    pub(crate) fn end(&self) -> (usize, usize) {
        (self.positions.len(), self.indices.len())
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
                let normal = side * point.x + other * point.y;
                let position = ring.center + normal * ring.radius;
                let uv = vec2(k as f32 / sides as f32 * repeat_u, ring.v);
                self.vertex(position, normal, uv, color(position, normal));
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
        let normal = (corners[1] - corners[0])
            .cross(corners[3] - corners[0])
            .normalize_or(Vec3::Y);
        let uvs = [vec2(0.0, size.y), size, vec2(size.x, 0.0), Vec2::ZERO];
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
            self.vertex(center + offset, normal, uv, leaf.dye(color))
        };
        let [a, b, c, d] = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| corner(x, y));
        self.indices.extend([a, b, c, a, c, d]);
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
}
