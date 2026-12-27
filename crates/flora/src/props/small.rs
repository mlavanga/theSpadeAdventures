//! Small things that something alive has made: mushrooms, cocoons and webs. Nobody sees them from far away.

use std::f32::consts::TAU;

use glam::{Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::{Kind, noise};

use super::{Brush, straight};
use crate::draw::{Layer, Parts, Pen};
use crate::geometry::{GLOWS, Geometry, SMOOTH, Spread, tint};
use crate::thing::Thing;

/// Colour of mushrooms that glow, as dark as leaves: most of what one sees is their own light. How strong that is stands in `surfaces.ron`.
const GLOW: Vec3 = vec3(0.072, 0.185, 0.105);

/// A cocoon of the spiders.
pub(super) fn cocoon(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let far = brush.far;
    if far >= 2 {
        return;
    }
    let seed = thing.seed;
    parts.at(Layer::Stone).blob(
        thing.at + Vec3::Y * (0.55 * thing.size),
        [[7, 9], [4, 6]][far],
        Spread::Around,
        |unit| {
            let wound =
                1.0 + 0.07 * libm::sinf(9.0 * unit.y + 3.0 * unit.x) + 0.12 * noise(seed, 3.0 * unit.x, 3.0 * unit.y);
            unit * vec3(0.8, 1.35, 0.8) * (thing.size * wound)
        },
        |_, normal| tint(vec3(0.95, 0.95, 0.88), 0.5 + 0.3 * normal.y.max(0.0)),
    );
}

/// A few mushrooms that stand together. Those that glow are made like leaves: only their surface has something that glows and costs nothing.
pub(super) fn mushrooms(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let &Brush { pen, far, light, .. } = brush;
    if far >= 2 {
        return;
    }
    let mut rng = Rng::new(thing.seed, "looks");
    let hat = [vec3(0.95, 0.50, 0.24), vec3(0.98, 0.84, 0.62), vec3(0.80, 0.32, 0.26)][rng.below(3)];
    let glows = thing.kind == Kind::Glowcap;
    let layer = if glows { Layer::Foliage } else { Layer::Stone };
    let start = parts.get(layer).end();
    // Close by they throw the shade of the second level, so none may be missing there.
    for i in 0..5 {
        let foot = thing.at + rng.heading() * (0.35 * i as f32 * thing.size + 0.04);
        let size = thing.size * rng.range(0.45, 1.0);
        // Each has the ground below itself, which is not level. Where it slopes, the lower side of the stem reaches it as well.
        let foot = pen.forest.land.on(vec2(foot.x, foot.z)) - Vec3::Y * (0.15 * size);
        let top = foot + Vec3::Y * (1.35 * size);
        let geometry = parts.at(layer);
        geometry.tube(&straight(foot, top, 0.18 * size), 5, 1.0, |place, _| {
            if glows {
                // Its light falls down along the stem.
                let near = (place.y - foot.y) / (top.y - foot.y);
                tint(GLOW, 0.25 + 0.60 * near)
            } else {
                tint(vec3(0.96, 0.92, 0.80), 0.7 * light)
            }
        });
        geometry.blob(
            top,
            [[6, 9], [4, 6]][far],
            Spread::Over,
            |unit| unit * vec3(1.0, if unit.y > 0.0 { 0.62 } else { 0.10 }, 1.0) * (0.72 * size),
            |place, normal| {
                if glows {
                    // It comes from the gills and the rim. On its top the hat is thick.
                    let rim = place.with_y(0.0).length() / (0.72 * size);
                    tint(GLOW, 1.0 - 0.62 * normal.y.max(0.0) * (1.0 - 0.7 * rim * rim * rim))
                } else {
                    tint(hat, light * (0.62 + 0.38 * normal.y))
                }
            },
        );
    }
    if glows {
        parts.at(layer).dye(start.0, GLOWS, SMOOTH);
        parts.throw_plants(start, pen.level);
    }
}

/// A web in a frame that is tied to two trunks. Its threads are as thin as hair, and the surface draws them as wide as a pixel (`stem` in
/// `surfaces.ron`). No spider works with a ruler, and here and there a thread is torn.
pub(super) fn web(pen: &Pen, [middle, wide, tall]: [Vec3; 3], geometry: &mut Geometry) {
    const MOST: usize = 17;
    let (spokes, rings, thin) = [(MOST, 12, 0.002), (11, 5, 0.004)][pen.far.min(1)];
    let color = tint(vec3(0.96, 1.0, 0.98), 0.62);
    let mut rng = Rng::new(pen.forest.land.data.seed ^ u64::from(middle.x.to_bits()), "web");
    let turns: [f32; MOST] = std::array::from_fn(|spoke| TAU * (spoke as f32 + rng.range(-0.3, 0.3)) / spokes as f32);
    let point = |spoke: usize, share: f32| {
        let (sin, cos) = libm::sincosf(turns[spoke % spokes]);
        // The outer end reaches the frame between the trunks.
        let reach = 1.0 / cos.abs().max(sin.abs()).max(0.75);
        let sag = 0.08 * share * (1.0 - share) * tall.length();
        middle + wide * (cos * share * reach.min(1.25)) + tall * (sin * share * reach.min(1.2)) - Vec3::Y * sag
    };
    let mut thread = |from: Vec3, to: Vec3| {
        geometry.tube(&straight(from, to, thin), 3, 1.0, |_, _| color);
    };
    for spoke in 0..spokes {
        thread(middle, point(spoke, 1.0));
        thread(point(spoke, 1.0), point(spoke + 1, 1.0));
    }
    for ring in 0..rings {
        let share = (ring as f32 + 1.0 + rng.range(-0.2, 0.2)) / (rings as f32 + 0.8);
        for spoke in 0..spokes {
            if !rng.chance(0.12) {
                thread(point(spoke, share), point(spoke + 1, share));
            }
        }
    }
}
