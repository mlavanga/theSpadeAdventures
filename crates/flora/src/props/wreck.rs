//! The wrecks of the machines that felled trees. Nearby they consist of plates that have lost most of their paint, of single track links, and of
//! everything else that nobody sees from afar.

use std::f32::consts::TAU;

use glam::{Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::noise;

use super::Brush;
use super::iron::{RUST, STEEL};
use crate::draw::{Layer, Parts};
use crate::geometry::{Geometry, Ring, Tint, across, tint};
use crate::thing::{TRACK, Thing};

/// What is left of the paint is yellow or red.
const PAINTS: [Vec3; 2] = [vec3(1.0, 0.63, 0.10), vec3(0.80, 0.15, 0.08)];
/// Glass and leather.
const LAMP: Vec3 = vec3(0.86, 0.90, 0.80);
const SEAT: Vec3 = vec3(0.24, 0.17, 0.13);

/// One of them while it is drawn.
struct Wreck<'a> {
    thing: &'a Thing,
    /// Half of its length.
    long: f32,
    light: f32,
    moss: Vec3,
    mossy: f32,
    paint: Vec3,
    /// How much of the paint is gone.
    worn: f32,
}

impl Wreck<'_> {
    /// So many metres ahead of its middle, above the ground, and to its right.
    fn at(&self, ahead: f32, up: f32, aside: f32) -> Vec3 {
        self.thing.at + self.thing.ahead * ahead + self.thing.up * up + self.thing.aside() * aside
    }

    /// Ahead, upwards and to the right, each so many metres long.
    fn half(&self, ahead: f32, up: f32, aside: f32) -> [Vec3; 3] {
        [self.thing.ahead * ahead, self.thing.up * up, self.thing.aside() * aside]
    }

    /// Metal with moss where the rain falls.
    fn dirty(&self, color: Vec3, shade: f32) -> impl Fn(Vec3) -> Tint + use<> {
        let (moss, mossy, light) = (self.moss, self.mossy, self.light);
        move |normal: Vec3| {
            let green = 0.55 * mossy * (normal.y - 0.3).max(0.0);
            tint(color.lerp(moss, green), light * shade * (0.72 + 0.28 * normal.y))
        }
    }

    /// The colour of a corner of a plate. Rust begins at the edges and runs down, and some plates have lost all of their paint.
    fn plate(&self, plate: usize, place: Vec3, normal: Vec3, rusty: f32) -> Tint {
        let from = place - self.thing.at;
        let own = noise(self.thing.seed, 7.3 * plate as f32, 0.5);
        let spots = noise(self.thing.seed ^ 5, 2.3 * from.x + 1.7 * from.y, 2.3 * from.z);
        let rust = (self.worn + 0.55 * own + 0.35 * spots + 0.75 * rusty).clamp(0.0, 1.0);
        // The picture is dark where it is rusty, so what is left of the paint has to be bright.
        let shade = (1.45 - 0.80 * rust.max(0.8 * rusty)) * (1.0 + 0.10 * own);
        self.dirty(self.paint.lerp(RUST, rust), shade)(normal)
    }
}

/// A pipe from one point to another one. Its picture is as long as it is wide: stretched along it, rust looks like the grain of wood.
fn rod(from: Vec3, to: Vec3, radius: f32) -> [Ring; 2] {
    let long = from.distance(to) / (TAU * radius);
    [(from, 0.0), (to, long)].map(|(center, v)| Ring { center, radius, v })
}

/// Two tracks, a hull, a cabin without panes, and an arm with a claw.
pub(super) fn engine(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let (pen, geometry) = (brush.pen, parts.at(Layer::Metal));
    let mut rng = Rng::new(thing.seed, "looks");
    let (moss, mossy) = pen.moss();
    let wreck = Wreck {
        thing,
        long: 0.5 * thing.length,
        light: pen.light(1.5),
        moss,
        mossy,
        paint: PAINTS[usize::from(rng.chance(0.4))],
        worn: rng.range(0.02, 0.36),
    };
    // From afar one sees the colour of paint and rust together.
    let hull = wreck.dirty(wreck.paint.lerp(RUST, wreck.worn + 0.25), 0.95);
    tracks(geometry, &wreck, pen.far, &mut rng);
    let mut first = 0;
    let mut part = |geometry: &mut Geometry, center: Vec3, half: [Vec3; 3]| {
        if pen.far == 0 {
            plates(geometry, center, half, |plate, place, normal, rusty| {
                wreck.plate(first + plate, place, normal, rusty)
            });
            first += 40;
        } else {
            geometry.slab(center, half, &hull);
        }
    };
    let long = wreck.long;
    part(geometry, wreck.at(0.25, 1.35, 0.0), wreck.half(long - 0.55, 0.48, 0.86));
    part(geometry, wreck.at(0.9, 1.95, 0.0), wreck.half(long - 1.35, 0.24, 0.72));
    let cabin = -0.24 * thing.length;
    part(geometry, wreck.at(cabin, 2.05, 0.0), wreck.half(0.78, 0.28, 0.8));
    let [joint, tip] = thing.arm().map(|point| thing.at + point);
    let reach = tip - joint;
    let along = reach.normalize_or(thing.ahead);
    // The second one points downwards.
    let (side, down) = across(along);
    part(geometry, joint.midpoint(tip), [reach * 0.5, side * 0.15, down * 0.2]);

    room(geometry, &wreck, cabin, pen.far, &hull, &mut rng);
    let pipe = rod(wreck.at(1.0, 2.1, -0.5), wreck.at(1.0, 3.3, -0.5), 0.09);
    geometry.tube(&pipe, 6, 1.0, |_, normal| wreck.dirty(RUST, 0.8)(normal));
    // Two claws at the end of the arm.
    for way in [-1.0, 1.0] {
        let knee = tip + Vec3::NEG_Y * 0.55 + thing.ahead * (way * 0.42);
        let end = knee + Vec3::NEG_Y * 0.55 - thing.ahead * (way * 0.28);
        for (from, to) in [(tip, knee), (knee, end)] {
            geometry.tube(&rod(from, to, 0.08), 5, 1.0, |_, normal| {
                wreck.dirty(STEEL, 0.75)(normal)
            });
        }
    }
    if pen.far == 0 {
        // What lifted the arm, and the bolts in its joints.
        let point = |ahead: f32, below: f32| joint + along * ahead + down * below;
        let (foot, middle, end) = (point(0.35, 0.36), point(1.7, 0.33), point(2.6, 0.24));
        geometry.tube(&rod(foot, middle, 0.085), 7, 1.0, |_, normal| {
            wreck.dirty(STEEL, 0.45)(normal)
        });
        geometry.disc(middle, along, 0.085, 7, tint(STEEL, 0.25 * wreck.light));
        geometry.tube(&rod(middle, end, 0.04), 5, 1.0, |_, normal| {
            wreck.dirty(Vec3::splat(1.0), 1.1)(normal)
        });
        for (place, radius) in [(joint, 0.17), (end, 0.09), (tip, 0.14)] {
            for way in [side, -side] {
                let out = place + way * 0.21;
                geometry.tube(&rod(place, out, radius), 7, 1.0, |_, normal| {
                    wreck.dirty(STEEL.lerp(RUST, 0.5), 0.7)(normal)
                });
                geometry.disc(out, way, radius, 7, tint(RUST, 0.85 * wreck.light));
            }
        }
    }
    if pen.far < 2 {
        trimmings(geometry, &wreck, pen.far);
    }
}

/// The tracks, seen from the side: flat rings with round ends, in which wheels run.
fn tracks(geometry: &mut Geometry, wreck: &Wreck, far: usize, rng: &mut Rng) {
    let long = wreck.long;
    let z = wreck.thing.aside();
    for side in [-1.0, 1.0] {
        let track = [
            (-1.0, 0.0),
            (-0.93, 0.36),
            (-0.74, 0.5),
            (0.74, 0.5),
            (0.93, 0.36),
            (1.0, 0.0),
            (0.88, -0.34),
            (0.66, -0.5),
            (-0.66, -0.5),
            (-0.88, -0.34),
        ];
        let outline = track.map(|(ahead, up)| wreck.at(ahead * long, TRACK + (0.5 + up) * 0.95, side * 1.15));
        if far > 0 {
            extrude(geometry, &outline, z * 0.31, wreck.dirty(STEEL * 0.62, 0.62));
        } else {
            // Between the wheels and between the links it is dark.
            extrude(geometry, &outline, z * 0.30, wreck.dirty(STEEL * 0.62, 0.22));
            links(geometry, wreck, &outline, rng);
        }
        if far >= 2 {
            continue;
        }
        let mut wheel = |ahead: f32, up: f32, radius: f32| {
            let hub = wreck.at(ahead, up, side * 1.15);
            let disc = |geometry: &mut Geometry, out: f32, radius: f32, color: Tint| {
                geometry.disc(hub + z * (side * out), z * side, radius, 8, color);
            };
            if far > 0 {
                disc(geometry, 0.35, radius, tint(RUST, 0.75 * wreck.light));
            } else {
                disc(geometry, 0.315, radius, tint(STEEL.lerp(RUST, 0.4), 0.95 * wreck.light));
                disc(geometry, 0.328, 0.70 * radius, tint(RUST, 0.38 * wreck.light));
            }
        };
        for i in 0..4 {
            wheel(long * (-0.54 + 0.36 * i as f32), 0.38, 0.27);
        }
        if far == 0 {
            wheel(-0.83 * long, 0.56, 0.31);
            wheel(0.83 * long, 0.56, 0.31);
        }
    }
}

/// The links of a track: plates that stand out from its band, wider than that, with gaps between them. Some are lost.
fn links(geometry: &mut Geometry, wreck: &Wreck, outline: &[Vec3], rng: &mut Rng) {
    /// Metres from one to the next, then half of their length, of their thickness and of their width.
    const STEP: f32 = 0.35;
    const HALF: Vec3 = vec3(0.125, 0.028, 0.345);
    let count = outline.len();
    let middle = outline.iter().sum::<Vec3>() / count as f32;
    let edges = || (0..count).map(|index| (outline[index], outline[(index + 1) % count]));
    let around: f32 = edges().map(|(from, to)| from.distance(to)).sum();
    let step = around / (around / STEP).round();
    // Metres to the next link from the beginning of an edge
    let mut next = 0.0;
    for (from, to) in edges() {
        let along = (to - from).normalize_or(wreck.thing.ahead);
        let out = along.cross(wreck.thing.aside());
        let out = if out.dot(from - middle) < 0.0 { -out } else { out };
        while next < from.distance(to) {
            let center = from + along * next + out * (HALF.y - 0.004);
            next += step;
            if rng.chance(0.06) {
                continue;
            }
            let color = wreck.dirty(STEEL.lerp(RUST, rng.range(0.20, 0.85)), rng.range(0.42, 0.68));
            let [x, y, z] = [along * HALF.x, out * HALF.y, along.cross(out) * HALF.z];
            // Its inner face lies on the band, and below the track its outer one lies on the ground.
            let faces = [(x, y, z), (-x, z, y), (z, x, y), (-z, y, x), (y, z, x)];
            let count = if out.dot(wreck.thing.up) < -0.8 { 4 } else { 5 };
            for (out, right, up) in &faces[..count] {
                face(geometry, center + *out, *right, *up, color(out.normalize_or(Vec3::Y)));
            }
        }
        next -= from.distance(to);
    }
}

/// The cabin above its floor: a roof on four posts. Nearby one sees that somebody sat in there; from afar only that it is dark.
fn room(geometry: &mut Geometry, wreck: &Wreck, cabin: f32, far: usize, hull: &impl Fn(Vec3) -> Tint, rng: &mut Rng) {
    geometry.slab(wreck.at(cabin, 3.12, 0.0), wreck.half(0.88, 0.07, 0.9), hull);
    for (ahead, aside) in [(-0.72, -0.74), (0.72, -0.74), (0.72, 0.74), (-0.72, 0.74)] {
        geometry.slab(wreck.at(cabin + ahead, 2.7, aside), wreck.half(0.06, 0.42, 0.06), hull);
    }
    let dark = |shade: f32| wreck.dirty(STEEL, shade);
    if far >= 2 {
        geometry.slab(wreck.at(cabin, 2.7, 0.0), wreck.half(0.62, 0.4, 0.64), dark(0.10));
        return;
    }
    let leather = wreck.dirty(SEAT, 0.8);
    geometry.slab(
        wreck.at(cabin - 0.70, 2.52, 0.0),
        wreck.half(0.025, 0.21, 0.68),
        dark(0.5),
    );
    geometry.slab(
        wreck.at(cabin - 0.16, 2.46, 0.0),
        wreck.half(0.25, 0.08, 0.25),
        &leather,
    );
    geometry.slab(
        wreck.at(cabin - 0.42, 2.78, 0.0),
        wreck.half(0.06, 0.26, 0.23),
        &leather,
    );
    if far > 0 {
        return;
    }
    // Sills, the bars that kept branches out, a panel, and two levers.
    for side in [-0.74, 0.74] {
        geometry.slab(wreck.at(cabin, 2.60, side), wreck.half(0.68, 0.03, 0.03), hull);
    }
    for bar in 0..6 {
        if rng.chance(0.25) {
            continue;
        }
        let aside = -0.55 + 0.22 * bar as f32;
        let bar = rod(
            wreck.at(cabin + 0.72, 2.32, aside),
            wreck.at(cabin + 0.72, 3.07, aside + rng.range(-0.05, 0.05)),
            0.016,
        );
        geometry.tube(&bar, 4, 1.0, |_, normal| dark(0.6)(normal));
    }
    geometry.slab(
        wreck.at(cabin + 0.46, 2.46, 0.0),
        wreck.half(0.09, 0.14, 0.46),
        dark(0.4),
    );
    for side in [-0.2, 0.2] {
        let lever = rod(
            wreck.at(cabin + 0.32, 2.4, side),
            wreck.at(cabin + 0.24, 2.84, 1.3 * side),
            0.016,
        );
        geometry.tube(&lever, 4, 1.0, |_, normal| dark(0.9)(normal));
    }
}

/// What is flat on the hull: dark openings before the motor and behind, and two lamps. Nearby the openings have slats, and one sees bolts.
fn trimmings(geometry: &mut Geometry, wreck: &Wreck, far: usize) {
    let (thing, long, light) = (wreck.thing, wreck.long, wreck.light);
    let (x, y, z) = (thing.ahead, thing.up, thing.aside());
    let (black, slat) = (tint(STEEL, 0.07), tint(RUST, 0.85 * light));
    // The motor stands under the deck, and its grilles are on both sides and in front.
    let motor = 0.9 + 0.30 * (long - 1.35);
    let front = |up: f32, aside: f32, out: f32| wreck.at(long - 0.45 + out, up, aside);
    let behind = |up: f32, out: f32| wreck.at(0.80 - long - out, up, 0.0);
    face(geometry, front(1.95, 0.0, 0.010), -z * 0.46, y * 0.18, black);
    face(geometry, behind(1.34, 0.010), z * 0.50, y * 0.24, black);
    for side in [-1.0, 1.0] {
        let right = x * side;
        let on = |ahead: f32, up: f32, out: f32| wreck.at(ahead, up, side * (0.72 + out));
        face(geometry, on(motor, 1.95, 0.010), right * 0.52, y * 0.17, black);
        let lamp = wreck.at(long - 0.30, 1.62, 0.60 * side);
        if far > 0 {
            geometry.disc(lamp + x * 0.012, x, 0.10, 6, tint(LAMP, 0.7 * light));
            continue;
        }
        geometry.disc(lamp + x * 0.012, x, 0.125, 9, tint(STEEL, 0.30 * light));
        geometry.disc(lamp + x * 0.022, x, 0.085, 9, tint(LAMP, light));
        for row in 0..4 {
            let up = 1.95 - 0.12 + 0.08 * row as f32;
            face(geometry, on(motor, up, 0.022), right * 0.52, y * 0.018, slat);
        }
        // Bolts along the upper edge of the hull and of the deck.
        for index in 0..7 {
            let share = index as f32 / 6.0;
            let hull = wreck.at(0.25 + (long - 0.62) * (2.0 * share - 1.0), 1.755, side * 0.872);
            let deck = wreck.at(0.9 + (long - 1.42) * (2.0 * share - 1.0), 2.155, side * 0.732);
            for bolt in [hull, deck] {
                face(
                    geometry,
                    bolt,
                    (right + y) * 0.019,
                    (y - right) * 0.019,
                    tint(STEEL, 1.35 * light),
                );
            }
        }
    }
    if far > 0 {
        return;
    }
    for column in 0..6 {
        let aside = -0.375 + 0.15 * column as f32;
        face(geometry, front(1.95, aside, 0.022), -z * 0.022, y * 0.18, slat);
    }
    for row in 0..5 {
        let up = 1.34 - 0.18 + 0.09 * row as f32;
        face(geometry, behind(up, 0.022), z * 0.50, y * 0.020, slat);
    }
}

/// A flat face around a place, seen from where `right` x `up` points to.
fn face(geometry: &mut Geometry, center: Vec3, right: Vec3, up: Vec3, color: Tint) {
    let corners = [
        center - right - up,
        center + right - up,
        center + right + up,
        center - right + up,
    ];
    geometry.quad(corners, vec2(2.0 * right.length(), 2.0 * up.length()), color);
}

/// A box like a slab, only that its faces consist of plates about as long as they are wide, each with a strip along its edges. `look` tints a
/// corner by the number of its plate, by its place and its normal, and by how soon rust gets there: 0 in the upper half of a plate, 1 at its
/// edges.
fn plates(geometry: &mut Geometry, center: Vec3, [x, y, z]: [Vec3; 3], look: impl Fn(usize, Vec3, Vec3, f32) -> Tint) {
    /// Width of the strips, and the smallest length of a plate.
    const STRIP: f32 = 0.055;
    const SHORT: f32 = 1.0;
    let faces = [(x, y, z), (-x, z, y), (y, z, x), (-y, x, z), (z, x, y), (-z, y, x)];
    for (face, (out, right, up)) in faces.into_iter().enumerate() {
        let normal = out.normalize_or(Vec3::Y);
        let size = 2.0 * vec2(right.length(), up.length());
        let pieces = |long: f32, wide: f32| (long / wide.max(SHORT)).round().clamp(1.0, 4.0);
        let [columns, rows] = [pieces(size.x, size.y), pieces(size.y, size.x)];
        // Two plates share the line between them: where it is, whether it is that line, and which plate is before it.
        let line = |index: usize, plates: f32, long: f32| {
            let strip = (STRIP * plates / long).min(0.3);
            let (plate, share) = (index / 3, [0.0, strip, 1.0 - strip][index % 3]);
            ((plate as f32 + share) / plates, index.is_multiple_of(3), plate)
        };
        let (wide, high) = (3 * columns as usize + 1, 3 * rows as usize + 1);
        let first = geometry.end().0 as u32;
        for row in 0..high {
            for column in 0..wide {
                let (across, is_side, left) = line(column, columns, size.x);
                let (upwards, is_end, below) = line(row, rows, size.y);
                let place = |across: f32, upwards: f32| {
                    center + out + right * (2.0 * across - 1.0) + up * (2.0 * upwards - 1.0)
                };
                let middle = place((left as f32 + 0.5) / columns, (below as f32 + 0.5) / rows);
                let at = place(across, upwards);
                let rusty = if is_side || is_end {
                    1.0
                } else if at.y < middle.y - 0.03 {
                    0.4
                } else {
                    0.0
                };
                let color = look(4 * face + left + below, at, normal, rusty);
                geometry.vertex(at, normal, vec2(across, 1.0 - upwards) * size, color);
            }
        }
        geometry.weave(first, wide as u32, high as u32);
    }
}

/// A flat outline, given anticlockwise as seen against `half`, made as thick as twice `half`.
fn extrude(geometry: &mut Geometry, outline: &[Vec3], half: Vec3, color: impl Fn(Vec3) -> Tint) {
    let count = outline.len();
    let middle = outline.iter().sum::<Vec3>() / count as f32;
    for i in 0..count {
        let (a, b) = (outline[i], outline[(i + 1) % count]);
        let out = (b - a).cross(half).normalize_or(Vec3::Y);
        let out = if out.dot(a - middle) < 0.0 { -out } else { out };
        let mut corners = [a - half, b - half, b + half, a + half];
        if (corners[1] - corners[0]).cross(corners[3] - corners[0]).dot(out) < 0.0 {
            corners.reverse();
        }
        geometry.quad(corners, vec2(1.0, 0.6), color(out));
        for face in [half, -half] {
            let mut corners = [middle, a, b];
            if (a - middle).cross(b - middle).dot(face) < 0.0 {
                corners.swap(1, 2);
            }
            let normal = face.normalize_or(Vec3::Z);
            let [p, q, r] = corners.map(|at| {
                let uv = vec2(at.dot(Vec3::X + Vec3::Z), at.y) / 1.5;
                geometry.vertex(at + face, normal, uv, color(normal))
            });
            geometry.indices.extend([p, q, r]);
        }
    }
}
