//! The huts of the village, high up on the trunks.

use std::f32::consts::TAU;

use glam::{Vec3, vec2, vec3};

use super::straight;
use crate::draw::{Layer, Parts, Pen};
use crate::geometry::{Geometry, Spread, Tint, tint};
use crate::tree::{Hut, Tree};

/// A ring or a cone between two circles, seen from above or outside, and from below as well if there is a colour for it.
fn collar(
    geometry: &mut Geometry,
    low: (Vec3, f32),
    high: (Vec3, f32),
    sides: usize,
    color: Tint,
    below: Option<Tint>,
) {
    let out = |k: usize| {
        let angle = TAU * k as f32 / sides as f32;
        vec3(libm::cosf(angle), 0.0, libm::sinf(angle))
    };
    let slant = vec2(low.1 - high.1, high.0.y - low.0.y);
    let slope = slant.length();
    for k in 0..sides {
        let [a, b] = [out(k), out(k + 1)];
        let corners = [
            low.0 + b * low.1,
            low.0 + a * low.1,
            high.0 + a * high.1,
            high.0 + b * high.1,
        ];
        let normals = [b, a, a, b].map(|out| (out * slant.y + Vec3::Y * slant.x).normalize_or(Vec3::Y));
        // The grain runs along the slope.
        let wide = TAU * low.1 / sides as f32 / 1.2;
        let uvs = [
            vec2(0.0, wide),
            vec2(0.0, 0.0),
            vec2(slope / 1.6, 0.0),
            vec2(slope / 1.6, wide),
        ];
        let [p, q, r, s] = [0, 1, 2, 3].map(|i| geometry.vertex(corners[i], normals[i], uvs[i], color));
        geometry.indices.extend([p, q, r, p, r, s]);
        if let Some(below) = below {
            let [p, q, r, s] = [0, 1, 2, 3].map(|i| geometry.vertex(corners[i], -normals[i], uvs[i], below));
            geometry.indices.extend([p, r, q, p, s, r]);
        }
    }
}

/// A round hut with a straw roof, windows full of light, and lanterns.
pub(super) fn hut(pen: &Pen, tree: &Tree, hut: &Hut, parts: &mut Parts) {
    let geometry = parts.at(Layer::Planks);
    let far = pen.far.min(2);
    let sides = [18, 12, 8][far];
    let light = 0.4 + 0.6 * pen.light(hut.floor.y - tree.foot.y);
    let shade = |color: Vec3, shade: f32| tint(color, shade * light);
    let (wood, straw) = (vec3(0.92, 0.74, 0.54), vec3(1.0, 0.88, 0.48));
    let at = |height: f32| hut.floor + Vec3::Y * height;
    let around = |angle: f32| vec3(libm::cosf(hut.turn + angle), 0.0, libm::sinf(hut.turn + angle));
    let porch = hut.radius + 0.6;
    // Floor, wall and a roof of two layers.
    collar(
        geometry,
        (at(0.0), porch),
        (at(0.02), 0.8 * tree.radius),
        sides,
        shade(wood, 0.9),
        Some(shade(wood, 0.4)),
    );
    collar(
        geometry,
        (at(-0.12), porch),
        (at(0.0), porch),
        sides,
        shade(wood, 0.7),
        None,
    );
    collar(
        geometry,
        // Exactly on the floor, which rises towards the tree: lower, a bright strip of the wall is seen below it, and higher, a slit above it.
        (at(0.02 * 0.6 / (porch - 0.8 * tree.radius)), hut.radius),
        (at(hut.height), hut.radius),
        sides,
        shade(wood, 0.78),
        None,
    );
    let (eaves, top) = (hut.height - 0.35, hut.height + Hut::ROOF);
    for (low, wide, high, narrow, tone) in [
        (eaves, porch + 0.15, 0.62 * eaves + 0.38 * top, 0.62 * porch, 0.86),
        (0.70 * eaves + 0.30 * top, 0.78 * porch, top, 0.75 * tree.radius, 1.0),
    ] {
        collar(
            geometry,
            (at(low), wide),
            (at(high), narrow),
            sides,
            shade(straw, tone),
            Some(shade(straw, 0.32)),
        );
    }
    // Struts.
    for i in 0..[7, 7, 4][far] {
        let out = around(TAU * (i as f32 + 0.5) / 7.0);
        let strut = straight(
            at(-1.7) + out * (0.95 * tree.radius),
            at(-0.1) + out * (0.85 * porch),
            0.09,
        );
        geometry.tube(&strut, 5, 1.0, |_, _| shade(wood, 0.5));
    }
    // A door and windows. What glows is as bright as a colour can be, on the brightest material.
    let glow = tint(vec3(1.0, 0.78, 0.30), 1.0);
    let door = shade(vec3(0.62, 0.42, 0.26), 0.7);
    for (angle, wide, low, high, layer) in [
        (0.0, 0.42, 0.05, 1.75, Layer::Planks),
        (1.35, 0.33, 0.85, 1.55, Layer::Stone),
        (2.75, 0.33, 0.85, 1.55, Layer::Stone),
        (4.15, 0.33, 0.85, 1.55, Layer::Stone),
        (5.2, 0.24, 0.95, 1.5, Layer::Stone),
    ] {
        let out = around(angle);
        let side = vec3(out.z, 0.0, -out.x);
        let middle = at(0.5 * (low + high)) + out * (hut.radius + 0.01);
        let tall = Vec3::Y * (0.5 * (high - low));
        parts.at(Layer::Planks).slab(
            middle,
            [side * (wide + 0.08), tall + Vec3::Y * 0.08, out * 0.05],
            |_| shade(wood, 0.5),
        );
        let pane = middle + out * 0.06;
        let corners = [
            pane - side * wide - tall,
            pane + side * wide - tall,
            pane + side * wide + tall,
            pane - side * wide + tall,
        ];
        let color = if layer == Layer::Stone { glow } else { door };
        parts.at(layer).quad(corners, vec2(0.2, 0.2), color);
    }
    if far < 2 {
        for angle in [0.55, 2.05, 3.45, 4.7] {
            let hook = at(eaves) + around(angle) * (porch + 0.05);
            let lamp = hook - Vec3::Y * 0.55;
            let rope = straight(lamp, hook, 0.015);
            parts.at(Layer::Planks).tube(&rope, 3, 1.0, |_, _| shade(wood, 0.4));
            parts.at(Layer::Stone).blob(
                lamp - Vec3::Y * 0.12,
                [4, 6],
                Spread::Around,
                |unit| unit * vec3(0.13, 0.18, 0.13),
                |_, _| glow,
            );
        }
    }
}
