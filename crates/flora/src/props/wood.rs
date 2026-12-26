//! Wood that lies and stands around: logs, stumps, piles, the trunks of tree ferns, and the pillars of the arenas.

use std::f32::consts::TAU;

use glam::{Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::noise;

use super::platform::PLANKS;
use super::{Brush, straight};
use crate::draw::{Layer, Parts};
use crate::geometry::{Ring, Tint, tint};
use crate::thing::Thing;

/// Freshly cut wood.
const CUT: Vec3 = vec3(1.0, 0.86, 0.60);

/// Of what a cut face is made. Far away it is not worth a mesh of its own.
fn cut_layer(far: usize) -> Layer {
    if far < 2 { Layer::Planks } else { Layer::Wood }
}

/// A felled trunk with two cut faces.
fn felled(parts: &mut Parts, far: usize, ends: [Vec3; 2], radius: f32, color: impl Fn(Vec3, Vec3) -> Tint, cut: Tint) {
    let sides = [10, 7, 5][far];
    let [from, to] = ends;
    let axis = (to - from).normalize_or(Vec3::X);
    let around = libm::roundf(2.6 * radius).max(1.0);
    parts
        .at(Layer::Wood)
        .tube(&straight(from, to, radius), sides, around, color);
    cut_face(parts, far, from, -axis, radius, sides, cut);
    cut_face(parts, far, to, axis, radius, sides, cut);
}

/// A cut face shows the rings of the years: the boards of the picture run in circles around its middle. Far away it is a plain disc.
fn cut_face(parts: &mut Parts, far: usize, center: Vec3, normal: Vec3, radius: f32, sides: usize, color: Tint) {
    let geometry = parts.at(cut_layer(far));
    if far >= 2 {
        geometry.disc(center, normal, radius, sides, color);
        return;
    }
    let shift = center.x.fract().abs();
    geometry.rings(center, normal, radius, sides, |share, around| {
        let across = shift + 10.0 * share / PLANKS.0 as f32;
        // Bark around it, and the oldest wood is the darkest.
        let tone = if share > 0.99 { 0.45 } else { 0.8 + 0.2 * share };
        let [red, green, blue, open] = color;
        let dim = |part: u8| (f32::from(part) * tone) as u8;
        (vec2(around, across) / PLANKS.2, [dim(red), dim(green), dim(blue), open])
    });
}

/// A fallen trunk, with the rest of a branch and with what grows on old wood.
pub(super) fn log(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let &Brush {
        pen, far, light, bark, ..
    } = brush;
    let half = thing.ahead * (0.5 * thing.length);
    let mut rng = Rng::new(thing.seed, "looks");
    let middle = thing.at + Vec3::Y * (0.72 * thing.size);
    let cut = tint(bark * 0.9, 0.6 * light);
    felled(
        parts,
        far,
        [middle - half, middle + half],
        thing.size,
        brush.wood(0.9),
        cut,
    );
    if far < 2 {
        // The rest of a branch, and what grows on old wood.
        let stub = middle + half * rng.range(-0.3, 0.5);
        let out = (Vec3::Y * 0.8 + thing.aside() * rng.range(-0.8, 0.8)).normalize();
        let rings = [
            Ring {
                center: stub,
                radius: 0.4 * thing.size,
                v: 0.0,
            },
            Ring {
                center: stub + out * (2.4 * thing.size),
                radius: 0.16 * thing.size,
                v: 0.5,
            },
        ];
        parts.at(Layer::Wood).tube(&rings, 5, 1.0, brush.wood(0.85));
        for _ in 0..7 - 3 * far {
            let foot = middle + half * rng.range(-0.95, 0.95) + Vec3::Y * (0.9 * thing.size);
            let height = rng.range(0.2, 0.5);
            pen.small_plant(foot, height, pen.light(1.0), &mut rng, parts.at(Layer::Foliage));
        }
    }
}

/// What is left of a felled tree.
pub(super) fn stump(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let &Brush {
        pen,
        far,
        sides,
        light,
        bark,
        moss,
        mossy,
    } = brush;
    let top = thing.at + Vec3::Y * thing.length;
    // Its roots go down into the ground, also where it falls away.
    let ways = [(1.0, 0.0), (0.7, 0.7), (0.0, 1.0), (-0.7, 0.7)].map(|(x, z)| vec2(x, z) * (1.5 * thing.size));
    let heights = ways.iter().flat_map(|way| [*way, -*way]).map(|way| {
        let at = thing.place() + way;
        pen.forest.land.height(at.x, at.y)
    });
    let fall = thing.at.y - heights.fold(thing.at.y, f32::min);
    let ring = |height: f32, wide: f32| Ring {
        center: thing.at + Vec3::Y * height,
        radius: wide * thing.size,
        v: height / 2.5,
    };
    let rings = [
        ring(-(fall + 0.15).max(0.4), 1.5),
        ring(0.12, 1.22),
        ring(0.5 * thing.length, 1.04),
        ring(thing.length, 1.0),
    ];
    let geometry = parts.at(Layer::Wood);
    geometry.tube(&rings, sides + 3, 3.0, |position, normal| {
        let low = 1.0 - ((position.y - thing.at.y) / thing.length).clamp(0.0, 1.0);
        tint(
            bark.lerp(moss, 0.8 * mossy * low),
            light * (0.6 + 0.3 * (1.0 - low) + 0.1 * normal.y),
        )
    });
    let cut = tint(CUT, 0.95 * light);
    cut_face(parts, far, top, Vec3::Y, thing.size, sides + 3, cut);
}

/// Logs piled up between posts.
pub(super) fn pile(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let &Brush { pen, far, light, .. } = brush;
    let half = thing.ahead * (0.5 * thing.length);
    let mut rng = Rng::new(thing.seed, "looks");
    for (index, at) in thing.logs().into_iter().enumerate() {
        let slip = half * (0.12 * rng.range(-1.0, 1.0));
        let ends = [thing.at + at - half + slip, thing.at + at + half + slip];
        let shade = 0.78 + 0.08 * (index / 2) as f32;
        felled(
            parts,
            far,
            ends,
            thing.size,
            brush.wood(shade),
            tint(CUT, light * rng.range(0.8, 1.0)),
        );
    }
    // Posts that hold it.
    if far < 2 {
        for (along, side) in [(-0.6, -1.0), (0.6, -1.0), (-0.6, 1.0), (0.6, 1.0)] {
            let foot = thing.at + half * along + thing.aside() * (side * 3.2 * thing.size);
            let foot = pen.forest.land.on(vec2(foot.x, foot.z));
            let post = straight(foot - Vec3::Y * 0.3, foot + Vec3::Y * 1.5, 0.08);
            parts.at(Layer::Wood).tube(&post, 5, 1.0, brush.wood(0.9));
        }
    }
}

/// The trunk of a tree fern: straight and fibrous, thicker at its foot and where the old fronds have broken off.
pub(super) fn tree_fern(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let top = thing.top();
    let ring = |share: f32, radius: f32| Ring {
        center: (thing.at - Vec3::Y * 0.3).lerp(top, share) + thing.aside() * (0.05 * libm::sinf(5.0 * share)),
        radius,
        v: 0.5 * thing.size * share,
    };
    let rings = [ring(0.0, 0.22), ring(0.25, 0.12), ring(0.75, 0.10), ring(1.0, 0.15)];
    parts
        .at(Layer::Wood)
        .tube(&rings, brush.sides.min(7), 1.0, brush.wood(0.55));
}

/// The stump of a giant that broke off high above a man. It is as thick as it is solid, and long splinters stand around its hollow heart.
pub(super) fn pillar(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let &Brush {
        pen,
        far,
        light,
        bark,
        moss,
        mossy,
        ..
    } = brush;
    // The corners of the coarsest one are among those of the others, so its splinters stay the same.
    let sides = [18, 18, 9][far];
    let (radius, height, seed) = (thing.size, thing.length, thing.seed);
    let mut rng = Rng::new(seed, "looks");
    let turn = rng.range(0.0, TAU);
    // How far the wood stands up on each side.
    let splinter = |out: Vec3| {
        let torn = 0.45 * noise(seed, 1.9 * out.x, 1.9 * out.z) + 0.55 * noise(seed ^ 1, 7.3 * out.x, 7.3 * out.z);
        // It has fallen to one side, where the wood stands up longest.
        height - 0.1 + 0.8 * (torn + 0.4 * out.dot(thing.ahead)).clamp(-0.9, 0.7)
    };
    let ring = |above: f32| Ring {
        center: thing.at + Vec3::Y * above,
        radius,
        v: above / 2.5,
    };
    let heights = [-0.5, 0.0, 0.18, 0.5, 1.2, 2.6, 4.0, height];
    let rings: &[Ring] = &heights.map(ring);
    let last = rings.len() - 1;
    let reach = |above: f32, out: Vec3| {
        // Five roots run out over the ground.
        let angle = 5.0 * (libm::atan2f(out.z, out.x) + turn);
        let root = (0.5 + 0.5 * libm::cosf(angle)).powi(2);
        let near = libm::expf(-above.max(0.0) / 0.2);
        let dent = 0.07 * noise(seed ^ 2, 1.6 * out.x + 0.5 * above, 1.6 * out.z - 0.3 * above);
        radius * (1.02 + dent + near * (0.12 + 0.6 * root))
    };
    parts.at(Layer::Wood).limb(
        rings,
        sides,
        3.0,
        |index, out| {
            let above = if index == last { splinter(out) } else { heights[index] };
            (thing.at + out * reach(above, out) + Vec3::Y * above, out)
        },
        |_, position, normal| {
            let above = (position.y - thing.at.y) / height;
            // The rain comes from one side, and it is wet at the foot.
            let side = 0.5 + 0.5 * normal.dot(thing.ahead);
            let green = mossy * (0.75 * side + 0.8 * (0.25 - above).max(0.0) / 0.25).min(1.0);
            let shade = 0.55 + 0.32 * above.clamp(0.0, 1.0).sqrt() + 0.08 * side;
            tint(bark.lerp(moss, green), light * shade)
        },
    );
    // Inside of the splinters it is hollow and rotten.
    let hollow: [(f32, f32); 4] = [(0.98, 0.0), (0.78, 0.42), (0.5, 0.86), (0.0, 1.05)];
    let rims: &[Ring] = &hollow.map(|(share, _)| Ring {
        // Only the order of the rings counts here: they run inwards.
        center: thing.at + Vec3::Y * (height - 0.01 * share),
        radius,
        v: 0.6 + 0.4 * share,
    });
    parts.at(cut_layer(far)).limb(
        rims,
        sides,
        2.0,
        |index, out| {
            let (share, down) = hollow[index];
            let edge = splinter(out);
            let above = edge + (height - 0.35 - down - edge) * (down / 1.05);
            let at = thing.at + out * (share * reach(edge, out)) + Vec3::Y * above;
            (at, (Vec3::Y - out * 0.7).normalize())
        },
        |index, _, _| tint(CUT * vec3(0.72, 0.62, 0.52), light * (0.72 - 0.17 * index as f32)),
    );
    if far < 2 {
        // Ferns at its foot, and what the birds have sown on its top.
        for index in 0..7 - 2 * far {
            let out = rng.heading();
            let (foot, size) = if index % 3 == 2 {
                (out * (0.5 * radius) + Vec3::Y * (height - 0.95), rng.range(0.4, 0.7))
            } else {
                let away = reach(0.0, out) + 0.12;
                let at = thing.place() + vec2(out.x, out.z) * away;
                (pen.forest.land.on(at) - thing.at, rng.range(0.3, 0.6))
            };
            let light = pen.light(foot.y);
            pen.small_plant(thing.at + foot, size, light, &mut rng, parts.at(Layer::Foliage));
        }
    }
}
