//! Water lilies: round leaves with a cut that float in loose groups, and here and there a flower.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::Leaf;

use super::Brush;
use crate::draw::{Layer, Parts};
use crate::geometry::{DYED, EVEN, Geometry, LIES, tint};
use crate::thing::Thing;

/// The smallest and the largest group.
const LEAVES: (usize, usize) = (5, 9);
/// Width of the smallest leaf in metres. How wide the largest one is stands in `world.ron`.
const YOUNG: f32 = 0.25;
/// Metres above the water: so little that they seem to lie on it, and enough for the depth of far pixels.
const ABOVE: f32 = 0.012;
/// The water below a leaf is at least so deep, or it would lie on the mud.
const FLOATS: f32 = 0.07;

/// A leaf: its middle, its radius, and the way into which its cut opens.
type Pad = (Vec3, f32, f32);

pub(super) fn lilies(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let &Brush { pen, far, .. } = brush;
    let mut rng = Rng::new(thing.seed, "lilies");
    let land = &pen.forest.land;
    // A leaf floats if there is water below its whole rim.
    let floats = |at: Vec3, radius: f32| {
        let mut points = (0..9).map(|point| {
            let (sin, cos) = libm::sincosf(TAU * point as f32 / 8.0);
            // The last one is its middle.
            let out = if point < 8 { radius } else { 0.0 };
            vec2(at.x + cos * out, at.z + sin * out)
        });
        points.all(|point| land.water(point).is_some_and(|water| water.depth > FLOATS))
    };
    let geometry = parts.at(Layer::Foliage);
    let light = pen.light(1.0);
    let count = LEAVES.0 + rng.below(LEAVES.1 - LEAVES.0 + 1);
    let mut pads: [Pad; LEAVES.1] = [(Vec3::ZERO, 0.0, 0.0); LEAVES.1];
    let mut placed = 0;
    // The first leaf is the largest one. Whatever finds no room on the water is left out.
    for _ in 0..24 * count {
        if placed == count {
            break;
        }
        let width = if placed == 0 {
            thing.length
        } else {
            rng.range(YOUNG, thing.length)
        };
        let at = thing.at + rng.heading() * (thing.size * rng.unit().sqrt());
        let pad = (at, 0.5 * width, rng.range(0.0, TAU));
        let is_free = |(other, wide, _): &Pad| other.distance(at) > 0.93 * (wide + pad.1);
        if pads[..placed].iter().all(is_free) && floats(at, pad.1) {
            leaf(geometry, far, pad, light, &mut rng);
            pads[placed] = pad;
            placed += 1;
        }
    }
    if rng.chance(0.42) && placed > 0 {
        let (at, radius, _) = pads[0];
        let beside = at + rng.heading() * (radius + 0.04);
        let is_pink = rng.chance(0.5);
        let first = geometry.end().0;
        flower(geometry, far, beside, light, is_pink, &mut rng);
        geometry.dye(first, DYED, EVEN);
    }
}

/// A round leaf with a cut from its rim to its middle. Some have a rim that is raised a little.
fn leaf(geometry: &mut Geometry, far: usize, (at, radius, cut): Pad, light: f32, rng: &mut Rng) {
    let sides = [13, 9, 5][far];
    let (old, raised) = (rng.unit(), if rng.chance(0.35) { rng.range(0.018, 0.035) } else { 0.0 });
    let open = rng.range(0.24, 0.50);
    // From a fresh green to the yellow and red of old leaves.
    let green = vec3(0.50, 0.86, 0.30).lerp(vec3(0.74, 0.82, 0.30), rng.unit());
    let green = green.lerp(vec3(0.95, 0.60, 0.28), 0.75 * (old - 0.72).max(0.0) / 0.28);
    let light = light * rng.range(0.80, 1.05);
    let first = geometry.end().0 as u32;
    let mut corner = |share: f32, turn: usize| {
        let way = turn as f32 / sides as f32;
        let (sin, cos) = libm::sincosf(cut + 0.5 * open + (TAU - open) * way);
        let out = vec3(cos, 0.0, sin);
        let is_rim = share > 0.99;
        let lift = if is_rim && far == 0 { raised } else { 0.0 };
        // It is a little higher in its middle, or bent up at its rim.
        let lean = if lift > 0.0 { -0.55 } else { 0.22 * share };
        let color = if is_rim {
            green.lerp(vec3(0.80, 0.42, 0.24), 0.45)
        } else {
            green
        };
        let shade = light * (0.86 + 0.14 * share);
        // The rosette has a leaf whose veins rise from its rib to the left. Here they run from the middle to the rim, all around there and back.
        let along = 1.0 - (2.0 * way - 1.0).abs();
        let rib = vec2(0.526, 0.40).lerp(vec2(0.546, 0.655), along);
        let picture = rib - Vec2::splat(0.01 + 0.085 * share);
        let [red, green, blue, _] = tint(color, shade);
        geometry.vertex(
            at + out * (radius * share) + Vec3::Y * (ABOVE + lift),
            (Vec3::Y + out * lean).normalize(),
            picture,
            [red, green, blue, LIES + Leaf::Rosette as u8],
        );
    };
    // Every triangle has a corner of its own in the middle, each at another place of the picture. Only nearby the rim has a colour of its own.
    let rows: &[(f32, usize)] = if far == 0 {
        &[(0.0, 0), (0.86, 1), (1.0, 1)]
    } else {
        &[(0.0, 0), (1.0, 1)]
    };
    for &(share, more) in rows {
        (0..sides + more).for_each(|turn| corner(share, turn));
    }
    let row = sides as u32 + 1;
    for middle in first..first + sides as u32 {
        let rim = middle + row - 1;
        geometry.indices.extend([middle, rim + 1, rim]);
        if far == 0 {
            geometry
                .indices
                .extend([rim, rim + 1, rim + 1 + row, rim, rim + 1 + row, rim + row]);
        }
    }
}

/// An open flower: pointed petals in circles, the inner ones steeper, around a yellow middle.
fn flower(geometry: &mut Geometry, far: usize, at: Vec3, light: f32, is_pink: bool, rng: &mut Rng) {
    let (tip, foot) = if is_pink {
        (vec3(0.90, 0.36, 0.52), vec3(0.94, 0.72, 0.76))
    } else {
        (vec3(0.90, 0.90, 0.86), vec3(0.86, 0.86, 0.62))
    };
    let turned = rng.range(0.0, TAU);
    let size = rng.range(0.115, 0.145);
    // Petals, how far they reach outwards and upwards, and half of their width, as shares of its size.
    let circles: &[(usize, Vec3)] = match far {
        0 => &[
            (9, vec3(1.0, 0.34, 0.24)),
            (8, vec3(0.74, 0.62, 0.21)),
            (5, vec3(0.38, 0.76, 0.17)),
        ],
        1 => &[(6, vec3(1.0, 0.36, 0.34)), (4, vec3(0.55, 0.70, 0.30))],
        _ => &[(4, vec3(0.95, 0.50, 0.50))],
    };
    for (circle, &(petals, form)) in circles.iter().enumerate() {
        for petal in 0..petals {
            let turn = turned + TAU * (petal as f32 + 0.5 * (circle % 2) as f32) / petals as f32;
            let (sin, cos) = libm::sincosf(turn);
            let (out, aside) = (vec3(cos, 0.0, sin), vec3(-sin, 0.0, cos));
            let place = |share: f32, side: f32| {
                // It rises more steeply towards its tip, and its sides are higher than its middle.
                let rise = form.y * share * (0.55 + 0.45 * share) + 0.22 * form.z * side.abs();
                let way = out * (0.12 + form.x * share) + Vec3::Y * (0.10 + rise) + aside * (form.z * side);
                at + way * size
            };
            let normal = (Vec3::Y * (0.4 + form.x) - out * form.y).normalize();
            let color = |share: f32| tint(foot.lerp(tip, share), light * (0.74 + 0.26 * share));
            let corners = [(0.0, 0.0), (0.55, 1.0), (1.0, 0.0), (0.55, -1.0)];
            let [a, b, c, d] = corners.map(|(share, side)| {
                geometry.vertex(place(share, side), normal, vec2(0.5 + 0.5 * side, share), color(share))
            });
            geometry.indices.extend([a, b, c, a, c, d]);
        }
    }
    if far < 2 {
        let middle = at + Vec3::Y * (0.34 * size);
        geometry.disc(middle, Vec3::Y, 0.24 * size, 6, tint(vec3(0.95, 0.62, 0.10), light));
    }
}
