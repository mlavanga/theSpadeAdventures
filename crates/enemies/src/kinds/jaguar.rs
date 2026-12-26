//! Giaguaro d'Ombra: a lean black cat, as high as the belt of a hero. The rings in its fur shine a little, and its eyes more than that.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use ts_ai::{Form, Mood};
use ts_core::Rng;
use ts_enemies::clay::{Clay, Spot};
use ts_enemies::maths::{self, about_x, about_y, about_z};
use ts_enemies::noise::{layers, step};
use ts_enemies::rig::{Foot, Model, Motion, Now, Signs, bend, bone, ease};
use ts_enemies::shape::{Hold, Look, Point, Ring, Shape};

const LOIN: usize = 0;
const HIPS: usize = 1;
const CHEST: usize = 2;
const NECK: usize = 3;
const HEAD: usize = 4;
const JAW: usize = 5;
const EARS: [usize; 2] = [6, 7];
/// First bone of the tail.
const TAIL: usize = 8;
const LINKS: usize = 6;
/// Shoulder blade, upper arm, forearm, hand and toes, first on the right.
const ARMS: [usize; 2] = [14, 19];
/// Thigh, shin, heel and toes.
const LEGS: [usize; 2] = [24, 28];
const BONES: usize = 32;

/// Joints of the trunk: it bends in front of the hips and behind the ribs.
const WAIST: Vec3 = vec3(0.0, 0.83, 0.15);
const CROUP: Vec3 = vec3(0.0, 0.84, 0.28);
const RIBS: Vec3 = vec3(0.0, 0.82, 0.02);
const NAPE: Vec3 = vec3(0.0, 0.83, -0.42);
const SKULL: Vec3 = vec3(0.0, 0.90, -0.70);
const HINGE: Vec3 = vec3(0.0, 0.872, -0.785);
const BROW: Vec3 = vec3(0.0, 0.955, -0.90);
const EAR: Vec3 = vec3(0.081, 0.985, -0.742);
const RUMP: Vec3 = vec3(0.0, 0.875, 0.60);
/// Length of one bone of the tail.
const LINK: f32 = 0.18;
/// The model has its mouth open so far, in radians. So the lips do not melt together.
const OPEN: f32 = 0.45;
/// The outer corners of the eyes are higher.
const SLANT: f32 = 0.30;
/// A jaguar has a large head. It is modelled in the size of a leopard's and grows by this around the joint of the skull.
const BROAD: f32 = 1.15;

/// Joints of the right legs: top of the shoulder blade, shoulder, elbow, wrist and ball of the foot; hip, knee, heel and ball.
const ARM: [Vec3; 5] = [
    vec3(0.075, 0.925, -0.235),
    vec3(0.135, 0.69, -0.44),
    vec3(0.150, 0.49, -0.295),
    vec3(0.150, 0.17, -0.330),
    vec3(0.150, 0.045, -0.385),
];
const LEG: [Vec3; 4] = [
    vec3(0.10, 0.79, 0.44),
    vec3(0.155, 0.53, 0.27),
    vec3(0.135, 0.27, 0.60),
    vec3(0.135, 0.045, 0.53),
];
/// Height of the joint of the toes above the sole.
const SOLE: f32 = 0.045;

fn sign(index: usize) -> f32 {
    if index == 0 { 1.0 } else { -1.0 }
}

/// A place on the right side of the model, or the same on the left one.
fn on(side: f32, at: Vec3) -> Vec3 {
    at * vec3(side, 1.0, 1.0)
}

/// The bone of a leg. It turns around `aside`, wherever the leg points to.
fn limb(from: Vec3, to: Vec3, aside: Vec3) -> Transform {
    bone(from, to, aside.cross(to - from))
}

/// Where a place of the head ends up when the head has grown. It begins gently in the neck.
fn grown(at: Vec3) -> Vec3 {
    let share = step(0.54, 0.74, -at.z);
    SKULL + (at - SKULL) * (1.0 + (BROAD - 1.0) * share)
}

/// A joint of the head, seen from that of the skull.
fn of_head(joint: Vec3) -> Vec3 {
    (joint - SKULL) * BROAD
}

fn bind() -> Vec<Transform> {
    let mut bones = vec![Transform::IDENTITY; BONES];
    for (index, at) in [(LOIN, WAIST), (HIPS, CROUP), (CHEST, RIBS), (NECK, NAPE), (HEAD, SKULL)] {
        bones[index] = Transform::from_translation(at);
    }
    bones[JAW] = Transform::from_translation(SKULL + of_head(HINGE)).with_rotation(about_x(-OPEN));
    for link in 0..LINKS {
        bones[TAIL + link] = Transform::from_translation(RUMP + Vec3::Z * (LINK * link as f32));
    }
    for index in 0..2 {
        let s = sign(index);
        bones[EARS[index]] = Transform::from_translation(SKULL + of_head(on(s, EAR)));
        for (first, joints) in [(ARMS[index], &ARM[..]), (LEGS[index], &LEG[..])] {
            for (part, pair) in joints.windows(2).enumerate() {
                bones[first + part] = limb(on(s, pair[0]), on(s, pair[1]), Vec3::X);
            }
            let last = joints.len() - 1;
            bones[first + last] = Transform::from_translation(on(s, joints[last]));
        }
    }
    bones
}

/// A place of the lower jaw, given with the mouth closed.
fn chin(at: Vec3) -> Vec3 {
    HINGE + about_x(-OPEN) * (at - HINGE)
}

/// Where the mouth is hollow, with its half size. It lies between the open jaws.
const MOUTH: (Vec3, Vec3) = (vec3(0.0, 0.824, -0.895), vec3(0.051, 0.030, 0.098));

fn clay() -> Clay {
    let mut clay = Clay::new(0.06, |at| 0.005 * layers(at * 9.0, 2));
    let level = Quat::IDENTITY;
    // Trunk: a deep, narrow chest, a waist that is drawn up, and strong hips.
    clay.egg(CHEST, vec3(0.0, 0.735, -0.20), vec3(0.152, 0.215, 0.33), about_x(0.10))
        .egg(CHEST, vec3(0.0, 0.725, -0.40), vec3(0.112, 0.130, 0.130), level)
        .limb(CHEST, vec3(0.0, 0.885, -0.34), vec3(0.0, 0.875, 0.0), 0.066, 0.072)
        .egg(LOIN, vec3(0.0, 0.775, 0.14), vec3(0.118, 0.135, 0.27), about_x(-0.10))
        .limb(LOIN, vec3(0.0, 0.875, 0.0), vec3(0.0, 0.885, 0.34), 0.068, 0.074)
        .egg(HIPS, vec3(0.0, 0.805, 0.43), vec3(0.122, 0.138, 0.20), level)
        .egg(HIPS, vec3(0.0, 0.820, 0.55), vec3(0.088, 0.100, 0.095), level);
    // The rump falls off towards the tail, which begins inside of it.
    clay.limb(HIPS, vec3(0.0, 0.855, 0.52), vec3(0.0, 0.862, 0.605), 0.066, 0.047);
    clay.limb(NECK, vec3(0.0, 0.83, -0.36), vec3(0.0, 0.905, -0.69), 0.134, 0.106)
        .limb(NECK, vec3(0.0, 0.735, -0.42), vec3(0.0, 0.835, -0.72), 0.104, 0.074);
    for index in 0..2 {
        let s = sign(index);
        let at = |x: f32, y: f32, z: f32| vec3(x * s, y, z);
        foreleg(&mut clay, ARMS[index], &at);
        hindleg(&mut clay, LEGS[index], &at);
    }
    head(&mut clay);
    clay
}

fn foreleg(clay: &mut Clay, first: usize, at: &dyn Fn(f32, f32, f32) -> Vec3) {
    let [blade, upper, fore, hand, toes] = [0, 1, 2, 3, 4].map(|part| first + part);
    // The shoulder blade shows under the skin.
    clay.limb(blade, at(0.068, 0.925, -0.225), at(0.128, 0.71, -0.425), 0.046, 0.066)
        .melting(0.045)
        .egg(
            blade,
            at(0.118, 0.81, -0.285),
            vec3(0.046, 0.125, 0.095),
            about_x(-0.55),
        )
        .melting(0.05);
    clay.egg(
        upper,
        at(0.138, 0.685, -0.435),
        vec3(0.060, 0.074, 0.070),
        Quat::IDENTITY,
    )
    .melting(0.05)
    .muscle(
        upper,
        at(0.138, 0.69, -0.42),
        at(0.150, 0.505, -0.305),
        [0.064, 0.064, 0.047],
        0.4,
    )
    .melting(0.04)
    .muscle(
        upper,
        at(0.122, 0.75, -0.235),
        at(0.150, 0.505, -0.268),
        [0.055, 0.066, 0.034],
        0.45,
    )
    .melting(0.04);
    clay.muscle(
        fore,
        at(0.152, 0.50, -0.298),
        at(0.150, 0.185, -0.330),
        [0.052, 0.055, 0.034],
        0.28,
    )
    .melting(0.04)
    .limb(fore, at(0.150, 0.505, -0.252), at(0.150, 0.40, -0.282), 0.024, 0.028)
    .melting(0.03);
    clay.limb(hand, at(0.150, 0.175, -0.330), at(0.150, 0.065, -0.368), 0.037, 0.043)
        .melting(0.03);
    clay.egg(
        toes,
        at(0.150, 0.045, -0.395),
        vec3(0.052, 0.036, 0.056),
        Quat::IDENTITY,
    )
    .melting(0.025);
}

fn hindleg(clay: &mut Clay, first: usize, at: &dyn Fn(f32, f32, f32) -> Vec3) {
    let [thigh, shin, heel, toes] = [0, 1, 2, 3].map(|part| first + part);
    clay.muscle(
        thigh,
        at(0.085, 0.80, 0.42),
        at(0.150, 0.555, 0.285),
        [0.100, 0.108, 0.062],
        0.38,
    )
    .melting(0.05)
    .muscle(
        thigh,
        at(0.082, 0.79, 0.555),
        at(0.137, 0.505, 0.405),
        [0.078, 0.084, 0.044],
        0.38,
    )
    .melting(0.04);
    clay.muscle(
        shin,
        at(0.152, 0.535, 0.29),
        at(0.135, 0.285, 0.585),
        [0.055, 0.056, 0.028],
        0.32,
    )
    .melting(0.04)
    .limb(shin, at(0.136, 0.45, 0.475), at(0.135, 0.30, 0.620), 0.030, 0.017)
    .melting(0.03);
    clay.limb(heel, at(0.135, 0.280, 0.603), at(0.135, 0.065, 0.540), 0.032, 0.037)
        .melting(0.03);
    clay.egg(toes, at(0.135, 0.043, 0.508), vec3(0.047, 0.034, 0.058), Quat::IDENTITY)
        .melting(0.025);
}

/// A broad skull with a flat forehead, a short square muzzle, strong cheeks, and the mouth open.
fn head(clay: &mut Clay) {
    let level = Quat::IDENTITY;
    clay.egg(HEAD, vec3(0.0, 0.935, -0.770), vec3(0.106, 0.090, 0.112), level)
        .melting(0.05)
        .limb(HEAD, vec3(0.0, 0.964, -0.825), vec3(0.0, 0.923, -0.930), 0.060, 0.041)
        .melting(0.03)
        .egg(HEAD, vec3(0.0, 0.888, -0.920), vec3(0.063, 0.044, 0.055), level)
        .melting(0.025);
    // The nose.
    clay.egg(HEAD, vec3(0.0, 0.911, -0.967), vec3(0.028, 0.018, 0.018), level)
        .melting(0.012);
    for s in [1.0, -1.0] {
        let at = |x: f32, y: f32, z: f32| vec3(x * s, y, z);
        // Brow, cheekbone, muscle of the jaw, and the pad with the whiskers.
        clay.limb(HEAD, at(0.032, 0.983, -0.868), at(0.086, 0.974, -0.832), 0.021, 0.026)
            .melting(0.022)
            .egg(
                HEAD,
                at(0.086, 0.900, -0.812),
                vec3(0.040, 0.046, 0.068),
                about_y(-0.30 * s),
            )
            .melting(0.03)
            .egg(HEAD, at(0.084, 0.872, -0.762), vec3(0.048, 0.062, 0.066), level)
            .melting(0.03)
            .egg(HEAD, at(0.035, 0.876, -0.943), vec3(0.038, 0.032, 0.037), level)
            .melting(0.012);
        clay.limb(
            JAW,
            chin(at(0.054, 0.848, -0.800)),
            chin(at(0.024, 0.832, -0.925)),
            0.034,
            0.027,
        )
        .melting(0.025);
        // The socket of the eye, higher at its outer corner.
        clay.egg(
            HEAD,
            at(0.056, 0.940, -0.893),
            vec3(0.030, 0.0175, 0.030),
            about_z(SLANT * s) * about_y(-0.40 * s),
        )
        .melting(0.010)
        .as_hole();
    }
    clay.egg(JAW, chin(vec3(0.0, 0.828, -0.934)), vec3(0.037, 0.027, 0.028), level)
        .melting(0.02);
    let (center, half) = MOUTH;
    clay.egg(HEAD, center, half, about_x(-0.5 * OPEN))
        .melting(0.012)
        .as_hole();
}

/// Black fur that catches some light on the back, smoke-grey below, and a dark red mouth.
fn paint(spot: &Spot) -> Look {
    let at = spot.at;
    let black = Look::new([30, 29, 34], 0.55, 0.0);
    let sheen = Look::new([54, 54, 64], 0.5, 0.0);
    let smoke = Look::new([74, 68, 70], 0.8, 0.0);
    let patches = layers(at * 5.0, 3);
    let mut look = black.mix(sheen, 0.25 + 0.7 * patches);
    look = look.mix(smoke, 0.22 * step(0.35, 0.95, -spot.normal.y + 0.3 * patches));
    if spot.bone == HEAD || spot.bone == JAW {
        // Lips and chin are paler, the nose is wet leather.
        let front = step(0.87, 0.95, -at.z) * step(-0.90, -0.86, -at.y);
        look = look.mix(smoke, 0.7 * front);
        let nose = 1.0 - step(0.016, 0.030, at.distance(vec3(0.0, 0.913, -0.981)));
        look = look.mix(Look::new([22, 17, 19], 0.25, 0.0), nose);
        let (center, half) = MOUTH;
        let inside = (about_x(0.5 * OPEN) * (at - center) / (half + 0.004)).length();
        look = look.mix(Look::new([92, 26, 30], 0.3, 0.0), 1.0 - step(0.90, 1.12, inside));
    }
    look.shaded(0.3 + 0.7 * spot.open)
}

/// The skin: finest in the face and at the feet.
fn flesh(clay: &Clay) -> Shape {
    let mut shape = Shape::default();
    let mut cast = |low: Vec3, high: Vec3, cell: f32, soft: f32| clay.cast(&mut shape, low, high, cell, soft, paint);
    cast(vec3(-0.32, 0.42, -0.57), vec3(0.32, 1.06, 0.76), 0.058, 0.09);
    cast(vec3(-0.24, 0.62, -0.84), vec3(0.24, 1.10, -0.57), 0.037, 0.05);
    cast(vec3(-0.16, 0.70, -1.06), vec3(0.16, 1.04, -0.84), 0.0195, 0.02);
    for sign in [1.0, -1.0] {
        let mut pair = |low: Vec3, high: Vec3, cell: f32, soft: f32| {
            let (low, high) = if sign > 0.0 {
                (low, high)
            } else {
                (vec3(-high.x, low.y, low.z), vec3(-low.x, high.y, high.z))
            };
            cast(low, high, cell, soft);
        };
        pair(vec3(0.03, 0.11, -0.52), vec3(0.28, 0.42, -0.14), 0.041, 0.05);
        pair(vec3(0.03, 0.11, 0.24), vec3(0.28, 0.42, 0.74), 0.041, 0.05);
        pair(vec3(0.03, -0.02, -0.52), vec3(0.28, 0.11, -0.24), 0.031, 0.03);
        pair(vec3(0.03, -0.02, 0.38), vec3(0.28, 0.11, 0.70), 0.031, 0.03);
    }
    shape
}

pub fn model() -> Model {
    let clay = clay();
    let mut shape = flesh(&clay);
    tail(&mut shape);
    let mut rng = Rng::new(9, "jaguar");
    let skin = shape.clone();
    fur(&mut shape, &mut rng);
    pattern(&mut shape, &skin, &mut rng);
    face(&mut shape);
    for index in 0..2 {
        ear(&mut shape, index);
        paw(&mut shape, on(sign(index), ARM[4]), 1.0, ARMS[index] + 4);
        paw(&mut shape, on(sign(index), LEG[3]), 0.9, LEGS[index] + 3);
    }
    for point in &mut shape.points {
        point.at = grown(point.at);
    }
    Model {
        shape,
        grain: 2.2,
        bind: bind(),
        missile: None,
        splash: None,
    }
}

/// Long, thick up to its blunt end.
fn tail(shape: &mut Shape) {
    const RINGS: usize = 14;
    let long = LINK * LINKS as f32;
    let rings: Vec<Ring> = (0..RINGS)
        .map(|i| {
            let share = i as f32 / (RINGS - 1) as f32;
            let along = share * long;
            let link = (along / LINK - 0.5).clamp(0.0, LINKS as f32 - 1.0);
            let first = (link as usize).min(LINKS - 2);
            Ring {
                at: RUMP + Vec3::Z * along,
                radius: [
                    0.046, 0.042, 0.037, 0.034, 0.032, 0.031, 0.031, 0.031, 0.032, 0.033, 0.034, 0.034, 0.031, 0.020,
                ][i],
                hold: if i == 0 {
                    Hold::between(HIPS, TAIL, 0.5)
                } else {
                    Hold::between(TAIL + first, TAIL + first + 1, link - first as f32)
                },
            }
        })
        .collect();
    shape.tube(&rings, 8, |at, normal, _| {
        paint(&Spot {
            at,
            normal,
            open: 0.8,
            bone: TAIL,
        })
    });
}

/// Eyes with slits, teeth, tongue and whiskers.
fn face(shape: &mut Shape) {
    let head = Hold::by(HEAD);
    let jaw = Hold::by(JAW);
    let tooth = Look::new([206, 198, 172], 0.3, 0.0);
    for s in [1.0, -1.0] {
        let at = |x: f32, y: f32, z: f32| vec3(x * s, y, z);
        eye(shape, at(0.0555, 0.9390, -0.8705), at(0.42, 0.06, -1.0).normalize(), s);
        // Fangs, the upper ones outside of the lower ones.
        shape.horn(
            at(0.0325, 0.864, -0.951),
            at(0.0305, 0.814, -0.946),
            0.0085,
            vec3(0.0, 0.0, -0.006),
            4,
            tooth,
            head,
        );
        let root = chin(at(0.0230, 0.842, -0.934));
        shape.horn(
            root,
            root + about_x(-OPEN) * at(0.001, 0.040, 0.002),
            0.0075,
            vec3(0.0, 0.0, -0.004),
            4,
            tooth,
            jaw,
        );
        for (x, z) in [(0.0070, -0.960), (0.0200, -0.957)] {
            spike(shape, at(x, 0.862, z), at(x, 0.845, z), 0.006, tooth, head);
        }
        for i in 0..5 {
            let share = i as f32 / 4.0;
            let root = at(
                0.056 + 0.006 * share,
                0.868 + 0.012 * maths::sin(5.0 * share),
                -0.955 + 0.030 * share,
            );
            let far = at(0.150 - 0.02 * share, 0.020 - 0.055 * share, 0.035 + 0.065 * share);
            whisker(shape, root, far);
        }
    }
    // The tongue lies in the lower jaw.
    let flesh = Look::new([150, 64, 66], 0.35, 0.0);
    let mut before: Option<[u32; 3]> = None;
    for (z, y, wide) in [
        (-0.822, 0.848, 0.020),
        (-0.870, 0.852, 0.023),
        (-0.910, 0.850, 0.020),
        (-0.928, 0.843, 0.009),
    ] {
        let row = [-1.0, 0.0, 1.0].map(|x: f32| {
            let at = chin(vec3(x * wide, y - 0.005 * (1.0 - x.abs()), z));
            shape.point(Point {
                at,
                normal: about_x(-OPEN) * vec3(0.0, 1.0, -0.2),
                look: flesh.shaded(0.6 + 0.4 * x.abs()),
                hold: jaw,
            })
        });
        if let Some(before) = before.replace(row) {
            shape.quad([before[0], before[1], row[1], row[0]]);
            shape.quad([before[1], before[2], row[2], row[1]]);
        }
    }
}

/// Adds a ball around the origin with a radius of 1 m, which its caller then puts into shape. It is made small: at the poles of a large one two
/// points can be apart by the last digit of the computer, and on some of them that would be a triangle.
fn round(shape: &mut Shape, sides: u32, hold: Hold, look: impl Fn(Vec3) -> Look) -> usize {
    const SMALL: f32 = 0.05;
    let first = shape.points.len();
    shape.ball(Vec3::ZERO, SMALL, sides, hold, look);
    for point in &mut shape.points[first..] {
        point.at /= SMALL;
    }
    first
}

/// An almond with a glowing iris, dark at the lids, and a slit from the upper to the lower one.
fn eye(shape: &mut Shape, center: Vec3, out: Vec3, side: f32) {
    let hold = Hold::by(HEAD);
    let level = out.cross(Vec3::Y).normalize();
    let (sin, cos) = (maths::sin(SLANT * side), maths::cos(SLANT));
    let upright = level.cross(out);
    let (aside, up) = (level * cos + upright * sin, upright * cos - level * sin);
    let half = vec3(0.0255, 0.0165, 0.0205);
    let place = |x: f32, y: f32, z: f32| center + aside * (x * half.x) + up * (y * half.y) + out * (z * half.z);
    let first = round(shape, 10, hold, |normal| {
        let iris = step(0.30, 0.72, normal.dot(out));
        Look::glowing([8, 22, 22], 0.02).mix(Look::glowing([120, 226, 204], 0.9), iris)
    });
    for point in &mut shape.points[first..] {
        let (x, y, z) = (point.at.dot(aside), point.at.dot(up), point.at.dot(out));
        point.at = place(x, y, z);
        point.normal = (aside * (x / half.x) + up * (y / half.y) + out * (z / half.z)).normalize_or(out);
    }
    let slit = Look::new([3, 5, 5], 0.2, 0.0);
    let mut before: Option<[u32; 2]> = None;
    for (y, wide) in [(-0.92, 0.02), (-0.55, 0.15), (0.0, 0.21), (0.55, 0.15), (0.92, 0.02)] {
        let deep = 1.05 * (1.0_f32 - y * y).sqrt();
        let row = [-wide, wide].map(|x: f32| {
            shape.point(Point {
                at: place(x, 1.05 * y, deep),
                normal: out,
                look: slit,
                hold,
            })
        });
        if let Some(before) = before.replace(row) {
            shape.quad([before[0], before[1], row[1], row[0]]);
        }
    }
}

/// A round, short ear like a cup, open to the front and to the side. Behind it carries a pale spot, like an eye that never closes.
fn ear(shape: &mut Shape, index: usize) {
    const ACROSS: usize = 5;
    /// Half width and height of each row, in metres.
    const ROWS: [(f32, f32); 5] = [
        (0.034, -0.022),
        (0.043, 0.012),
        (0.041, 0.040),
        (0.030, 0.061),
        (0.012, 0.071),
    ];
    let s = sign(index);
    let hold = Hold::by(EARS[index]);
    let turn = about_y(-0.40 * s) * about_z(-0.55 * s) * about_x(0.10);
    let outside = Look::new([30, 29, 34], 0.7, 0.0);
    let inside = Look::new([88, 74, 74], 0.85, 0.0);
    // Its rim comes forward, and it is lower at the sides.
    let place = |across: f32, wide: f32, high: f32| {
        let bow = across * across;
        vec3(across * wide, high - 0.25 * high * bow, 0.016 - 0.032 * bow)
    };
    for is_inside in [false, true] {
        let mut before: Option<[u32; ACROSS]> = None;
        for (row, (wide, high)) in ROWS.into_iter().enumerate() {
            let share = row as f32 / (ROWS.len() - 1) as f32;
            let ids: [u32; ACROSS] = std::array::from_fn(|column| {
                let across = column as f32 / (ACROSS - 1) as f32 * 2.0 - 1.0;
                let mut at = place(across, wide, high);
                let (normal, look) = if is_inside {
                    // Both sides meet at the rim.
                    at.z -= 0.010 * (1.0 - across * across) * (1.0 - share * share);
                    (vec3(-0.7 * across, 0.15, -1.0), inside.shaded(0.30 + 0.70 * share))
                } else {
                    (vec3(0.8 * across, 0.25, 1.0), outside)
                };
                shape.point(Point {
                    at: on(s, EAR) + turn * at,
                    normal: (turn * normal).normalize(),
                    look,
                    hold,
                })
            });
            if let Some(before) = before.replace(ids) {
                for i in 0..ACROSS - 1 {
                    shape.quad([before[i], before[i + 1], ids[i + 1], ids[i]]);
                }
            }
        }
    }
    let spot = Look::glowing([112, 132, 128], 0.10);
    let ids = [(-0.55, 0.020), (0.0, 0.002), (0.55, 0.020), (0.0, 0.042)].map(|(x, y): (f32, f32)| {
        shape.point(Point {
            at: on(s, EAR) + turn * (place(x, 0.046, y) + Vec3::Z * 0.003),
            normal: (turn * vec3(0.3 * x, 0.2, 1.0)).normalize(),
            look: spot,
            hold,
        })
    });
    shape.quad(ids);
}

/// Four round toes with claws in front of the ball of a foot.
fn paw(shape: &mut Shape, ball: Vec3, size: f32, bone: usize) {
    let hold = Hold::by(bone);
    let claw = Look::new([168, 160, 146], 0.3, 0.0);
    for (x, z) in [(-0.043, -0.026), (-0.0155, -0.049), (0.0155, -0.049), (0.043, -0.026)] {
        let center = ball + vec3(x, -0.018, z) * size;
        let half = vec3(0.0185, 0.023, 0.031) * size;
        let first = round(shape, 6, hold, |out| {
            let look = paint(&Spot {
                at: center,
                normal: out,
                open: 0.55 + 0.45 * step(-0.6, 0.5, out.y),
                bone,
            });
            look.shaded(1.15)
        });
        for point in &mut shape.points[first..] {
            point.normal = (point.at / half).normalize_or(Vec3::Y);
            point.at = center + point.at * half;
        }
        let root = center + vec3(0.0, 0.004, -0.024) * size;
        let tip = center + vec3(0.1 * x, -0.018, -0.058) * size;
        spike(shape, root, tip, 0.0068 * size, claw, hold);
    }
}

/// A claw or a small tooth: a pointed pyramid.
fn spike(shape: &mut Shape, from: Vec3, to: Vec3, radius: f32, look: Look, hold: Hold) {
    let along = (to - from).normalize_or(Vec3::NEG_Z);
    let across = along.cross(vec3(0.2, 0.9, 0.3)).normalize_or(Vec3::X);
    let other = along.cross(across);
    let corners = [0.0, 1.0, 2.0].map(|third| {
        let turn = third * TAU / 3.0 + 0.3;
        across * maths::cos(turn) + other * maths::sin(turn)
    });
    for i in 0..3 {
        let (one, two) = (corners[i], corners[(i + 1) % 3]);
        let normal = (one + two).normalize_or(across);
        let ids = [(from + one * radius, 0.55), (from + two * radius, 0.55), (to, 1.0)].map(|(at, shade)| {
            shape.point(Point {
                at,
                normal,
                look: look.shaded(shade),
                hold,
            })
        });
        shape.triangle(ids);
    }
}

fn whisker(shape: &mut Shape, root: Vec3, far: Vec3) {
    let look = Look::new([150, 152, 150], 0.4, 0.0);
    let across = far.cross(Vec3::Z).normalize_or(Vec3::Y) * 0.0016;
    let normal = across.cross(far).normalize_or(Vec3::Y);
    let bow = root + far * 0.55 + Vec3::Y * 0.012;
    let ids = [
        root - across,
        root + across,
        bow + across * 0.7,
        bow - across * 0.7,
        root + far,
    ]
    .map(|at| {
        shape.point(Point {
            at,
            normal,
            look,
            hold: Hold::by(HEAD),
        })
    });
    shape.quad([ids[0], ids[1], ids[2], ids[3]]);
    shape.triangle([ids[3], ids[2], ids[4]]);
}

/// Hair that breaks the outline: on the cheeks, below the throat and the belly, behind the legs and at the end of the tail.
fn fur(shape: &mut Shape, rng: &mut Rng) {
    let skin = shape.points.len();
    let mut left = 330;
    while left > 0 {
        let point = shape.points[rng.below(skin)];
        let (at, out) = (point.at, point.normal);
        let bone = usize::from(point.hold.bones[0]);
        // Direction in which it lies, and its length.
        let (lean, length) = match bone {
            HEAD if at.z > -0.80 && at.x.abs() > 0.06 && at.y < 0.93 => (vec3(0.0, -0.35, 1.0), 0.045),
            NECK | CHEST | LOIN if out.y < -0.25 => (vec3(0.0, -0.2, 1.0), 0.050),
            NECK if out.y > 0.4 => (vec3(0.0, 0.1, 1.0), 0.045),
            HIPS if out.z > 0.3 => (vec3(0.0, -1.0, 0.5), 0.055),
            _ if (TAIL..TAIL + LINKS).contains(&bone) && at.z > 1.0 => (vec3(0.0, -0.1, 1.0), 0.055),
            _ if (LEGS[0]..BONES).contains(&bone) && out.z > 0.45 && at.y > 0.32 => (vec3(0.0, -1.0, 0.35), 0.050),
            _ if (ARMS[0]..LEGS[0]).contains(&bone) && out.z > 0.5 && at.y > 0.24 => (vec3(0.0, -1.0, 0.3), 0.042),
            _ => continue,
        };
        left -= 1;
        let stray = vec3(rng.range(-0.3, 0.3), rng.range(-0.25, 0.25), rng.range(-0.25, 0.25));
        let along = (0.42 * out + lean.normalize() + stray).normalize();
        let across = along.cross(out).normalize_or(Vec3::X) * rng.range(0.0035, 0.0065);
        let foot = at - out * 0.006;
        let length = length * rng.range(0.6, 1.25);
        let shade = rng.range(0.6, 1.3);
        let ids = [(foot - across, 0.7), (foot + across, 0.7), (foot + along * length, 1.1)].map(|(at, light)| {
            shape.point(Point {
                at,
                look: point.look.shaded(light * shade),
                ..point
            })
        });
        shape.triangles.push(ids);
    }
}

/// The part of the skin on which something is laid.
struct Skin<'a> {
    points: &'a [Point],
    triangles: Vec<[u32; 3]>,
}

impl<'a> Skin<'a> {
    fn around(skin: &'a Shape, at: Vec3, reach: f32) -> Self {
        let is_near = |corners: &&[u32; 3]| skin.points[corners[0] as usize].at.distance_squared(at) < reach * reach;
        Self {
            points: &skin.points,
            triangles: skin.triangles.iter().filter(is_near).copied().collect(),
        }
    }

    /// Where a line from outside first meets the skin. The bones hold this place as they hold the skin there.
    fn meets(&self, from: Vec3, way: Vec3) -> Option<(Vec3, Vec3, Hold)> {
        let mut nearest: Option<(f32, [f32; 3], [&Point; 3])> = None;
        for corners in &self.triangles {
            let [a, b, c] = corners.map(|i| &self.points[i as usize]);
            let (side, other) = (b.at - a.at, c.at - a.at);
            let across = way.cross(other);
            let size = side.dot(across);
            if size.abs() < 1e-9 {
                continue;
            }
            let out = from - a.at;
            let turned = out.cross(side);
            let (v, w, far) = (out.dot(across) / size, way.dot(turned) / size, other.dot(turned) / size);
            let shares = [1.0 - v - w, v, w];
            // An edge belongs to both of its triangles, so that no line slips through between them.
            if shares.iter().all(|share| *share > -1e-3) && far > 0.0 && nearest.is_none_or(|(known, ..)| far < known) {
                nearest = Some((far, shares, [a, b, c]));
            }
        }
        let (far, shares, corners) = nearest?;
        let normal: Vec3 = (0..3).map(|i| corners[i].normal * shares[i]).sum();
        let normal = normal.normalize_or(-way);
        let mut holds: Vec<(f32, u16)> = Vec::with_capacity(12);
        for (corner, share) in corners.iter().zip(shares) {
            for (bone, own) in corner.hold.bones.iter().zip(corner.hold.shares) {
                match holds.iter_mut().find(|(_, known)| known == bone) {
                    Some(same) => same.0 += own * share,
                    None => holds.push((own * share, *bone)),
                }
            }
        }
        holds.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut hold = Hold::default();
        for (i, (share, bone)) in holds.iter().take(4).enumerate() {
            (hold.bones[i], hold.shares[i]) = (*bone, share.max(0.0));
        }
        let sum: f32 = hold.shares.iter().sum();
        hold.shares = hold.shares.map(|share| share / sum);
        (normal.dot(way) < -0.2).then_some((from + way * far, normal, hold))
    }

    /// Lays a strip on the skin around a place, seen from `out`. `strip` has the two edges, metres to the right and up from there. A strip that
    /// would hang over an edge is left out.
    fn lay(&self, shape: &mut Shape, (center, out, up): (Vec3, Vec3, Vec3), strip: &[(Vec2, Vec2)], look: Look) {
        const ABOVE: f32 = 0.0035;
        let right = up.cross(out);
        let put = |at: &Vec2| {
            let flat = right * at.x + up * at.y;
            let (at, normal, hold) = self.meets(center + flat + out * 0.08, -out)?;
            let is_level = (at - center).dot(out).abs() < 0.5 * flat.length() + 0.012;
            is_level.then_some(Point {
                at: at + normal * ABOVE,
                normal,
                look,
                hold,
            })
        };
        let rows: Option<Vec<[Point; 2]>> = strip.iter().map(|(one, two)| Some([put(one)?, put(two)?])).collect();
        let Some(rows) = rows else { return };
        let rows: Vec<[u32; 2]> = rows.iter().map(|row| row.map(|point| shape.point(point))).collect();
        for pair in rows.windows(2) {
            shape.quad([pair[0][0], pair[0][1], pair[1][1], pair[1][0]]);
        }
    }
}

/// A broken ring with corners, mostly with a spot in it. No two are the same.
fn rosette(shape: &mut Shape, skin: &Skin, rng: &mut Rng, frame: (Vec3, Vec3, Vec3), size: f32, look: Look) {
    let count = 3 + rng.below(3);
    let start = rng.range(0.0, TAU);
    let long = rng.range(1.0, 1.35);
    for i in 0..count {
        let at = |share: f32| start + (i as f32 + share) * TAU / count as f32;
        let (from, to) = (at(rng.range(0.0, 0.12)), at(rng.range(0.78, 0.98)));
        // One end lies further out than the other.
        let (near, far) = (rng.range(0.80, 1.08), rng.range(0.80, 1.08));
        let wide = size * rng.range(0.15, 0.27);
        let place = |share: f32, out: f32| {
            let turn = from.lerp(to, share);
            vec2(long * maths::cos(turn), maths::sin(turn)) * (size * near.lerp(far, share) + out)
        };
        let strip = [(0.0, 0.0), (0.30, 1.0), (0.72, 0.8), (1.0, 0.0)]
            .map(|(share, half)| (place(share, -half * wide), place(share, half * wide)));
        skin.lay(shape, frame, &strip, look);
    }
    if rng.chance(0.65) {
        let middle = vec2(rng.range(-0.25, 0.25), rng.range(-0.2, 0.2)) * size;
        dot(shape, skin, frame, middle, 0.22 * size, rng.range(0.0, PI), look);
    }
}

/// A small spot, twice as long as wide.
fn dot(shape: &mut Shape, skin: &Skin, frame: (Vec3, Vec3, Vec3), middle: Vec2, size: f32, turn: f32, look: Look) {
    let along = vec2(maths::cos(turn), maths::sin(turn));
    let across = vec2(-along.y, along.x);
    let strip = [(-1.25, 0.0), (-0.3, 0.72), (0.45, 0.62), (1.25, 0.0)].map(|(far, half)| {
        let at = middle + along * (far * size);
        (at - across * (half * size), at + across * (half * size))
    });
    skin.lay(shape, frame, &strip, look);
}

/// The pattern of a jaguar: rings on the flanks, long spots on the spine, small ones on legs, neck and forehead, bands around the tail. It
/// shines a little, more so where little light falls.
fn pattern(shape: &mut Shape, skin: &Shape, rng: &mut Rng) {
    // By day it is only a shade brighter than the fur. Its light grows with that of the eyes, so it flares up in every warning.
    let look = |glow: f32| Look::glowing([60, 76, 78], 0.42 * glow);
    let mut mark = |from: Vec3, way: Vec3, up: Vec3, size: f32, glow: f32, is_ring: bool, rng: &mut Rng| {
        let whole = Skin::around(skin, from + way * 0.35, 0.45);
        let Some((at, normal, _)) = whole.meets(from, way) else {
            return;
        };
        let up = (up - normal * up.dot(normal)).normalize_or(normal.any_orthonormal_vector());
        let near = Skin::around(skin, at, 0.16);
        let frame = (at, normal, up);
        if is_ring {
            rosette(shape, &near, rng, frame, size, look(glow));
        } else {
            dot(shape, &near, frame, Vec2::ZERO, size, rng.range(-0.8, 0.8), look(glow));
        }
    };
    // Along the spine.
    for i in 0..9 {
        let z = -0.36 + 0.115 * i as f32;
        let from = vec3(0.012 * maths::sin(9.0 * i as f32), 1.2, z);
        mark(from, Vec3::NEG_Y, Vec3::X, 0.026, 0.09, false, rng);
    }
    for s in [1.0, -1.0] {
        for (row, (turn, size, glow)) in [(0.56, 0.041, 0.10), (1.18, 0.047, 0.10), (1.80, 0.043, 0.08)]
            .into_iter()
            .enumerate()
        {
            for column in 0..8 {
                let z = -0.40 + 0.134 * (column as f32 + 0.5 * (row % 2) as f32) + rng.range(-0.018, 0.018);
                let turn = turn + rng.range(-0.09, 0.09);
                let out = vec3(s * maths::sin(turn), maths::cos(turn), 0.0);
                let size = size * rng.range(0.80, 1.08);
                mark(vec3(0.0, 0.77, z) + out * 0.5, -out, Vec3::Y, size, glow, z < 0.62, rng);
            }
        }
        // Neck, forehead and cheeks.
        for (row, turn) in [0.55, 1.25, 1.95].into_iter().enumerate() {
            for column in 0..3 {
                let z = -0.50 - 0.075 * (column as f32 + 0.4 * (row % 2) as f32) + rng.range(-0.02, 0.02);
                let turn = turn + rng.range(-0.14, 0.14);
                let out = vec3(s * maths::sin(turn), maths::cos(turn), 0.0);
                mark(vec3(0.0, 0.84, z) + out * 0.4, -out, Vec3::Y, 0.021, 0.08, false, rng);
            }
        }
        for (x, z) in [(0.022, -0.765), (0.047, -0.795), (0.018, -0.83), (0.040, -0.855)] {
            mark(vec3(x * s, 1.2, z), Vec3::NEG_Y, Vec3::X, 0.0105, 0.10, false, rng);
        }
        for (y, z) in [(0.905, -0.79), (0.875, -0.83), (0.93, -0.75)] {
            mark(vec3(0.5 * s, y, z), Vec3::NEG_X * s, Vec3::Y, 0.012, 0.07, false, rng);
        }
        // Legs: smaller and smaller towards the feet, on the outside and in front.
        for i in 0..11 {
            let y = 0.61 - 0.044 * i as f32 + rng.range(-0.014, 0.014);
            let size = 0.022 - 0.0009 * i as f32;
            for joints in [&ARM[1..], &LEG[..]] {
                let Some(pair) = joints.windows(2).find(|pair| (pair[1].y..=pair[0].y).contains(&y)) else {
                    continue;
                };
                let axis = pair[0].lerp(pair[1], (pair[0].y - y) / (pair[0].y - pair[1].y));
                let turn = if i % 2 == 0 { -0.1 } else { 1.0 } + rng.range(-0.3, 0.3);
                let out = vec3(s * maths::cos(turn), 0.0, -maths::sin(turn));
                mark(on(s, axis) + out * 0.3, -out, Vec3::Y, size, 0.06, false, rng);
            }
        }
    }
    // Bands around the tail, closer to each other towards its end.
    for (i, z) in [0.10, 0.22, 0.35, 0.48, 0.60, 0.71, 0.81, 0.90, 0.98]
        .into_iter()
        .enumerate()
    {
        let z = RUMP.z + z;
        for turn in [-0.95, 0.0, 0.95] {
            let out = vec3(maths::sin(turn), maths::cos(turn), 0.0);
            let size = if i < 4 { 0.014 } else { 0.0165 };
            mark(vec3(0.0, RUMP.y, z) + out * 0.2, -out, Vec3::Z, size, 0.10, false, rng);
        }
    }
}

/// How the cat holds itself. A movement goes from one of these to the next.
#[derive(Clone, Copy, Debug, Default)]
struct Key {
    /// Metres by which the trunk is lowered, by which the chest is lower than the hips, and by which it is moved ahead.
    low: f32,
    dip: f32,
    ahead: f32,
    /// The back bent upwards, and the chest turned to the left against the hips.
    arch: f32,
    twist: f32,
    /// Neck and head, above 0 when raised.
    neck: f32,
    nod: f32,
    jaw: f32,
    /// 1 when the ears lie flat.
    ears: f32,
    /// The tail, above 0 when raised, its end against that, and how far it swings.
    tail: f32,
    curl: f32,
    lash: f32,
    /// 1 when the feet are wide apart.
    spread: f32,
}

const NOTHING: Key = Key {
    low: 0.0,
    dip: 0.0,
    ahead: 0.0,
    arch: 0.0,
    twist: 0.0,
    neck: 0.0,
    nod: 0.0,
    jaw: 0.0,
    ears: 0.0,
    tail: 0.0,
    curl: 0.0,
    lash: 0.0,
    spread: 0.0,
};
const STANDS: Key = Key {
    low: 0.03,
    neck: 0.06,
    tail: -0.85,
    curl: 1.25,
    lash: 0.22,
    ..NOTHING
};
/// Belly near the ground, the head lower than the shoulders.
const PROWLS: Key = Key {
    low: 0.16,
    dip: 0.03,
    arch: 0.04,
    neck: -0.46,
    ears: 0.3,
    tail: -0.42,
    curl: 0.65,
    lash: 0.16,
    ..NOTHING
};
const RUNS: Key = Key {
    low: 0.08,
    neck: -0.20,
    jaw: 0.12,
    ears: 0.6,
    tail: 0.04,
    curl: 0.1,
    lash: 0.10,
    ..NOTHING
};
/// Before the leap.
const COILS: Key = Key {
    low: 0.33,
    dip: 0.08,
    ahead: -0.12,
    arch: 0.26,
    neck: -0.26,
    jaw: 0.42,
    ears: 1.0,
    tail: -0.10,
    curl: 0.25,
    lash: 0.55,
    ..NOTHING
};
const FLIES: Key = Key {
    neck: 0.12,
    jaw: 0.95,
    ears: 1.0,
    tail: 0.15,
    curl: 0.1,
    lash: 0.08,
    ..NOTHING
};
/// With its chest on the ground after a leap into the air.
const SPRAWLS: Key = Key {
    low: 0.37,
    dip: 0.31,
    ahead: 0.08,
    arch: -0.10,
    neck: 0.16,
    nod: 0.02,
    jaw: 0.24,
    ears: 0.8,
    tail: 0.35,
    curl: 0.45,
    lash: 0.35,
    spread: 1.0,
    ..NOTHING
};
/// Backs off and hisses.
const HISSES: Key = Key {
    low: 0.17,
    dip: 0.05,
    arch: 0.26,
    neck: -0.24,
    jaw: 0.34,
    ears: 0.95,
    tail: -0.45,
    curl: 0.7,
    lash: 0.5,
    ..NOTHING
};
/// On its haunches with a paw in the air.
const REARS: Key = Key {
    low: 0.17,
    dip: -0.20,
    ahead: -0.17,
    arch: 0.16,
    neck: 0.10,
    jaw: 0.75,
    ears: 1.0,
    tail: -0.35,
    curl: 0.7,
    lash: 0.6,
    ..NOTHING
};
const SLASHES: Key = Key {
    low: 0.13,
    dip: 0.05,
    ahead: 0.27,
    arch: -0.10,
    neck: -0.10,
    jaw: 0.6,
    ears: 1.0,
    tail: 0.10,
    curl: 0.4,
    lash: 0.2,
    ..NOTHING
};
const REELS: Key = Key {
    low: 0.17,
    dip: -0.07,
    ahead: -0.12,
    arch: 0.30,
    neck: 0.12,
    jaw: 0.7,
    ears: 1.0,
    tail: 0.2,
    curl: 0.9,
    lash: 0.4,
    spread: 0.3,
    ..NOTHING
};
const DAZED: Key = Key {
    low: 0.17,
    dip: 0.09,
    neck: -0.55,
    nod: -0.45,
    jaw: 0.22,
    ears: 0.65,
    tail: -1.05,
    curl: 0.5,
    lash: 0.1,
    spread: 0.6,
    ..NOTHING
};

impl Key {
    fn mix(self, other: Self, share: f32) -> Self {
        let mix = |own: f32, other: f32| own.lerp(other, share);
        Self {
            low: mix(self.low, other.low),
            dip: mix(self.dip, other.dip),
            ahead: mix(self.ahead, other.ahead),
            arch: mix(self.arch, other.arch),
            twist: mix(self.twist, other.twist),
            neck: mix(self.neck, other.neck),
            nod: mix(self.nod, other.nod),
            jaw: mix(self.jaw, other.jaw),
            ears: mix(self.ears, other.ears),
            tail: mix(self.tail, other.tail),
            curl: mix(self.curl, other.curl),
            lash: mix(self.lash, other.lash),
            spread: mix(self.spread, other.spread),
        }
    }
}

/// When each foot is on the ground at a speed: right and left forefoot, right and left hind foot.
struct Gait {
    /// Of one stride.
    seconds: f32,
    /// Share of the stride for which a foot stands.
    stands: f32,
    /// Share of the stride at which it comes down.
    lands: [f32; 4],
    /// From 0 in a walk to 1 in a gallop.
    run: f32,
}

impl Gait {
    fn at(speed: f32) -> Self {
        let run = step(3.0, 5.6, speed);
        let stride = 0.55 + 0.36 * speed;
        // One foot after the other in a walk. In a gallop both hind feet push and both forefeet catch it.
        let lands = [(0.75, 0.50), (0.25, 0.61), (0.50, 0.11), (0.0, 0.0)]
            .map(|(walk, gallop): (f32, f32)| walk.lerp(gallop, run));
        Self {
            seconds: (stride / speed.max(0.1)).min(1.0),
            stands: (0.52 + 0.04 * speed) / stride,
            lands,
            run,
        }
    }
}

/// Places along a path at a share of it.
fn along(path: &[(f32, Vec3)], share: f32) -> Vec3 {
    let next = path.iter().position(|(at, _)| share < *at).unwrap_or(path.len());
    match next {
        0 => path[0].1,
        next if next == path.len() => path[next - 1].1,
        next => {
            let ((from, one), (to, other)) = (path[next - 1], path[next]);
            one.lerp(other, step(from, to, share))
        }
    }
}

pub struct Jaguar {
    key: Key,
    /// Right and left forefoot, right and left hind foot.
    feet: [Foot; 4],
    /// Strides since it appeared.
    clock: f32,
    /// How much of a gallop it is, and how much its feet have left the ground in a leap.
    run: f32,
    air: f32,
    was_flying: bool,
    /// Speed upwards with which the leap began.
    rise: f32,
    /// Height of the ground below its forefeet and its hind feet, against that below the middle.
    slope: Vec2,
    gaze: Vec2,
    /// Which paw strikes, 0 is the right one, and how far it is raised.
    paw: usize,
    raise: f32,
    was_striking: bool,
    /// It has leapt, and since then it has not got up. The rules may let it stand open because of a leap after a stagger: it stays on its feet then.
    has_leapt: bool,
    /// Swing of the tail, and how far it is left behind in a turn.
    wag: f32,
    yaw: Option<f32>,
    lag: f32,
    /// The side to which it falls: 1 is the right one.
    falls: f32,
    /// Seconds since its defeat in the picture before.
    down: f32,
}

impl Default for Jaguar {
    fn default() -> Self {
        Self {
            key: STANDS,
            feet: default(),
            clock: 0.0,
            run: 0.0,
            air: 0.0,
            was_flying: false,
            rise: 0.0,
            slope: Vec2::ZERO,
            gaze: Vec2::ZERO,
            paw: 1,
            raise: 0.0,
            was_striking: false,
            has_leapt: false,
            wag: 0.0,
            yaw: None,
            lag: 0.0,
            falls: 0.0,
            down: 0.0,
        }
    }
}

impl Motion for Jaguar {
    fn bones(&self) -> usize {
        BONES
    }

    fn pose(&mut self, now: &Now, bones: &mut [Transform]) -> Signs {
        let delta = now.delta;
        let velocity = now.own_velocity();
        let speed = velocity.with_y(0.0).length();
        let is_flying = !now.is_grounded && now.down.is_none();
        let mut signs = Signs {
            glow: 1.0 + 0.2 * (now.age * 1.7).sin(),
            ..default()
        };
        let (goal, rate) = self.goal(now, speed, is_flying, &mut signs);
        self.key = self.key.mix(goal, 1.0 - (-rate * delta).exp());
        ease(
            &mut self.air,
            f32::from(u8::from(is_flying)),
            if is_flying { 13.0 } else { 40.0 },
            delta,
        );
        let gait = Gait::at(speed);
        ease(&mut self.run, if is_flying { 0.0 } else { gait.run }, 9.0, delta);
        self.look(now, bones);
        self.turn_around(now);

        let trunk = self.trunk(now, &gait);
        bones[LOIN] = trunk.loin;
        bones[HIPS] = trunk.hips;
        bones[CHEST] = trunk.chest;
        self.head(now, &trunk, bones);
        signs.eyes = bones[HEAD] * of_head(BROW);
        self.tail(&trunk, bones);
        self.walk(now, &gait, velocity, speed, is_flying);
        self.legs(now, &trunk, bones, is_flying);

        if let Some(down) = now.down {
            if self.falls == 0.0 {
                // Away from the blow.
                self.falls = if now.blow.x < 0.0 { -1.0 } else { 1.0 };
            }
            let limp = step(0.10, 0.62, down);
            signs.glow = 1.0 - step(0.2, 1.1, down);
            // Once, however many pictures show this moment.
            if down >= 0.5 && self.down < 0.5 {
                signs.thud = Some((now.place.translation, 0.4));
            }
            self.down = down;
            let mut lying = [Transform::IDENTITY; BONES];
            lie(&mut lying, self.falls, down);
            for (bone, lying) in bones.iter_mut().zip(&lying) {
                bone.translation = bone.translation.lerp(lying.translation, limp);
                bone.rotation = bone.rotation.slerp(lying.rotation, limp);
            }
        }
        signs
    }
}

/// How a leg stands: where its toes are in the space of the body, how the foot is turned, how far heel or wrist are behind the toes, and how
/// far the toes hang down.
struct Stand {
    ball: Vec3,
    turn: Quat,
    tilt: f32,
    droop: f32,
}

impl Stand {
    /// The joint above the ball of the foot.
    fn ankle(&self, length: f32) -> Vec3 {
        self.ball + self.turn * vec3(0.0, self.tilt.cos(), self.tilt.sin()) * length
    }
}

fn put_foreleg(bones: &mut [Transform], index: usize, blade: Vec3, shoulder: Vec3, stand: &Stand) {
    let [upper, fore, hand] = [1, 2, 3].map(|part| ARM[part].distance(ARM[part + 1]));
    let wrist = stand.ankle(hand);
    let pole = stand.turn * vec3(0.12 * sign(index), 0.0, 1.0);
    let (elbow, reached) = bend(shoulder, wrist, upper, fore, pole);
    let ball = stand.ball + (reached - wrist);
    let aside = stand.turn * Vec3::X;
    let first = ARMS[index];
    for (part, (from, to)) in [(blade, shoulder), (shoulder, elbow), (elbow, reached), (reached, ball)]
        .into_iter()
        .enumerate()
    {
        bones[first + part] = limb(from, to, aside);
    }
    bones[first + 4] =
        Transform::from_translation(ball).with_rotation(stand.turn * Quat::from_rotation_x(-stand.droop));
}

fn put_hindleg(bones: &mut [Transform], index: usize, hip: Vec3, stand: &Stand) {
    let [thigh, shin, heel] = [0, 1, 2].map(|part| LEG[part].distance(LEG[part + 1]));
    let hock = stand.ankle(heel);
    let pole = stand.turn * vec3(0.22 * sign(index), 0.1, -1.0);
    let (knee, reached) = bend(hip, hock, thigh, shin, pole);
    let ball = stand.ball + (reached - hock);
    let aside = stand.turn * Vec3::X;
    let first = LEGS[index];
    for (part, (from, to)) in [(hip, knee), (knee, reached), (reached, ball)].into_iter().enumerate() {
        bones[first + part] = limb(from, to, aside);
    }
    bones[first + 3] =
        Transform::from_translation(ball).with_rotation(stand.turn * Quat::from_rotation_x(-stand.droop));
}

/// The three pieces of the trunk, and how far the front one looks up.
struct Trunk {
    loin: Transform,
    hips: Transform,
    chest: Transform,
    pitch: f32,
    yaw: f32,
}

impl Jaguar {
    /// What it wants to look like now, and how quickly.
    fn goal(&mut self, now: &Now, speed: f32, is_flying: bool, signs: &mut Signs) -> (Key, f32) {
        let is_leap = matches!(now.attack, Some((_, attack)) if matches!(attack.form, Form::Leap { .. }));
        // During a recovery there is an attack only if it has met nobody, for as long as it stands open.
        let has_missed = is_leap && now.mood == Mood::Recover;
        let run = step(3.2, 6.0, speed);
        let is_striking = matches!(now.mood, Mood::Strike(_));
        if is_striking && !self.was_striking && is_leap {
            self.rise = 0.0;
        }
        self.was_striking = is_striking;
        // It lies on its chest, and gets up shortly before the time is over.
        self.has_leapt = match now.mood {
            Mood::Strike(_) => is_leap,
            Mood::Recover => self.has_leapt && has_missed && now.share < 0.80,
            _ => false,
        };
        let lies = self.has_leapt && !is_striking;
        let mut raise = 0.0;
        let (mut goal, mut rate) = match now.mood {
            Mood::Guard | Mood::Return => (STANDS.mix(RUNS, run), 6.0),
            Mood::Windup(_) if is_leap => {
                // Deeper and deeper, and still for a moment before it takes off.
                let mut key = COILS;
                key.low += 0.05 * step(0.6, 1.0, now.share);
                key.ahead -= 0.07 * step(0.6, 1.0, now.share);
                (key, 9.0)
            }
            Mood::Windup(_) => {
                if self.raise < 0.02 && now.share < 0.3 {
                    self.paw = usize::from(now.prey.is_some_and(|prey| prey.x < 0.0));
                }
                raise = step(0.05, 0.6, now.share);
                let twist = -0.38 * sign(self.paw);
                (Key { twist, ..REARS }, 11.0)
            }
            Mood::Strike(_) if is_leap => (FLIES, 16.0),
            Mood::Strike(_) => {
                raise = 1.0 - step(0.72, 1.0, now.share);
                let twist = 0.42 * sign(self.paw);
                match now.share {
                    ..0.10 => (REARS, 11.0),
                    ..0.62 => (Key { twist, ..SLASHES }, 26.0),
                    _ => (HISSES, 9.0),
                }
            }
            Mood::Recover if lies => {
                signs.glow = 0.55;
                (SPRAWLS, 17.0)
            }
            Mood::Recover => (HISSES, 9.0),
            Mood::Retreat => (HISSES.mix(RUNS, 0.6 * run), 8.0),
            Mood::Reel => {
                let twist = 0.45 * now.blow.x;
                (Key { twist, ..REELS }, 17.0)
            }
            _ => (PROWLS.mix(RUNS, run), 7.0),
        };
        if matches!(now.mood, Mood::Windup(_)) {
            signs.glow = 1.4 + 2.6 * now.share;
        } else if is_striking {
            signs.glow = 3.4;
        }
        if now.is_stunned {
            // No shock lifts it from the ground.
            goal = if lies { SPRAWLS } else { DAZED };
            goal.nod += 0.10 * (now.age * 3.1).sin();
            (rate, raise) = (8.0, 0.0);
            signs.glow = 0.35 + 0.35 * (now.age * 11.0).sin().abs() * (now.age * 2.3).sin().abs();
        }
        if now.down.is_some() {
            (goal, rate, raise) = (Key { low: 0.30, ..DAZED }, 9.0, 0.0);
        }
        if is_flying && (!is_leap || has_missed) && now.down.is_none() {
            goal = goal.mix(FLIES, 0.4);
        }
        let quick = if raise > self.raise { 16.0 } else { 12.0 };
        ease(&mut self.raise, raise, quick, now.delta);
        (goal, rate)
    }

    /// Where it looks: at the hero, or around.
    fn look(&mut self, now: &Now, bones: &[Transform]) {
        let head = bones[HEAD].translation;
        let gaze = match now.prey.filter(|_| now.down.is_none() && !now.is_stunned) {
            Some(prey) => {
                let way = prey + Vec3::Y * 1.15 - head;
                vec2(
                    (-way.x).atan2(-way.z).clamp(-1.05, 1.05),
                    way.y.atan2(vec2(way.x, way.z).length()).clamp(-0.45, 0.42),
                )
            }
            None => vec2(0.45 * layers(Vec3::X * (now.age * 0.35), 2) * 2.0, 0.0),
        };
        ease(&mut self.gaze, gaze, 9.0, now.delta);
    }

    /// The tail swings, and it is left behind when the body turns.
    fn turn_around(&mut self, now: &Now) {
        let forward = now.place.rotation * Vec3::NEG_Z;
        let yaw = (-forward.x).atan2(-forward.z);
        let turn = (yaw - self.yaw.unwrap_or(yaw) + PI).rem_euclid(TAU) - PI;
        self.yaw = Some(yaw);
        self.lag = (self.lag - turn).clamp(-1.0, 1.0);
        ease(&mut self.lag, 0.0, 5.0, now.delta);
        self.wag = (self.wag + now.delta * (1.5 + 9.0 * self.key.lash)) % (20.0 * TAU);
    }

    fn trunk(&mut self, now: &Now, gait: &Gait) -> Trunk {
        let key = &self.key;
        let round = TAU * self.clock;
        let (walk, run) = ((1.0 - gait.run) * (self.pace(gait)), self.run * (1.0 - self.air));
        let slope = [ARM[4].z, LEG[3].z].map(|z| now.ground(now.place * vec3(0.0, 0.0, z)) - now.place.translation.y);
        ease(&mut self.slope, Vec2::from(slope), 9.0, now.delta);
        // In a gallop the back bends while the hind feet come forward, and stretches while the forefeet do. That lifts it twice in a stride.
        // The chest comes up while the hind feet push, and down to the forefeet when they land.
        let gather = (round - 0.93 * TAU).cos();
        let mut arch = key.arch + 0.44 * run * gather;
        let mut lift = 0.035 * run * (2.0 * round - 0.86 * TAU).cos() + 0.008 * walk * (2.0 * round).sin();
        let mut pitch = 0.11 * run * (round - 0.10 * TAU).cos();
        if self.air > 0.0 {
            // Along the path of its leap: stretched on the way up, and hunched before it lands.
            let velocity = now.own_velocity();
            let climb = velocity.y.atan2(velocity.with_y(0.0).length().max(2.0));
            pitch += self.air * 0.75 * climb;
            arch += self.air * (-0.26).lerp(0.30, step(0.35, 0.95, self.flown(now)));
            lift += 0.03 * self.air;
        }
        let breath = 0.006 * (now.age * if now.is_stunned { 5.5 } else { 2.4 }).sin();
        let jerk = now.blow * (0.13 * now.hurt * now.hurt);
        let is_coiled = matches!(now.mood, Mood::Windup(_)) && key.low > 0.25;
        // The hips swing before a leap.
        let wiggle = if is_coiled {
            0.05 * (now.age * 23.0).sin() * step(0.25, 0.45, now.share) * (1.0 - step(0.86, 0.96, now.share))
        } else {
            0.0
        };
        let sway = if now.is_stunned {
            0.05 * (now.age * 2.7).sin()
        } else {
            0.0
        };
        pitch += (self.slope.x - self.slope.y).atan2(0.92)
            - (key.dip / 0.9).clamp(-0.9, 0.9).asin()
            - 0.18 * now.hurt * now.blow.z;
        let roll =
            0.045 * walk * round.sin() + 1.4 * sway - 0.25 * now.hurt * now.blow.x + 0.12 * self.raise * sign(self.paw);
        let height = WAIST.y - key.low + lift + 0.5 * breath + 0.5 * (self.slope.x + self.slope.y);
        let loin = Transform::from_translation(
            vec3(
                sway + 0.5 * wiggle + 0.012 * walk * round.sin(),
                height,
                WAIST.z - key.ahead,
            ) + jerk,
        )
        .with_rotation(
            Quat::from_rotation_y(-0.12 * key.twist - 1.2 * wiggle)
                * Quat::from_rotation_z(roll)
                * Quat::from_rotation_x(pitch),
        );
        let swing = 0.07 * walk * round.sin();
        let hips = loin
            * Transform::from_translation(CROUP - WAIST).with_rotation(
                Quat::from_rotation_y(-0.4 * key.twist - swing - 1.6 * wiggle)
                    * Quat::from_rotation_z(0.05 * walk * round.cos())
                    * Quat::from_rotation_x(arch),
            );
        let chest = loin
            * Transform::from_translation(RIBS - WAIST)
                .with_rotation(Quat::from_rotation_y(0.7 * key.twist + swing) * Quat::from_rotation_x(-0.55 * arch))
                .with_scale(vec3(1.0 + 1.6 * breath, 1.0 + breath, 1.0));
        let forward = chest.rotation * Vec3::NEG_Z;
        Trunk {
            loin,
            hips,
            chest,
            pitch: forward.y.clamp(-1.0, 1.0).asin(),
            yaw: (-forward.x).atan2(-forward.z),
        }
    }

    /// How much it walks, from 0 when it stands.
    fn pace(&self, gait: &Gait) -> f32 {
        if gait.seconds < 0.99 { 1.0 } else { 0.0 }
    }

    /// How much of the leap is over: it slows down on the way up and falls faster and faster.
    fn flown(&self, now: &Now) -> f32 {
        if self.rise > 0.5 {
            (0.5 - 0.5 * now.velocity.y / self.rise).clamp(0.0, 1.0)
        } else {
            0.5
        }
    }

    /// Neck, head, jaw and ears. The head keeps still, whatever the trunk does.
    fn head(&self, now: &Now, trunk: &Trunk, bones: &mut [Transform]) {
        let key = &self.key;
        let gaze = self.gaze;
        let hurt = 0.35 * now.hurt * now.blow.x;
        let neck = Transform::from_translation(trunk.chest * (NAPE - RIBS)).with_rotation(
            Quat::from_rotation_y(0.6 * trunk.yaw + 0.5 * gaze.x + hurt)
                * Quat::from_rotation_x(key.neck + 0.35 * trunk.pitch + 0.25 * gaze.y),
        );
        let tilt = if now.is_stunned {
            0.25 * (now.age * 2.7 + 0.8).sin()
        } else {
            0.0
        };
        let head = Transform::from_translation(neck * (SKULL - NAPE)).with_rotation(
            Quat::from_rotation_y(gaze.x + 0.2 * trunk.yaw + 1.4 * hurt)
                * Quat::from_rotation_z(tilt - 0.8 * hurt)
                * Quat::from_rotation_x(gaze.y + key.nod + 0.34 * key.jaw + 0.12 * trunk.pitch),
        );
        bones[NECK] = neck;
        bones[HEAD] = head;
        let snarl = 0.03 * key.jaw * (now.age * 31.0).sin();
        bones[JAW] =
            head * Transform::from_translation(of_head(HINGE)).with_rotation(Quat::from_rotation_x(-key.jaw - snarl));
        for (index, ear) in EARS.into_iter().enumerate() {
            let s = sign(index);
            // Now and then one of them turns by itself.
            let twitch = (now.age * 0.9 + 2.1 * index as f32).sin().powi(24) * (1.0 - key.ears);
            let turn = Quat::from_rotation_z(-0.6 * s * key.ears)
                * Quat::from_rotation_x(0.95 * key.ears)
                * Quat::from_rotation_y(-0.8 * s * twitch);
            bones[ear] = head * Transform::from_translation(of_head(on(s, EAR))).with_rotation(turn);
        }
    }

    fn tail(&self, trunk: &Trunk, bones: &mut [Transform]) {
        let key = &self.key;
        let back = trunk.hips.rotation * Vec3::Z;
        let (yaw, pitch) = (back.x.atan2(back.z), 0.6 * back.y.clamp(-1.0, 1.0).asin());
        let mut at = trunk.hips * (RUMP - CROUP);
        let low = self.slope.y.min(0.0) + 0.04;
        for link in 0..LINKS {
            let share = (link + 1) as f32 / LINKS as f32;
            let wave = self.wag - 0.75 * link as f32;
            let aside = yaw + key.lash * (0.35 + 1.1 * share) * wave.sin() + 1.3 * self.lag * share;
            let beat = 0.26 * self.run * (TAU * self.clock - 0.8 * link as f32).sin();
            let up = pitch + key.tail * (0.62 + 0.38 * share).min(1.0) + key.curl * share * share + beat * share;
            let way = vec3(aside.sin() * up.cos(), up.sin(), aside.cos() * up.cos());
            // Not into the ground.
            let way = way
                .with_y(way.y.max((low - at.y) / LINK).min(1.0))
                .normalize_or(Vec3::Z);
            bones[TAIL + link] = Transform::from_translation(at).with_rotation(Quat::from_rotation_arc(Vec3::Z, way));
            at += way * LINK;
        }
    }

    /// Where a foot stands at rest.
    fn rest(&self, foot: usize, run: f32) -> Vec3 {
        let s = sign(foot % 2);
        let joint = if foot < 2 { ARM[4] } else { LEG[3] };
        // It sets its feet nearly in one line when it goes faster.
        let wide = joint.x - 0.02 - 0.055 * run + 0.10 * self.key.spread;
        let ahead = if foot < 2 { -0.20 } else { 0.14 };
        let back = if foot < 2 { 0.10 * run } else { 0.0 };
        vec3(s * wide, 0.0, joint.z + ahead * self.key.spread + back)
    }

    /// Moves the feet, each at its moment of the stride.
    fn walk(&mut self, now: &Now, gait: &Gait, velocity: Vec3, speed: f32, is_flying: bool) {
        /// How far the body gets past a foot that stands before the leg is too short.
        const REACH: f32 = 0.70;
        let has_landed = self.was_flying && !is_flying;
        self.was_flying = is_flying;
        if has_landed {
            // The legs reach for the ground, and in the last picture in the air a paw was already below it. A foot stays where it is until its turn.
            for foot in &mut self.feet {
                foot.at.y = now.ground(foot.at);
            }
        }
        if is_flying {
            self.rise = self.rise.max(now.velocity.y);
            // Whoever appears in the air has not set down any foot yet.
            for foot in 0..4 {
                let at = now.place * self.rest(foot, 0.0);
                if self.feet[foot].at.distance_squared(at) > 9.0 {
                    self.feet[foot] = Foot::default();
                    self.feet[foot].at = at;
                }
            }
            return;
        }
        let is_going = speed > 0.25;
        let quick = step(0.4, 3.0, speed);
        let goals: [Vec3; 4] = std::array::from_fn(|foot| {
            let ahead = (velocity.with_y(0.0) * (0.5 * gait.stands * gait.seconds)).clamp_length_max(0.5 * REACH);
            let goal = now.place * (self.rest(foot, quick) + ahead);
            goal.with_y(now.ground(goal))
        });
        let stride = gait.seconds.min(0.75);
        let slack = if is_going { 0.05 } else { 0.12 };
        let is_apart = |foot: usize| self.feet[foot].at.distance(goals[foot]) > slack;
        if is_going || (0..4).any(is_apart) {
            self.clock = (self.clock + now.delta / stride) % 64.0;
        }
        for (foot, goal) in goals.into_iter().enumerate() {
            let since = (self.clock - gait.lands[foot]).rem_euclid(1.0);
            let swing = 1.0 - gait.stands;
            let is_its_turn = (gait.stands..gait.stands + 0.6 * swing).contains(&since);
            // Whoever starts or lands all at once does not wait until a foot is out of reach.
            let is_late = self.feet[foot].at.distance(goal) > REACH && now.down.is_none();
            // It comes down at its moment of the stride, whenever it was lifted: or it would soon come down together with another one.
            let share = Some(self.feet[foot].share).filter(|share| *share < 1.0).unwrap_or(0.0);
            let seconds = ((1.0 - since) * stride / (1.0 - share)).clamp(0.12, 0.42);
            let lift = 0.045 + 0.011 * speed;
            self.feet[foot].step(goal, slack, is_its_turn || is_late, seconds, lift, now.delta);
        }
    }

    fn legs(&mut self, now: &Now, trunk: &Trunk, bones: &mut [Transform], is_flying: bool) {
        let back = now.place.rotation.inverse();
        let flown = self.flown(now);
        let level = Quat::from_rotation_x((self.slope.x - self.slope.y).atan2(0.92));
        for foot in 0..4 {
            let (index, is_front) = (foot % 2, foot < 2);
            let s = sign(index);
            let sole = back * (self.feet[foot].at - now.place.translation);
            let mut stand = Stand {
                ball: sole + Vec3::Y * SOLE,
                turn: level,
                tilt: 0.0,
                droop: 0.0,
            };
            let share = self.feet[foot].share;
            let swing = if share < 1.0 { (share * PI).sin() } else { 0.0 };
            let own = if is_front { &trunk.chest } else { &trunk.hips };
            let joint = if is_front { ARM[1] - RIBS } else { LEG[0] - CROUP };
            let joint = own.translation + own.rotation * on(s, joint);
            let behind = joint.z - stand.ball.z;
            if is_front {
                // The wrist leans back while the paw is ahead, goes over it, and folds when the foot is lifted.
                let stands = 0.50 + 1.7 * (behind + 0.05) + 0.9 * (0.66 - joint.y).max(0.0);
                stand.tilt = stands.clamp(-0.6, 1.15).lerp((-1.5).lerp(0.8, share), swing);
                stand.droop = swing * (1.2 - 1.3 * share);
            } else {
                let stands = 0.30 + 0.9 * (behind + 0.09) + 1.35 * (0.76 - joint.y).max(0.0);
                stand.tilt = stands.clamp(-0.5, 1.25).lerp((-0.8).lerp(0.9, share), swing);
                stand.droop = swing * (1.1 - 1.0 * share);
            }
            if self.air > 0.001 {
                // Forelegs reach for the prey and then for the ground, the hind legs push and then come after them.
                let (from, over, to, tilts, droops) = if is_front {
                    (
                        vec3(-0.035 * s, 0.05, -0.66),
                        vec3(0.0, -0.18, -0.64),
                        vec3(0.0, -0.52, -0.36),
                        (1.45, 0.6),
                        (-0.35, 0.1),
                    )
                } else {
                    (
                        vec3(0.0, -0.40, 0.66),
                        vec3(0.0, -0.40, 0.52),
                        vec3(0.02 * s, -0.46, -0.26),
                        (-1.2, 0.7),
                        (1.0, 0.2),
                    )
                };
                let own = own.rotation;
                let reach = joint + own * along(&[(0.05, from), (0.5, over), (0.95, to)], flown);
                stand.ball = stand.ball.lerp(reach, self.air);
                stand.turn = stand.turn.slerp(own, self.air);
                let late = step(0.45, 0.95, flown);
                stand.tilt = stand.tilt.lerp(tilts.0.lerp(tilts.1, late), self.air);
                stand.droop = stand.droop.lerp(droops.0.lerp(droops.1, late), self.air);
            }
            if is_front && index == self.paw && self.raise > 0.001 {
                self.strike(now, &mut stand, s);
            }
            if is_flying || (is_front && index == self.paw && self.raise > 0.3) {
                // From here it comes down again.
                let at = now.place * stand.ball;
                let mut from = Foot::default();
                from.at = at.with_y(now.ground(at).min(at.y));
                self.feet[foot] = from;
            }
            if is_front {
                // The blades glide up along the ribs under the weight, and stand out over a low chest.
                let load = 1.0 - step(0.02, 0.14, stand.ball.y - SOLE - self.slope.x);
                let up = 0.030 * load - 0.012 + 0.24 * self.key.low.min(0.30) * (1.0 - self.air);
                let reach = (-behind / 0.45).clamp(-1.0, 1.0);
                let shift = vec3(0.0, up, 0.0);
                let place = |at: Vec3, aside: f32| {
                    trunk.chest.translation
                        + trunk.chest.rotation * (on(s, at) - RIBS + shift + Vec3::Z * (aside * reach))
                };
                put_foreleg(bones, index, place(ARM[0], -0.015), place(ARM[1], 0.055), &stand);
            } else {
                put_hindleg(bones, index, joint, &stand);
            }
        }
    }

    /// The path of the paw that strikes: up beside the head, across before the breast and back to the ground.
    fn strike(&self, now: &Now, stand: &mut Stand, s: f32) {
        let up = vec3(0.32 * s, 0.94, -0.80);
        let share = if matches!(now.mood, Mood::Strike(_)) {
            now.share
        } else {
            0.0
        };
        let path = [
            (0.06, up),
            (0.33, vec3(0.02 * s, 0.74, -1.24)),
            (0.55, vec3(-0.42 * s, 0.46, -1.02)),
            (0.90, vec3(-0.12 * s, 0.10, -0.66)),
        ];
        let at = along(&path, share);
        stand.ball = stand.ball.lerp(at, self.raise);
        stand.tilt = stand.tilt.lerp(1.15, self.raise);
        stand.droop = stand.droop.lerp(-0.5, self.raise);
        // The claws point to where it strikes.
        let turn = Quat::from_rotation_y(0.9 * s * step(0.05, 0.5, share)) * Quat::from_rotation_z(-0.5 * s);
        stand.turn = stand.turn.slerp(turn, self.raise);
    }
}

/// On its side, with the legs stretched out, the head and the tail on the ground. `side` is 1 for the right one.
fn lie(bones: &mut [Transform], side: f32, down: f32) {
    let calm = 1.0 - step(0.7, 1.5, down);
    let roll = Quat::from_rotation_z(-1.50 * side);
    let loin = Transform::from_xyz(0.12 * side, 0.155, WAIST.z).with_rotation(roll);
    let hips = loin * Transform::from_translation(CROUP - WAIST).with_rotation(Quat::from_rotation_x(0.18));
    let chest = loin * Transform::from_translation(RIBS - WAIST).with_rotation(Quat::from_rotation_x(-0.10));
    // The side of the cat that lies below is that of `side`. The head rests on its cheek, which is as wide as the breast.
    let neck = chest
        * Transform::from_translation(NAPE - RIBS)
            .with_rotation(Quat::from_rotation_y(0.08 * side) * Quat::from_rotation_x(-0.12));
    let head = neck
        * Transform::from_translation(SKULL - NAPE)
            .with_rotation(Quat::from_rotation_y(-0.08 * side) * Quat::from_rotation_x(0.20));
    (bones[LOIN], bones[HIPS], bones[CHEST]) = (loin, hips, chest);
    (bones[NECK], bones[HEAD]) = (neck, head);
    bones[JAW] = head * Transform::from_translation(of_head(HINGE)).with_rotation(Quat::from_rotation_x(-0.30));
    for (index, ear) in EARS.into_iter().enumerate() {
        let s = sign(index);
        let turn = Quat::from_rotation_z(-0.3 * s) * Quat::from_rotation_x(0.5);
        bones[ear] = head * Transform::from_translation(of_head(on(s, EAR))).with_rotation(turn);
    }
    let mut at = hips * (RUMP - CROUP);
    for link in 0..LINKS {
        let aside = side * (0.25 - 0.22 * link as f32);
        let sinks = ((0.040 - at.y) / LINK).clamp(-0.5, 0.5);
        let way = vec3(aside.sin(), sinks, aside.cos()).normalize();
        bones[TAIL + link] = Transform::from_translation(at).with_rotation(Quat::from_rotation_arc(Vec3::Z, way));
        at += way * LINK;
    }
    for index in 0..2 {
        let s = sign(index);
        // The leg above falls over the one below, a little behind it.
        let is_below = s * side > 0.0;
        let (high, shift) = if is_below { (0.050, -0.10) } else { (0.115, 0.07) };
        let kick = 0.05 * calm * (21.0 * down + index as f32).sin();
        for is_front in [true, false] {
            let (own, joint, reach) = if is_front {
                (&chest, ARM[1] - RIBS, vec3(0.0, -0.58, -0.16 + shift + kick))
            } else {
                (&hips, LEG[0] - CROUP, vec3(0.0, -0.64, 0.06 - shift - kick))
            };
            let joint = *own * on(s, joint);
            let ball = (joint + roll * reach).with_y(high);
            let stand = Stand {
                ball,
                turn: roll,
                tilt: if is_front { 0.15 } else { 0.35 },
                droop: 0.5,
            };
            if is_front {
                put_foreleg(bones, index, chest * (on(s, ARM[0]) - RIBS), joint, &stand);
            } else {
                put_hindleg(bones, index, joint, &stand);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;
    use ts_ai::species;
    use ts_contracts::{Body, Conditions, Harm, Realm, Strike};
    use ts_core::EnemyKind;

    use super::*;
    use crate::foes::Foe;
    use crate::trials::{conditions, fair_game, hero};

    const KIND: EnemyKind = EnemyKind::GiaguaroDOmbra;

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
            (usize::from(bones[0]), at)
        };
        shape.points.iter().map(at).collect()
    }

    /// Lowest place of the skin of some bones.
    fn lowest(shape: &Shape, bones: &[Transform], of: &[usize]) -> f32 {
        let heights = skin(shape, bones).into_iter().filter(|(bone, _)| of.contains(bone));
        heights.map(|(_, at)| at.y).fold(f32::MAX, f32::min)
    }

    #[test]
    fn the_skin_has_no_holes() {
        let clay = clay();
        let holes = clay.holes(&flesh(&clay));
        assert!(holes.is_empty(), "{} holes: {holes:.2?}", holes.len());
    }

    #[test]
    fn it_is_as_big_as_the_rules_say() {
        let (mut cat, mut bones) = (Jaguar::default(), bind());
        let mut signs = Signs::default();
        for frame in 0..90 {
            signs = cat.pose(&Now::calm(Transform::IDENTITY, frame as f32 / 60.0), &mut bones);
        }
        let skin = skin(&model().shape, &bones);
        let species = species(KIND);
        let high = skin.iter().map(|(_, at)| at.y).fold(0.0, f32::max);
        assert!((high - species.height).abs() < 0.12, "{high} m high");
        let eyes = signs.eyes.y;
        assert!(
            (eyes - species.eyes).abs() < 0.10,
            "the eyes are {eyes} m above the ground"
        );
        let wide = skin
            .iter()
            .filter(|(bone, _)| *bone != HEAD)
            .map(|(_, at)| at.x.abs())
            .fold(0.0, f32::max);
        assert!(wide < species.radius, "{wide} m to the side");
    }

    /// Everybody is put down from a little above the ground, so the first pictures show it in the air.
    #[test]
    fn whoever_appears_in_the_air_has_its_legs_under_it() {
        for place in [Vec3::ZERO, vec3(300.0, 7.0, -250.0)] {
            let (mut cat, mut bones) = (Jaguar::default(), bind());
            for frame in 0..30 {
                let is_grounded = frame >= 5;
                let now = Now {
                    is_grounded,
                    velocity: if is_grounded { Vec3::ZERO } else { Vec3::NEG_Y },
                    mood: Mood::Chase,
                    ..Now::calm(Transform::from_translation(place), frame as f32 / 60.0)
                };
                cat.pose(&now, &mut bones);
                for (index, bone) in bones.iter().enumerate() {
                    let far = bone.translation.length();
                    assert!(bone.is_finite() && far < 1.9, "bone {index} in frame {frame}: {bone:?}");
                }
                for foot in [ARMS[0] + 4, ARMS[1] + 4, LEGS[0] + 3, LEGS[1] + 3] {
                    let high = bones[foot].translation.y;
                    assert!((-0.1..0.6).contains(&high), "foot {foot} at {high} m in frame {frame}");
                }
            }
        }
    }

    #[test]
    fn feet_that_stand_do_not_slide() {
        for (way, least) in [
            (Vec3::NEG_Z * 1.0, 2),
            (Vec3::NEG_Z * 3.0, 1),
            (Vec3::X * 3.0, 1),
            (Vec3::NEG_Z * 8.5, 0),
        ] {
            let (mut cat, mut bones) = (Jaguar::default(), bind());
            let mut place = Transform::IDENTITY;
            let (mut before, mut has_stood) = ([Vec3::ZERO; 4], [false; 4]);
            let (mut slid, mut stood) = (0, 0);
            for frame in 0..360 {
                place.translation += way / 60.0;
                let now = Now {
                    velocity: way,
                    mood: Mood::Chase,
                    ..Now::calm(place, frame as f32 / 60.0)
                };
                cat.pose(&now, &mut bones);
                let balls: [Vec3; 4] = std::array::from_fn(|foot| {
                    let first = if foot < 2 { ARMS[foot] + 4 } else { LEGS[foot - 2] + 3 };
                    place * bones[first].translation
                });
                let is_low = |foot: usize| balls[foot].y < SOLE + 0.004;
                let standing = (0..4).filter(|foot| cat.feet[*foot].stands()).count();
                assert!(
                    frame < 60 || standing >= least,
                    "{standing} feet carry it at {way} in frame {frame}"
                );
                for foot in 0..4 {
                    // The first moment after a foot has come down does not count.
                    let stands = cat.feet[foot].stands();
                    if frame >= 60 && stands && has_stood[foot] {
                        stood += 1;
                        let is_still = is_low(foot) && balls[foot].distance(before[foot]) < 0.02;
                        slid += i32::from(!is_still);
                    }
                    has_stood[foot] = stands;
                }
                before = balls;
            }
            // In a gallop a leg may be too short for a moment.
            println!("{way}: {slid} of {stood}");
            assert!(slid * 5 < stood, "at {way} feet slide in {slid} of {stood} moments");
        }
    }

    /// The breast in the middle of the recovery after a leap that has met nobody, or somebody: metres above the ground.
    fn breast_after_a_leap(shape: &Shape, has_missed: bool, seconds: f32) -> f32 {
        const RISE: f32 = 4.4;
        let (mut cat, mut bones) = (Jaguar::default(), bind());
        let attack = &species(KIND).attacks[0];
        let mut place = Transform::IDENTITY;
        let flight = (2.0 * RISE / 9.81 * 60.0) as i32;
        for frame in 0..flight + (seconds * 30.0) as i32 {
            let since = frame as f32 / 60.0;
            let velocity = if frame < flight {
                vec3(0.0, RISE - 9.81 * since, -9.0)
            } else {
                Vec3::ZERO
            };
            place.translation += velocity / 60.0;
            place.translation.y = place.translation.y.max(0.0);
            let landed = (frame - flight) as f32 / 60.0;
            let now = Now {
                velocity,
                is_grounded: frame >= flight,
                mood: if frame < flight { Mood::Strike(0) } else { Mood::Recover },
                share: if frame < flight { since } else { landed / seconds },
                attack: (frame < flight || has_missed).then_some((0, attack)),
                ..Now::calm(place, since)
            };
            cat.pose(&now, &mut bones);
        }
        lowest(shape, &bones, &[CHEST])
    }

    #[test]
    fn a_leap_into_the_air_ends_on_the_chest() {
        let shape = model().shape;
        // However long it takes: a shock can hold it up as well.
        for seconds in [0.5, 0.9] {
            let [missed, met] = [true, false].map(|has_missed| breast_after_a_leap(&shape, has_missed, seconds));
            assert!((-0.03..0.05).contains(&missed), "{missed} m above the ground");
            assert!(met > 0.25, "{met} m above the ground although the leap met somebody");
        }
    }

    /// The height of its chest in every picture from the moment on in which a leap has met nobody until it goes for the next one, by the real
    /// rules, on a screen with so many pictures a second. So many seconds later a blow strikes it, with this damage and this stun.
    fn struck_while_open(rate: f32, (after, damage, stun): (f32, f32, f32)) -> Vec<(Mood, f32, f32)> {
        let mut app = fair_game();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / rate)));
        let solids = &app.world().resource::<Realm>().solids;
        let [here, there] = [14.0, 21.0].map(|z| vec3(0.0, solids.ground(0.0, z) + 0.05, z));
        let prey = hero(&mut app, here, 1e6);
        conditions(&mut app, prey).untouchable = 1e6;
        let foe = crate::summon(app.world_mut(), KIND, there, here - there);
        let (mut cat, mut bones) = (Jaguar::default(), bind());
        let mut seen = Vec::new();
        for frame in 0..(25.0 * rate) as i32 {
            app.update();
            // What `looks::animate` tells it for every picture.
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
                is_grounded: body.mover.ground.is_some(),
                mood,
                share: who.brain.share(),
                attack: index.map(|index| (index, &species(KIND).attacks[usize::from(index)])),
                hurt: who.hurt,
                blow: place.rotation.inverse() * who.blow,
                is_stunned: who.is_dazed(conditions),
                ..Now::calm(*place, frame as f32 / rate)
            };
            cat.pose(&now, &mut bones);
            if seen.is_empty() && (conditions.exposed <= 0.0 || index != Some(0)) {
                continue;
            }
            if !matches!(mood, Mood::Recover | Mood::Reel) || seen.len() as f32 > 4.0 * rate {
                break;
            }
            seen.push((mood, now.share, bones[CHEST].translation.y));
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
        }
        seen
    }

    /// No shock lifts it from its chest only to lay it down again. A blow that is too hard for it does lift it, and then it stays on its feet.
    #[test]
    fn whatever_strikes_it_on_its_chest_it_gets_up_once() {
        // Damage and stun: nothing, Guanto Voltaico, Balestra a Rampino, the last blow of the Lame Gemelle, Martello Sismico, a Terremoto.
        const BLOWS: [(f32, f32); 6] = [
            (0.0, 0.0),
            (7.2, 0.06),
            (17.5, 0.35),
            (15.0, 0.4),
            (26.0, 0.7),
            (34.0, 1.5),
        ];
        let (mut all, mut lay) = (Vec::new(), 0);
        for (part, after) in [0.25, 0.4, 0.6].into_iter().enumerate() {
            for (number, (damage, stun)) in BLOWS.into_iter().enumerate() {
                let rate = [30.0, 45.0, 60.0, 90.0, 120.0, 144.0][(part + number) % 6];
                let seen = struck_while_open(rate, (after, damage, stun));
                let (mut lies, mut is_up) = (false, false);
                for (mood, share, chest) in &seen {
                    lies |= *chest < 0.48;
                    let rises = lies && *chest > 0.56;
                    if rises && !is_up && *mood == Mood::Recover && *share < 0.80 {
                        all.push(format!("{rate}, {stun} s after {after}: gets up at {share:.2}"));
                    }
                    is_up |= rises;
                    if is_up && *chest < 0.48 {
                        all.push(format!("{rate}, {stun} s after {after}: lies down again at {share:.2}"));
                        break;
                    }
                }
                lay += i32::from(lies);
            }
        }
        assert_eq!(lay, 18, "it has to lie on its chest after every leap");
        assert!(all.is_empty(), "{}", all.join("\n"));
    }

    /// The time since its defeat goes on in steps of a sixtieth of a second, however many pictures a screen shows.
    #[test]
    fn its_fall_shakes_the_ground_once_on_every_screen() {
        let thuds = [30.0, 45.0, 58.0, 60.0, 90.0, 120.0, 144.0].map(|rate: f32| {
            let (mut cat, mut bones) = (Jaguar::default(), bind());
            let (mut down, mut steps, mut thuds) = (0.0, 0, 0);
            for frame in 1..=(1.5 * rate) as i32 {
                let seconds = frame as f32 / rate;
                while (steps + 1) as f32 / 60.0 <= seconds + 1e-5 {
                    (down, steps) = (down + 1.0 / 60.0, steps + 1);
                }
                let now = Now {
                    delta: 1.0 / rate,
                    mood: Mood::Reel,
                    down: Some(down),
                    ..Now::calm(Transform::IDENTITY, seconds)
                };
                thuds += i32::from(cat.pose(&now, &mut bones).thud.is_some());
            }
            (rate, thuds)
        });
        assert!(
            thuds.iter().all(|(_, thuds)| *thuds == 1),
            "pictures a second, thuds: {thuds:?}"
        );
    }

    #[test]
    fn the_paw_is_in_front_when_the_blow_lands() {
        let attack = &species(KIND).attacks[1];
        for side in [-0.6, 0.6] {
            let (mut cat, mut bones) = (Jaguar::default(), bind());
            let mut strike = |mood: Mood, share: f32| {
                let now = Now {
                    mood,
                    share,
                    attack: Some((1, attack)),
                    prey: Some(vec3(side, 0.0, -1.8)),
                    ..Now::calm(Transform::IDENTITY, share)
                };
                cat.pose(&now, &mut bones);
                [0, 1].map(|index| bones[ARMS[index] + 4].translation)
            };
            let steps = |seconds: f32| (seconds * 60.0) as i32;
            let mut paws = [Vec3::ZERO; 2];
            for frame in 0..=steps(attack.warning) {
                paws = strike(Mood::Windup(1), frame as f32 / steps(attack.warning) as f32);
            }
            let index = usize::from(side < 0.0);
            assert!(paws[index].y > 0.75, "the paw does not rise: {paws:.2?}");
            for frame in 0..=steps(0.35 * attack.lasts) {
                paws = strike(Mood::Strike(1), frame as f32 / steps(attack.lasts) as f32);
            }
            let paw = paws[index];
            assert!(paw.z < -1.05 && paw.x.abs() < 0.35, "the paw is at {paw:.2}");
        }
    }

    #[test]
    fn nothing_sinks_into_the_ground() {
        let shape = model().shape;
        let attacks = &species(KIND).attacks;
        for (mood, speed) in [
            (Mood::Guard, 0.0),
            (Mood::Return, 1.2),
            (Mood::Chase, 3.0),
            (Mood::Chase, 8.5),
            (Mood::Windup(0), 0.0),
            (Mood::Strike(1), 0.0),
            (Mood::Retreat, 0.0),
            (Mood::Reel, 0.0),
        ] {
            let (mut cat, mut bones) = (Jaguar::default(), bind());
            let mut place = Transform::IDENTITY;
            let attack = match mood {
                Mood::Windup(index) | Mood::Strike(index) => Some((index, &attacks[usize::from(index)])),
                _ => None,
            };
            for frame in 0..90 {
                place.translation.z -= speed / 60.0;
                let now = Now {
                    velocity: Vec3::NEG_Z * speed,
                    mood,
                    share: frame as f32 / 90.0,
                    attack,
                    ..Now::calm(place, frame as f32 / 60.0)
                };
                cat.pose(&now, &mut bones);
                if frame % 9 == 8 {
                    let least = lowest(&shape, &bones, &std::array::from_fn::<_, BONES, _>(|bone| bone));
                    assert!(least > -0.035, "{mood:?} at {speed} m/s, frame {frame}: {least} m");
                }
            }
        }
    }
}
