//! Vines that can be grabbed. They have to stand out from the ones that only decorate: two thick strands wound around each
//! other, fresh leaves, and flowers where the hands belong. A ladder vine has rungs instead.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use ts_core::Rng;

use crate::geometry::{Geometry, Tint, circle, tint};

/// Metres of the vine that hang on below its lower end.
const TAIL: f32 = 0.45;

const STEM: Vec3 = vec3(0.42, 0.78, 0.14);
const FRESH: Vec3 = vec3(0.50, 1.0, 0.15);
const PETAL: Vec3 = vec3(1.0, 0.20, 0.04);
const HEART: Vec3 = vec3(1.0, 0.72, 0.10);

/// A vine at rest, and how each of its points hangs on it.
pub struct GrabVine {
    /// The mesh relative to the anchor, when the vine hangs straight down.
    pub geometry: Geometry,
    /// For every point its distance from the anchor along the vine, and its offset from there while the vine hangs straight down.
    points: Vec<(f32, Vec3)>,
    normals: Vec<Vec3>,
    length: f32,
}

/// Point of a vine at a share of its length: 0 at the anchor, 1 at the tip, and a little more at the tail. It hangs more steeply near
/// the anchor and so gets a soft bend while somebody swings on it.
pub fn bend(anchor: Vec3, tip: Vec3, length: f32, share: f32) -> Vec3 {
    let rest = Vec3::NEG_Y * length;
    let way = tip - anchor;
    let inside = share.clamp(0.0, 1.0);
    let bow = (rest - way) * (0.55 * inside * (1.0 - inside));
    anchor + way * share + bow
}

impl GrabVine {
    /// `aside` is the horizontal direction of the rungs of a ladder; other vines have none. `far` is 0 for the finest version.
    pub fn new(length: f32, aside: Option<Vec2>, seed: u64, far: usize) -> Self {
        let mut vine = Self {
            geometry: Geometry::default(),
            points: Vec::new(),
            normals: Vec::new(),
            length,
        };
        let mut rng = Rng::new(seed, "vine");
        match aside {
            Some(aside) => vine.ladder(vec3(aside.x, 0.0, aside.y), &mut rng, far),
            None => vine.rope(&mut rng, far),
        }
        let points = vine.geometry.positions.iter().map(|point| {
            let point = Vec3::from(*point);
            (-point.y, vec3(point.x, 0.0, point.z))
        });
        vine.points = points.collect();
        vine.normals = vine.geometry.normals.iter().map(|normal| Vec3::from(*normal)).collect();
        vine
    }

    fn rope(&mut self, rng: &mut Rng, far: usize) {
        /// Turns of the strands around each other, in radians per metre.
        const TWIST: f32 = 3.6;
        let whole = self.length + TAIL;
        let (rings, sides) = [(46, 6), (14, 4)][far.min(1)];
        for strand in 0..2 {
            let turn = PI * strand as f32;
            let path = move |down: f32| {
                let angle = turn + TWIST * down;
                vec3(libm::cosf(angle) * 0.055, -down, libm::sinf(angle) * 0.055)
            };
            let thick = move |down: f32| 0.06 * (1.0 - 0.75 * ((down - whole + 0.5) / 0.5).clamp(0.0, 1.0));
            self.strand(path, thick, whole, rings, sides);
        }
        let count = [30, 12][far.min(1)];
        for i in 0..count {
            let down = 0.6 + (whole - 2.0) * (i as f32 + rng.unit()) / count as f32;
            let out = rng.heading();
            let size = rng.range(0.17, 0.30);
            self.leaf(
                out * 0.08 - Vec3::Y * down,
                (out + Vec3::Y * rng.range(-0.6, 0.4)).normalize(),
                size,
                FRESH * rng.range(0.75, 1.0),
            );
        }
        // A wreath of larger leaves above the hands, with flowers in it.
        for i in 0..9 {
            let angle = TAU * i as f32 / 9.0 + rng.range(-0.2, 0.2);
            let out = vec3(libm::cosf(angle), rng.range(0.0, 0.5), libm::sinf(angle)).normalize();
            let height = 0.78 + 0.16 * (i % 2) as f32;
            self.leaf(
                out * 0.07 - Vec3::Y * (self.length - height),
                out,
                rng.range(0.36, 0.48),
                FRESH,
            );
        }
        for i in 0..4 {
            let angle = 0.4 + TAU * i as f32 / 4.0;
            let out = vec3(libm::cosf(angle), 0.12, libm::sinf(angle)).normalize();
            let height = 0.66 + 0.14 * (i % 2) as f32;
            self.flower(out * 0.13 - Vec3::Y * (self.length - height), out, 0.24);
        }
        self.flower(Vec3::NEG_Y * whole, Vec3::NEG_Y, 0.2);
    }

    fn ladder(&mut self, aside: Vec3, rng: &mut Rng, far: usize) {
        let whole = self.length + 0.1;
        let (rings, sides) = [(18, 6), (8, 4)][far.min(1)];
        for side in [-1.0, 1.0] {
            let path = move |down: f32| aside * (side * (0.2 + 0.018 * libm::sinf(2.1 * down))) - Vec3::Y * down;
            self.strand(path, |_| 0.042, whole, rings, sides);
        }
        let rungs = (whole / 0.42) as usize;
        for i in 1..rungs {
            let down = 0.42 * i as f32;
            let tilt = Vec3::Y * rng.range(-0.03, 0.03);
            let (from, to) = (
                aside * -0.25 + tilt - Vec3::Y * down,
                aside * 0.25 - tilt - Vec3::Y * down,
            );
            self.stick(from, to, 0.032);
            if i % 2 == 0 && far == 0 {
                let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
                let out = (aside * side + Vec3::Y * rng.range(-0.5, 0.2)).normalize();
                self.leaf(
                    aside * (0.23 * side) - Vec3::Y * down,
                    out,
                    rng.range(0.13, 0.22),
                    FRESH * rng.range(0.75, 1.0),
                );
            }
        }
        // Flowers at the height of the eyes, for whoever stands before it.
        for side in [-1.0, 1.0] {
            let out = (aside * side + Vec3::Y * 0.3).normalize();
            self.flower(aside * (0.25 * side) - Vec3::Y * (self.length - 1.4), out, 0.18);
        }
    }

    fn strand(
        &mut self,
        path: impl Fn(f32) -> Vec3,
        thick: impl Fn(f32) -> f32,
        whole: f32,
        rings: usize,
        sides: usize,
    ) {
        let (points, sides) = circle(sides);
        let first = self.geometry.positions.len() as u32;
        // From the lower end upwards, so that the faces look outwards.
        for ring in 0..rings {
            let down = whole * (1.0 - ring as f32 / (rings - 1) as f32);
            for (k, point) in points[..=sides].iter().enumerate() {
                let out = vec3(point.x, 0.0, -point.y);
                let uv = vec2(k as f32 / sides as f32, down / 0.9);
                let shade = 0.72 + 0.28 * point.x.abs();
                self.geometry
                    .vertex(path(down) + out * thick(down), out, uv, tint(STEM, shade));
            }
        }
        self.geometry.weave(first, sides as u32 + 1, rings as u32);
    }

    fn stick(&mut self, from: Vec3, to: Vec3, radius: f32) {
        let ring = |center: Vec3, v: f32| crate::Ring { center, radius, v };
        self.geometry
            .tube(&[ring(from, 0.0), ring(to, 0.5)], 5, 1.0, |_, normal| {
                tint(STEM, 0.75 + 0.2 * normal.y)
            });
        let axis = (to - from).normalize_or(Vec3::X);
        self.geometry.disc(from, -axis, radius, 5, tint(FRESH, 0.7));
        self.geometry.disc(to, axis, radius, 5, tint(FRESH, 0.7));
    }

    /// Two triangles that are seen from both sides.
    fn blade(&mut self, corners: [Vec3; 4], colors: [Tint; 4]) {
        let normal = (corners[1] - corners[0])
            .cross(corners[3] - corners[0])
            .normalize_or(Vec3::Y);
        // Lit from above whichever side is seen.
        let lit = (normal * normal.y.signum() + Vec3::Y * 0.4).normalize_or(Vec3::Y);
        let uvs = [vec2(0.0, 0.0), vec2(0.4, 0.0), vec2(0.4, 0.4), vec2(0.0, 0.4)];
        let [a, b, c, d] = [0, 1, 2, 3].map(|i| self.geometry.vertex(corners[i], lit, uvs[i], colors[i]));
        self.geometry.indices.extend([a, b, c, a, c, d, a, c, b, a, d, c]);
    }

    /// A pointed leaf that is folded along its middle.
    fn leaf(&mut self, from: Vec3, out: Vec3, size: f32, color: Vec3) {
        let side = out.cross(Vec3::Y).normalize_or(Vec3::X) * (0.34 * size);
        let (middle, tip) = (
            from + out * (0.45 * size) - Vec3::Y * 0.02,
            from + out * size - Vec3::Y * (0.28 * size),
        );
        let lift = Vec3::Y * (0.12 * size);
        let [dark, bright, end] = [0.62, 1.0, 0.85].map(|shade| tint(color, shade));
        self.blade([from, middle + side + lift, tip, middle], [dark, bright, end, dark]);
        self.blade([from, middle, tip, middle - side + lift], [dark, dark, end, bright]);
    }

    fn flower(&mut self, center: Vec3, facing: Vec3, size: f32) {
        let (side, other) = crate::geometry::across(facing);
        for i in 0..6 {
            let angle = |turn: f32| {
                let angle = TAU * (i as f32 + turn) / 6.0;
                side * libm::cosf(angle) + other * libm::sinf(angle)
            };
            let base = center + facing * 0.02;
            let corners = [
                base,
                center + (angle(-0.42) * 0.62 + facing * 0.30) * size,
                center + (angle(0.0) + facing * 0.22) * size,
                center + (angle(0.42) * 0.62 + facing * 0.30) * size,
            ];
            let [deep, wide, end] = [tint(HEART, 0.95), tint(PETAL, 0.92), tint(PETAL, 1.0)];
            self.blade(corners, [deep, wide, end, wide]);
        }
        self.geometry
            .disc(center + facing * (0.16 * size), facing, 0.2 * size, 6, tint(HEART, 1.0));
    }

    /// Bends the vine so that its lower end is at `tip`.
    pub fn frames(&self, anchor: Vec3, tip: Vec3) -> Frames {
        let whole = 1.0 + TAIL / self.length;
        let mut frames = [[Vec3::ZERO; 4]; PIECES + 1];
        for (i, frame) in frames.iter_mut().enumerate() {
            let share = whole * i as f32 / PIECES as f32;
            let at = |share: f32| bend(anchor, tip, self.length, share) - anchor;
            let down = (at(share + 0.02) - at(share - 0.02)).normalize_or(Vec3::NEG_Y);
            let side = (Vec3::X - down * down.x).normalize_or(Vec3::X);
            // At rest side is X and the other one Z, as in the mesh.
            *frame = [at(share), side, down.cross(side), down];
        }
        Frames {
            frames,
            whole: whole * self.length,
        }
    }

    /// Writes the bent positions, relative to the anchor.
    pub fn bend_positions(&self, frames: &Frames, positions: &mut [[f32; 3]]) {
        for ((down, offset), position) in self.points.iter().zip(positions) {
            let [center, side, other, _] = frames.at(*down);
            *position = (center + side * offset.x + other * offset.z).to_array();
        }
    }

    pub fn bend_normals(&self, frames: &Frames, normals: &mut [[f32; 3]]) {
        for (((down, _), normal), bent) in self.points.iter().zip(&self.normals).zip(normals) {
            let [_, side, other, along] = frames.at(*down);
            let turned = side * normal.x + other * normal.z - along * normal.y;
            *bent = turned.normalize_or(Vec3::Y).to_array();
        }
    }
}

/// Pieces in which a vine bends. It is stiff enough that a few of them suffice.
const PIECES: usize = 24;

/// Middle and directions of a bent vine at even distances from the anchor.
pub struct Frames {
    frames: [[Vec3; 4]; PIECES + 1],
    whole: f32,
}

impl Frames {
    fn at(&self, down: f32) -> [Vec3; 4] {
        // The flower at the lower end goes on in the direction of the last piece.
        let place = down / self.whole * PIECES as f32;
        let index = (place as usize).min(PIECES - 1);
        let share = place - index as f32;
        [0, 1, 2, 3].map(|i| self.frames[index][i].lerp(self.frames[index + 1][i], share))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vine_keeps_its_shape_at_rest_and_follows_its_tip() {
        let vine = GrabVine::new(12.0, None, 1, 0);
        let mesh = &vine.geometry;
        assert!(
            (400..2000).contains(&mesh.triangles()),
            "{} triangles",
            mesh.triangles()
        );
        let (mut positions, mut normals) = (mesh.positions.clone(), mesh.normals.clone());
        let anchor = vec3(5.0, 20.0, 1.0);
        let rest = vine.frames(anchor, anchor - Vec3::Y * 12.0);
        vine.bend_positions(&rest, &mut positions);
        vine.bend_normals(&rest, &mut normals);
        for (new, old) in normals.iter().zip(&mesh.normals) {
            assert!(Vec3::from(*new).dot(Vec3::from(*old)) > 0.99, "{new:?} was {old:?}");
        }
        for (new, old) in positions.iter().zip(&mesh.positions) {
            assert!(
                Vec3::from(*new).distance(Vec3::from(*old)) < 0.02,
                "{new:?} was {old:?}"
            );
        }
        let tip = anchor + vec3(6.0, -10.4, 0.0);
        vine.bend_positions(&vine.frames(anchor, tip), &mut positions);
        let nearest = positions
            .iter()
            .map(|point| (Vec3::from(*point) + anchor).distance(tip))
            .fold(f32::MAX, f32::min);
        assert!(nearest < 0.12, "{nearest} m from the hands");
        assert!(
            bend(anchor, tip, 12.0, 0.0).distance(anchor) < 1e-5 && bend(anchor, tip, 12.0, 1.0).distance(tip) < 1e-5
        );
        // Half way it hangs a little nearer to the vertical than a straight line.
        let (middle, bent) = (anchor.midpoint(tip), bend(anchor, tip, 12.0, 0.5));
        assert!((0.3..1.2).contains(&(middle.x - bent.x)), "{bent}");
    }

    #[test]
    fn a_ladder_has_rungs() {
        let vine = GrabVine::new(12.0, Some(Vec2::X), 1, 0);
        let widest = vine
            .geometry
            .positions
            .iter()
            .map(|point| point[0].abs())
            .fold(0.0, f32::max);
        assert!((0.24..0.6).contains(&widest), "{widest}");
    }
}
