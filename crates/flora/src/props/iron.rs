//! What the machines have left behind: cog wheels, saw blades, pipes, and the wrecks themselves.

use std::f32::consts::{PI, TAU};

use glam::{Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::Kind;

use super::{Brush, straight};
use crate::draw::{Layer, Parts, Pen};
use crate::geometry::{Geometry, Tint, across, tint};
use crate::thing::{TRACK, Thing};

/// Colours of old machines: paint, rust, bare steel.
const PAINT: Vec3 = vec3(0.92, 0.66, 0.24);
const RUST: Vec3 = vec3(0.72, 0.42, 0.26);
const STEEL: Vec3 = vec3(0.56, 0.56, 0.58);

pub(super) fn gear(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let teeth = [12, 12, 7][brush.far];
    wheel(brush.pen, thing, teeth, 0.16, 0.42, RUST, parts.at(Layer::Metal));
}

pub(super) fn blade(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let teeth = [22, 14, 9][brush.far];
    wheel(brush.pen, thing, teeth, 0.13, 0.14, STEEL, parts.at(Layer::Metal));
}

/// A pipe with flanges.
pub(super) fn pipe(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let &Brush {
        sides,
        light,
        moss,
        mossy,
        ..
    } = brush;
    let half = thing.ahead * (0.5 * thing.length);
    let middle = thing.at + Vec3::Y * (0.72 * thing.size);
    let geometry = parts.at(Layer::Metal);
    let rust = |shade: f32| {
        move |_: Vec3, normal: Vec3| {
            tint(
                RUST.lerp(moss, 0.4 * mossy * normal.y.max(0.0)),
                shade * light * (0.75 + 0.25 * normal.y),
            )
        }
    };
    geometry.tube(
        &straight(middle - half, middle + half, thing.size),
        sides + 2,
        2.0,
        rust(1.0),
    );
    for (at, out) in [(-0.92, 0.09), (0.92, 0.09), (0.0, 0.05)] {
        // Flanges.
        let at = middle + half * at;
        let axis = thing.ahead * 0.07;
        geometry.tube(
            &straight(at - axis, at + axis, thing.size + out),
            sides + 2,
            2.0,
            rust(0.8),
        );
        geometry.disc(
            at - axis,
            -thing.ahead,
            thing.size + out,
            sides + 2,
            tint(RUST, 0.10 * light),
        );
        geometry.disc(
            at + axis,
            thing.ahead,
            thing.size + out,
            sides + 2,
            tint(RUST, 0.10 * light),
        );
    }
}

/// A cog wheel or a saw blade: how many teeth, how deep they are, and the hole, both as a share of the radius.
fn wheel(pen: &Pen, thing: &Thing, teeth: usize, depth: f32, hole: f32, color: Vec3, geometry: &mut Geometry) {
    let (middle, normal, up) = thing.wheel();
    let side = up.cross(normal);
    let is_saw = thing.kind == Kind::Blade;
    // Corners of one tooth: share of the way to the next one, and whether it is the tip.
    let corners: &[(f32, bool)] = if is_saw {
        &[(0.0, true), (0.12, false)]
    } else {
        &[(0.0, false), (0.14, true), (0.5, true), (0.64, false)]
    };
    let count = teeth * corners.len();
    let half = normal * (0.5 * thing.length);
    let light = pen.light(1.0);
    let (moss, mossy) = pen.moss();
    let shade = |height: f32| {
        tint(
            color.lerp(moss, 0.5 * mossy * (0.4 - height).clamp(0.0, 1.0)),
            light * (0.7 + 0.25 * height),
        )
    };
    let point = |index: usize| {
        let (share, is_tip) = corners[index % corners.len()];
        let angle = TAU * ((index / corners.len()) as f32 + share) / teeth as f32;
        let out = side * libm::cosf(angle) + up * libm::sinf(angle);
        (out, thing.size * if is_tip { 1.0 } else { 1.0 - depth })
    };
    for index in 0..count {
        let ((out, radius), (next, wide)) = (point(index), point((index + 1) % count));
        let (color, inner) = (shade(out.y), hole * thing.size);
        for face in [half, -half] {
            let [a, b, c, d] = [
                middle + out * inner,
                middle + out * radius,
                middle + next * wide,
                middle + next * inner,
            ]
            .map(|p| p + face);
            // The other face runs the other way round.
            let corners = if face == half { [a, b, c, d] } else { [d, c, b, a] };
            geometry.quad(corners, vec2(1.0, 1.0) * thing.size, color);
        }
        let rim = [
            middle + out * radius + half,
            middle + out * radius - half,
            middle + next * wide - half,
            middle + next * wide + half,
        ];
        geometry.quad(rim, vec2(1.0, thing.length), color);
        let bore = [
            middle + next * inner + half,
            middle + next * inner - half,
            middle + out * inner - half,
            middle + out * inner + half,
        ];
        geometry.quad(bore, vec2(1.0, thing.length), color);
    }
    if !is_saw {
        // Spokes and hub.
        for i in 0..2 {
            let angle = 0.3 + 0.5 * PI * i as f32;
            let out = side * libm::cosf(angle) + up * libm::sinf(angle);
            let wide = normal.cross(out);
            geometry.slab(
                middle,
                [out * (0.48 * thing.size), wide * (0.09 * thing.size), half * 0.6],
                |normal| shade(normal.y),
            );
        }
        geometry.tube(
            &straight(middle - half * 1.3, middle + half * 1.3, 0.16 * thing.size),
            8,
            1.0,
            |_, normal| shade(normal.y),
        );
        geometry.disc(middle - half * 1.3, -normal, 0.16 * thing.size, 8, shade(0.2));
        geometry.disc(middle + half * 1.3, normal, 0.16 * thing.size, 8, shade(0.2));
    }
}

/// The wreck of a machine that felled trees: two tracks, a hull, a cabin with empty windows, and an arm with a claw.
pub(super) fn engine(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let (pen, geometry) = (brush.pen, parts.at(Layer::Metal));
    let mut rng = Rng::new(thing.seed, "looks");
    let light = pen.light(1.5);
    let (moss, mossy) = pen.moss();
    let (x, z, y) = (thing.ahead, thing.aside(), thing.up);
    let at = |ahead: f32, up: f32, aside: f32| thing.at + x * ahead + y * up + z * aside;
    let dirty = |color: Vec3, shade: f32| {
        move |normal: Vec3| {
            let green = 0.55 * mossy * (normal.y - 0.3).max(0.0);
            tint(color.lerp(moss, green), light * shade * (0.72 + 0.28 * normal.y))
        }
    };
    let long = 0.5 * thing.length;
    for side in [-1.0, 1.0] {
        // The track, seen from the side: a flat ring with round ends.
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
        let outline = track.map(|(ahead, up)| at(ahead * long, TRACK + (0.5 + up) * 0.95, side * 1.15));
        extrude(geometry, &outline, z * 0.31, dirty(STEEL * 0.62, 0.8));
        if pen.far < 2 {
            for i in 0..4 {
                let hub = at(long * (-0.6 + 0.4 * i as f32), 0.42, side * 1.15);
                let out = z * (side * 0.35);
                geometry.disc(hub + out, z * side, 0.30, 8, tint(RUST, 0.75 * light));
            }
        }
    }
    let hull = dirty(PAINT.lerp(RUST, rng.range(0.15, 0.6)), 0.95);
    geometry.slab(at(0.25, 1.35, 0.0), [x * (long - 0.55), y * 0.48, z * 0.86], hull);
    geometry.slab(
        at(0.9, 1.95, 0.0),
        [x * (long - 1.35), y * 0.24, z * 0.72],
        dirty(RUST, 0.9),
    );
    // The cabin: floor, roof, four posts, and darkness behind the empty windows.
    let cabin = -0.24 * thing.length;
    geometry.slab(at(cabin, 2.05, 0.0), [x * 0.78, y * 0.28, z * 0.8], hull);
    geometry.slab(at(cabin, 3.12, 0.0), [x * 0.88, y * 0.07, z * 0.9], hull);
    geometry.slab(at(cabin, 2.7, 0.0), [x * 0.62, y * 0.4, z * 0.64], |_| {
        tint(STEEL, 0.10)
    });
    for (ahead, aside) in [(-0.72, -0.74), (0.72, -0.74), (0.72, 0.74), (-0.72, 0.74)] {
        geometry.slab(at(cabin + ahead, 2.7, aside), [x * 0.06, y * 0.42, z * 0.06], hull);
    }
    let pipe = straight(at(1.0, 2.1, -0.5), at(1.0, 3.3, -0.5), 0.09);
    geometry.tube(&pipe, 6, 1.0, |_, normal| dirty(RUST, 0.8)(normal));
    let [joint, tip] = thing.arm().map(|point| thing.at + point);
    let reach = tip - joint;
    let along = reach.normalize_or(x);
    let (side, up) = across(along);
    geometry.slab(joint.midpoint(tip), [reach * 0.5, side * 0.15, up * 0.2], hull);
    // Two claws at the end of the arm.
    for way in [-1.0, 1.0] {
        let knee = tip + Vec3::NEG_Y * 0.55 + x * (way * 0.42);
        let end = knee + Vec3::NEG_Y * 0.55 - x * (way * 0.28);
        for (from, to) in [(tip, knee), (knee, end)] {
            geometry.tube(&straight(from, to, 0.08), 5, 1.0, |_, normal| {
                dirty(STEEL, 0.75)(normal)
            });
        }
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
