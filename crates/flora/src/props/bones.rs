//! What is left of giant animals: chests, skulls with tusks, single bones.

use glam::{Vec3, vec3};
use ts_worldgen::noise;

use super::Brush;
use crate::draw::{Layer, Parts};
use crate::geometry::{Geometry, Ring, Spread, Tint, tint};
use crate::thing::{BENDS, Bend, Thing};

const BONE: Vec3 = vec3(1.0, 0.93, 0.78);
const EARTH: Vec3 = vec3(0.42, 0.34, 0.24);
/// Where nothing shines: inside of a skull.
const HOLLOW: Vec3 = vec3(0.10, 0.08, 0.06);

impl Brush<'_> {
    /// Bleached, dark where it comes out of the ground, and green where the rain falls. Asks for the height above the ground.
    fn bone(&self) -> impl Fn(f32, Vec3) -> Tint + use<> {
        let (moss, mossy, light) = (self.moss, self.mossy, self.light);
        move |height: f32, normal: Vec3| {
            let low = (1.0 - height / 0.6).clamp(0.0, 1.0);
            let green = mossy * (0.10 + 0.55 * low) * (0.35 + 0.65 * normal.y).clamp(0.0, 1.0);
            let color = BONE.lerp(EARTH, 0.7 * low * low).lerp(moss, green);
            tint(color, light * (1.4 + 0.45 * normal.y))
        }
    }

    /// A bone along these points with a blunt end.
    fn bent(&self, at: Vec3, bends: &[Bend; BENDS], geometry: &mut Geometry) {
        let step = [1, 2, 3][self.far];
        let mut rings = [Ring::default(); BENDS + 1];
        let (mut count, mut v) = (0, 0.0);
        for (place, radius) in bends.iter().step_by(step) {
            let center = at + *place;
            if count > 0 {
                v += center.distance(rings[count - 1].center) / 2.5;
            }
            rings[count] = Ring {
                center,
                radius: *radius,
                v,
            };
            count += 1;
        }
        // It is closed by a last ring without any width.
        let [last, end] = [bends[BENDS - 2], bends[BENDS - 1]];
        rings[count] = Ring {
            center: at + end.0 + (end.0 - last.0).normalize_or(Vec3::Y) * (0.7 * end.1),
            radius: 0.0,
            v,
        };
        let look = self.bone();
        geometry.tube(&rings[..=count], [7, 5, 3][self.far], 1.0, |place, normal| {
            look(place.y - at.y, normal)
        });
    }
}

/// The chest of a giant that lies on its back. Its spine looks out of the ground.
pub(super) fn ribs(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    const JOINTS: usize = 13;
    let geometry = parts.at(Layer::Stone);
    for rib in thing.ribs() {
        brush.bent(thing.at, &rib, geometry);
    }
    if brush.far >= 2 {
        return;
    }
    let look = brush.bone();
    for joint in 0..JOINTS {
        let share = joint as f32 / (JOINTS - 1) as f32;
        let seed = thing.seed ^ (joint as u64 + 1);
        let size = 0.075 * thing.size * (1.1 - 0.5 * share);
        let place = thing.ahead * ((0.56 - 1.12 * share) * thing.length) + Vec3::Y * (0.25 * size);
        geometry.blob(
            thing.at + place,
            [[5, 7], [3, 5]][brush.far],
            Spread::Over,
            |unit| {
                // Wider than long, with a crest on top.
                let crest = 1.0 + 0.55 * unit.y.max(0.0) * (1.0 - unit.x.abs());
                let lumps = 1.0 + 0.25 * noise(seed, 3.0 * unit.x, 3.0 * unit.z + unit.y);
                let wide = thing.ahead * (0.85 * unit.x) + thing.aside() * (1.35 * unit.z) + Vec3::Y * unit.y;
                wide * (size * crest * lumps)
            },
            |place, normal| look(0.25 + place.y, normal),
        );
    }
}

/// How deep a point of a skull lies, seen from its middle: 1 in the middle of an eye or of the nose, 0 where there is bone.
fn hollow(unit: Vec3) -> f32 {
    let near = |place: Vec3, wide: f32| (1.6 - 1.6 * unit.distance(place.normalize()) / wide).clamp(0.0, 1.0);
    let eye = near(vec3(0.42, 0.40, 0.95 * unit.z.signum()), 0.34);
    eye.max(near(vec3(0.95, 0.42, 0.0), 0.26))
}

pub(super) fn skull(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    let geometry = parts.at(Layer::Stone);
    // Broad behind, with a high forehead, and narrow at the jaw. Shares of half of its length.
    let wide = |along: f32| 0.60 - 0.30 * smooth(-0.1, 0.8, along);
    let tall = |along: f32| 0.62 - 0.30 * smooth(0.0, 0.9, along);
    let seed = thing.seed;
    let middle = Vec3::Y * (0.22 * thing.size);
    let look = brush.bone();
    geometry.blob(
        thing.at + middle,
        [[14, 18], [8, 10], [4, 6]][brush.far],
        Spread::Over,
        |unit| {
            let lumps = 1.0 + 0.07 * noise(seed, 2.5 * unit.x, 2.5 * unit.z + 1.5 * unit.y) - 0.30 * hollow(unit);
            let shape =
                thing.ahead * unit.x + thing.aside() * (unit.z * wide(unit.x)) + Vec3::Y * (unit.y * tall(unit.x));
            shape * (thing.size * lumps)
        },
        |place, normal| {
            let along = place.dot(thing.ahead) / thing.size;
            let unit = vec3(
                along,
                place.y / (thing.size * tall(along)),
                place.dot(thing.aside()) / (thing.size * wide(along)),
            );
            let dark = hollow(unit.normalize_or(Vec3::Y));
            let [red, green, blue, _] = look(0.2 + middle.y + place.y, normal).map(|part| f32::from(part) / 255.0);
            tint(vec3(red, green, blue).lerp(HOLLOW * brush.light, dark), 1.0)
        },
    );
    for tusk in thing.tusks() {
        brush.bent(thing.at + middle * 0.2, &tusk, geometry);
    }
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let share = ((value - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// The bone of a leg, with a knob at both ends. Nobody sees it from far away.
pub(super) fn bone(brush: &Brush, thing: &Thing, parts: &mut Parts) {
    /// Places along it, and how thick it is there.
    const SHAPE: [(f32, f32); 9] = [
        (0.0, 0.0),
        (0.015, 1.3),
        (0.07, 1.95),
        (0.18, 1.15),
        (0.5, 0.92),
        (0.80, 1.1),
        (0.92, 1.75),
        (0.985, 1.25),
        (1.0, 0.0),
    ];
    if brush.far >= 2 {
        return;
    }
    let from = thing.at - thing.ahead * (0.5 * thing.length) + Vec3::Y * (0.75 * thing.size);
    let mut rings = [Ring::default(); SHAPE.len()];
    let mut count = 0;
    for (along, thick) in SHAPE.iter().step_by([1, 2][brush.far]) {
        rings[count] = Ring {
            center: from + thing.ahead * (along * thing.length),
            radius: thick * thing.size,
            v: along * thing.length / 2.5,
        };
        count += 1;
    }
    let look = brush.bone();
    parts
        .at(Layer::Stone)
        .tube(&rings[..count], [8, 5][brush.far], 1.0, |place, normal| {
            look(0.35 + place.y - thing.at.y, normal)
        });
}
