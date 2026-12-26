//! Stones, and the altars that somebody has built of them.

use std::f32::consts::TAU;

use glam::{Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::noise;

use super::Brush;
use crate::draw::{Layer, Parts, Pen};
use crate::geometry::{Geometry, Spread, tint};
use crate::thing::Thing;

const STONE: Vec3 = vec3(0.74, 0.76, 0.70);

/// A rock with moss. A small one vanishes in the distance.
pub(super) fn rock(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let &Brush {
        far,
        light,
        moss,
        mossy,
        ..
    } = brush;
    if far >= 2 && thing.size <= 0.7 {
        return;
    }
    let (rings, sides) = [(6, 10), (4, 7), (3, 5)][far];
    let seed = thing.seed;
    // The few faces of a distant one cannot follow every dent.
    let rough = [1.0, 0.8, 0.45][far];
    let shape = |unit: Vec3| {
        let lumps = rough * 0.30 * noise(seed, 2.2 * unit.x + 5.0, 2.2 * unit.z + 1.7 * unit.y)
            + rough * 0.12 * noise(seed ^ 1, 5.0 * unit.x, 5.0 * unit.z + 4.0 * unit.y);
        let stretched = thing.ahead * (1.2 * unit.x) + thing.aside() * (0.95 * unit.z) + Vec3::Y * (0.8 * unit.y);
        stretched * (thing.size * (1.0 + lumps))
    };
    parts.at(Layer::Stone).blob(
        thing.at + Vec3::Y * (0.18 * thing.size),
        [rings, sides],
        Spread::Over,
        shape,
        |position, normal| {
            let green = mossy * (1.4 * normal.y - 0.2).clamp(0.0, 1.0);
            tint(
                STONE.lerp(moss, green),
                light * (0.45 + 0.35 * (position.y / thing.size + 0.4).clamp(0.0, 1.0) + 0.2 * normal.y.max(0.0)),
            )
        },
    );
}

/// Foot, height and radius of the stones around an altar.
pub(crate) fn altar_stones(altar: Vec3) -> impl Iterator<Item = (Vec3, f32, f32)> {
    (0..6).map(move |i| {
        let angle = TAU * (i as f32 + 0.5) / 6.0;
        let offset = vec3(libm::cosf(angle), 0.0, libm::sinf(angle)) * 2.2;
        let height = [1.55, 1.05, 1.35, 0.95, 1.5, 1.15][i];
        (altar + offset, height, 0.26)
    })
}

/// How far the flagstones of an altar lie above the ground. Feet stand on the ground, so they must not sink into the stones.
const FLAGS: f32 = 0.018;

/// A ring of standing stones around a floor of flagstones that is level with the ground.
pub(super) fn altar(pen: &Pen, altar: Vec3, geometry: &mut Geometry) {
    let light = 0.55 + 0.45 * pen.light(2.0);
    let moss = Vec3::from(pen.look.moss.0);
    let far = pen.far.min(2);
    let shade = |color: Vec3, shade: f32| tint(color, shade * light);
    let mut rng = Rng::new(u64::from(altar.x.to_bits()), "flagstones");
    // Dark earth between them.
    let earth = altar + Vec3::Y * (0.4 * FLAGS);
    geometry.disc(
        earth,
        Vec3::Y,
        1.62,
        [24, 16, 8][far],
        shade(moss.lerp(STONE, 0.3), 0.34),
    );
    geometry.disc(
        altar + Vec3::Y * FLAGS,
        Vec3::Y,
        0.40,
        [14, 10, 6][far],
        shade(vec3(0.98, 0.90, 0.62), 0.95),
    );
    for (count, from, to) in [(7, 0.44, 0.94), (12, 0.98, 1.58)] {
        let start = rng.range(0.0, TAU);
        for i in 0..count {
            let gap = 0.022 / to;
            let turn = |share: f32| {
                let angle = start + TAU * (i as f32 + share) / count as f32;
                vec3(libm::cosf(angle), 0.0, libm::sinf(angle))
            };
            let [a, b, c] = [gap, 0.5, 1.0 - gap].map(turn);
            let edge = to + rng.range(-0.07, 0.03);
            let place = |out: Vec3, away: f32| altar + out * away + Vec3::Y * FLAGS;
            let color = shade(STONE.lerp(moss, rng.range(0.0, 0.35)), rng.range(0.72, 1.0));
            let size = vec2(to - from, 0.5 * TAU * to / count as f32);
            geometry.quad(
                [place(b, from), place(b, edge), place(a, edge), place(a, from)],
                size,
                color,
            );
            geometry.quad(
                [place(c, from), place(c, edge), place(b, edge), place(b, from)],
                size,
                color,
            );
        }
    }
    for (index, (foot, height, radius)) in altar_stones(altar).enumerate() {
        let inward = (altar - foot).with_y(0.0).normalize_or(Vec3::X);
        let aside = vec3(inward.z, 0.0, -inward.x);
        let seed = pen.forest.land.data.seed ^ (index as u64 + 77);
        let (rings, sides) = [(8, 9), (5, 6), (4, 5)][pen.far.min(2)];
        geometry.blob(
            foot + Vec3::Y * (0.42 * height),
            [rings, sides],
            Spread::Around,
            |unit| {
                // A square block with worn edges.
                let square = unit / unit.abs().max_element().max(0.6);
                let worn = 1.0 + 0.12 * noise(seed, 3.0 * unit.x + 2.0 * unit.y, 3.0 * unit.z - unit.y);
                (aside * (square.x * radius * 1.05)
                    + inward * (square.z * radius * 0.7)
                    + Vec3::Y * (square.y * 0.6 * height))
                    * worn
            },
            |position, normal| {
                let low = (1.0 - (position.y + 0.42 * height) / height).clamp(0.0, 1.0);
                let green = 0.75 * low + 0.5 * (normal.y - 0.5).max(0.0);
                shade(STONE.lerp(moss, green.min(0.9)), 0.62 + 0.36 * (1.0 - low))
            },
        );
    }
}
