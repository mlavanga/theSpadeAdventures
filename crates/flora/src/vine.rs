//! Vines that can be grabbed. They have to stand out from the ones that only decorate: thick strands wound around each other, fresh
//! leaves, and a wreath of flowers where the hands belong. A ladder has two ropes twisted from fibres, with rungs tied into them.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use ts_core::Rng;
use ts_routes::Ladder;

use crate::geometry::{Geometry, Ring, circle, tint};

/// Metres of the vine that hang on below its lower end.
const TAIL: f32 = 0.45;
/// By how much something with three or four sides has to be thicker to look as thick as a round one, on average from all sides.
const THREE_SIDED: f32 = 1.15;
const FOUR_SIDED: f32 = 1.05;

/// Pale old fibre and young green one, side by side in every rope, so that one sees how it is twisted.
const FIBRE: Vec3 = vec3(0.86, 0.76, 0.48);
const GREEN: Vec3 = vec3(0.50, 0.72, 0.22);
/// Leaves in the shade and in the light.
const LEAF: Vec3 = vec3(0.30, 0.62, 0.12);
const FRESH: Vec3 = vec3(0.62, 0.98, 0.20);
/// A petal at its sides and at its tip, and the middle of the flower. In bright light the picture loses its colours, so they are deeper than they
/// look. The shader finds them by how much more red than green they are, and lets them glow in their own colour.
const PETAL: Vec3 = vec3(0.56, 0.035, 0.008);
const EDGE: Vec3 = vec3(0.86, 0.15, 0.025);
const HEART: Vec3 = vec3(1.0, 0.56, 0.06);
/// Where the picture of the vine is brightest and has no fibres, or a petal would look like a piece of wood. `ts_materials` paints it, and a test
/// there looks at this place.
const SMOOTH: Vec2 = vec2(0.872, 0.690);
/// Freshly peeled wood, and what ties it.
const RUNG: Vec3 = vec3(1.0, 0.84, 0.58);
const LASHING: Vec3 = vec3(0.60, 0.48, 0.28);

/// A vine at rest, and how each of its points hangs on it.
pub struct GrabVine {
    /// The mesh relative to the anchor, when the vine hangs straight down.
    pub geometry: Geometry,
    /// For every point its distance from the anchor along the vine, and its offset from there while the vine hangs straight down.
    points: Vec<(f32, Vec3)>,
    normals: Vec<Vec3>,
    length: f32,
    /// Leaves and flowers of a few large faces, for a vine that is seen from afar. They hang where those of the finest version hang, or one
    /// would see how the one takes the place of the other.
    is_plain: bool,
}

/// A horizontal direction.
fn heading(angle: f32) -> Vec3 {
    vec3(libm::cosf(angle), 0.0, libm::sinf(angle))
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
    /// `aside` is the horizontal direction of the rungs of a ladder, `perp()` of the one in which it faces; other vines have none. `far` is 0
    /// for the finest version.
    pub fn new(length: f32, aside: Option<Vec2>, seed: u64, far: usize) -> Self {
        let mut vine = Self {
            geometry: Geometry::default(),
            points: Vec::new(),
            normals: Vec::new(),
            length,
            is_plain: far > 0,
        };
        // Every version takes the same numbers from it, in the same order.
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
        let whole = self.length + TAIL;
        let (rings, sides, wide) = [(46, 5, 1.0), (26, 4, FOUR_SIDED)][far.min(1)];
        let phase = rng.range(0.0, TAU);
        // Two strands as thick as an arm, and a young one that climbs up around them.
        for (turn, twist, away, radius, sides, color) in [
            (0.0, 3.6, 0.05, 0.058 * wide, sides, FIBRE),
            (PI, 3.6, 0.05, 0.054 * wide, sides, GREEN),
            (phase, -2.7, 0.105, 0.019, 3, LEAF * 1.25),
        ] {
            let path = move |down: f32| {
                let angle = turn + twist * down;
                vec3(libm::cosf(angle) * away, -down, libm::sinf(angle) * away)
            };
            let thick = move |down: f32| {
                let knots = 1.0 + 0.13 * libm::sinf(4.3 * down + turn + phase);
                radius * knots * (1.0 - 0.75 * ((down - whole + 0.5) / 0.5).clamp(0.0, 1.0))
            };
            self.strand(path, thick, whole, rings, sides, color);
        }
        for i in 0..20 {
            let down = 0.6 + (whole - 2.0) * (i as f32 + rng.unit()) / 20.0;
            let out = (rng.heading() + Vec3::Y * rng.range(-0.5, 0.3)).normalize();
            let size = rng.range(0.20, 0.34);
            self.leaf(out * 0.08 - Vec3::Y * down, out, size, LEAF.lerp(FRESH, rng.unit()));
        }
        // A wreath of larger leaves above the hands, and the flowers in it.
        for i in 0..7 {
            let angle = TAU * i as f32 / 7.0 + rng.range(-0.3, 0.3);
            let out = (heading(angle) + Vec3::Y * rng.range(-0.1, 0.5)).normalize();
            let height = 0.80 + 0.2 * (i % 2) as f32;
            let color = LEAF.lerp(FRESH, 0.5 + 0.5 * rng.unit());
            self.leaf(
                out * 0.07 - Vec3::Y * (self.length - height),
                out,
                rng.range(0.34, 0.46),
                color,
            );
        }
        for i in 0..5 {
            let angle = 0.4 + TAU * i as f32 / 5.0 + rng.range(-0.15, 0.15);
            let out = (heading(angle) + Vec3::Y * rng.range(-0.15, 0.35)).normalize();
            let height = 0.62 + 0.24 * (i % 2) as f32;
            self.flower(
                out * 0.13 - Vec3::Y * (self.length - height),
                out,
                rng.range(0.22, 0.31),
            );
        }
        // A few smaller ones farther up lead the eye to the wreath, and a last one hangs from the end.
        for i in 0..2 {
            let out = (rng.heading() + Vec3::Y * 0.2).normalize();
            let height = 2.3 + 1.9 * i as f32 + rng.range(-0.4, 0.4);
            self.flower(
                out * 0.11 - Vec3::Y * (self.length - height),
                out,
                rng.range(0.17, 0.22),
            );
        }
        self.flower(Vec3::NEG_Y * whole, Vec3::NEG_Y, 0.16);
    }

    fn ladder(&mut self, aside: Vec3, rng: &mut Rng, far: usize) {
        let whole = self.length + 0.1;
        // To whoever stands before it.
        let ahead = vec3(aside.z, 0.0, -aside.x);
        let (rings, sides, thick) = [(48, 4, 0.032), (22, 4, 0.032 * FOUR_SIDED)][far.min(1)];
        // Half of the distance between the ropes, which do not hang as straight as if they were made of steel.
        let wide = |side: f32, down: f32| Ladder::HALF + 0.016 * libm::sinf(1.9 * down + side);
        for side in [-1.0, 1.0] {
            for (turn, color) in [(0.0, FIBRE), (PI, GREEN)] {
                let path = move |down: f32| {
                    let angle = turn + side * 5.2 * down;
                    aside * (side * wide(side, down) + 0.027 * libm::cosf(angle)) + ahead * (0.027 * libm::sinf(angle))
                        - Vec3::Y * down
                };
                self.strand(path, |_| thick, whole, rings, sides, color);
            }
        }
        for i in 1..(whole / Ladder::STEP) as usize {
            let down = Ladder::STEP * i as f32;
            let tilt = Vec3::Y * rng.range(-0.02, 0.02);
            let end = |side: f32, more: f32| (aside * side) * (wide(side, down) + more) + tilt * side - Vec3::Y * down;
            let more = [rng.range(0.07, 0.12), rng.range(0.07, 0.12)];
            let color = RUNG * rng.range(0.8, 1.0);
            self.stick(end(-1.0, more[0]), end(1.0, more[1]), rng.range(0.030, 0.037), color);
            for side in [-1.0, 1.0] {
                self.lashing(end(side, -0.045), end(side, 0.045), 0.05);
            }
            if i % 3 == 0 {
                let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
                let out = (aside * side + ahead * rng.range(-0.5, 0.5) + Vec3::Y * rng.range(-0.5, 0.2)).normalize();
                let color = LEAF.lerp(FRESH, rng.unit());
                self.leaf(end(side, 0.03), out, rng.range(0.15, 0.25), color);
            }
        }
        // Flowers at the height of the eyes, for whoever stands before it, and some farther up.
        for (side, height, size) in [
            (-1.0, 1.35, 0.20),
            (1.0, 1.55, 0.18),
            (1.0, 4.1, 0.17),
            (-1.0, 6.9, 0.17),
        ] {
            let out = (aside * (0.55 * side) + ahead + Vec3::Y * 0.25).normalize();
            self.flower(
                aside * (0.26 * side) - Vec3::Y * (self.length - height).max(0.3),
                out,
                size,
            );
        }
    }

    fn strand(
        &mut self,
        path: impl Fn(f32) -> Vec3,
        thick: impl Fn(f32) -> f32,
        whole: f32,
        rings: usize,
        sides: usize,
        color: Vec3,
    ) {
        let (points, sides) = circle(sides);
        let first = self.geometry.positions.len() as u32;
        // From the lower end upwards, so that the faces look outwards.
        for ring in 0..rings {
            let down = whole * (1.0 - ring as f32 / (rings - 1) as f32);
            let middle = path(down);
            for (k, point) in points[..=sides].iter().enumerate() {
                let out = vec3(point.x, 0.0, -point.y);
                let uv = vec2(k as f32 / sides as f32, down / 0.9);
                let place = middle + out * thick(down);
                // Dark where the strands touch each other.
                let away =
                    vec2(place.x - middle.x, place.z - middle.z).dot(vec2(middle.x, middle.z).normalize_or_zero());
                let shade = 0.74 + 0.26 * (away / thick(down)).clamp(-1.0, 1.0);
                self.geometry.vertex(place, out, uv, tint(color, shade));
            }
        }
        self.geometry.weave(first, sides as u32 + 1, rings as u32);
    }

    fn stick(&mut self, from: Vec3, to: Vec3, radius: f32, color: Vec3) {
        let (sides, radius) = if self.is_plain {
            (3, radius * THREE_SIDED)
        } else {
            (5, radius)
        };
        let ring = |center: Vec3, v: f32| Ring { center, radius, v };
        self.geometry
            .tube(&[ring(from, 0.0), ring(to, 0.5)], sides, 1.0, |_, normal| {
                tint(color, 0.8 + 0.2 * normal.y)
            });
        // From afar nobody sees its ends.
        if self.is_plain {
            return;
        }
        let axis = (to - from).normalize_or(Vec3::X);
        self.geometry.disc(from, -axis, radius, 5, tint(color, 0.95));
        self.geometry.disc(to, axis, radius, 5, tint(color, 0.95));
    }

    /// The cord around a rung and its rope.
    fn lashing(&mut self, from: Vec3, to: Vec3, radius: f32) {
        let ring = |share: f32, radius: f32| Ring {
            center: from.lerp(to, share),
            radius,
            v: 0.3 * share,
        };
        let color = |_: Vec3, normal: Vec3| tint(LASHING, 0.75 + 0.25 * normal.y);
        if self.is_plain {
            let radius = 0.85 * THREE_SIDED * radius;
            return self
                .geometry
                .tube(&[ring(0.0, radius), ring(1.0, radius)], 3, 1.0, color);
        }
        let rings = [ring(0.0, 0.7 * radius), ring(0.5, radius), ring(1.0, 0.7 * radius)];
        self.geometry.tube(&rings, 5, 1.0, color);
    }

    /// Triangles between corners that are seen from both sides and lit from above, whichever side is seen.
    fn blade<const CORNERS: usize, const FACES: usize>(
        &mut self,
        corners: [(Vec3, Vec3); CORNERS],
        normal: Vec3,
        faces: [[usize; 3]; FACES],
    ) {
        let lit = (normal * normal.y.signum() + Vec3::Y * 0.4).normalize_or(Vec3::Y);
        let middle = corners[0].0;
        let places = corners.map(|(place, color)| {
            let uv = vec2(0.5, 0.5) + vec2(place.x - middle.x, place.y + place.z - middle.y - middle.z);
            self.geometry.vertex(place, lit, uv, tint(color, 1.0))
        });
        for [a, b, c] in faces.map(|face| face.map(|corner| places[corner])) {
            self.geometry.indices.extend([a, b, c, a, c, b]);
        }
    }

    /// A pointed leaf that is folded along its middle and hangs over at its tip.
    fn leaf(&mut self, from: Vec3, out: Vec3, size: f32, color: Vec3) {
        let side = out.cross(Vec3::Y).normalize_or(Vec3::X);
        let normal = side.cross(out);
        let place = |ahead: f32, wide: f32| {
            let hangs = 0.38 * ahead * ahead - 0.22 * wide.abs();
            from + (out * ahead + side * wide - Vec3::Y * hangs) * size
        };
        let (deep, bright) = (color * 0.62, color);
        if self.is_plain {
            // As large as the other one.
            let corners = [
                (place(0.0, 0.0), deep),
                (place(0.48, 0.31), bright),
                (place(1.0, 0.0), bright),
                (place(0.48, -0.31), bright * 0.88),
            ];
            return self.blade(corners, normal, [[0, 1, 2], [0, 2, 3]]);
        }
        let corners = [
            (place(0.0, 0.0), deep),
            (place(0.36, 0.0), deep * 1.15),
            (place(0.72, 0.0), color * 0.8),
            (place(1.0, 0.0), bright),
            (place(0.34, 0.27), bright),
            (place(0.70, 0.19), bright),
            (place(0.34, -0.27), bright * 0.88),
            (place(0.70, -0.19), bright * 0.88),
        ];
        let half = |near: usize, far: usize| [[0, near, 1], [1, near, far], [1, far, 2], [2, far, 3]];
        self.blade(corners, normal, half(4, 5));
        self.blade(corners, normal, half(6, 7));
    }

    /// Five rounded petals around a yellow middle, each hollow like a spoon.
    fn flower(&mut self, center: Vec3, facing: Vec3, size: f32) {
        const PETALS: usize = 5;
        let (side, other) = crate::geometry::across(facing);
        // One looks at its front, and light also comes through a petal. Only of the one that hangs down one sees the back.
        let front = if facing.y < -0.5 { -facing } else { facing };
        for i in 0..PETALS {
            // `turn` goes across a petal, whose sides are at -0.5 and 0.5.
            let place = |turn: f32, away: f32, up: f32| {
                let angle = TAU * (i as f32 + turn) / PETALS as f32;
                let out = side * libm::cosf(angle) + other * libm::sinf(angle);
                (out * away + facing * up) * size
            };
            let hollow = place(0.0, 0.55, 0.13);
            let mut petal = |corners: &[(Vec3, Vec3)], faces: &[[u32; 3]]| {
                let first = self.geometry.positions.len() as u32;
                for (corner, color) in corners {
                    // Its rim leans towards its middle, and all petals lean towards the middle of the flower.
                    let lean = (hollow - *corner) * (0.9 / size) - hollow * (0.35 / size);
                    let normal = (front + lean - facing * lean.dot(facing) + Vec3::Y * 0.4).normalize_or(Vec3::Y);
                    self.geometry
                        .vertex(center + *corner, normal, SMOOTH, tint(*color, 1.0));
                }
                for [a, b, c] in faces.iter().map(|face| face.map(|corner| first + corner)) {
                    self.geometry.indices.extend([a, b, c, a, c, b]);
                }
            };
            if self.is_plain {
                let edge = PETAL.lerp(EDGE, 0.6);
                let corners = [
                    (place(0.0, 0.05, 0.05), HEART),
                    (place(-0.37, 1.0, 0.28), edge),
                    (place(0.37, 1.0, 0.28), edge),
                ];
                petal(&corners, &[[0, 1, 2]]);
                continue;
            }
            let corners = [
                (place(0.0, 0.05, 0.05), HEART),
                (place(-0.42, 0.50, 0.27), PETAL),
                (place(-0.30, 0.90, 0.31), EDGE),
                (place(0.0, 1.08, 0.18), EDGE),
                (place(0.30, 0.90, 0.31), EDGE),
                (place(0.42, 0.50, 0.27), PETAL),
            ];
            petal(&corners, &[[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]]);
        }
        let first = self.geometry.uvs.len();
        self.geometry.disc(
            center + facing * (0.15 * size),
            facing,
            0.19 * size,
            if self.is_plain { 4 } else { 6 },
            tint(HEART, 1.0),
        );
        self.geometry.uvs[first..].fill(SMOOTH.to_array());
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

    /// A vine as somebody sees it who stands so far away that a pixel is this wide, in metres: how much of every pixel is covered, and with
    /// which colour. The nearest part hides the others.
    fn picture(mesh: &Geometry, pixel: f32) -> Vec<([f32; 3], f32)> {
        const WIDE: usize = 24;
        /// Points of a pixel in each direction.
        const FINE: usize = 4;
        let high = (14.0 / pixel) as usize * FINE;
        let wide = WIDE * FINE;
        let step = pixel / FINE as f32;
        let mut points = vec![(f32::MIN, [0.0f32; 3]); wide * high];
        for face in mesh.indices.as_chunks::<3>().0 {
            let corners = face.map(|corner| Vec3::from(mesh.positions[corner as usize]));
            let colors = face.map(|corner| mesh.colors[corner as usize]);
            let [a, b, c] = corners.map(|corner| vec2(corner.x / step + 0.5 * wide as f32, -corner.y / step));
            let area = (b - a).perp_dot(c - a);
            // It looks away. In the picture y points downwards.
            if area >= -1e-6 {
                continue;
            }
            let (low, top) = (a.min(b).min(c).floor(), a.max(b).max(c).ceil());
            for y in low.y.max(0.0) as usize..(top.y.max(0.0) as usize).min(high) {
                for x in low.x.max(0.0) as usize..(top.x.max(0.0) as usize).min(wide) {
                    let at = vec2(x as f32 + 0.5, y as f32 + 0.5);
                    let shares = [(b, c), (c, a), (a, b)].map(|(from, to)| (to - from).perp_dot(at - from) / area);
                    if shares.iter().any(|share| *share < 0.0) {
                        continue;
                    }
                    let mix = |values: [f32; 3]| (0..3).map(|i| shares[i] * values[i]).sum::<f32>();
                    let depth = mix(corners.map(|corner| corner.z));
                    if depth > points[y * wide + x].0 {
                        let color = [0, 1, 2].map(|i| mix(colors.map(|color| color[i] as f32 / 255.0)));
                        points[y * wide + x] = (depth, color);
                    }
                }
            }
        }
        let share = 1.0 / (FINE * FINE) as f32;
        (0..WIDE * high / FINE)
            .map(|index| {
                let (x, y) = (index % WIDE * FINE, index / WIDE * FINE);
                let inside = (0..FINE * FINE).map(|i| points[(y + i / FINE) * wide + x + i % FINE]);
                inside
                    .filter(|(depth, _)| *depth > f32::MIN)
                    .fold(([0.0; 3], 0.0), |(sum, covered), (_, color)| {
                        ([0, 1, 2].map(|i| sum[i] + share * color[i]), covered + share)
                    })
            })
            .collect()
    }

    /// Where the simpler mesh takes the place of the finer one, 45 m from the camera, nobody shall see it happen. On a phone that is 22 m.
    #[test]
    fn from_afar_the_simpler_vine_looks_like_the_finer_one() {
        // Pixels of a screen of 720 lines at both distances.
        for pixel in [0.072, 0.036] {
            for aside in [None, Some(Vec2::X)] {
                let (mut all, mut other, mut fewer) = (0.0, 0.0, 0.0f32);
                for seed in 0..12 {
                    let length = 9.0 + 0.3 * seed as f32;
                    let [fine, coarse] = [0, 1].map(|far| GrabVine::new(length, aside, seed, far).geometry);
                    fewer = fewer.max(coarse.triangles() as f32 / fine.triangles() as f32);
                    for (fine, coarse) in picture(&fine, pixel).iter().zip(picture(&coarse, pixel)) {
                        all += fine.1;
                        let color = (0..3).map(|i| (fine.0[i] - coarse.0[i]).abs()).sum::<f32>() / 3.0;
                        other += color.max((fine.1 - coarse.1).abs());
                    }
                }
                let change = other / all;
                println!("{pixel} m, rungs {aside:?}: {change:.3} of the picture change, {fewer:.2} of the triangles");
                assert!(change < 0.15, "{change} of the picture change");
                assert!(fewer < 0.42, "{fewer} of the triangles");
            }
        }
    }

    /// Vines that hold are found by their form and by their flowers, not by one flat colour.
    #[test]
    fn vines_have_the_colours_of_plants_and_flowers_where_the_hands_belong() {
        for aside in [None, Some(Vec2::X)] {
            let vine = GrabVine::new(12.0, aside, 5, 0);
            let mesh = &vine.geometry;
            let green = |color: &&crate::Tint| color[1] > color[0] && color[1] > color[2];
            let greens = mesh.colors.iter().filter(green).count() as f32 / mesh.colors.len() as f32;
            assert!((0.15..0.75).contains(&greens), "{greens} of it is green");
            let is_petal = |color: &crate::Tint| color[0] > 130 && color[1] < color[0] / 4 && color[2] < 20;
            let petals = mesh
                .colors
                .iter()
                .zip(&mesh.positions)
                .filter(|(color, _)| is_petal(color));
            let near = petals.filter(|(_, place)| (-12.5..-10.3).contains(&place[1])).count();
            assert!(near >= 24, "{near} corners of petals near the hands");
        }
    }
}
