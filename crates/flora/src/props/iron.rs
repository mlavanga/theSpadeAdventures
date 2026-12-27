//! What the machines have left behind: cog wheels, saw blades and pipes. Their wrecks are in `wreck.rs`.

use std::f32::consts::{PI, TAU};

use glam::{Vec3, vec2, vec3};
use ts_worldgen::Kind;

use super::{Brush, straight};
use crate::draw::{Layer, Parts, Pen};
use crate::geometry::{Geometry, tint};
use crate::thing::Thing;

/// Colours of old machines: rust and bare steel.
pub(super) const RUST: Vec3 = vec3(0.72, 0.42, 0.26);
pub(super) const STEEL: Vec3 = vec3(0.56, 0.56, 0.58);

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
