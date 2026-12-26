//! Troll delle Radici: a slim troll braided out of roots that have grown around a core of earth. His arms end in claws of roots. He rams them
//! into the ground, and they come out again below the hero.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use ts_ai::{Form, Mood};
use ts_core::Rng;
use ts_enemies::clay::{Clay, Spot};
use ts_enemies::maths::{about_x, about_z, cos, sin};
use ts_enemies::noise::{layers, noise, step};
use ts_enemies::rig::{Model, Motion, Now, Signs, ease};
use ts_enemies::shape::{Hold, Look, Point, Ring, Shape};

use super::troll_frame::{
    self as frame, ARMS, BELLY, Build, CHEST, DAZED, Frame, Goal, HEAD, HIPS, JAW, Key, LEGS, REEL, on, sign,
};

/// The outer half of each claw.
const TIPS: [usize; 2] = [frame::BONES, frame::BONES + 1];
const BONES: usize = frame::BONES + 2;

const BUILD: Build = Build {
    pelvis: vec3(0.0, 0.98, 0.05),
    waist: vec3(0.0, 1.16, 0.04),
    ribs: vec3(0.0, 1.46, 0.05),
    neck: vec3(0.0, 2.05, -0.14),
    brow: vec3(0.0, 2.26, -0.42),
    chin: vec3(0.0, 2.13, -0.28),
    shoulder: vec3(0.46, 1.90, 0.03),
    hip: vec3(0.18, 0.96, 0.05),
    stance: vec3(0.27, 0.0, -0.02),
    reach: vec3(1.16, 1.00, -0.14),
    upper_arm: 0.62,
    forearm: 0.66,
    palm: 0.12,
    thigh: 0.50,
    shin: 0.49,
    ankle: 0.12,
    back: 0.34,
    grows: 1.8,
    stride: 0.5,
};
/// From the joint of a claw to that of its outer half.
const KNUCKLE: f32 = 0.24;

/// Of wood, moss and earth alike: where the gloss changes within some pixels, thin roots far away would shine (see `drill`).
const ROUGH: f32 = 0.95;

fn bind() -> Vec<Transform> {
    let mut bones = BUILD.bind(2);
    for index in 0..2 {
        bones[TIPS[index]] = bones[ARMS[index] + 3] * Transform::from_xyz(0.0, KNUCKLE, 0.0);
    }
    bones
}

/// Wood that has been under the ground: brown and grey, with dark grooves, and moss on top of it. `open` is 0 where it lies on something. The haze
/// of the forest makes it paler than the examples do, so its brown is a strong one.
fn bark(at: Vec3, out: Vec3, open: f32) -> Look {
    let wood = Look::new([108, 68, 36], ROUGH, 0.0);
    let grey = Look::new([134, 98, 62], ROUGH, 0.0);
    let groove = Look::new([50, 32, 18], ROUGH, 0.0);
    let moss = Look::new([84, 116, 24], ROUGH, 0.0);
    let old = step(-0.15, 0.35, layers(at * 3.2, 3));
    let grooves = step(0.05, 0.4, layers(vec3(at.x * 15.0, at.y * 5.0, at.z * 15.0), 2));
    let growth = step(0.10, 0.65, out.y + 0.4 * layers(at * 5.0, 2)) * step(1.15, 1.65, at.y);
    wood.mix(grey, 0.8 * old)
        .mix(groove, 0.7 * grooves)
        .mix(
            moss,
            0.92 * growth * step(-0.22, 0.1, layers(at * 2.4 + Vec3::splat(3.0), 3)),
        )
        .shaded(0.20 + 0.80 * step(0.15, 0.75, open))
}

/// Where the wood has just torn, and at the tips that break through the ground.
fn fresh() -> Look {
    Look::new([190, 142, 80], ROUGH, 0.0)
}

/// A place along a root.
#[derive(Clone, Copy)]
struct Bead {
    at: Vec3,
    radius: f32,
    hold: Hold,
    /// Away from what the root has grown around.
    out: Vec3,
}

/// One root through some places. `pale` of its end is fresh wood.
fn root(shape: &mut Shape, beads: &[Bead], sides: u32, pale: f32) {
    let rings: Vec<Ring> = beads
        .iter()
        .map(|bead| Ring {
            at: bead.at,
            radius: bead.radius,
            hold: bead.hold,
        })
        .collect();
    let last = (beads.len() - 1) as f32;
    shape.tube(&rings, sides, |at, out, share| {
        let bead = &beads[(share * last + 0.5) as usize];
        let end = if pale > 0.0 {
            step(1.0 - pale, 1.0 - 0.3 * pale, share)
        } else {
            0.0
        };
        bark(at, out, 0.5 + 0.5 * out.dot(bead.out)).mix(fresh(), 0.9 * end)
    });
}

/// A place in the middle of a limb: how far the roots lie from it, and how thick they are.
struct Knot {
    at: Vec3,
    apart: f32,
    thick: f32,
    hold: Hold,
}

/// One of the roots that wind around each other along a limb.
fn strand(knots: &[Knot], angle: f32, turns: f32, seed: f32) -> Vec<Bead> {
    let last = knots.len() - 1;
    let mut across = vec3(0.3, 0.1, 1.0);
    let bead = |(i, knot): (usize, &Knot)| {
        let along = (knots[(i + 1).min(last)].at - knots[i.saturating_sub(1)].at).normalize();
        across = (across - along * across.dot(along)).normalize();
        let turn = angle + turns * TAU * i as f32 / last as f32;
        let out = across * cos(turn) + along.cross(across) * sin(turn);
        Bead {
            at: knot.at + out * knot.apart,
            radius: knot.thick * (1.0 + 0.22 * noise(vec3(seed, 0.9 * i as f32, 4.2))),
            hold: knot.hold,
            out,
        }
    };
    knots.iter().enumerate().map(bead).collect()
}

/// Everything of a limb is made on the right. This puts it on the side with this number.
fn place(beads: &mut [Bead], index: usize) {
    if index == 0 {
        return;
    }
    for bead in beads {
        (bead.at, bead.out) = (on(-1.0, bead.at), on(-1.0, bead.out));
        bead.hold.bones = bead.hold.bones.map(|bone| other(usize::from(bone)) as u16);
    }
}

/// The bone on the left for one on the right.
fn other(bone: usize) -> usize {
    match bone {
        _ if (ARMS[0]..ARMS[1]).contains(&bone) => bone + ARMS[1] - ARMS[0],
        _ if (LEGS[0]..LEGS[1]).contains(&bone) => bone + LEGS[1] - LEGS[0],
        _ if bone == TIPS[0] => TIPS[1],
        _ => bone,
    }
}

/// From the chest to the wrist four roots wind around each other. There they part and become the prongs of a claw.
fn arm(shape: &mut Shape, bind: &[Transform], index: usize) {
    let first = ARMS[0];
    let [upper, fore, hand, claw] = [0, 1, 2, 3].map(|part| bind[first + part]);
    let knot = |bone: Transform, along: f32, apart: f32, thick: f32, hold: Hold| Knot {
        at: bone * vec3(0.0, along, 0.0),
        apart,
        thick,
        hold,
    };
    let within = |part: usize, share: f32| Hold::between(first + part, first + part + 1, share);
    let knots = [
        knot(upper, -0.06, 0.060, 0.062, Hold::between(CHEST, first, 0.4)),
        knot(upper, 0.05, 0.088, 0.078, Hold::between(CHEST, first, 0.75)),
        knot(upper, 0.20, 0.090, 0.075, within(0, 0.0)),
        knot(upper, 0.36, 0.074, 0.064, within(0, 0.0)),
        knot(upper, 0.50, 0.062, 0.057, within(0, 0.12)),
        knot(upper, 0.62, 0.060, 0.057, within(0, 0.5)),
        knot(fore, 0.12, 0.076, 0.067, within(0, 0.88)),
        knot(fore, 0.25, 0.092, 0.076, within(1, 0.0)),
        knot(fore, 0.40, 0.084, 0.068, within(1, 0.0)),
        knot(fore, 0.54, 0.062, 0.054, within(1, 0.1)),
        knot(fore, 0.66, 0.050, 0.046, within(1, 0.5)),
        knot(hand, 0.08, 0.064, 0.044, within(2, 0.3)),
    ];
    for i in 0..4 {
        let seed = 10.0 * index as f32 + 1.7 * i as f32;
        let mut beads = strand(&knots, 0.6 + 0.25 * TAU * i as f32, 0.85, seed);
        let aside = claw.rotation.inverse() * beads[beads.len() - 1].out * vec3(1.2, 0.0, 0.85);
        let long = [1.0, 0.88, 1.12, 0.95][(i + index) % 4];
        for (far, along, ahead, radius, share) in [
            (0.090, 0.07, 0.0, 0.041, 0.0),
            (0.132, 0.16, 0.0, 0.037, 0.0),
            (0.142, 0.24, 0.01, 0.032, 0.5),
            (0.122, 0.33, 0.03, 0.026, 1.0),
            (0.085, 0.43, 0.06, 0.018, 1.0),
            (0.040, 0.52, 0.10, 0.007, 1.0),
        ] {
            let at = claw * (aside * far + vec3(0.0, along * long, ahead));
            beads.push(Bead {
                at,
                radius,
                hold: Hold::between(first + 3, TIPS[0], share),
                out: (claw.rotation * aside).normalize(),
            });
        }
        place(&mut beads, index);
        root(shape, &beads, 5, 0.18);
    }
    // One more in their middle, longer than all others.
    let mut beads = [
        (0.0, 0.05, 0.0),
        (0.08, 0.046, 0.0),
        (0.22, 0.038, 0.4),
        (0.40, 0.024, 1.0),
        (0.60, 0.007, 1.0),
    ]
    .map(|(along, radius, share)| Bead {
        at: claw * vec3(0.02 * sin(9.0 * along), along, 0.02 + 0.1 * along * along),
        radius,
        hold: Hold::between(first + 3, TIPS[0], share),
        out: Vec3::ZERO,
    });
    place(&mut beads, index);
    root(shape, &beads, 5, 0.4);
}

/// The same with the legs: at the ankles the roots part and hold on to the ground.
fn leg(shape: &mut Shape, bind: &[Transform], index: usize) {
    let first = LEGS[0];
    let [thigh, shin] = [0, 1].map(|part| bind[first + part]);
    let knot = |bone: Transform, along: f32, apart: f32, thick: f32, hold: Hold| Knot {
        at: bone * vec3(0.0, along, 0.0),
        apart,
        thick,
        hold,
    };
    let within = |part: usize, share: f32| Hold::between(first + part, first + part + 1, share);
    let knots = [
        knot(thigh, -0.06, 0.060, 0.070, Hold::between(HIPS, first, 0.3)),
        knot(thigh, 0.08, 0.092, 0.080, Hold::between(HIPS, first, 0.8)),
        knot(thigh, 0.25, 0.086, 0.073, within(0, 0.0)),
        knot(thigh, 0.40, 0.068, 0.060, within(0, 0.15)),
        knot(thigh, 0.50, 0.064, 0.058, within(0, 0.5)),
        knot(shin, 0.10, 0.072, 0.062, within(0, 0.9)),
        knot(shin, 0.22, 0.070, 0.059, within(1, 0.0)),
        knot(shin, 0.37, 0.054, 0.049, within(1, 0.1)),
        knot(shin, 0.49, 0.050, 0.046, within(1, 0.6)),
    ];
    for i in 0..4 {
        let seed = 50.0 + 10.0 * index as f32 + 1.7 * i as f32;
        let mut beads = strand(&knots, 1.0 + 0.25 * TAU * i as f32, 0.6, seed);
        let way = (beads[beads.len() - 1].out * vec3(1.0, 0.0, 1.0)).normalize();
        // Longer in front than behind.
        let long = 1.0 - 0.4 * way.z;
        for (far, high, radius) in [
            (0.11, 0.072, 0.047),
            (0.18, 0.044, 0.041),
            (0.27, 0.030, 0.029),
            (0.36, 0.012, 0.010),
        ] {
            beads.push(Bead {
                at: BUILD.stance + way * (far * long) + Vec3::Y * high,
                radius,
                hold: Hold::by(first + 2),
                out: Vec3::Y,
            });
        }
        place(&mut beads, index);
        root(shape, &beads, 5, 0.1);
    }
}

/// Who holds a place of the trunk.
fn trunk(at: Vec3) -> Hold {
    if at.y < 1.225 {
        Hold::between(HIPS, BELLY, step(0.98, 1.22, at.y))
    } else {
        Hold::between(BELLY, CHEST, step(1.23, 1.55, at.y))
    }
}

/// The earth that the roots of the trunk have grown around.
fn core() -> Clay {
    let mut clay = Clay::new(0.10, |at| 0.014 * layers(at * 6.0, 2));
    clay.egg(HIPS, vec3(0.0, 0.98, 0.05), vec3(0.25, 0.17, 0.19), Quat::IDENTITY)
        .egg(BELLY, vec3(0.0, 1.22, 0.0), vec3(0.21, 0.24, 0.18), Quat::IDENTITY)
        .egg(CHEST, vec3(0.0, 1.62, 0.04), vec3(0.33, 0.30, 0.24), about_x(-0.2))
        .egg(CHEST, vec3(0.0, 1.88, 0.11), vec3(0.33, 0.18, 0.20), about_x(-0.4))
        .limb(CHEST, vec3(0.0, 1.86, 0.04), vec3(0.0, 2.11, -0.17), 0.17, 0.12);
    for s in [1.0, -1.0] {
        clay.limb(
            CHEST,
            vec3(0.10 * s, 1.95, 0.04),
            vec3(0.41 * s, 1.91, 0.04),
            0.12,
            0.12,
        );
    }
    clay
}

/// Dark earth, with moss where rain falls on it. Between the legs, where no roots cover it, it is wood.
fn soil(at: Vec3, out: Vec3) -> Look {
    let earth = Look::new([66, 47, 32], ROUGH, 0.0).mix(
        Look::new([44, 31, 21], ROUGH, 0.0),
        step(-0.2, 0.3, layers(at * 7.0, 2)),
    );
    let moss = Look::new([82, 104, 32], ROUGH, 0.0);
    let growth = step(0.10, 0.55, out.y + 0.3 * layers(at * 5.0, 2)) * step(1.55, 1.85, at.y);
    earth
        .mix(moss, 0.9 * growth)
        .mix(bark(at, out, 0.7), 1.0 - step(0.86, 1.0, at.y))
}

/// A root over the trunk, from one height to another, while it turns around it.
fn winding(core: &Clay, angles: Vec2, heights: Vec2, thick: f32, seed: f32) -> Vec<Bead> {
    const COUNT: usize = 10;
    (0..COUNT)
        .map(|i| {
            let share = i as f32 / (COUNT - 1) as f32;
            let turn = angles.x.lerp(angles.y, share) + 0.22 * noise(vec3(seed, 3.0 * share, 0.5));
            let way = vec3(cos(turn), 0.0, sin(turn));
            let from = vec3(0.0, heights.x.lerp(heights.y, share), 0.04) + way * 0.8;
            let (at, out) = core.surface(from, -way);
            let end = (2.0 * share - 1.0) * (2.0 * share - 1.0);
            let radius = thick * (1.0 + 0.25 * noise(vec3(4.0 * share, seed, 7.5))) * (1.0 - 0.6 * end * end);
            Bead {
                // Both ends disappear in the earth.
                at: at + out * (radius * (0.35 - 1.1 * end * end * end)),
                radius,
                hold: trunk(at),
                out,
            }
        })
        .collect()
}

/// A smooth way through some places. The first and the last one only say where it comes from and goes to.
fn through(places: &[Vec3], share: f32) -> Vec3 {
    let along = share * (places.len() - 3) as f32;
    let index = (along as usize).min(places.len() - 4);
    let t = along - index as f32;
    let [a, b, c, d] = [0, 1, 2, 3].map(|i| places[index + i]);
    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * (t * t) + (3.0 * (b - c) + d - a) * (t * t * t))
}

/// Roots that lead from the chest over a shoulder into the arm, and the stumps of some that have broken off there.
fn shoulder(shape: &mut Shape, bind: &[Transform], index: usize) {
    let upper = bind[ARMS[0]];
    let joint = BUILD.shoulder;
    let ways = [
        [
            vec3(-0.12, 1.70, -0.28),
            vec3(0.09, 1.76, -0.17),
            vec3(0.33, 1.99, -0.17),
            upper * vec3(0.05, 0.07, 0.17),
            upper * vec3(0.10, 0.36, 0.05),
            upper * vec3(0.0, 0.60, 0.0),
        ],
        [
            vec3(-0.10, 2.02, 0.08),
            vec3(0.07, 1.98, 0.09),
            vec3(0.36, 2.09, 0.06),
            upper * vec3(0.15, 0.06, 0.02),
            upper * vec3(0.06, 0.34, -0.07),
            upper * vec3(0.0, 0.60, 0.0),
        ],
        [
            vec3(-0.05, 1.66, 0.30),
            vec3(0.08, 1.70, 0.22),
            vec3(0.34, 1.98, 0.25),
            upper * vec3(0.06, 0.06, -0.16),
            upper * vec3(-0.08, 0.32, -0.06),
            upper * vec3(0.0, 0.55, 0.0),
        ],
    ];
    for (i, way) in ways.iter().enumerate() {
        const COUNT: usize = 8;
        let mut beads: Vec<Bead> = (0..COUNT)
            .map(|step| {
                let share = step as f32 / (COUNT - 1) as f32;
                let at = through(way, share);
                let swell = 1.0 - (2.0 * share - 1.0) * (2.0 * share - 1.0);
                let uneven = 1.0 + 0.2 * noise(vec3(3.0 * share, 5.0 * i as f32 + 20.0 * index as f32, 2.5));
                Bead {
                    at,
                    radius: (0.026 + 0.050 * swell) * uneven,
                    hold: Hold::between(CHEST, ARMS[0], follows(at, upper)),
                    out: (at - joint).normalize(),
                }
            })
            .collect();
        place(&mut beads, index);
        root(shape, &beads, 5, 0.0);
    }
    let stumps = [
        (vec3(0.40, 2.05, 0.02), vec3(0.13, 0.30, 0.04), 0.050),
        (vec3(0.28, 2.05, 0.17), vec3(0.05, 0.36, 0.16), 0.046),
        (vec3(0.44, 1.96, 0.18), vec3(0.16, 0.17, 0.20), 0.042),
    ];
    for (i, (from, way, thick)) in stumps.into_iter().enumerate() {
        let long = [1.0, 0.8, 0.9][(i + index) % 3];
        let mut beads = [
            (-0.15, 1.0, 0.0),
            (0.3, 0.86, 0.0),
            (0.65, 0.62, 0.05),
            (1.0, 0.22, 0.10),
        ]
        .map(|(along, thin, bent)| Bead {
            at: from + way * (along * long) + vec3(-bent, 0.0, 0.5 * bent),
            radius: thick * thin,
            hold: Hold::by(CHEST),
            out: Vec3::ZERO,
        });
        place(&mut beads, index);
        root(shape, &beads, 5, 0.35);
    }
}

/// How much a place at the shoulder follows the arm.
fn follows(at: Vec3, upper: Transform) -> f32 {
    let along = (at - upper.translation).dot(upper.rotation * Vec3::Y);
    step(-0.10, 0.16, along)
}

/// The face: a low skull under heavy knots, sunken eyes, a nose like a root, and a mouth like a crack.
fn face() -> Clay {
    let mut clay = Clay::new(0.05, |at| 0.007 * layers(vec3(at.x * 22.0, at.y * 9.0, at.z * 22.0), 2));
    clay.egg(HEAD, vec3(0.0, 2.280, -0.22), vec3(0.150, 0.150, 0.175), about_x(0.15))
        .limb(HEAD, vec3(0.0, 2.080, -0.12), vec3(0.0, 2.200, -0.20), 0.115, 0.13);
    clay.egg(HEAD, vec3(0.0, 2.190, -0.34), vec3(0.105, 0.075, 0.085), Quat::IDENTITY)
        .melting(0.04);
    // Nose.
    clay.limb(HEAD, vec3(0.0, 2.295, -0.385), vec3(0.0, 2.175, -0.455), 0.026, 0.042)
        .melting(0.025);
    clay.egg(JAW, vec3(0.0, 2.075, -0.315), vec3(0.120, 0.052, 0.135), about_x(-0.12))
        .melting(0.02);
    clay.limb(
        JAW,
        vec3(-0.055, 2.055, -0.415),
        vec3(0.055, 2.055, -0.415),
        0.046,
        0.046,
    )
    .melting(0.025);
    for s in [1.0, -1.0] {
        // Knots of the brow, low above the nose: he looks angry.
        clay.limb(
            HEAD,
            vec3(0.150 * s, 2.360, -0.305),
            vec3(0.030 * s, 2.292, -0.405),
            0.044,
            0.040,
        )
        .melting(0.022);
        clay.limb(
            HEAD,
            vec3(0.125 * s, 2.225, -0.345),
            vec3(0.085 * s, 2.140, -0.375),
            0.034,
            0.028,
        )
        .melting(0.025);
        clay.limb(
            JAW,
            vec3(0.115 * s, 2.135, -0.215),
            vec3(0.100 * s, 2.065, -0.335),
            0.044,
            0.040,
        )
        .melting(0.025);
        clay.egg(
            HEAD,
            vec3(0.068 * s, 2.255, -0.405),
            vec3(0.048, 0.034, 0.052),
            about_z(0.35 * s),
        )
        .melting(0.015)
        .as_hole();
    }
    clay.egg(HEAD, vec3(0.0, 2.122, -0.41), vec3(0.105, 0.016, 0.10), Quat::IDENTITY)
        .melting(0.012)
        .as_hole();
    clay
}

fn paint_face(spot: &Spot) -> Look {
    let dark = Look::new([34, 23, 15], ROUGH, 0.0);
    bark(spot.at, spot.normal, 1.0).mix(dark, 0.85 * (1.0 - step(0.25, 0.75, spot.open)))
}

/// Eyes, splinters for teeth, a beard, and a crown of roots, as if he had been pulled out of the ground with his head down.
fn head(shape: &mut Shape) {
    let clay = face();
    clay.cast(
        shape,
        vec3(-0.28, 1.960, -0.60),
        vec3(0.28, 2.520, 0.06),
        0.042,
        0.04,
        paint_face,
    );
    let hold = Hold::by(HEAD);
    for s in [1.0, -1.0] {
        shape.ball(vec3(0.064 * s, 2.252, -0.368), 0.033, 8, hold, |out| {
            if out.z < -0.70 {
                Look::glowing([255, 176, 60], 0.95)
            } else {
                Look::new([40, 24, 12], ROUGH, 0.0)
            }
        });
        for (x, high) in [(0.030, 0.045), (0.066, 0.065), (0.096, 0.040)] {
            let from = vec3(x * s, 2.090, -0.440 + 1.6 * x * x);
            shape.horn(
                from,
                from + vec3(0.0, high, -0.012),
                0.013,
                Vec3::ZERO,
                4,
                fresh(),
                Hold::by(JAW),
            );
            let from = vec3((x + 0.017) * s, 2.158, -0.425 + 1.6 * x * x);
            shape.horn(from, from - Vec3::Y * high, 0.012, Vec3::ZERO, 4, fresh(), hold);
        }
    }
    for i in 0..7 {
        let x = 0.036 * (i as f32 - 3.0);
        let long = 0.24 + 0.10 * noise(vec3(3.7 * i as f32, 1.5, 0.5));
        let beads = [(0.0, 1.0), (0.35, 0.85), (0.7, 0.6), (1.0, 0.25)].map(|(along, thin)| {
            let wave = 0.030 * sin(5.0 * along + 1.9 * i as f32);
            Bead {
                at: vec3(
                    x * (1.0 + 0.5 * along) + wave,
                    2.045,
                    -0.435 + 3.0 * x * x + 0.05 * along,
                ) - Vec3::Y * (long * along),
                radius: 0.019 * thin,
                hold: Hold::by(JAW),
                out: Vec3::NEG_Z,
            }
        });
        root(shape, &beads, 4, 0.0);
    }
    for i in 0..7 {
        let turn = 0.60 * (i as f32 - 3.0) + 0.15;
        let way = vec3(sin(turn), 0.0, cos(turn));
        let long = 1.0 + 0.30 * noise(vec3(2.3 * i as f32, 8.5, 0.5));
        let from = vec3(0.0, 2.310, -0.21);
        let beads = [
            (0.07, 0.02, 0.046),
            (0.16, 0.08, 0.041),
            (0.24, 0.16, 0.033),
            (0.27, 0.24, 0.023),
            (0.25, 0.31, 0.008),
        ]
        .map(|(far, high, radius)| Bead {
            at: from + (way * far + Vec3::Y * high) * long,
            radius,
            hold,
            out: way,
        });
        root(shape, &beads, 5, 0.3);
        // A twig.
        let from = beads[2].at;
        let side = way.cross(Vec3::Y) * if i % 2 == 0 { 1.0 } else { -1.0 };
        shape.horn(
            from,
            from + (way * 0.09 + side * 0.07 + Vec3::Y * 0.10) * long,
            0.021,
            Vec3::Y * -0.015,
            4,
            bark(from, way, 1.0).mix(fresh(), 0.35),
            hold,
        );
    }
}

pub fn model() -> Model {
    let bind = bind();
    let mut shape = Shape::default();
    let core = core();
    core.cast(
        &mut shape,
        vec3(-0.62, 0.72, -0.50),
        vec3(0.62, 2.26, 0.50),
        0.118,
        0.12,
        |spot| soil(spot.at, spot.normal).shaded(0.35 + 0.65 * spot.open),
    );
    for i in 0..7 {
        let from = TAU * i as f32 / 7.0;
        let thick = [0.092, 0.074, 0.086, 0.070, 0.090, 0.076, 0.082][i];
        let beads = winding(
            &core,
            vec2(from, from + 1.7),
            vec2(0.90, 2.03),
            thick,
            1.3 + 2.7 * i as f32,
        );
        root(&mut shape, &beads, 5, 0.0);
    }
    for i in 0..6 {
        let from = TAU * (i as f32 + 0.4) / 6.0;
        let beads = winding(
            &core,
            vec2(from, from - 1.5),
            vec2(0.86, 1.98),
            0.056,
            31.0 + 2.7 * i as f32,
        );
        root(&mut shape, &beads, 5, 0.0);
    }
    for index in 0..2 {
        shoulder(&mut shape, &bind, index);
        arm(&mut shape, &bind, index);
        leg(&mut shape, &bind, index);
    }
    let wood = shape.points.len();
    head(&mut shape);
    growth(&mut shape, wood);
    Model {
        shape,
        grain: 1.5,
        bind,
        missile: None,
        splash: None,
    }
}

/// Moss that hangs from shoulders and arms, and thin rootlets all over.
fn growth(shape: &mut Shape, wood: usize) {
    let mut rng = Rng::new(17, "roots");
    let moss = Look::new([98, 120, 42], ROUGH, 0.0);
    let far = |point: &Point| vec2(point.at.x, point.at.z).length();
    let mut tufts = 0;
    while tufts < 64 {
        let point = shape.points[rng.below(wood)];
        let is_high = point.at.y > 1.25 && point.normal.y > 0.25;
        if is_high && far(&point) > 0.12 {
            tufts += 1;
            frame::tuft(shape, &mut rng, &point, moss);
        }
    }
    let mut rootlets = 0;
    while rootlets < 10 {
        let point = shape.points[rng.below(wood)];
        if point.at.y > 0.25 && far(&point) > 0.22 {
            rootlets += 1;
            let long = rng.range(0.10, 0.22);
            let way = (point.normal + 0.5 * rng.heading() - 0.3 * Vec3::Y).normalize();
            shape.horn(
                point.at - point.normal * 0.01,
                point.at + way * long,
                0.012,
                rng.heading() * (0.2 * long),
                4,
                point.look.mix(fresh(), 0.3),
                point.hold,
            );
        }
    }
}

const REST: Key = Key {
    hands: [vec3(0.80, 0.90, -0.30), vec3(-0.80, 0.90, -0.30)],
    lean: 0.09,
    twist: 0.0,
    low: 0.04,
    curl: 0.35,
};
/// Both arms up, the claws spread.
const RAISED: Key = Key {
    hands: [vec3(0.62, 2.92, -0.10), vec3(-0.62, 2.92, -0.10)],
    lean: -0.24,
    twist: 0.0,
    low: -0.03,
    curl: -0.2,
};
/// Both in the ground, up to the middle of the forearms.
const RAMMED: Key = Key {
    hands: [vec3(0.44, -0.20, -0.98), vec3(-0.44, -0.20, -0.98)],
    lean: 0.95,
    twist: 0.0,
    low: 0.34,
    curl: 0.0,
};
/// They come free with a jerk.
const FREE: Key = Key {
    hands: [vec3(0.78, 1.60, -0.85), vec3(-0.78, 1.60, -0.85)],
    lean: -0.18,
    twist: 0.0,
    low: 0.02,
    curl: 0.3,
};
/// The right arm drawn back for a sweep, the left one in front of the chest.
const DRAWN: Key = Key {
    hands: [vec3(1.20, 1.35, 0.72), vec3(-0.50, 1.40, -0.62)],
    lean: 0.05,
    twist: -0.85,
    low: 0.10,
    curl: 0.0,
};
/// Out of the ground: first the claws, then he pushes himself up.
const BURST: Key = Key {
    hands: [vec3(0.36, 2.90, -0.15), vec3(-0.36, 2.90, -0.15)],
    lean: 0.10,
    twist: 0.0,
    low: 0.0,
    curl: 0.1,
};
const PUSH: Key = Key {
    hands: [vec3(0.92, 0.80, -0.48), vec3(-0.92, 0.80, -0.48)],
    lean: 0.55,
    twist: 0.0,
    low: 0.16,
    curl: 0.7,
};
const ROAR: Key = Key {
    hands: [vec3(1.05, 1.45, -0.25), vec3(-1.05, 1.45, -0.25)],
    lean: -0.12,
    twist: 0.0,
    low: 0.03,
    curl: 0.0,
};

/// Share of the warning at which the claws are in the ground.
const RAM: f32 = 0.92;
/// Share of the time in which he stands open at which they come out again.
const TORN: f32 = 0.84;

impl Key {
    /// The same movement with the other arm.
    fn turned(self, side: f32) -> Self {
        if side > 0.0 {
            return self;
        }
        Self {
            hands: [1, 0].map(|i| on(-1.0, self.hands[i])),
            twist: -self.twist,
            ..self
        }
    }
}

/// The long arm sweeps through whoever stands in front, from its own side to the other one. It is about straight ahead when the blow lands.
fn sweep(share: f32) -> Key {
    let done = step(0.0, 0.58, share);
    let turn = 1.95 - 2.75 * done;
    let far = 1.30 + 1.25 * step(0.0, 0.30, share) * (1.0 - step(0.42, 0.75, share));
    let hand = vec3(sin(turn) * far, 1.35 - 0.42 * done, -cos(turn) * far);
    let key = Key {
        hands: [hand, vec3(-0.90, 1.25, 0.30)],
        lean: 0.05 + 0.38 * done,
        twist: -0.85 + 1.65 * done,
        low: 0.10 + 0.06 * done,
        curl: 0.0,
    };
    key.mix(REST, (share - 0.68) / 0.32)
}

/// He pulls at the arms that are stuck in the ground, three times.
fn stuck(share: f32) -> Key {
    let pulls = [0.10, 0.36, 0.60].map(|from| {
        let share = ((share - from) / 0.22).clamp(0.0, 1.0);
        sin(share * PI)
    });
    let pull: f32 = pulls.iter().sum();
    Key {
        lean: RAMMED.lean - 0.80 * pull,
        low: RAMMED.low - 0.30 * pull,
        twist: 0.26 * (pulls[1] - pulls[0]),
        ..RAMMED
    }
}

pub struct Roots {
    frame: Frame,
    /// Which arm sweeps: 1 the right one, −1 the left one.
    side: f32,
    /// How much of the warning, the strike or the recovery was over in the picture before.
    before: f32,
    mood: Mood,
    /// He has rammed his arms into the ground, and since then he has done nothing else. The rules may let him stand open because of an eruption
    /// after he has staggered: his arms are out then and must not go back in.
    has_rammed: bool,
    /// Bend of the outer halves of the claws.
    claws: f32,
}

impl Default for Roots {
    fn default() -> Self {
        Self {
            frame: Frame::new(REST),
            side: 1.0,
            before: 0.0,
            mood: Mood::Guard,
            has_rammed: false,
            claws: 0.0,
        }
    }
}

impl Motion for Roots {
    fn bones(&self) -> usize {
        BONES
    }

    fn pose(&mut self, now: &Now, bones: &mut [Transform]) -> Signs {
        let form = now.attack.map(|(_, attack)| attack.form);
        let erupts = matches!(form, Some(Form::Erupt { .. }));
        let mut signs = Signs {
            glow: 1.0 + 0.1 * (now.age * 1.9).sin(),
            ..default()
        };
        let mut goal = Goal {
            key: REST,
            rate: 7.0,
            jaw: 0.06 + 0.04 * (now.age * 1.6).sin(),
        };
        let mut claws = 0.45;
        let mut dazed = DAZED;
        // In a shock he only gives way, however quickly he has moved before.
        let rate = |usual: f32| if now.is_stunned { 7.0 } else { usual };
        if now.mood != self.mood {
            self.before = 0.0;
        }
        self.has_rammed = erupts
            && match now.mood {
                Mood::Windup(_) => now.share >= RAM,
                Mood::Strike(_) => true,
                Mood::Recover => self.has_rammed,
                _ => false,
            };
        // Whether a share of this mood has gone by since the picture before. Once, also when a shock holds it up at that moment.
        let passes = |share: f32| self.before < share && now.share >= share;
        let mut thud = None;
        match now.mood {
            Mood::Rise => {
                let keys = [(0.0, BURST), (0.36, BURST), (0.66, PUSH), (0.88, ROAR), (1.0, ROAR)];
                goal = Goal {
                    key: Key::along(&keys, now.share),
                    rate: rate(25.0),
                    jaw: 0.6 * step(0.6, 0.85, now.share),
                };
                claws = 0.1;
                // A shock only makes it last longer.
                dazed = goal.key;
            }
            Mood::Windup(_) if erupts => {
                let keys = [(0.0, REST), (0.42, RAISED), (0.72, RAISED), (RAM, RAMMED)];
                goal = Goal {
                    key: Key::along(&keys, now.share),
                    rate: if now.share < 0.72 { 12.0 } else { 45.0 },
                    jaw: 0.6,
                };
                // He strains before he strikes.
                goal.key.twist = 0.05 * (now.age * 31.0).sin() * step(0.3, 0.7, now.share);
                claws = -0.1;
                signs.glow = 1.4 + 2.2 * now.share;
                if passes(RAM) {
                    thud = Some(0.7);
                }
            }
            Mood::Strike(_) if erupts => {
                goal = Goal {
                    key: RAMMED,
                    rate: 45.0,
                    jaw: 0.35,
                };
                // They push themselves on through the ground.
                goal.key.lean += 0.07 * (now.age * 38.0).sin();
                goal.key.twist = 0.06 * (now.age * 27.0).sin();
                claws = 0.0;
                signs.glow = 3.2 - 1.6 * now.share;
            }
            // They have come out where nobody was, and his arms are stuck.
            Mood::Recover if self.has_rammed && now.share < TORN => {
                goal = Goal {
                    key: stuck(now.share),
                    rate: rate(30.0),
                    jaw: 0.45,
                };
                // No shock tears them out. He hangs on them, and pulls on when it is over.
                dazed = RAMMED;
                claws = 0.0;
                signs.glow = 0.7;
            }
            Mood::Recover if self.has_rammed => {
                goal = Goal {
                    key: Key::along(&[(TORN, FREE), (0.92, FREE), (1.0, REST)], now.share),
                    rate: rate(16.0),
                    jaw: 0.45,
                };
                claws = 0.3;
                signs.glow = 0.7;
                if passes(TORN) {
                    thud = Some(0.28);
                }
            }
            Mood::Windup(_) => {
                if self.mood != now.mood {
                    self.side = if now.prey.is_some_and(|prey| prey.x < 0.0) {
                        -1.0
                    } else {
                        1.0
                    };
                }
                goal = Goal {
                    key: Key::along(&[(0.0, REST), (0.65, DRAWN)], now.share).turned(self.side),
                    rate: 12.0,
                    jaw: 0.5,
                };
                claws = 0.1;
                signs.glow = 1.4 + 2.2 * now.share;
            }
            Mood::Strike(_) => {
                goal = Goal {
                    key: sweep(now.share).turned(self.side),
                    rate: 38.0,
                    jaw: 0.4,
                };
                claws = 0.15;
            }
            Mood::Recover => {
                goal = Goal {
                    key: REST.mix(DAZED, 0.4),
                    rate: 7.0,
                    jaw: 0.25,
                };
            }
            Mood::Reel => {
                goal = Goal {
                    key: REEL,
                    rate: 13.0,
                    jaw: 0.45,
                };
            }
            _ => {}
        }
        (self.before, self.mood) = (now.share, now.mood);
        self.frame.succumb(&BUILD, now, dazed, &mut goal, &mut signs);
        self.frame.stand(&BUILD, now, &goal, &mut signs, bones);
        ease(&mut self.claws, claws, 14.0, now.delta);
        // Never quite still while he lives.
        let life = 1.0 - step(0.0, 0.8, now.down.unwrap_or(0.0));
        for index in 0..2 {
            let claw = bones[ARMS[index] + 3];
            let writhing = 0.16 * life * (now.age * 1.7 + 2.3 * index as f32).sin();
            let aside = 0.10 * life * sign(index) * (now.age * 1.1 + 1.3 * index as f32).sin();
            bones[TIPS[index]] = claw
                * Transform::from_xyz(0.0, KNUCKLE, 0.0)
                    .with_rotation(Quat::from_rotation_x(self.claws + writhing) * Quat::from_rotation_z(aside));
        }
        if let Some(force) = thud.filter(|_| now.down.is_none()) {
            let middle = bones[ARMS[0] + 2].translation.midpoint(bones[ARMS[1] + 2].translation);
            signs.thud = Some(((now.place * middle).with_y(now.place.translation.y), force));
        }
        BUILD.lay_down(now, bones);
        signs
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;
    use ts_ai::{Attack, species};
    use ts_contracts::{Body, Conditions, Harm, Realm, Strike};
    use ts_core::EnemyKind;

    use super::*;
    use crate::foes::Foe;
    use crate::trials::{conditions, fair_game, hero};

    const KIND: EnemyKind = EnemyKind::TrollDelleRadici;
    /// Every movement has to look the same on all these screens, in pictures a second.
    const SCREENS: [f32; 6] = [30.0, 45.0, 60.0, 90.0, 120.0, 144.0];

    /// Every point of the skin with the bone that holds it most, in the space of the body.
    fn skin(shape: &Shape, bones: &[Transform]) -> Vec<(usize, Vec3)> {
        let moves: Vec<Mat4> = bones
            .iter()
            .zip(bind())
            .map(|(bone, bind)| bone.to_matrix() * bind.to_matrix().inverse())
            .collect();
        let at = |point: &Point| {
            let Hold { bones, shares } = point.hold;
            let at = (0..4)
                .map(|i| shares[i] * moves[usize::from(bones[i])].transform_point3(point.at))
                .sum();
            let most = (0..4).max_by(|a, b| shares[*a].total_cmp(&shares[*b])).unwrap_or(0);
            (usize::from(bones[most]), at)
        };
        shape.points.iter().map(at).collect()
    }

    /// Where a claw ends.
    fn tip(bones: &[Transform], index: usize) -> Vec3 {
        bones[TIPS[index]] * vec3(0.0, 0.32, 0.0)
    }

    fn attack(is_eruption: bool) -> (u8, &'static Attack) {
        let attacks = &species(KIND).attacks;
        let index = attacks
            .iter()
            .position(|attack| matches!(attack.form, Form::Erupt { .. }) == is_eruption);
        let index = index.unwrap_or_else(|| panic!("no such attack"));
        (index as u8, &attacks[index])
    }

    /// Goes through one mood on a screen with so many pictures a second, and looks at every picture.
    fn go(
        troll: &mut Roots,
        bones: &mut [Transform],
        (rate, seconds): (f32, f32),
        now: &Now,
        mut look: impl FnMut(f32, &[Transform], &Signs),
    ) {
        for frame in 0..(seconds * rate) as i32 {
            let share = frame as f32 / rate / seconds;
            let age = now.age + frame as f32 / rate;
            let now = Now {
                delta: 1.0 / rate,
                age,
                share,
                ..*now
            };
            let signs = troll.pose(&now, bones);
            look(share, bones, &signs);
        }
    }

    #[test]
    fn he_is_as_big_as_the_rules_say() {
        let (mut troll, mut bones) = (Roots::default(), bind());
        let mut signs = Signs::default();
        let calm = Now::calm(Transform::IDENTITY, 0.0);
        go(&mut troll, &mut bones, (60.0, 1.5), &calm, |_, _, now| {
            signs.eyes = now.eyes
        });
        let shape = model().shape;
        let skin = skin(&shape, &bones);
        let species = species(KIND);
        let high = skin.iter().map(|(_, at)| at.y).fold(0.0, f32::max);
        let low = skin.iter().map(|(_, at)| at.y).fold(f32::MAX, f32::min);
        let wide = skin.iter().map(|(_, at)| at.x.abs()).fold(0.0, f32::max);
        let trunk = skin.iter().filter(|(bone, _)| *bone < ARMS[0]);
        let trunk = trunk.map(|(_, at)| at.x.abs()).fold(0.0, f32::max);
        let eyes = signs.eyes.y;
        println!(
            "{} triangles, from {low} to {high} m, {trunk} m to the side, {wide} m with the arms, eyes at {eyes} m",
            shape.triangles.len()
        );
        assert!((high - species.height).abs() < 0.12, "{high} m high");
        assert!((eyes - species.eyes).abs() < 0.10, "the eyes are {eyes} m high");
        assert!(trunk < species.radius, "{trunk} m to the side");
        assert!((-0.03..0.03).contains(&low), "he stands at {low} m");
        assert!((3_000..=8_000).contains(&shape.triangles.len()));
    }

    #[test]
    fn earth_and_face_have_no_holes() {
        for (clay, low, high, cell) in [
            (core(), vec3(-0.62, 0.72, -0.50), vec3(0.62, 2.26, 0.50), 0.118),
            (face(), vec3(-0.28, 1.96, -0.60), vec3(0.28, 2.52, 0.06), 0.042),
        ] {
            let mut shape = Shape::default();
            clay.cast(&mut shape, low, high, cell, 0.05, |_| fresh());
            let holes = clay.holes(&shape);
            assert!(holes.is_empty(), "{} holes: {holes:.2?}", holes.len());
        }
    }

    /// That is how a hero learns when to run towards him.
    #[test]
    fn his_arms_are_in_the_ground_as_long_as_the_roots_are_out() {
        let eruption = attack(true);
        let (index, erupts) = eruption;
        for rate in SCREENS {
            for has_missed in [true, false] {
                let (mut troll, mut bones) = (Roots::default(), bind());
                let mut now = Now::calm(Transform::IDENTITY, 0.0);
                (now.mood, now.attack) = (Mood::Windup(index), Some(eruption));
                let mut highest = f32::MIN;
                go(
                    &mut troll,
                    &mut bones,
                    (rate, erupts.warning),
                    &now,
                    |share, bones, _| {
                        if (0.4..0.72).contains(&share) {
                            highest = highest.max(bones[ARMS[0] + 2].translation.y);
                        }
                    },
                );
                assert!(highest > 2.4, "{rate}: he lifts his arms to {highest} m only");
                now.mood = Mood::Strike(index);
                go(&mut troll, &mut bones, (rate, erupts.lasts), &now, |share, bones, _| {
                    for index in 0..2 {
                        let wrist = bones[ARMS[index] + 2].translation;
                        assert!(wrist.y < 0.05 || share < 0.1, "{rate}: a wrist at {wrist} at {share}");
                    }
                });
                now.mood = Mood::Recover;
                now.attack = has_missed.then_some(eruption);
                let seconds = if has_missed { erupts.exposes } else { erupts.recovery };
                let mut stuck = 0.0;
                go(&mut troll, &mut bones, (rate, seconds), &now, |share, bones, _| {
                    if (0..2).all(|index| bones[ARMS[index] + 2].translation.y < 0.05) {
                        stuck = share;
                    }
                });
                if has_missed {
                    assert!((0.78..0.95).contains(&stuck), "{rate}: free after {stuck} of the time");
                } else {
                    assert!(stuck < 0.4, "{rate}: free after {stuck} of the time");
                }
                for index in 0..2 {
                    let high = tip(&bones, index).y;
                    assert!(high > 0.0, "{rate}: a claw is still {high} m deep");
                }
            }
        }
    }

    #[test]
    fn ramming_shakes_the_ground_once_also_when_a_shock_holds_it_up() {
        let (index, erupts) = attack(true);
        for rate in SCREENS {
            for held in 88..96 {
                let (mut troll, mut bones) = (Roots::default(), bind());
                let (mut frame, mut left, mut share, mut thuds) = (0.0, 0.18, 0.0, 0);
                while share < 1.0 {
                    let now = Now {
                        delta: 1.0 / rate,
                        mood: Mood::Windup(index),
                        share,
                        attack: Some((index, erupts)),
                        ..Now::calm(Transform::IDENTITY, frame / rate)
                    };
                    let thud = troll.pose(&now, &mut bones).thud;
                    thuds += i32::from(thud.is_some());
                    frame += 1.0;
                    if share * 100.0 >= held as f32 && left > 0.0 {
                        left -= 1.0 / rate;
                    } else {
                        share += 1.0 / rate / erupts.warning;
                    }
                }
                assert_eq!(thuds, 1, "{rate} pictures a second, held up at {held} %");
            }
        }
    }

    /// Some weapons shock him with every blow, and he is struck most of all while he is stuck. His arms may stay in the ground then, as the drill
    /// of the Sentinella Trivella stays in its trunk, or come out for good, but not come out and go back in.
    #[test]
    fn a_shock_does_not_pull_his_arms_out_only_to_put_them_back() {
        let eruption = attack(true);
        let (index, erupts) = eruption;
        // He stands open from the moment in which the roots have hit nobody.
        let open = erupts.exposes - (1.0 - ts_ai::LANDS) * erupts.lasts;
        let mut wrong = Vec::new();
        for rate in SCREENS {
            // Two blows of the Guanto Voltaico, the last ones of the Falce di Luna and of the Lame Gemelle.
            for shock in [0.06, 0.1, 0.3, 0.4] {
                let (mut troll, mut bones) = (Roots::default(), bind());
                let mut now = Now::calm(Transform::IDENTITY, 0.0);
                (now.mood, now.attack) = (Mood::Windup(index), Some(eruption));
                go(&mut troll, &mut bones, (rate, erupts.warning), &now, |_, _, _| ());
                now.mood = Mood::Strike(index);
                go(&mut troll, &mut bones, (rate, erupts.lasts), &now, |_, _, _| ());
                now.mood = Mood::Recover;
                let (mut highest, mut is_back) = (f32::MIN, false);
                // Up to the moment in which he tears them out himself.
                for frame in 0..(TORN * open * rate) as i32 {
                    let seconds = frame as f32 / rate;
                    let now = Now {
                        delta: 1.0 / rate,
                        age: seconds,
                        share: seconds / open,
                        is_stunned: (0.2..0.2 + shock).contains(&seconds),
                        ..now
                    };
                    troll.pose(&now, &mut bones);
                    let wrist = bones[ARMS[0] + 2].translation.y;
                    highest = highest.max(wrist);
                    is_back |= highest > 0.2 && wrist < 0.0;
                }
                if is_back {
                    wrong.push(format!(
                        "{rate} pictures a second, {shock} s: out to {highest:.2} m and in again"
                    ));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// One picture of an opening: what he does, how much of that is over, and how high his wrists are.
    type Picture = (Mood, f32, [f32; 2]);

    /// Every picture from the moment on in which an eruption has met nobody, by the real rules. So many seconds later a blow strikes him, with this
    /// damage and this stun.
    fn struck_while_open(rate: f32, (after, damage, stun): (f32, f32, f32)) -> Vec<Picture> {
        let mut app = fair_game();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / rate)));
        let solids = &app.world().resource::<Realm>().solids;
        let [here, there] = [14.0, 22.0].map(|z| vec3(0.0, solids.ground(0.0, z) + 0.05, z));
        let prey = hero(&mut app, here, 1e6);
        conditions(&mut app, prey).untouchable = 1e6;
        let foe = crate::summon(app.world_mut(), KIND, there, here - there);
        let (mut troll, mut bones) = (Roots::default(), bind());
        let mut seen = Vec::new();
        for frame in 0..(20.0 * rate) as i32 {
            app.update();
            // What `looks::animate` tells him for every picture.
            let world = app.world();
            let (who, body, conditions, place) =
                world.entity(foe).components::<(&Foe, &Body, &Conditions, &Transform)>();
            let mood = who.brain.mood();
            let index = match mood {
                Mood::Windup(index) | Mood::Strike(index) => Some(index),
                Mood::Recover if conditions.exposed > 0.0 => who.missed,
                _ => None,
            };
            let now = Now {
                delta: 1.0 / rate,
                velocity: body.mover.velocity,
                mood,
                share: who.brain.share(),
                attack: index.map(|index| (index, &species(KIND).attacks[usize::from(index)])),
                hurt: who.hurt,
                blow: place.rotation.inverse() * who.blow,
                is_stunned: who.is_dazed(conditions),
                ..Now::calm(*place, frame as f32 / rate)
            };
            troll.pose(&now, &mut bones);
            if seen.is_empty() && conditions.exposed <= 0.0 {
                continue;
            }
            let wrists = [0, 1].map(|index| bones[ARMS[index] + 2].translation.y);
            seen.push((now.mood, now.share, wrists));
            if seen.len() == 1 + (after * rate) as usize {
                app.world_mut().write_message(Strike {
                    to: foe,
                    by: None,
                    damage,
                    harm: Harm::Blade,
                    at: Vec3::Y,
                    push: Vec3::ZERO,
                    stun,
                });
            }
            // Before he rams them again.
            if seen.len() as f32 > 2.4 * rate {
                break;
            }
        }
        seen
    }

    /// What is wrong with these pictures, if anything: his arms come out before he tears them free or staggers, or they go back in, or stay in.
    fn wrong(seen: &[Picture]) -> Option<String> {
        let mut out = [false; 2];
        for (mood, share, wrists) in seen {
            let may = match mood {
                Mood::Recover => *share >= TORN,
                Mood::Strike(_) => false,
                _ => true,
            };
            for (is_out, wrist) in out.iter_mut().zip(wrists) {
                let is_high = *wrist > 0.05;
                if is_high && !*is_out && !may {
                    return Some(format!("out at {share:.2} of {mood:?}"));
                }
                if *is_out && *wrist < 0.0 {
                    return Some(format!("out and in again at {share:.2} of {mood:?}"));
                }
                *is_out |= is_high;
            }
        }
        (out != [true; 2]).then(|| "never out".to_owned())
    }

    /// A blow that is too hard for him lets him stagger at the end of the opening, and his arms come out. If it stuns him as well, the rules have him
    /// stand open once more after that, because of the same eruption: then his arms must not go back in.
    #[test]
    fn whatever_strikes_him_while_he_stands_open_his_arms_come_out_once() {
        // Damage and stun: nothing, Guanto Voltaico, Balestra a Rampino, the last blows of the Falce di Luna and of the Lame Gemelle, Martello
        // Sismico, and the wave of a Terremoto.
        const BLOWS: [(f32, f32); 7] = [
            (0.0, 0.0),
            (7.2, 0.06),
            (17.5, 0.35),
            (20.0, 0.3),
            (15.0, 0.4),
            (26.0, 0.7),
            (34.0, 1.5),
        ];
        // Seconds since the miss: the roots are still out, he pulls, a hard blow makes him stagger, his arms are free again.
        const PARTS: [(f32, f32); 4] = [(0.0, 0.38), (0.4, 0.9), (0.97, 1.13), (1.26, 1.38)];
        let mut rng = Rng::new(7, "blows");
        let (mut all, mut again) = (Vec::new(), 0);
        for (part, (from, to)) in PARTS.into_iter().enumerate() {
            for (number, (damage, stun)) in BLOWS.into_iter().enumerate() {
                // Each on another screen.
                let rate = SCREENS[(part + number) % SCREENS.len()];
                let after = rng.range(from, to);
                let seen = struck_while_open(rate, (after, damage, stun));
                let mut moods = seen.windows(2).map(|two| (two[0].0, two[1].0));
                again += i32::from(moods.any(|two| two == (Mood::Reel, Mood::Recover)));
                if let Some(what) = wrong(&seen) {
                    all.push(format!(
                        "{rate} pictures a second, stunned for {stun} s after {after:.2} s: {what}"
                    ));
                }
            }
        }
        assert!(again > 0, "nobody stood open once more after he had staggered");
        assert!(all.is_empty(), "{}", all.join("\n"));
    }

    /// Nothing interrupts whoever comes out of the ground. `looks` takes from his highest bone how deep he still is: if a shock made him lower his
    /// arms, all of him would jump up.
    #[test]
    fn a_shock_does_not_lift_him_while_he_comes_out_of_the_ground() {
        let ts_ai::Comes::Rises { lasts, .. } = species(KIND).comes else {
            panic!("he does not come out of the ground");
        };
        let highest = |bones: &[Transform]| bones.iter().map(|bone| bone.translation.y).fold(0.0, f32::max);
        for rate in SCREENS {
            for held in [0.25, 0.4, 0.55, 0.7, 0.85] {
                let (mut troll, mut bones) = (Roots::default(), bind());
                let mut now = Now::calm(Transform::IDENTITY, 0.0);
                (now.mood, now.delta) = (Mood::Rise, 1.0 / rate);
                for frame in 0..=(held * lasts * rate) as i32 {
                    (now.age, now.share) = (frame as f32 / rate, frame as f32 / rate / lasts);
                    troll.pose(&now, &mut bones);
                }
                // The rules hold him where he is until it is over, and he has come to rest there.
                for _ in 0..(0.2 * rate) as i32 {
                    troll.pose(&now, &mut bones);
                }
                let before = highest(&bones);
                now.is_stunned = true;
                for frame in 1..=(0.4 * rate) as i32 {
                    let now = Now {
                        age: now.age + frame as f32 / rate,
                        ..now
                    };
                    troll.pose(&now, &mut bones);
                    let after = highest(&bones);
                    assert!(
                        (after - before).abs() < 0.12,
                        "{rate} pictures a second: his highest bone goes from {before:.2} to {after:.2} m after {held} of the way"
                    );
                }
            }
        }
    }

    /// The rules let the sweep hit at 4.2 m, so the arm has to get there.
    #[test]
    fn the_long_arm_is_where_the_hero_stands_when_the_blow_lands() {
        let sweep = attack(false);
        let (index, attack) = sweep;
        for rate in SCREENS {
            for side in [-1.0, 1.0] {
                let (mut troll, mut bones) = (Roots::default(), bind());
                let now = Now {
                    mood: Mood::Windup(index),
                    attack: Some(sweep),
                    prey: Some(vec3(0.6 * side, 0.0, -3.4)),
                    ..Now::calm(Transform::IDENTITY, 0.0)
                };
                go(&mut troll, &mut bones, (rate, attack.warning), &now, |_, _, _| ());
                let arm = usize::from(side < 0.0);
                let behind = bones[ARMS[arm] + 2].translation;
                assert!(
                    behind.z > 0.3 && behind.x * side > 0.7,
                    "it is not drawn back: {behind}"
                );
                let now = Now {
                    mood: Mood::Strike(index),
                    ..now
                };
                let (mut lands, mut nearest) = (Vec3::ZERO, f32::MAX);
                go(&mut troll, &mut bones, (rate, attack.lasts), &now, |share, bones, _| {
                    if (share - ts_ai::LANDS).abs() < nearest {
                        nearest = (share - ts_ai::LANDS).abs();
                        lands = tip(bones, arm);
                    }
                });
                assert!(
                    lands.z < -3.2 && lands.x.abs() < 1.4 && (0.4..1.7).contains(&lands.y),
                    "{rate}: the claw is at {lands} when the blow lands"
                );
            }
        }
    }

    #[test]
    fn feet_that_stand_do_not_slide() {
        for (way, least) in [(Vec3::NEG_Z * 1.5, 1), (Vec3::NEG_Z * 3.4, 1), (Vec3::X * 2.0, 1)] {
            let (mut troll, mut bones) = (Roots::default(), bind());
            let mut place = Transform::IDENTITY;
            let (mut before, mut slid, mut stood) = ([Vec3::splat(9.0); 2], 0, 0);
            for frame in 0..300 {
                place.translation += way / 60.0;
                let now = Now {
                    velocity: way,
                    mood: Mood::Chase,
                    ..Now::calm(place, frame as f32 / 60.0)
                };
                troll.pose(&now, &mut bones);
                let feet = [0, 1].map(|index| place * bones[LEGS[index] + 2].translation);
                let low = |foot: Vec3| foot.y < BUILD.ankle + 0.02;
                let standing = feet.iter().filter(|foot| low(**foot)).count();
                assert!(
                    frame < 60 || standing >= least,
                    "at {way} {standing} feet carry him in frame {frame}: {feet:.3?}"
                );
                for index in 0..2 {
                    if frame > 60 && low(feet[index]) && low(before[index]) {
                        stood += 1;
                        slid += i32::from(feet[index].distance(before[index]) > 0.02);
                    }
                }
                before = feet;
            }
            println!("{way}: {slid} of {stood}");
            assert!(slid * 8 < stood, "at {way} feet slide in {slid} of {stood} moments");
        }
    }

    #[test]
    fn only_his_blows_go_into_the_ground() {
        let shape = model().shape;
        let sweep = attack(false);
        for (mood, attack, speed) in [
            (Mood::Guard, None, 0.0),
            (Mood::Return, None, 1.5),
            (Mood::Chase, None, 3.4),
            (Mood::Windup(sweep.0), Some(sweep), 0.0),
            (Mood::Strike(sweep.0), Some(sweep), 0.0),
            (Mood::Recover, None, 0.0),
            (Mood::Reel, None, 0.0),
        ] {
            let (mut troll, mut bones) = (Roots::default(), bind());
            let mut place = Transform::IDENTITY;
            for frame in 0..120 {
                place.translation.z -= speed / 60.0;
                let now = Now {
                    velocity: Vec3::NEG_Z * speed,
                    mood,
                    attack,
                    share: frame as f32 / 120.0,
                    ..Now::calm(place, frame as f32 / 60.0)
                };
                troll.pose(&now, &mut bones);
                if frame % 8 == 7 {
                    let least = skin(&shape, &bones).iter().map(|(_, at)| at.y).fold(f32::MAX, f32::min);
                    assert!(least > -0.07, "{mood:?} at {speed} m/s, frame {frame}: {least} m");
                }
            }
        }
    }

    /// The gloss lies in a small texture: where it changes within some pixels, thin roots far away would shine.
    #[test]
    fn gloss_and_metal_are_the_same_everywhere() {
        for point in &model().shape.points {
            assert!(
                point.look.glow > 0.0 || ((point.look.rough - ROUGH).abs() < 1e-4 && point.look.metal == 0.0),
                "{:?}",
                point.look
            );
        }
    }
}
