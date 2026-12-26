//! Sentinella Trivella: an old drilling machine on two legs. Rust and moss have grown on it, and it runs into trees.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use ts_ai::{Form, Mood};
use ts_collision::Nearby;
use ts_core::Rng;
use ts_enemies::maths::{self, about_x, about_y, about_z};
use ts_enemies::noise::{self, layers, step};
use ts_enemies::rig::{Foot, Model, Motion, Now, Signs, bend, bone, ease};
use ts_enemies::shape::{Hold, Look, Point, Ring, Shape};

const HIPS: usize = 0;
const HULL: usize = 1;
const LAMP: usize = 2;
/// The right arm: upper arm, motor and drill.
const BORER: [usize; 3] = [3, 4, 5];
/// The left arm: upper arm, forearm, upper and lower jaw.
const GRAB: [usize; 4] = [6, 7, 8, 9];
/// Thigh, shin and foot of the right and of the left leg.
const LEGS: [usize; 2] = [10, 13];
const BONES: usize = 16;

const PELVIS: Vec3 = vec3(0.0, 0.98, 0.05);
/// Here the hull turns on the hips.
const WAIST: Vec3 = vec3(0.0, 1.10, 0.05);
const SOCKET: Vec3 = vec3(0.0, 1.98, -0.24);
/// Both upper arms, from the right elbow to the root of the drill, the drill itself, and the left forearm.
const UPPER: f32 = 0.42;
const MOTOR: f32 = 0.50;
const BIT: f32 = 0.86;
const FORE: f32 = 0.44;
/// From the right elbow to the tip.
const LANCE: f32 = MOTOR + BIT;
const THIGH: f32 = 0.56;
const SHIN: f32 = 0.56;
const ANKLE: f32 = 0.11;

fn sign(index: usize) -> f32 {
    if index == 0 { 1.0 } else { -1.0 }
}

fn shoulder(sign: f32) -> Vec3 {
    vec3(0.44 * sign, 1.70, 0.02)
}

fn hip(sign: f32) -> Vec3 {
    vec3(0.24 * sign, 0.98, 0.05)
}

fn stance(sign: f32) -> Vec3 {
    vec3(0.30 * sign, 0.0, 0.04)
}

/// A bone whose hinges lie along `side`: its own X stays there, however the limb is bent.
fn limb(from: Vec3, to: Vec3, side: Vec3) -> Transform {
    bone(from, to, side.cross(to - from))
}

/// Bones of the right arm, from the directions of the upper arm and of the drill, both 1 m long.
fn put_borer(bones: &mut [Transform], shoulder: Vec3, [arm, aim]: [Vec3; 2], side: Vec3, turned: Quat) {
    let elbow = shoulder + arm * UPPER;
    bones[BORER[0]] = limb(shoulder, elbow, side);
    bones[BORER[1]] = limb(elbow, elbow + aim, side);
    bones[BORER[2]] = bones[BORER[1]] * Transform::from_xyz(0.0, MOTOR, 0.0).with_rotation(turned);
}

/// Bones of the left arm from the shoulder to the hinge of the jaws.
fn put_grab(bones: &mut [Transform], shoulder: Vec3, hand: Vec3, side: Vec3, open: f32) {
    let (elbow, wrist) = bend(shoulder, hand, UPPER, FORE, vec3(-0.45, -0.5, 0.75));
    bones[GRAB[0]] = limb(shoulder, elbow, side);
    bones[GRAB[1]] = limb(elbow, wrist, side);
    for index in 0..2 {
        let s = sign(index);
        let hinge = Transform::from_xyz(0.0, FORE, 0.045 * s).with_rotation(about_x(open * s));
        bones[GRAB[2 + index]] = bones[GRAB[1]] * hinge;
    }
}

/// Bones of a leg from the hip to the sole. Its knee points backwards, as that of a bird seems to. `turn` is that of the foot, whose sole
/// looks down without it.
fn put_leg(bones: &mut [Transform], index: usize, hip: Vec3, sole: Vec3, turn: Quat) {
    let pole = vec3(0.10 * sign(index), 0.0, 1.0);
    let (knee, ankle) = bend(hip, sole + turn * (Vec3::Y * ANKLE), THIGH, SHIN, pole);
    let first = LEGS[index];
    bones[first] = limb(hip, knee, Vec3::X);
    bones[first + 1] = limb(knee, ankle, Vec3::X);
    bones[first + 2] = Transform::from_translation(ankle).with_rotation(turn);
}

fn bind() -> Vec<Transform> {
    let mut bones = vec![Transform::IDENTITY; BONES];
    for (index, at) in [(HIPS, PELVIS), (HULL, WAIST), (LAMP, SOCKET)] {
        bones[index] = Transform::from_translation(at);
    }
    let ways = [REST.arm, REST.aim].map(Vec3::normalize);
    put_borer(&mut bones, shoulder(1.0), ways, Vec3::X, Quat::IDENTITY);
    put_grab(&mut bones, shoulder(-1.0), REST.claw, Vec3::X, 0.0);
    for index in 0..2 {
        let s = sign(index);
        put_leg(&mut bones, index, hip(s), stance(s), Quat::IDENTITY);
    }
    bones
}

fn steel() -> Look {
    Look::new([124, 124, 118], 0.42, 0.8)
}

fn iron() -> Look {
    Look::new([54, 52, 49], 0.66, 0.5)
}

fn yellow() -> Look {
    Look::new([192, 134, 30], 0.66, 0.05)
}

fn black() -> Look {
    Look::new([25, 24, 23], 0.62, 0.05)
}

/// Something in the colour of `other`, with the gloss and the metal of `look`.
///
/// Those two and the glow lie side by side in one small texture (`skin::finish`). Where they change within some pixels, one of its smaller
/// versions is read, in which they are blended: thin rusty metal far away would shine like the lamp. So they stay the same all over a part.
fn tinted(look: Look, other: Look) -> Look {
    Look {
        tint: other.tint,
        ..look
    }
}

/// Rust where the noise says so, grime below, and dried mud near the ground.
fn worn(look: Look, amount: f32) -> impl Fn(Vec3) -> Look {
    move |at| {
        let rust = Look::new([116, 56, 25], 0.92, 0.15);
        let mud = Look::new([72, 54, 36], 0.95, 0.0);
        let share = step(0.22 - amount, 0.5 - amount, layers(at * 6.0 + Vec3::splat(8.0), 3));
        let grime = 0.72 + 0.38 * layers(at * 3.0, 2);
        let low = 1.0 - step(0.04, 0.34, at.y + 0.10 * layers(at * 9.0, 2));
        tinted(look, look.mix(rust, share).shaded(grime).mix(mud, 0.8 * low))
    }
}

/// Yellow paint. Moss has settled on top of it and grows down the sides.
fn painted(at: Vec3) -> Look {
    let moss = Look::new([66, 80, 30], 0.95, 0.0);
    let share = step(1.62, 1.92, at.y + 0.16 * layers(at * 4.0, 3));
    let paint = worn(yellow(), 0.17)(at);
    let grown = moss.shaded(0.8 + 0.4 * layers(at * 11.0, 2));
    // The paint is as dull as the moss, or the haze that mirrors in it would whiten both.
    tinted(moss, paint.mix(grown, 0.9 * share))
}

/// A place on a bone, turned.
fn on(bone: &Transform, at: Vec3, turn: Quat) -> Transform {
    *bone * Transform::from_translation(at).with_rotation(turn)
}

/// From the axis of a lathe to X.
fn cross() -> Quat {
    about_z(-FRAC_PI_2)
}

/// A round joint across a limb, with this radius and this half of its width.
fn joint(
    shape: &mut Shape,
    place: Transform,
    radius: f32,
    half: f32,
    sides: u32,
    hold: Hold,
    look: impl Fn(Vec3) -> Look,
) {
    let outline = [
        (-half, 0.0),
        (-half, 0.72 * radius),
        (-0.72 * half, radius),
        (0.72 * half, radius),
        (half, 0.72 * radius),
        (half, 0.0),
    ];
    let place = place * Transform::from_rotation(cross());
    shape.lathe(place, &outline.map(Vec2::from), sides, hold, look);
}

/// A piston: a thick cylinder with a bright rod in it.
fn piston(shape: &mut Shape, bone: &Transform, [from, to]: [Vec3; 2], radius: f32, hold: Hold) {
    let rings = [(0.0, 1.0), (0.58, 1.0), (0.6, 0.55), (1.0, 0.55)].map(|(share, wide)| Ring {
        at: *bone * from.lerp(to, share),
        radius: radius * wide,
        hold,
    });
    shape.tube(&rings, 7, |at, _, share| {
        if share > 0.5 {
            steel()
        } else {
            tinted(steel(), worn(iron(), 0.12)(at))
        }
    });
}

/// A flat patch of paint in the plane of `place`, which looks along its −Z.
fn patch(shape: &mut Shape, place: Transform, corners: [Vec2; 4], hold: Hold, look: impl Fn(Vec3) -> Look) {
    let ids = corners.map(|corner| {
        let at = place * corner.extend(0.0);
        shape.point(Point {
            at,
            normal: place.rotation * Vec3::NEG_Z,
            look: look(at),
            hold,
        })
    });
    shape.quad(ids);
}

/// Slanted warning stripes on a side that is this wide and high.
fn stripes(shape: &mut Shape, place: Transform, half: Vec2, count: usize, hold: Hold) {
    let wide = 2.0 * half.x / (count as f32 + 0.5);
    for i in 0..count {
        let from = -half.x + wide * i as f32;
        let corners = [
            vec2(from, -half.y),
            vec2(from + 0.5 * wide, -half.y),
            vec2(from + wide, half.y),
            vec2(from + 0.5 * wide, half.y),
        ];
        patch(shape, place, corners, hold, worn(black(), 0.05));
    }
}

pub fn model() -> Model {
    let mut shape = Shape::default();
    let bind = bind();
    hips(&mut shape);
    hull(&mut shape);
    lamp(&mut shape);
    borer(&mut shape, &bind);
    bit(&mut shape, bind[BORER[2]]);
    grab(&mut shape, &bind);
    for index in 0..2 {
        leg(&mut shape, &bind, index);
    }
    greens(&mut shape);
    Model {
        shape,
        grain: 1.6,
        bind,
        missile: None,
        splash: None,
    }
}

fn hips(shape: &mut Shape) {
    let hold = Hold::by(HIPS);
    let at = Transform::from_translation;
    shape.slab(
        at(PELVIS + vec3(0.0, -0.01, 0.0)),
        vec3(0.15, 0.085, 0.14),
        0.03,
        vec2(0.8, 0.8),
        hold,
        worn(iron(), 0.14),
    );
    joint(shape, at(PELVIS), 0.075, 0.20, 12, hold, worn(steel(), 0.1));
    // The ring on which the hull turns.
    let ring = [(0.05, 0.15), (0.06, 0.225), (0.085, 0.225), (0.09, 0.19), (0.13, 0.19)];
    shape.lathe(at(PELVIS), &ring.map(Vec2::from), 16, hold, worn(iron(), 0.1));
}

/// The crate: a body of plates with a grille like a mouth, an engine on its back, and an exhaust.
fn hull(shape: &mut Shape) {
    let hold = Hold::by(HULL);
    let at = Transform::from_translation;
    let one = Vec2::ONE;
    shape.slab(
        at(vec3(0.0, 1.50, 0.06)),
        vec3(0.33, 0.34, 0.32),
        0.06,
        vec2(0.88, 0.92),
        hold,
        painted,
    );
    shape.slab(
        at(vec3(0.0, 1.86, 0.13)),
        vec3(0.25, 0.06, 0.24),
        0.035,
        vec2(0.85, 0.7),
        hold,
        painted,
    );
    shape.slab(
        at(vec3(0.0, 1.16, 0.05)),
        vec3(0.27, 0.05, 0.27),
        0.02,
        one,
        hold,
        worn(iron(), 0.14),
    );
    // The mouth: bars in front of a dark hole.
    let mouth = vec3(0.0, 1.45, -0.262);
    shape.slab(
        at(mouth),
        vec3(0.235, 0.155, 0.03),
        0.018,
        vec2(0.95, 0.92),
        hold,
        worn(iron(), 0.1),
    );
    patch(
        shape,
        at(mouth + vec3(0.0, 0.0, -0.032)),
        [(-0.2, -0.12), (0.2, -0.12), (0.2, 0.12), (-0.2, 0.12)].map(Vec2::from),
        hold,
        |_| Look::new([10, 9, 9], 0.9, 0.0),
    );
    for i in 0..5 {
        let x = -0.15 + 0.075 * i as f32;
        let bar = at(mouth + vec3(x, 0.0, -0.045)).with_rotation(about_z(0.35 * x));
        shape.slab(bar, vec3(0.013, 0.135, 0.014), 0.005, one, hold, worn(steel(), 0.12));
    }
    // A bumper with warning stripes under it.
    let bumper = vec3(0.0, 1.225, -0.285);
    shape.slab(
        at(bumper),
        vec3(0.31, 0.055, 0.045),
        0.016,
        one,
        hold,
        worn(yellow(), 0.14),
    );
    stripes(shape, at(bumper - Vec3::Z * 0.0465), vec2(0.29, 0.038), 5, hold);
    // Shoulders, and a guard above the one with the drill.
    for s in [1.0, -1.0] {
        let place = at(vec3(0.345 * s, 1.70, 0.02));
        joint(shape, place, 0.135, 0.055, 14, hold, worn(iron(), 0.12));
    }
    let guard = at(vec3(0.440, 1.848, 0.02)).with_rotation(about_z(-0.42));
    shape.slab(guard, vec3(0.145, 0.024, 0.19), 0.01, vec2(0.85, 1.0), hold, painted);
    shape.slab(
        at(vec3(0.325, 1.83, 0.02)),
        vec3(0.045, 0.045, 0.12),
        0.012,
        one,
        hold,
        worn(iron(), 0.12),
    );
    let edge = guard * at(vec3(0.147, 0.0, 0.0)).with_rotation(about_y(-FRAC_PI_2));
    stripes(shape, edge, vec2(0.15, 0.014), 4, hold);
    // A hatch on the left side.
    shape.slab(
        at(vec3(-0.335, 1.42, 0.12)),
        vec3(0.022, 0.16, 0.15),
        0.01,
        vec2(1.0, 0.95),
        hold,
        worn(yellow(), 0.26),
    );
    for y in [1.33, 1.51] {
        shape.slab(
            at(vec3(-0.362, y, 0.02)),
            vec3(0.012, 0.018, 0.035),
            0.005,
            one,
            hold,
            worn(steel(), 0.1),
        );
    }
    // The engine with its ribs.
    shape.slab(
        at(vec3(0.0, 1.47, 0.43)),
        vec3(0.23, 0.22, 0.09),
        0.03,
        one,
        hold,
        worn(iron(), 0.16),
    );
    for i in 0..5 {
        let rib = at(vec3(0.0, 1.31 + 0.08 * i as f32, 0.525));
        shape.slab(rib, vec3(0.205, 0.012, 0.022), 0.005, one, hold, worn(steel(), 0.18));
    }
    // Two chimneys, black inside. The rain has not been kept out for a long time.
    for (x, z, high) in [(0.17, 0.33, 0.42), (0.05, 0.40, 0.27)] {
        let foot = vec3(x, 1.86, z);
        let pipe = at(foot).with_rotation(about_x(0.10));
        let outline = [
            (-0.03, 0.055),
            (0.05, 0.057),
            (0.06, 0.040),
            (high - 0.11, 0.040),
            (high - 0.10, 0.055),
            (high - 0.01, 0.055),
            (high, 0.047),
            (high, 0.036),
            (high - 0.14, 0.034),
        ];
        shape.lathe(pipe, &outline.map(Vec2::from), 11, hold, |p| {
            let up = (p - foot).length() / high;
            worn(iron(), 0.34)(p).shaded(1.0 - 0.55 * step(0.8, 1.0, up))
        });
    }
    // Bolts along the seams.
    for s in [1.0, -1.0] {
        for i in 0..4 {
            let y = 1.29 + 0.145 * i as f32;
            shape.ball(vec3(0.262 * s, y, -0.262), 0.016, 6, hold, worn(steel(), 0.1));
        }
        for i in 0..3 {
            let z = -0.10 + 0.17 * i as f32;
            let wide = 0.33 * 0.88_f32.lerp(1.0, (z + 0.26) / 0.64);
            shape.ball(vec3((wide - 0.005) * s, 1.76, z), 0.016, 6, hold, worn(steel(), 0.1));
        }
    }
}

/// The one red lamp, in a cage and under a brow that makes it look angry.
fn lamp(shape: &mut Shape) {
    let hold = Hold::by(LAMP);
    let at = Transform::from_translation;
    let ahead = at(SOCKET).with_rotation(about_x(-FRAC_PI_2));
    let housing = [
        (-0.15, 0.0),
        (-0.15, 0.085),
        (-0.09, 0.128),
        (0.05, 0.140),
        (0.055, 0.152),
        (0.105, 0.152),
        (0.11, 0.128),
        (0.05, 0.108),
        (0.02, 0.09),
    ];
    shape.lathe(ahead, &housing.map(Vec2::from), 18, hold, worn(iron(), 0.1));
    shape.ball(SOCKET + vec3(0.0, 0.0, -0.035), 0.108, 16, hold, |out| {
        let ahead = -out.z;
        // A bright middle in a dim ring. Dark glass, so that one sees when the light in it goes out.
        if ahead > 0.91 {
            Look::glowing([150, 52, 40], 1.0)
        } else if ahead > 0.55 {
            Look::glowing([96, 16, 10], 0.4)
        } else {
            Look::new([16, 8, 8], 0.08, 0.0)
        }
    });
    // The cage.
    for x in [-0.052, 0.052] {
        let rings = [(0.128, -0.100), (0.055, -0.158), (-0.055, -0.158), (-0.128, -0.100)].map(|(y, z)| Ring {
            at: SOCKET + vec3(x, y, z),
            radius: 0.0085,
            hold,
        });
        shape.tube(&rings, 5, |p, _, _| worn(steel(), 0.1)(p));
    }
    for s in [1.0, -1.0] {
        let brow = at(SOCKET + vec3(0.080 * s, 0.136, -0.060)).with_rotation(about_z(0.26 * s) * about_x(-0.10));
        shape.slab(brow, vec3(0.098, 0.020, 0.120), 0.008, vec2(0.85, 0.7), hold, painted);
        // Ears that hold the housing.
        let ear = at(SOCKET + vec3(0.148 * s, -0.045, 0.03));
        shape.slab(
            ear,
            vec3(0.013, 0.085, 0.045),
            0.006,
            Vec2::ONE,
            Hold::by(HULL),
            worn(iron(), 0.12),
        );
    }
}

/// The right arm without its drill.
fn borer(shape: &mut Shape, bind: &[Transform]) {
    let along = about_x(FRAC_PI_2);
    let (upper, motor) = (BORER[0], BORER[1]);
    let hold = Hold::by(upper);
    let place = |at: Vec3, turn: Quat| on(&bind[upper], at, turn);
    joint(
        shape,
        place(Vec3::ZERO, Quat::IDENTITY),
        0.10,
        0.075,
        12,
        hold,
        worn(steel(), 0.12),
    );
    for x in [0.055, -0.055] {
        shape.slab(
            place(vec3(x, 0.5 * UPPER, 0.0), along),
            vec3(0.017, 0.062, 0.5 * UPPER),
            0.008,
            vec2(1.0, 0.8),
            hold,
            worn(yellow(), 0.2),
        );
    }
    piston(
        shape,
        &bind[upper],
        [vec3(0.0, 0.07, -0.07), vec3(0.0, 0.39, -0.055)],
        0.028,
        hold,
    );
    // The motor.
    let hold = Hold::by(motor);
    let place = |at: Vec3, turn: Quat| on(&bind[motor], at, turn);
    joint(
        shape,
        place(Vec3::ZERO, Quat::IDENTITY),
        0.078,
        0.095,
        12,
        hold,
        worn(iron(), 0.12),
    );
    let outline = [
        (-0.03, 0.0),
        (-0.03, 0.055),
        (0.05, 0.075),
        (0.08, 0.118),
        (0.10, 0.126),
        (0.30, 0.126),
        (0.31, 0.146),
        (0.37, 0.146),
        (0.39, 0.118),
        (0.46, 0.100),
        (0.49, 0.100),
        (0.49, 0.0),
    ];
    let elbow = bind[motor].translation;
    let way = bind[motor].rotation * Vec3::Y;
    shape.lathe(bind[motor], &outline.map(Vec2::from), 16, hold, |p| {
        let far = (p - elbow).dot(way);
        // A yellow ring in front, black paint behind it.
        let look = if far > 0.303 && far < 0.38 { yellow() } else { iron() };
        worn(tinted(yellow(), look), 0.15)(p)
    });
    // Ribs that cool it, and the box with the wires.
    for i in 0..4 {
        let turn = about_y(FRAC_PI_2 * (0.5 + i as f32));
        let rib = place(turn * vec3(0.0, 0.20, 0.135), turn);
        shape.slab(
            rib,
            vec3(0.012, 0.085, 0.022),
            0.005,
            Vec2::ONE,
            hold,
            worn(steel(), 0.16),
        );
    }
    shape.slab(
        place(vec3(0.0, 0.20, 0.150), Quat::IDENTITY),
        vec3(0.048, 0.080, 0.038),
        0.012,
        Vec2::ONE,
        hold,
        worn(yellow(), 0.15),
    );
    // A hose around the elbow.
    let (from, to) = (
        bind[upper] * vec3(0.0, 0.10, -0.09),
        bind[motor] * vec3(0.0, 0.09, 0.13),
    );
    let bow = [from, from + vec3(0.09, -0.12, 0.16), to + vec3(0.10, 0.05, 0.18), to];
    hose(shape, bow, [upper, motor]);
}

/// A black hose along a bent line, held by a bone at each end.
fn hose(shape: &mut Shape, [a, b, c, d]: [Vec3; 4], [one, other]: [usize; 2]) {
    let rings: Vec<Ring> = (0..8)
        .map(|i| {
            let share = i as f32 / 7.0;
            let (ab, bc, cd) = (a.lerp(b, share), b.lerp(c, share), c.lerp(d, share));
            Ring {
                at: ab.lerp(bc, share).lerp(bc.lerp(cd, share), share),
                radius: 0.017,
                hold: Hold::between(one, other, step(0.15, 0.85, share)),
            }
        })
        .collect();
    shape.tube(&rings, 6, |_, _, _| Look::new([20, 19, 18], 0.7, 0.0));
}

/// The drill: a cone with two sharp blades that wind around it up to the tip.
fn bit(shape: &mut Shape, place: Transform) {
    const PARTS: usize = 32;
    const TURNS: f32 = 2.6;
    let hold = Hold::by(BORER[2]);
    let collar = [
        (0.0, 0.0),
        (0.0, 0.135),
        (0.015, 0.160),
        (0.065, 0.160),
        (0.08, 0.140),
        (0.08, 0.12),
    ];
    let red = Look::new([142, 36, 24], 0.5, 0.2);
    shape.lathe(place, &collar.map(Vec2::from), 16, hold, worn(red, 0.12));
    let thick = |share: f32| 0.132 * (1.0 - share) + 0.006;
    let core = [0.0, 0.35, 0.7, 1.0].map(|share| vec2(0.08 + (BIT - 0.08) * share, thick(share)));
    shape.lathe(place, &core, 12, hold, |p| worn(iron(), 0.2)(p).shaded(0.8));
    let mut rng = Rng::new(3, "bit");
    for blade in 0..2 {
        let mut before: Option<[u32; 4]> = None;
        for i in 0..=PARTS {
            let share = i as f32 / PARTS as f32;
            let turn = TAU * (TURNS * share + 0.5 * blade as f32);
            let out = vec3(maths::cos(turn), 0.0, maths::sin(turn));
            let high = 0.10 + (BIT - 0.10) * share;
            let near = 0.9 * thick(share);
            let far = near + 0.074 * (1.0 - share) + 0.004 * share;
            // Half of its width where it grows out of the core.
            let wide = 0.046 * (1.0 - 0.72 * share);
            let edge = Look::new([206, 204, 196], 0.24, 0.95).shaded(rng.range(0.8, 1.1));
            let groove = worn(steel(), 0.18)(place * (out * near + Vec3::Y * high)).shaded(0.55);
            let groove = tinted(edge, groove);
            let mut put = |far: f32, high: f32, slope: Vec2, look: Look| {
                shape.point(Point {
                    at: place * (out * far + Vec3::Y * high),
                    normal: place.rotation * (out * slope.x + Vec3::Y * slope.y).normalize(),
                    look,
                    hold,
                })
            };
            let deep = far - near;
            let row = [
                put(near, high - wide, vec2(wide, -deep), groove),
                put(far, high, vec2(wide, -deep), edge),
                put(far, high, vec2(wide, deep), edge),
                put(near, (high + wide).min(BIT), vec2(wide, deep), groove),
            ];
            if let Some(last) = before {
                shape.quad([last[0], last[1], row[1], row[0]]);
                shape.quad([last[2], last[3], row[3], row[2]]);
            }
            before = Some(row);
        }
    }
}

/// The left arm with its claw.
fn grab(shape: &mut Shape, bind: &[Transform]) {
    let along = about_x(FRAC_PI_2);
    let (upper, fore) = (GRAB[0], GRAB[1]);
    let hold = Hold::by(upper);
    let place = |at: Vec3, turn: Quat| on(&bind[upper], at, turn);
    joint(
        shape,
        place(Vec3::ZERO, Quat::IDENTITY),
        0.085,
        0.06,
        10,
        hold,
        worn(steel(), 0.12),
    );
    shape.slab(
        place(vec3(0.0, 0.5 * UPPER, 0.0), along),
        vec3(0.042, 0.058, 0.5 * UPPER),
        0.014,
        vec2(0.85, 0.75),
        hold,
        worn(yellow(), 0.2),
    );
    let hold = Hold::by(fore);
    let place = |at: Vec3, turn: Quat| on(&bind[fore], at, turn);
    joint(
        shape,
        place(Vec3::ZERO, Quat::IDENTITY),
        0.062,
        0.062,
        10,
        hold,
        worn(iron(), 0.12),
    );
    shape.slab(
        place(vec3(0.0, 0.48 * FORE, 0.0), along),
        vec3(0.034, 0.046, 0.46 * FORE),
        0.012,
        vec2(0.9, 0.85),
        hold,
        worn(iron(), 0.16),
    );
    piston(
        shape,
        &bind[fore],
        [vec3(0.0, 0.03, 0.065), vec3(0.0, 0.40, 0.055)],
        0.021,
        hold,
    );
    let wrist = [(-0.07, 0.0), (-0.07, 0.055), (-0.04, 0.078), (0.01, 0.078), (0.01, 0.0)];
    shape.lathe(
        place(vec3(0.0, FORE, 0.0), Quat::IDENTITY),
        &wrist.map(Vec2::from),
        12,
        hold,
        worn(yellow(), 0.2),
    );
    // One finger above and two below.
    for (index, x) in [(0, 0.0), (1, 0.048), (1, -0.048)] {
        let (s, bone) = (sign(index), GRAB[2 + index]);
        let hold = Hold::by(bone);
        let path = [(0.0, 0.0), (0.09, 0.075), (0.21, 0.080), (0.31, -0.005)].map(|(y, z)| vec3(x, y, z * s));
        let mut rings = [Ring {
            at: Vec3::ZERO,
            radius: 0.0,
            hold,
        }; 4];
        for (ring, (at, radius)) in rings.iter_mut().zip(path.iter().zip([0.034, 0.031, 0.024, 0.005])) {
            (ring.at, ring.radius) = (bind[bone] * *at, radius);
        }
        shape.tube(&rings, 6, |p, _, share| {
            worn(steel(), 0.14)(p).shaded(0.75 + 0.35 * share)
        });
        let root = bind[bone] * path[2];
        let tip = bind[bone] * (path[2] + vec3(0.0, 0.015, -0.055 * s));
        shape.horn(root, tip, 0.014, Vec3::ZERO, 4, steel(), hold);
    }
}

/// One leg. Every part lies in the space of its bone, so another machine can wear it too.
fn leg(shape: &mut Shape, bind: &[Transform], index: usize) {
    let along = about_x(FRAC_PI_2);
    let [thigh, shin, foot] = [0, 1, 2].map(|part| LEGS[index] + part);
    let s = sign(index);
    let hold = Hold::by(thigh);
    let place = |at: Vec3, turn: Quat| on(&bind[thigh], at, turn);
    joint(
        shape,
        place(Vec3::ZERO, Quat::IDENTITY),
        0.115,
        0.075,
        12,
        hold,
        worn(iron(), 0.12),
    );
    shape.slab(
        place(vec3(0.0, 0.5 * THIGH, 0.0), along),
        vec3(0.062, 0.092, 0.5 * THIGH),
        0.02,
        vec2(0.8, 0.62),
        hold,
        worn(yellow(), 0.2),
    );
    piston(
        shape,
        &bind[thigh],
        [vec3(0.03 * s, 0.07, 0.105), vec3(0.03 * s, 0.50, 0.070)],
        0.030,
        hold,
    );
    let hold = Hold::by(shin);
    let place = |at: Vec3, turn: Quat| on(&bind[shin], at, turn);
    joint(
        shape,
        place(Vec3::ZERO, Quat::IDENTITY),
        0.085,
        0.082,
        12,
        hold,
        worn(steel(), 0.14),
    );
    shape.slab(
        place(vec3(0.0, 0.5 * SHIN, 0.0), along),
        vec3(0.046, 0.068, 0.49 * SHIN),
        0.016,
        vec2(0.85, 0.7),
        hold,
        worn(iron(), 0.2),
    );
    piston(
        shape,
        &bind[shin],
        [vec3(0.0, 0.10, -0.085), vec3(0.0, 0.52, -0.050)],
        0.026,
        hold,
    );
    let hold = Hold::by(foot);
    let place = |at: Vec3, turn: Quat| on(&bind[foot], at, turn);
    joint(
        shape,
        place(Vec3::ZERO, Quat::IDENTITY),
        0.056,
        0.070,
        10,
        hold,
        worn(iron(), 0.16),
    );
    // Two broad toes in front, a spur behind.
    shape.slab(
        place(vec3(0.0, -0.045, 0.0), Quat::IDENTITY),
        vec3(0.082, 0.045, 0.085),
        0.02,
        vec2(0.95, 0.8),
        hold,
        worn(iron(), 0.16),
    );
    for (turn, far, wide) in [(0.30, 0.17, 0.050), (-0.30, 0.17, 0.050), (PI, 0.13, 0.042)] {
        let way = about_y(turn);
        shape.slab(
            place(way * vec3(0.0, -0.076, -far), way),
            vec3(wide, 0.034, 0.115),
            0.014,
            vec2(0.85, 0.55),
            hold,
            worn(yellow(), 0.3),
        );
        let [root, tip] = [0.10, 0.165].map(|more| bind[foot] * (way * vec3(0.0, -0.088, -far - more)));
        shape.horn(root, tip, 0.024, Vec3::ZERO, 4, steel(), hold);
    }
}

/// What has grown on it: moss that hangs over the edges, a fern, and vines that got caught.
fn greens(shape: &mut Shape) {
    let hold = Hold::by(HULL);
    let mut rng = Rng::new(26, "drill");
    let moss = Look::new([74, 92, 34], 0.95, 0.0);
    // Along the upper edges: a place, the way along the edge, and outwards.
    let edges = [
        (vec3(-0.32, 1.80, 0.36), vec3(0.0, 0.0, -0.62), Vec3::NEG_X, 9),
        (vec3(0.32, 1.80, 0.36), vec3(0.0, 0.0, -0.30), Vec3::X, 5),
        (vec3(-0.30, 1.81, 0.38), vec3(0.60, 0.0, 0.0), Vec3::Z, 8),
        (vec3(-0.27, 1.79, -0.26), vec3(0.12, 0.0, 0.0), Vec3::NEG_Z, 3),
        (vec3(0.572, 1.79, 0.18), vec3(0.0, 0.0, -0.30), Vec3::X, 5),
    ];
    for (from, way, out, count) in edges {
        for i in 0..count {
            let at = from + way * ((i as f32 + rng.range(0.1, 0.9)) / count as f32);
            tuft(shape, &mut rng, at, way.normalize(), out, moss, hold);
        }
    }
    fern(shape, &mut rng, vec3(-0.15, 1.90, 0.20), hold);
    for (from, parts) in [
        (vec3(-0.30, 1.78, -0.16), 7),
        (vec3(0.26, 1.33, 0.40), 6),
        (vec3(-0.12, 1.13, 0.33), 5),
    ] {
        let mut at = from;
        let rings: Vec<Ring> = (0..parts)
            .map(|i| {
                at += vec3(rng.range(-0.022, 0.016), -0.06, rng.range(-0.015, 0.03));
                Ring {
                    at,
                    radius: 0.010 - 0.001 * i as f32,
                    hold,
                }
            })
            .collect();
        shape.tube(&rings, 5, |_, _, _| Look::new([72, 88, 34], 0.85, 0.0));
        for ring in rings.iter().skip(1) {
            leaf(shape, &mut rng, ring.at, hold);
        }
    }
}

/// Some strands of moss over an edge: narrow, pointed, hanging down.
fn tuft(shape: &mut Shape, rng: &mut Rng, at: Vec3, along: Vec3, out: Vec3, look: Look, hold: Hold) {
    let normal = (out + 0.4 * Vec3::Y).normalize();
    let long = rng.range(0.5, 1.15);
    for _ in 0..4 {
        let from = at + along * rng.range(-0.05, 0.05) + out * rng.range(0.004, 0.012);
        let half = along * rng.range(0.007, 0.017);
        let lean = along * rng.range(-0.02, 0.02);
        let tip = from + out * rng.range(0.006, 0.02) + lean - Vec3::Y * (long * rng.range(0.05, 0.24));
        let shade = rng.range(0.35, 1.0);
        let ids = [(from - half, 0.8), (from + half, 0.8), (tip, 1.2)].map(|(at, light)| {
            shape.point(Point {
                at,
                normal,
                look: look.shaded(light * shade),
                hold,
            })
        });
        shape.triangle(ids);
    }
}

/// Leaves on both sides of stems that bend outwards. It is seen from above and from below.
fn fern(shape: &mut Shape, rng: &mut Rng, root: Vec3, hold: Hold) {
    const FRONDS: usize = 7;
    const PAIRS: usize = 5;
    for i in 0..FRONDS {
        let out = about_y(TAU * (i as f32 + rng.range(-0.25, 0.25)) / FRONDS as f32) * Vec3::X;
        let across = out.cross(Vec3::Y);
        let (long, high) = (rng.range(0.22, 0.30), rng.range(0.27, 0.37));
        let stem = |share: f32| root + out * (long * share) + Vec3::Y * (high * share * (1.9 - 1.15 * share));
        // Bright and dull, or the haze that mirrors in it turns it grey.
        let green = Look::new([108, 164, 44], 1.0, 0.0).shaded(rng.range(0.75, 1.1));
        for normal in [Vec3::Y, Vec3::NEG_Y] {
            let mut before: Option<[u32; 2]> = None;
            for part in 0..4 {
                let share = part as f32 / 3.0;
                let look = green.shaded(0.65);
                let row = [0.008, -0.008].map(|aside| {
                    let at = stem(share) + across * (aside * (1.2 - share));
                    shape.point(Point { at, normal, look, hold })
                });
                if let Some(last) = before {
                    shape.quad([last[0], last[1], row[1], row[0]]);
                }
                before = Some(row);
            }
        }
        for pair in 0..PAIRS {
            let share = (pair as f32 + 0.7) / PAIRS as f32;
            let (from, to) = (stem(share - 0.10), stem(share + 0.12));
            let wide = 0.105 * (1.15 - share);
            for s in [1.0, -1.0] {
                let tip = stem(share + 0.05) + across * (wide * s) - Vec3::Y * 0.018;
                let up = (Vec3::Y + across * (0.35 * s)).normalize();
                for normal in [up, -up] {
                    let look = green.shaded(if normal.y > 0.0 { 1.0 } else { 0.6 });
                    let ids = [from, to, tip].map(|at| {
                        shape.point(Point {
                            at,
                            normal,
                            look: look.shaded(0.7 + 0.45 * share),
                            hold,
                        })
                    });
                    shape.triangle(ids);
                }
            }
        }
    }
}

fn leaf(shape: &mut Shape, rng: &mut Rng, at: Vec3, hold: Hold) {
    let out = rng.heading();
    let across = out.cross(Vec3::Y) * 0.024;
    let normal = (Vec3::Y + out * 0.4).normalize();
    let look = Look::new([92, 138, 42], 1.0, 0.0).shaded(rng.range(0.6, 1.1));
    let corners = [
        at,
        at + out * 0.038 + across,
        at + out * 0.092 - Vec3::Y * 0.03,
        at + out * 0.038 - across,
    ];
    let ids = corners.map(|at| shape.point(Point { at, normal, look, hold }));
    shape.triangle([ids[0], ids[1], ids[2]]);
    shape.triangle([ids[0], ids[2], ids[3]]);
}

/// The machine at a moment of a movement, in the space of the body.
#[derive(Clone, Copy, Debug)]
struct Key {
    /// Directions of the right upper arm and of the drill.
    arm: Vec3,
    aim: Vec3,
    /// Where the hinge of the claw is, and how far its jaws are open.
    claw: Vec3,
    open: f32,
    /// The hull: bent forward, turned to the left, tilted to the left, lowered, and moved ahead.
    lean: f32,
    twist: f32,
    tilt: f32,
    low: f32,
    ahead: f32,
    /// How far the left foot stands in front of its place, and the right one behind it.
    split: f32,
}

const REST: Key = Key {
    arm: vec3(0.04, -0.92, 0.40),
    aim: vec3(-0.03, -0.44, -0.90),
    claw: vec3(-0.46, 1.06, -0.36),
    open: 0.25,
    lean: 0.08,
    twist: 0.0,
    tilt: 0.0,
    low: 0.03,
    ahead: 0.0,
    split: 0.0,
};

impl Default for Key {
    fn default() -> Self {
        REST
    }
}

impl Key {
    fn mix(self, other: Self, share: f32) -> Self {
        Self {
            arm: self.arm.lerp(other.arm, share),
            aim: self.aim.lerp(other.aim, share),
            claw: self.claw.lerp(other.claw, share),
            open: self.open.lerp(other.open, share),
            lean: self.lean.lerp(other.lean, share),
            twist: self.twist.lerp(other.twist, share),
            tilt: self.tilt.lerp(other.tilt, share),
            low: self.low.lerp(other.low, share),
            ahead: self.ahead.lerp(other.ahead, share),
            split: self.split.lerp(other.split, share),
        }
    }

    /// The key at a share of a movement that passes through some others.
    fn along(keys: &[(f32, Self)], share: f32) -> Self {
        let next = keys.iter().position(|(at, _)| share < *at).unwrap_or(keys.len());
        match next {
            0 => keys[0].1,
            next if next == keys.len() => keys[next - 1].1,
            next => {
                let ((from, one), (to, other)) = (keys[next - 1], keys[next]);
                one.mix(other, step(from, to, share))
            }
        }
    }
}

/// Before it runs: the drill level beside the hull, the left foot in front.
const READY: Key = Key {
    arm: vec3(0.16, -0.62, 0.77),
    aim: vec3(-0.15, 0.03, -0.99),
    claw: vec3(-0.62, 1.22, 0.02),
    open: 0.8,
    lean: 0.36,
    twist: -0.28,
    tilt: 0.0,
    low: 0.20,
    ahead: -0.14,
    split: 0.30,
};
/// The run, with the drill under the arm like a lance.
const RAM: Key = Key {
    arm: vec3(0.10, -0.86, 0.32),
    aim: vec3(-0.20, 0.03, -0.98),
    claw: vec3(-0.62, 1.12, 0.34),
    open: 0.5,
    lean: 0.52,
    twist: 0.12,
    tilt: 0.0,
    low: 0.05,
    ahead: 0.0,
    split: 0.0,
};
/// The drill sits in the wood, and the weight lies on it. Where it points, the hole says.
const RAMMED: Key = Key {
    arm: vec3(0.18, -0.72, 0.62),
    aim: vec3(-0.15, 0.0, -0.98),
    claw: vec3(-0.40, 1.40, -0.55),
    open: 0.6,
    lean: 0.40,
    twist: 0.10,
    tilt: 0.0,
    low: 0.16,
    ahead: 0.0,
    split: 0.26,
};
/// It hangs back and pulls.
const PULLS: Key = Key {
    arm: vec3(0.10, -0.92, -0.12),
    lean: -0.26,
    twist: -0.16,
    tilt: 0.06,
    low: 0.24,
    ahead: -0.10,
    ..RAMMED
};
/// Free again, so suddenly that it nearly falls over. The drill flies up, out of the way of the trunk.
const FREED: Key = Key {
    arm: vec3(0.36, -0.50, 0.79),
    aim: vec3(0.10, 0.88, -0.46),
    claw: vec3(-0.75, 1.50, -0.30),
    open: 0.9,
    lean: -0.30,
    twist: -0.20,
    tilt: 0.0,
    low: 0.12,
    ahead: -0.16,
    split: -0.10,
};
/// It has run past everybody: the drill bites into the ground.
const DUG: Key = Key {
    arm: vec3(0.02, -0.74, -0.36),
    aim: vec3(-0.18, -0.82, -0.56),
    claw: vec3(-0.70, 1.10, -0.16),
    open: 0.9,
    lean: 0.55,
    twist: 0.14,
    tilt: -0.06,
    low: 0.28,
    ahead: 0.05,
    split: 0.26,
};
const DRAWN: Key = Key {
    arm: vec3(0.26, -0.42, 0.87),
    aim: vec3(-0.12, 0.05, -0.99),
    claw: vec3(-0.34, 1.42, -0.66),
    open: 0.7,
    lean: 0.02,
    twist: -0.60,
    tilt: 0.0,
    low: 0.12,
    ahead: -0.12,
    split: 0.24,
};
const THRUST: Key = Key {
    arm: vec3(-0.14, -0.34, -0.92),
    aim: vec3(-0.16, -0.10, -0.98),
    claw: vec3(-0.72, 1.24, 0.20),
    open: 0.3,
    lean: 0.38,
    twist: 0.50,
    tilt: 0.0,
    low: 0.20,
    ahead: 0.26,
    split: 0.24,
};
const SPENT: Key = Key {
    arm: vec3(0.04, -0.94, 0.20),
    aim: vec3(-0.03, -0.62, -0.78),
    claw: vec3(-0.46, 0.94, -0.30),
    open: 0.4,
    lean: 0.30,
    low: 0.14,
    ..REST
};
const HIT: Key = Key {
    arm: vec3(0.40, -0.45, 0.62),
    aim: vec3(0.10, 0.36, -0.92),
    claw: vec3(-0.84, 1.56, -0.28),
    open: 1.0,
    lean: -0.34,
    twist: -0.30,
    tilt: 0.0,
    low: 0.10,
    ahead: -0.14,
    split: -0.12,
};
const DAZED: Key = Key {
    arm: vec3(0.05, -0.97, 0.12),
    aim: vec3(-0.02, -0.66, -0.75),
    claw: vec3(-0.46, 0.84, -0.26),
    open: 0.1,
    lean: 0.36,
    low: 0.20,
    ..REST
};
/// How far to the left of its middle the ground is for a machine that lies on its left side.
const SIDE: f32 = 0.47;
/// Lying on its left side: the claw in front of it, the drill with its tip on the ground.
const LIMP: Key = Key {
    arm: vec3(-0.50, -0.40, -0.76),
    aim: vec3(-0.44, -0.22, -0.87),
    claw: vec3(-SIDE + 0.06, 1.42, -0.72),
    open: 0.9,
    lean: 0.12,
    twist: 0.0,
    tilt: 0.0,
    low: 0.10,
    ahead: 0.0,
    split: 0.0,
};
/// When it hits the ground after its defeat. The sound of its fall has its thud there.
const FALLS: f32 = 0.40;
/// The drill turns as fast as this at most, in radians a second. On a screen with 30 pictures a second a blade has to move by less than half of
/// the way to the next one from picture to picture, or it would seem to turn backwards.
const FASTEST: f32 = 42.0;
/// How deep the drill sits in a trunk, at least and at most.
const DEPTH: (f32, f32) = (0.22, 0.48);
/// How fast the hole draws the machine to where the drill sits right, and lets it go again: nine tenths of the way in a tenth of a second.
const DRAWS: f32 = 23.0;

/// Where the drill has gone into something hard, in the world.
#[derive(Clone, Copy, Debug)]
struct Hole {
    at: Vec3,
    /// The trunk: a place on its axis at that height, and its radius.
    trunk: Option<(Vec3, f32)>,
}

#[derive(Default)]
pub struct Drill {
    key: Key,
    feet: [Foot; 2],
    /// Which foot steps next.
    turn: usize,
    /// Where the soles are shown, and how far that is from where they belong after a change between walking and running.
    soles: [Vec3; 2],
    lag: [Vec3; 2],
    is_running: bool,
    /// Steps of the run so far: a whole number stands for both legs.
    run: f32,
    /// Sway from one leg to the other.
    stride: f32,
    /// Angle and speed of the drill.
    spin: (f32, f32),
    gaze: Vec2,
    /// How much higher the hero stands, per metre of the way to him.
    rise: f32,
    /// The charge is over, and nothing has happened since then.
    has_charged: bool,
    hole: Option<Hole>,
    /// How far the hole has drawn the machine away from where it would stand without one, in its own space.
    drawn: Vec3,
    /// How far the claw has got on its way to the bark, and where it pushes there.
    grip: f32,
    touch: Vec3,
    /// Seconds since the drill went in, and until it is lowered again after it has come out.
    stuck: f32,
    raised: f32,
    /// How far the left foot has got on its way to the bark, where it pushes, and how it is turned there.
    press: f32,
    bark: Vec3,
    push: Quat,
    /// 1 after a shock through the whole machine, then fading.
    jolt: f32,
    /// Seconds since its defeat in the picture before.
    down: f32,
    /// Counts the sparks, and how often the foot has scraped the ground.
    beat: i32,
    scraped: i32,
}

impl Motion for Drill {
    fn bones(&self) -> usize {
        BONES
    }

    fn pose(&mut self, now: &Now, bones: &mut [Transform]) -> Signs {
        let delta = now.delta;
        let velocity = now.own_velocity().with_y(0.0);
        let speed = velocity.length();
        let is_up = now.down.is_none();
        let is_blow = is_up && matches!(now.mood, Mood::Windup(_) | Mood::Strike(_));
        let back = now.place.rotation.inverse();
        let mut signs = Signs {
            glow: 1.0 + 0.12 * (now.age * 3.1).sin(),
            ..default()
        };
        self.charge(now, &mut signs);
        let (goal, rate, spin) = self.goal(now, speed, &mut signs);
        self.key = self.key.mix(goal, 1.0 - (-rate * delta).exp());
        ease(&mut self.spin.1, spin, if is_up { 6.0 } else { 2.6 }, delta);
        self.spin.0 = (self.spin.0 + self.spin.1 * delta) % TAU;
        ease(&mut self.jolt, 0.0, 8.0, delta);

        let soles = self.legs(now, velocity, speed, &mut signs);
        let key = self.key;
        let middle = soles[0].midpoint(soles[1]);
        // The engine shakes all of it, more when it races and not at all when it is dead.
        let shake = if is_up {
            0.0012 + 0.00012 * self.spin.1.abs()
        } else {
            0.0
        };
        let shake = shake * vec3((now.age * 83.0).sin(), (now.age * 97.0).sin(), (now.age * 71.0).sin());
        let jerk = now.blow * (0.12 * now.hurt * now.hurt);
        // In a run it is lowest when a foot carries it.
        let bob = if self.is_running {
            0.05 * (self.run * TAU).sin()
        } else {
            -0.035 * self.stride.abs()
        };
        let moved = vec3(
            0.4 * middle.x + 0.055 * self.stride,
            0.5 * (soles[0].y + soles[1].y).min(0.0) + bob - key.low - 0.05 * self.jolt,
            -key.ahead,
        );
        let turn = Quat::from_rotation_y(0.4 * key.twist) * Quat::from_rotation_z(0.05 * self.stride);
        let down = now.down.unwrap_or(0.0);
        let limp = step(0.5 * FALLS, 1.3 * FALLS, down);
        let mut hips = Transform::from_translation(PELVIS + moved + shake + jerk).with_rotation(turn);
        let turn = Quat::from_rotation_y(0.6 * key.twist)
            * Quat::from_rotation_z(key.tilt - 0.09 * self.stride + 0.3 * now.hurt * now.blow.x)
            * Quat::from_rotation_x(
                -key.lean - 0.10 * self.jolt + 0.02 * (now.age * 1.6).sin() + 0.3 * now.hurt * now.blow.z,
            );
        let mut hull = hips * Transform::from_translation(WAIST - PELVIS).with_rotation(turn);
        // A blow goes to the height at which the hero stands. When it runs past him it keeps the last one.
        match now.prey {
            Some(prey) if is_blow && prey.z < -1.5 => {
                ease(&mut self.rise, (prey.y / -prey.z).clamp(-0.4, 0.4), 9.0, delta)
            }
            _ if is_blow => {}
            _ => ease(&mut self.rise, 0.0, 6.0, delta),
        }
        let aim = key.aim + Vec3::Y * self.rise;
        let mut arms = [key.arm, aim].map(|way| way.normalize_or(Vec3::NEG_Z));
        let mut claw = key.claw + moved.with_y(-0.5 * key.low) + jerk;
        let elbow = hull * (shoulder(1.0) - WAIST) + arms[0] * UPPER;
        let hole = self
            .hole
            .map(|hole| (hole, back * (hole.at - now.place.translation) - elbow));
        // The machine hangs on the hole. Whoever is defeated there falls from where it hung.
        if is_up {
            let shift = hole.map_or(Vec3::ZERO, |(_, way)| {
                let far = way.length();
                way.normalize_or(Vec3::NEG_Z) * (far - far.clamp(LANCE - DEPTH.1, LANCE - DEPTH.0))
            });
            ease(&mut self.drawn, shift.clamp_length_max(0.45), DRAWS, delta);
        }
        hips.translation += self.drawn;
        hull.translation += self.drawn;
        if let Some((hole, way)) = hole {
            // The drill points at it.
            arms[1] = (way - self.drawn).normalize_or(Vec3::NEG_Z);
            // The claw pushes against the bark next to it, and so does the left foot.
            if let Some((axis, radius)) = hole.trunk {
                let axis = back * (axis - now.place.translation);
                let out = |from: Vec3| (from - axis).with_y(0.0).normalize_or(Vec3::Z);
                let way = out(hull * (shoulder(-1.0) - WAIST));
                self.touch = axis + way * (radius + 0.20) + Vec3::Y * 0.24;
                let way = out(hips * (hip(-1.0) - PELVIS));
                self.bark = (axis + way * radius).with_y(soles[1].y + 0.52);
                self.push = Quat::from_mat3(&Mat3::from_cols(way.cross(Vec3::NEG_Y), way, Vec3::NEG_Y));
            }
            // Where it comes out it goes on from here.
            (self.key.arm, self.key.aim, self.rise) = (arms[0], arms[1], 0.0);
        }
        claw = claw.lerp(self.touch, step(0.0, 1.0, self.grip));
        bones[HIPS] = hips;
        bones[HULL] = hull;
        // The lamp follows the hero, or sweeps the forest.
        let gaze = match now.prey {
            _ if !is_up => vec2(0.5, -0.4),
            _ if now.is_stunned => vec2(0.3 * (now.age * 2.1).sin(), -0.45),
            Some(prey) => {
                let way = hull.rotation.inverse() * (prey + Vec3::Y * 1.2 - hull * (SOCKET - WAIST));
                vec2(
                    (-way.x).atan2(-way.z).clamp(-0.75, 0.75),
                    way.y.atan2(vec2(way.x, way.z).length()).clamp(-0.5, 0.5),
                )
            }
            None => vec2(0.5 * (now.age * 0.7).sin(), -0.05),
        };
        ease(&mut self.gaze, gaze, 7.0, delta);
        let look = Quat::from_rotation_y(self.gaze.x) * Quat::from_rotation_x(self.gaze.y - 0.25 * self.jolt);
        bones[LAMP] = hull * Transform::from_translation(SOCKET - WAIST).with_rotation(look);
        let side = hull.rotation * Vec3::X;
        let turned = Quat::from_rotation_y(-self.spin.0);
        put_borer(bones, hull * (shoulder(1.0) - WAIST), arms, side, turned);
        let open = key.open + 0.04 * (now.age * 2.2).sin();
        put_grab(bones, hull * (shoulder(-1.0) - WAIST), claw, side, open);
        for (index, sole) in soles.into_iter().enumerate() {
            let s = sign(index);
            // A foot that is lifted hangs down with its toes, and they must not touch the ground.
            let high = (sole.y - self.floor(now, sole)).max(0.0);
            let droop = (2.6 * high).min(0.75);
            let mut turn = Quat::from_rotation_y(-0.14 * s) * Quat::from_rotation_x(-droop);
            // Nobody holds the legs any longer: what is above falls over what is below.
            let mut sole = sole.lerp([vec3(-0.36, 0.30, -0.42), vec3(-0.34, 0.16, 0.20)][index], limp);
            if index == 1 && self.press > 0.0 {
                // Up in a bow, so that the toes do not go through the bark.
                let share = step(0.0, 1.0, self.press);
                sole = sole.lerp(self.bark, share) + self.push * Vec3::Y * (0.20 * (share * PI).sin());
                turn = turn.slerp(self.push, share);
            }
            put_leg(bones, index, hips * (hip(s) - PELVIS), sole, turn);
        }
        if now.down.is_some() {
            lie(bones, down);
            // Once, however many pictures show this moment.
            if self.down < FALLS && down >= FALLS {
                signs.thud = Some((now.place * vec3(-0.6, 0.0, -0.1), 0.9));
            }
        }
        self.down = down;
        signs.eyes = bones[LAMP] * vec3(0.0, 0.0, -0.12);
        signs
    }
}

impl Drill {
    /// Follows the charge to its end, which is a trunk, the ground, or somebody whom it has met.
    fn charge(&mut self, now: &Now, signs: &mut Signs) {
        let runs = runs(now);
        let is_over = self.is_running && !runs;
        if runs {
            self.has_charged = true;
        } else if now.mood != Mood::Recover || now.down.is_some() {
            (self.has_charged, self.hole) = (false, None);
        }
        self.stuck += now.delta;
        if is_over && self.has_charged {
            self.hole = hole(now);
            if let Some(hole) = self.hole {
                (self.stuck, self.jolt) = (0.0, 1.0);
                signs.thud = Some((hole.at, 0.9));
                signs.spark = Some(hole.at);
            }
        }
        // It comes out a moment before the machine can fight again.
        self.raised = (self.raised - now.delta).max(0.0);
        if self.hole.is_some() && now.share > 0.85 {
            (self.hole, self.jolt, self.raised) = (None, 0.6, 1.3);
        }
        let has_bark = self.hole.is_some_and(|hole| hole.trunk.is_some());
        let grips = has_bark && self.stuck > 0.1;
        let way = if grips { 1.0 / 0.30 } else { -1.0 / 0.15 };
        self.grip = (self.grip + way * now.delta).clamp(0.0, 1.0);
        let pushes = has_bark && self.stuck > 0.45 && !now.is_stunned;
        let way = if pushes { 1.0 } else { -1.0 };
        self.press = (self.press + way * now.delta / 0.28).clamp(0.0, 1.0);
        if runs != self.is_running {
            // The feet go on from where they are.
            self.lag = self.soles;
        }
    }

    /// Whether a new beat has begun since the picture before, however long that took.
    fn beats(&mut self, now: f32) -> bool {
        let beat = now as i32;
        std::mem::replace(&mut self.beat, beat) != beat
    }

    /// The pose that it wants to take, how fast, and how fast the drill turns.
    fn goal(&mut self, now: &Now, speed: f32, signs: &mut Signs) -> (Key, f32, f32) {
        let is_charge = is_charge(now);
        let share = now.share;
        let flicker = noise::noise(vec3(now.age * 14.0, 0.0, 5.0));
        if let Some(down) = now.down {
            signs.glow = if down < 0.75 && flicker > 0.0 { 1.3 } else { 0.0 };
            return (LIMP, 9.0, 0.0);
        }
        if now.is_stunned {
            // With its drill in the wood it hangs on it.
            let mut goal = if self.hole.is_some() { RAMMED } else { DAZED };
            goal.tilt = 0.10 * (now.age * 2.4).sin();
            goal.lean += 0.08 * (now.age * 3.3).sin();
            signs.glow = if flicker > 0.1 { 1.2 } else { 0.06 };
            if self.beats(now.age * 2.5) {
                signs.spark = Some(now.place * (WAIST + vec3(0.25 * (now.age * 7.0).sin(), 0.62, -0.1)));
            }
            return (goal, 6.0, 0.0);
        }
        if self.hole.is_some() {
            // Three heaves of all its weight, each of them stronger. The motor howls and stalls.
            let pull = ((self.stuck / 0.62).fract() * PI).sin().powi(2);
            let strength = 0.55 + 0.45 * share;
            if self.beats(self.stuck * 5.0) && pull > 0.4 {
                signs.spark = Some(now.place * (WAIST + vec3(0.40, 0.25, -0.30)));
            }
            signs.glow = 1.2 + 1.6 * pull;
            let goal = if self.stuck < 0.2 {
                RAMMED
            } else {
                RAMMED.mix(PULLS, pull * strength)
            };
            return (goal, 13.0, FASTEST * (0.55 * pull - 0.25));
        }
        match now.mood {
            Mood::Windup(_) if is_charge => {
                signs.glow = 1.6 + 2.8 * share * (0.75 + 0.25 * (now.age * 38.0).sin().signum());
                let goal = Key::along(&[(0.0, REST), (0.5, READY)], share);
                (goal, 12.0, 6.0 + (FASTEST - 6.0) * step(0.05, 0.8, share))
            }
            Mood::Windup(_) => {
                signs.glow = 1.6 + 2.6 * share;
                let goal = Key::along(&[(0.0, REST), (0.75, DRAWN)], share);
                (goal, 14.0, 6.0 + 24.0 * share)
            }
            Mood::Strike(_) if is_charge => {
                signs.glow = 4.0;
                (RAM, 13.0, FASTEST)
            }
            Mood::Strike(_) => {
                signs.glow = 4.0;
                let keys = [(0.0, DRAWN), (0.28, THRUST), (0.62, THRUST), (1.0, SPENT)];
                (Key::along(&keys, share), 38.0, FASTEST)
            }
            Mood::Recover | Mood::Chase | Mood::Close(_) if self.raised > 0.0 => {
                (REST.mix(FREED, step(0.0, 0.7, self.raised)), 16.0, 12.0)
            }
            // Whoever has met nobody stands open.
            Mood::Recover if self.has_charged && now.attack.is_some() => {
                (if share < 0.75 { DUG } else { FREED.mix(REST, 0.6) }, 11.0, 5.0)
            }
            Mood::Recover => (SPENT, 6.0, 3.0),
            Mood::Reel => {
                let mut goal = HIT;
                goal.twist = -0.35 * now.blow.x.signum();
                (goal, 14.0, 0.0)
            }
            _ => (REST, 7.0, 3.0 + 1.5 * speed),
        }
    }

    /// Height of the ground under a place in the space of the body.
    fn floor(&self, now: &Now, at: Vec3) -> f32 {
        now.ground(now.place * at) - now.place.translation.y
    }

    /// Walks or runs. Returns where the soles are in the space of the body.
    fn legs(&mut self, now: &Now, velocity: Vec3, speed: f32, signs: &mut Signs) -> [Vec3; 2] {
        let runs = runs(now);
        let back = now.place.rotation.inverse();
        let thud = if runs {
            self.run(now, speed)
        } else {
            self.walk(now, velocity, speed)
        };
        if let Some(thud) = thud {
            signs.thud = signs.thud.or(Some(thud));
            self.jolt = self.jolt.max(0.22);
        }
        let goals = if runs {
            [0, 1].map(|index| {
                let (ahead, lift) = running((self.run + 0.5 * index as f32).fract(), speed);
                let at = stance(sign(index)) * vec3(0.72, 0.0, 1.0) + Vec3::NEG_Z * ahead;
                at + Vec3::Y * (self.floor(now, at) + lift)
            })
        } else {
            let mut soles = [0, 1].map(|index| back * (self.feet[index].at - now.place.translation));
            soles[0] += self.scrape(now, soles[0], signs);
            soles
        };
        if runs != self.is_running {
            self.lag = [0, 1].map(|index| (self.lag[index] - goals[index]).clamp_length_max(1.2));
            self.is_running = runs;
        }
        for index in 0..2 {
            ease(&mut self.lag[index], Vec3::ZERO, 16.0, now.delta);
            self.soles[index] = goals[index] + self.lag[index];
        }
        if runs {
            // Here it stands as soon as the run is over.
            for (foot, sole) in self.feet.iter_mut().zip(self.soles) {
                *foot = Foot::default();
                let at = now.place * sole;
                foot.at = at.with_y(now.ground(at));
            }
        }
        let steps = [0, 1].map(|index| {
            if runs || self.feet[index].stands() {
                0.0
            } else {
                (self.feet[index].share * PI).sin()
            }
        });
        ease(&mut self.stride, steps[1] - steps[0], 11.0, now.delta);
        self.soles
    }

    /// Before it runs, its right foot scrapes the ground twice, as that of a bull. Returns how far it is from its place.
    fn scrape(&mut self, now: &Now, sole: Vec3, signs: &mut Signs) -> Vec3 {
        if !is_charge(now) || !matches!(now.mood, Mood::Windup(_)) || now.down.is_some() {
            self.scraped = 0;
            return Vec3::ZERO;
        }
        let strokes = ((now.share - 0.42) / 0.27).clamp(0.0, 2.0);
        let stroke = strokes.fract();
        // Forward through the air, and back over the ground.
        let (ahead, lift) = if stroke < LANDS {
            (step(0.0, LANDS, stroke), (stroke / LANDS * PI).sin())
        } else {
            (1.0 - step(LANDS, 1.0, stroke), 0.0)
        };
        // Dust whenever it comes down.
        let scraped = (strokes + 1.0 - LANDS) as i32;
        if scraped > self.scraped {
            signs.thud = Some((now.place * (sole + Vec3::NEG_Z * 0.24), 0.2));
        }
        self.scraped = scraped;
        vec3(0.0, 0.13 * lift, -0.24 * ahead)
    }

    /// Goes on with the run. Returns where a foot has just come down, and how hard.
    fn run(&mut self, now: &Now, speed: f32) -> Option<(Vec3, f32)> {
        let before = self.run.fract();
        self.run = before + now.delta / period(speed);
        let lands = |index: usize| (self.run + 0.5 * index as f32).floor() > (before + 0.5 * index as f32).floor();
        let index = (0..2).find(|index| lands(*index))?;
        let at = now.place * (stance(sign(index)) + Vec3::NEG_Z * (REACH - PUSHES));
        Some((at.with_y(now.ground(at)), 0.4))
    }

    /// Moves the feet, one after the other. Returns where one has just come down, and how hard.
    fn walk(&mut self, now: &Now, velocity: Vec3, speed: f32) -> Option<(Vec3, f32)> {
        let seconds = (1.0 / speed.max(0.5)).clamp(0.27, 0.44);
        let slack = if speed > 0.3 { 0.10 } else { 0.18 };
        let mut thud = None;
        for index in 0..2 {
            let s = sign(index);
            let split = Vec3::Z * (self.key.split * s);
            let goal = now.place * (stance(s) + split + velocity * (0.38 * seconds));
            let goal = goal.with_y(now.ground(goal));
            let may = index == self.turn && self.feet[1 - index].stands() && now.down.is_none();
            if self.feet[index].step(goal, slack, may, seconds, 0.13 + 0.03 * speed, now.delta) {
                self.turn = 1 - index;
                thud = Some(self.feet[index].at);
            } else if self.feet[index].stands() && index == self.turn && may {
                // It stands well already, so it is the turn of the other one.
                self.turn = 1 - index;
            }
        }
        // It walks up noisily, and whoever strolls is only felt.
        thud.filter(|_| speed > 0.8).map(|at| (at, 0.14 + 0.045 * speed))
    }
}

/// Whether its attack, of which this is some part, is the charge and not the thrust.
fn is_charge(now: &Now) -> bool {
    matches!(now.attack, Some((_, attack)) if matches!(attack.form, Form::Charge { .. }))
}

/// Whether it runs, which it does only in a charge.
fn runs(now: &Now) -> bool {
    is_charge(now) && matches!(now.mood, Mood::Strike(_)) && now.down.is_none()
}

/// How far a foot reaches out in a run, to both sides of a place behind the hips: legs that bend backwards push.
const REACH: f32 = 0.50;
const PUSHES: f32 = 0.22;

/// The part of a scrape after which the foot is on the ground again.
const LANDS: f32 = 0.4;

/// Seconds from one step of a leg in a run to the next one of the same leg.
fn period(speed: f32) -> f32 {
    0.42 + 0.014 * (11.0 - speed).clamp(0.0, 11.0)
}

/// A running foot at a phase of its step, from 0 to 1: how far it is in front of its place, and how high.
fn running(phase: f32, speed: f32) -> (f32, f32) {
    let reach = REACH * (speed / 7.0).min(1.0);
    // On the ground it stays where it is while the machine goes over it.
    let stands = (2.0 * reach / (speed.max(1.0) * period(speed))).clamp(0.05, 0.6);
    if phase < stands {
        (reach * (1.0 - 2.0 * phase / stands) - PUSHES, 0.0)
    } else {
        let share = (phase - stands) / (1.0 - stands);
        (
            reach * (2.0 * step(0.0, 1.0, share) - 1.0) - PUSHES,
            0.44 * (share * PI).sin(),
        )
    }
}

/// What the drill has run into, if anything hard is right in front of the machine.
fn hole(now: &Now) -> Option<Hole> {
    let solids = now.solids?;
    let from = now.place * vec3(0.0, 1.20, 0.0);
    let way = now.place.rotation * Vec3::NEG_Z;
    // About where the elbow is: from there the drill goes through the middle of a trunk, also of a thin one.
    let elbow = now.place * vec3(0.44, 1.15, 0.05);
    // Only at this moment. The list is empty again when the next picture is made.
    let hit = solids.cast(&mut Nearby::default(), from, way * 0.75, 0.45)?;
    let trunk = hit
        .capsule
        .and_then(|index| solids.capsules().get(index as usize))
        .map(|capsule| {
            let (a, b) = (capsule.segment.a, capsule.segment.b);
            let along = b - a;
            let share = ((elbow - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (a + along * share, capsule.radius)
        });
    let at = match trunk {
        Some((axis, radius)) => axis + (elbow - axis).normalize_or(-way) * radius,
        None => from + way * (0.75 * hit.time) - hit.normal * 0.45,
    };
    Some(Hole { at, trunk })
}

/// Topples over to the left, faster and faster, until it lies on its side.
fn lie(bones: &mut [Transform], down: f32) {
    let fall = (down / FALLS).min(1.0).powi(2);
    let bounce = 0.05 * step(FALLS, FALLS + 0.08, down) * (1.0 - step(FALLS + 0.08, FALLS + 0.26, down));
    let turn = Quat::from_rotation_z(fall * (FRAC_PI_2 - 0.05) - bounce);
    // Around the outer edge of its left side. Its legs slip away to the right.
    let shift = Transform::from_translation(vec3(-SIDE + 0.75 * fall, bounce, 0.0)).with_rotation(turn)
        * Transform::from_translation(vec3(SIDE, 0.0, 0.0));
    for bone in bones.iter_mut() {
        *bone = shift * *bone;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::state::app::StatesPlugin;
    use bevy::time::{TimePlugin, TimeUpdateStrategy};
    use ts_ai::species;
    use ts_collision::{Capsule, Solids};
    use ts_contracts::{AppState, Body, Conditions, ContractsPlugin, Defeat, Game, Hero, Life, Realm, Strike, course};
    use ts_core::{Difficulty, EnemyKind, HeroId, Progress};

    use super::*;
    use crate::foes::Foe;
    use crate::stand_in::{self, Errand};

    const KIND: EnemyKind = EnemyKind::SentinellaTrivella;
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
            (usize::from(bones[0]), at)
        };
        shape.points.iter().map(at).collect()
    }

    fn tip(bones: &[Transform]) -> Vec3 {
        bones[BORER[2]] * vec3(0.0, BIT, 0.0)
    }

    #[test]
    fn it_is_as_big_as_the_rules_say() {
        let (mut drill, mut bones) = (Drill::default(), bind());
        let mut signs = Signs::default();
        for frame in 0..90 {
            signs = drill.pose(&Now::calm(Transform::IDENTITY, frame as f32 / 60.0), &mut bones);
        }
        let shape = model().shape;
        let skin = skin(&shape, &bones);
        let species = species(KIND);
        let high = skin.iter().map(|(_, at)| at.y).fold(0.0, f32::max);
        let wide = skin.iter().map(|(_, at)| at.x.abs()).fold(0.0, f32::max);
        let eyes = signs.eyes.y;
        println!(
            "{} triangles, {high} m high, {wide} m to the side, eyes at {eyes} m",
            shape.triangles.len()
        );
        assert!((high - species.height).abs() < 0.12, "{high} m high");
        assert!(
            (eyes - species.eyes).abs() < 0.10,
            "the lamp is {eyes} m above the ground"
        );
        assert!(wide < species.radius + 0.02, "{wide} m to the side");
        assert!((3_000..=8_000).contains(&shape.triangles.len()));
    }

    /// Or thin parts far away shine in the colour of the lamp, see `tinted`.
    #[test]
    fn gloss_and_metal_stay_the_same_all_over_a_part() {
        let shape = model().shape;
        for triangle in &shape.triangles {
            let [a, b, c] = triangle.map(|index| shape.points[index as usize]);
            if [a, b, c].iter().any(|point| point.look.glow > 0.0) {
                continue;
            }
            for other in [b, c] {
                let far = crate::skin::finish(&a.look).distance(crate::skin::finish(&other.look));
                assert!(far < 0.01, "{far} between {:.2} and {:.2}", a.at, other.at);
            }
        }
    }

    /// Everybody is put down from a little above the ground, so the first pictures show it in the air.
    #[test]
    fn whoever_appears_in_the_air_has_its_legs_under_it() {
        for place in [Vec3::ZERO, vec3(300.0, 7.0, -250.0)] {
            let (mut drill, mut bones) = (Drill::default(), bind());
            for frame in 0..30 {
                let is_grounded = frame >= 5;
                let now = Now {
                    is_grounded,
                    velocity: if is_grounded { Vec3::ZERO } else { Vec3::NEG_Y },
                    mood: Mood::Chase,
                    ..Now::calm(Transform::from_translation(place), frame as f32 / 60.0)
                };
                drill.pose(&now, &mut bones);
                for (index, bone) in bones.iter().enumerate() {
                    let far = bone.translation.length();
                    assert!(bone.is_finite() && far < 2.6, "bone {index} in frame {frame}: {bone:?}");
                }
                for leg in LEGS {
                    let ankle = bones[leg + 2].translation.y;
                    assert!((0.0..0.5).contains(&ankle), "an ankle at {ankle} m in frame {frame}");
                }
            }
        }
    }

    #[test]
    fn feet_that_stand_do_not_slide() {
        for way in [Vec3::NEG_Z * 1.9, Vec3::NEG_Z * 4.2, Vec3::X * 1.9] {
            let (mut drill, mut bones) = (Drill::default(), bind());
            let mut place = Transform::IDENTITY;
            let (mut before, mut has_stood) = ([Vec3::ZERO; 2], [false; 2]);
            let (mut slid, mut stood) = (0, 0);
            for frame in 0..360 {
                place.translation += way / 60.0;
                let now = Now {
                    velocity: way,
                    mood: Mood::Chase,
                    ..Now::calm(place, frame as f32 / 60.0)
                };
                drill.pose(&now, &mut bones);
                let standing = drill.feet.iter().filter(|foot| foot.stands()).count();
                assert!(
                    frame < 60 || standing > 0,
                    "no foot carries it at {way} in frame {frame}"
                );
                for foot in 0..2 {
                    let at = place * bones[LEGS[foot] + 2].translation;
                    let stands = drill.feet[foot].stands();
                    if frame >= 60 && stands && has_stood[foot] {
                        stood += 1;
                        slid += i32::from(at.y > ANKLE + 0.01 || at.distance(before[foot]) > 0.02);
                    }
                    (before[foot], has_stood[foot]) = (at, stands);
                }
            }
            println!("{way}: {slid} of {stood}");
            assert!(slid * 10 < stood, "at {way} feet slide in {slid} of {stood} moments");
        }
    }

    #[test]
    fn nothing_sinks_into_the_ground() {
        let shape = model().shape;
        let attacks = &species(KIND).attacks;
        for (mood, speed) in [
            (Mood::Guard, 0.0),
            (Mood::Return, 1.9),
            (Mood::Chase, 4.2),
            (Mood::Windup(0), 0.0),
            (Mood::Strike(0), 11.0),
            (Mood::Windup(1), 0.0),
            (Mood::Strike(1), 0.0),
            (Mood::Recover, 0.0),
            (Mood::Reel, 0.0),
        ] {
            let (mut drill, mut bones) = (Drill::default(), bind());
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
                drill.pose(&now, &mut bones);
                if frame % 5 == 4 {
                    let skin = skin(&shape, &bones);
                    let (bone, least) = skin
                        .iter()
                        .map(|(bone, at)| (*bone, at.y))
                        .fold((0, f32::MAX), |least, next| if next.1 < least.1 { next } else { least });
                    assert!(
                        least > -0.05,
                        "{mood:?} at {speed} m/s, frame {frame}: bone {bone} at {least} m"
                    );
                }
            }
        }
    }

    #[test]
    fn the_drill_points_ahead_like_a_lance_during_the_charge() {
        let attack = &species(KIND).attacks[0];
        for rate in SCREENS {
            let (mut drill, mut bones) = (Drill::default(), bind());
            let mut place = Transform::IDENTITY;
            let warning = (attack.warning * rate) as i32;
            for frame in 0..=warning + (attack.lasts * rate) as i32 {
                let ran = (frame - warning) as f32 / rate;
                let speed = (ran / 0.15).clamp(0.0, 1.0) * 11.0;
                place.translation.z -= speed / rate;
                let now = Now {
                    delta: 1.0 / rate,
                    velocity: Vec3::NEG_Z * speed,
                    mood: if ran <= 0.0 { Mood::Windup(0) } else { Mood::Strike(0) },
                    share: if ran <= 0.0 {
                        frame as f32 / warning as f32
                    } else {
                        ran / attack.lasts
                    },
                    attack: Some((0, attack)),
                    ..Now::calm(place, frame as f32 / rate)
                };
                drill.pose(&now, &mut bones);
                if ran > 0.25 {
                    let tip = tip(&bones);
                    let is_ahead = tip.z < -1.25 && (0.9..1.5).contains(&tip.y) && tip.x.abs() < 0.4;
                    assert!(
                        is_ahead,
                        "the tip is at {tip:.2} after {ran} s at {rate} pictures a second"
                    );
                }
            }
            assert!(
                drill.spin.1 > 0.95 * FASTEST,
                "{} at {rate} pictures a second",
                drill.spin.1
            );
        }
        let step = FASTEST / 30.0;
        assert!(
            step < 0.5 * PI,
            "a blade jumps by {step} from picture to picture, so it seems to turn backwards"
        );
    }

    #[test]
    fn the_tip_is_far_in_front_when_the_thrust_lands() {
        let attack = &species(KIND).attacks[1];
        for rate in SCREENS {
            let (mut drill, mut bones) = (Drill::default(), bind());
            let mut act = |mood: Mood, share: f32| {
                let now = Now {
                    delta: 1.0 / rate,
                    mood,
                    share,
                    attack: Some((1, attack)),
                    ..Now::calm(Transform::IDENTITY, share)
                };
                drill.pose(&now, &mut bones);
                tip(&bones)
            };
            let steps = |seconds: f32| (seconds * rate).round() as i32;
            let mut at = Vec3::ZERO;
            for frame in 0..=steps(attack.warning) {
                at = act(Mood::Windup(1), frame as f32 / steps(attack.warning) as f32);
            }
            assert!(at.z > -1.15, "the drill is not drawn back: {at:.2}");
            for frame in 0..=steps(0.35 * attack.lasts) {
                at = act(Mood::Strike(1), frame as f32 / rate / attack.lasts);
            }
            let is_there = at.z < -1.95 && at.x.abs() < 0.4 && (0.9..1.5).contains(&at.y);
            assert!(is_there, "the tip is at {at:.2} at {rate} pictures a second");
        }
    }

    #[test]
    fn blows_go_to_the_height_at_which_the_hero_stands() {
        let attacks = &species(KIND).attacks;
        for (index, attack) in attacks.iter().enumerate() {
            let [low, level, high] = [-1.2, 0.0, 1.2].map(|up| {
                let (mut drill, mut bones) = (Drill::default(), bind());
                for frame in 0..80 {
                    let warning = 48.0;
                    let is_ready = frame as f32 >= warning;
                    let now = Now {
                        mood: if is_ready {
                            Mood::Strike(index as u8)
                        } else {
                            Mood::Windup(index as u8)
                        },
                        share: if is_ready { 0.35 } else { frame as f32 / warning },
                        attack: Some((index as u8, attack)),
                        prey: Some(vec3(0.0, up, -4.0)),
                        ..Now::calm(Transform::IDENTITY, frame as f32 / 60.0)
                    };
                    drill.pose(&now, &mut bones);
                }
                tip(&bones).y
            });
            assert!(
                low < level - 0.25 && high > level + 0.25,
                "attack {index}: {low}, {level}, {high}"
            );
        }
    }

    /// Its right foot scrapes the ground before it runs, as that of a bull.
    #[test]
    fn it_scrapes_the_ground_twice_before_it_runs_on_every_screen() {
        let attack = &species(KIND).attacks[0];
        for rate in SCREENS {
            let (mut drill, mut bones) = (Drill::default(), bind());
            // It has stood there for a while.
            for frame in 0..rate as i32 {
                let now = Now {
                    delta: 1.0 / rate,
                    ..Now::calm(Transform::IDENTITY, frame as f32 / rate)
                };
                drill.pose(&now, &mut bones);
            }
            let (mut scrapes, mut least, mut most) = (0, f32::MAX, f32::MIN);
            let steps = (attack.warning * rate) as i32;
            for frame in 0..=steps {
                let share = frame as f32 / steps as f32;
                let now = Now {
                    delta: 1.0 / rate,
                    mood: Mood::Windup(0),
                    share,
                    attack: Some((0, attack)),
                    ..Now::calm(Transform::IDENTITY, 1.0 + frame as f32 / rate)
                };
                let is_dust = drill.pose(&now, &mut bones).thud.is_some();
                if share > 0.4 {
                    scrapes += i32::from(is_dust);
                    let foot = bones[LEGS[0] + 2].translation.z;
                    (least, most) = (least.min(foot), most.max(foot));
                }
            }
            assert_eq!(scrapes, 2, "{rate} pictures a second");
            assert!(most - least > 0.12, "the foot moves by {} m", most - least);
        }
    }

    /// The time since its defeat goes on in steps of a sixtieth of a second, however many pictures a screen shows.
    #[test]
    fn its_fall_shakes_the_ground_once_on_every_screen() {
        for rate in SCREENS {
            let (mut drill, mut bones) = (Drill::default(), bind());
            let mut thuds = Vec::new();
            for frame in 1..=(1.8 * rate) as i32 {
                let seconds = frame as f32 / rate;
                let now = Now {
                    delta: 1.0 / rate,
                    mood: Mood::Reel,
                    down: Some((seconds * 60.0 + 1e-3).floor() / 60.0),
                    ..Now::calm(Transform::IDENTITY, seconds)
                };
                if drill.pose(&now, &mut bones).thud.is_some() {
                    thuds.push(seconds);
                }
            }
            assert!(
                thuds.len() == 1 && (thuds[0] - FALLS).abs() < 0.05,
                "at {rate} pictures a second it hits the ground at {thuds:?}"
            );
        }
    }

    /// A flat place with trunks, a hero whom nothing touches, and the Trivella, on a screen with so many pictures a second.
    struct Fight {
        app: App,
        hero: Entity,
        foe: Entity,
        drill: Drill,
        bones: Vec<Transform>,
        rate: f32,
    }

    /// One picture of a fight.
    struct Seen {
        mood: Mood,
        share: f32,
        exposed: f32,
        place: Transform,
        /// How far the shock of a blow moves the whole machine right now, in its own space.
        jerk: Vec3,
        signs: Signs,
    }

    impl Fight {
        fn new(trunks: Vec<Capsule>, hero: Vec3, rate: f32) -> Self {
            let mut app = App::new();
            app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / rate)));
            crate::rules(&mut app);
            stand_in::build(&mut app);
            app.add_systems(FixedUpdate, Self::run_out.in_set(ts_contracts::SimSet::Damage));
            let (mut realm, vines) = course();
            realm.solids = Solids::new(120.0, 61, |_, _| 0.0, trunks, Vec::new());
            realm.places.seeds = [Vec3::splat(1e4); 3];
            realm.places.altars.clear();
            realm.places.landmarks.clear();
            app.insert_resource(realm)
                .insert_resource(vines)
                .insert_resource(Game(Progress::new(HeroId::Ambra, Difficulty::Medio, 5)));
            app.finish();
            app.cleanup();
            app.update();
            app.world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(AppState::InGame);
            app.update();
            let foe = crate::summon(app.world_mut(), KIND, Vec3::Y * 0.05, hero);
            let hero = app.world_mut().spawn(stand_in::hero(hero, 10_000.0)).id();
            Self {
                app,
                hero,
                foe,
                drill: Drill::default(),
                bones: bind(),
                rate,
            }
        }

        /// The stand-in lets only what it knows run out.
        fn run_out(mut all: Query<&mut Conditions>) {
            for mut conditions in &mut all {
                conditions.exposed = (conditions.exposed - ts_collision::STEP_SECONDS).max(0.0);
            }
        }

        fn heroes(&mut self, change: impl Fn(&mut Conditions)) {
            let world = self.app.world_mut();
            let mut heroes = world.query_filtered::<&mut Conditions, With<Hero>>();
            heroes
                .iter_mut(world)
                .for_each(|mut conditions| change(&mut conditions));
        }

        /// The same as `looks::animate` does for every picture.
        fn picture(&mut self, age: f32) -> Seen {
            self.app.update();
            let world = self.app.world();
            let since = world.resource::<Time<Fixed>>().overstep().as_secs_f32();
            let solids = &world.resource::<Realm>().solids;
            let hero = world.get::<Transform>(self.hero).expect("a hero").translation;
            let place = *world.get::<Transform>(self.foe).expect("a place");
            let foe = world.get::<Foe>(self.foe).expect("it lives");
            let (body, conditions) = (
                world.get::<Body>(self.foe).expect("a body"),
                world.get::<Conditions>(self.foe).expect("conditions"),
            );
            let mood = foe.brain.mood();
            let index = match mood {
                Mood::Windup(index) | Mood::Strike(index) => Some(index),
                Mood::Recover if conditions.exposed > 0.0 => foe.missed,
                _ => None,
            };
            let attack = index.map(|index| (index, &species(KIND).attacks[usize::from(index)]));
            let back = place.rotation.inverse();
            let now = Now {
                delta: 1.0 / self.rate,
                age,
                place,
                velocity: body.mover.velocity,
                is_grounded: body.mover.ground.is_some(),
                mood: if foe.is_down() { Mood::Reel } else { mood },
                share: foe.brain.share(),
                attack: attack.filter(|_| !foe.is_down()),
                hurt: foe.hurt,
                blow: back * foe.blow,
                is_stunned: foe.is_dazed(conditions),
                down: foe.down.map(|down| down + since),
                prey: foe.brain.is_alert().then_some(back * (hero - place.translation)),
                solids: Some(solids),
            };
            let signs = self.drill.pose(&now, &mut self.bones);
            Seen {
                mood,
                share: now.share,
                exposed: conditions.exposed,
                place,
                jerk: now.blow * (0.12 * now.hurt * now.hurt),
                signs,
            }
        }
    }

    fn trunk(x: f32, z: f32, radius: f32) -> Capsule {
        Capsule::new(vec3(x, -2.0, z), vec3(x, 30.0, z), radius)
    }

    /// The hero stands in front of a trunk and lets it run through him: what the Trivella teaches.
    #[test]
    fn a_crash_leaves_the_drill_in_the_trunk_until_it_can_fight_again_on_every_screen() {
        for (rate, (aside, radius)) in SCREENS.into_iter().zip([
            (0.0, 0.9),
            (0.4, 0.6),
            (-0.5, 1.4),
            (0.0, 0.35),
            (0.7, 1.0),
            (-0.3, 0.5),
        ]) {
            let axis = vec3(aside, 0.0, -12.0);
            let mut fight = Fight::new(vec![trunk(axis.x, axis.z, radius)], vec3(0.0, 0.0, -9.0), rate);
            let (mut stuck, mut thuds, mut depths) = (0, 0, Vec::new());
            let mut free = None;
            for frame in 0..(25.0 * rate) as i32 {
                fight.heroes(|conditions| conditions.untouchable = 1e3);
                let seen = fight.picture(frame as f32 / rate);
                let tip = seen.place * tip(&fight.bones);
                let far = (tip - axis).with_y(0.0).length();
                thuds += i32::from(seen.signs.thud.is_some_and(|(_, force)| force > 0.7));
                let is_open = seen.mood == Mood::Recover && seen.exposed > 0.0;
                if is_open && fight.drill.hole.is_some() {
                    stuck += 1;
                    // It takes the machine a tenth of a second to come to rest at the bark.
                    if fight.drill.stuck <= 0.1 {
                        continue;
                    }
                    depths.push(radius - far);
                    let root = seen.place * fight.bones[BORER[2]].translation;
                    let bark = (root - axis).with_y(0.0).length() - radius;
                    assert!(
                        bark > 0.05,
                        "the motor is {bark} m in front of the bark at {rate} pictures a second"
                    );
                    assert!((0.5..1.7).contains(&tip.y), "the tip is {} m above the ground", tip.y);
                } else if stuck > 0 && seen.mood == Mood::Chase {
                    free.get_or_insert(far - radius);
                    if seen.share >= 0.0 {
                        break;
                    }
                }
            }
            let seconds = stuck as f32 / rate;
            println!("{rate} pictures a second: {seconds} s in the trunk");
            assert!(
                (1.9..2.4).contains(&seconds),
                "{seconds} s in the trunk at {rate} pictures a second"
            );
            assert_eq!(thuds, 1, "{rate} pictures a second");
            let least = depths.iter().copied().fold(f32::MAX, f32::min);
            assert!(
                least > 0.08,
                "the tip is only {least} m in the wood at {rate} pictures a second"
            );
            let free = free.expect("it goes on");
            assert!(free > 0.0, "the tip is still {} m in the wood when it goes on", -free);
        }
    }

    /// The wood draws the machine and lets it go again, and a blow may end it meanwhile: its body never moves much faster than in the run before, and
    /// its claw only by the swing of the arm.
    #[test]
    fn nothing_jumps_at_the_crash_nor_when_the_drill_comes_out_nor_at_a_defeat() {
        /// How fast it runs, and how fast its arm swings to the bark meanwhile, in metres a second.
        const RUNS: f32 = 11.0;
        const SWINGS: f32 = 13.0;
        let mut rng = Rng::new(27, "jumps");
        for rate in [30.0, 60.0, 144.0] {
            let mut most = [0.0_f32; 2];
            for round in 0..12 {
                // Every other machine gets a blow that is too much for it while its drill is stuck.
                let ends = (round % 2 == 1).then(|| rng.range(0.4, 1.9));
                let (radius, aside) = (rng.range(0.3, 2.2), rng.range(-0.8, 0.8));
                let trunks = vec![trunk(aside, -11.1 - radius, radius)];
                let mut fight = Fight::new(trunks, vec3(0.0, 0.0, -9.0), rate);
                let mut last: Option<[Vec3; 2]> = None;
                let (mut stuck, mut later) = (0.0, 0.0);
                for frame in 0..(20.0 * rate) as i32 {
                    fight.heroes(|conditions| conditions.untouchable = 1e3);
                    if ends.is_some_and(|ends| (ends..ends + 1.0 / rate).contains(&stuck)) {
                        fight.app.world_mut().write_message(Strike {
                            to: fight.foe,
                            by: None,
                            harm: ts_contracts::Harm::Blade,
                            damage: 1e6,
                            push: Vec3::ZERO,
                            stun: 0.0,
                            at: Vec3::Y,
                        });
                    }
                    let seen = fight.picture(frame as f32 / rate);
                    let is_stuck = fight.drill.hole.is_some();
                    stuck += f32::from(u8::from(is_stuck)) / rate;
                    later += f32::from(u8::from(stuck > 0.0 && !is_stuck)) / rate;
                    // Without the shock of the blow, which may be sudden. A claw at the bark does not get it.
                    let free = 1.0 - step(0.0, 1.0, fight.drill.grip);
                    let at = [(HULL, 1.0), (GRAB[2], free)]
                        .map(|(bone, share)| seen.place * (fight.bones[bone].translation - share * seen.jerk));
                    if let Some(last) = last.filter(|_| stuck > 0.0) {
                        for (most, (at, last)) in most.iter_mut().zip(at.into_iter().zip(last)) {
                            *most = most.max(at.distance(last) * rate);
                        }
                    }
                    last = Some(at);
                    // Whoever falls gets fast soon, and moves as a whole then.
                    if later > if ends.is_some() { 0.1 } else { 0.5 } {
                        break;
                    }
                }
                assert!(later > 0.0, "round {round}: stuck for {stuck} s");
            }
            println!(
                "{rate} pictures a second: hull {:.1} m/s, claw {:.1} m/s at most",
                most[0], most[1]
            );
            assert!(
                most[0] < 1.25 * RUNS && most[1] < RUNS + SWINGS,
                "hull and claw move at up to {most:.1?} m/s at {rate} pictures a second"
            );
        }
    }

    /// Runs into a trunk, and then something happens to it.
    fn crashed(then: impl Fn(&mut Now)) -> (Drill, Vec<Transform>, Vec<Signs>) {
        let solids = Solids::new(120.0, 61, |_, _| 0.0, vec![trunk(0.0, -1.7, 1.0)], Vec::new());
        let attack = &species(KIND).attacks[0];
        let (mut drill, mut bones) = (Drill::default(), bind());
        let mut signs = Vec::new();
        for frame in 0..110 {
            let ran = frame as f32 / 60.0;
            let is_over = ran > 0.5;
            let mut now = Now {
                velocity: if is_over { Vec3::ZERO } else { Vec3::NEG_Z * 11.0 },
                mood: if is_over { Mood::Recover } else { Mood::Strike(0) },
                share: if is_over { (ran - 0.5) / 2.4 } else { ran / 1.3 },
                attack: Some((0, attack)),
                solids: Some(&solids),
                ..Now::calm(Transform::from_xyz(0.0, 0.0, (0.5 - ran).max(0.0) * 11.0), ran)
            };
            if ran > 0.9 {
                then(&mut now);
            }
            let sign = drill.pose(&now, &mut bones);
            if ran > 0.9 {
                signs.push(sign);
            }
        }
        (drill, bones, signs)
    }

    #[test]
    fn whoever_is_stunned_while_the_drill_is_stuck_hangs_on_it() {
        let (heaves, bones, _) = crashed(|_| ());
        assert!(heaves.hole.is_some() && tip(&bones).z < -0.8);
        let (drill, bones, signs) = crashed(|now| now.is_stunned = true);
        assert!(drill.hole.is_some() && tip(&bones).z < -0.8, "{:?}", tip(&bones));
        assert!(drill.spin.1.abs() < 2.0, "the drill turns at {}", drill.spin.1);
        assert!(drill.press < heaves.press, "the foot still pushes: {}", drill.press);
        let dark = signs.iter().filter(|signs| signs.glow < 0.2).count();
        assert!(
            (5..signs.len() - 5).contains(&dark),
            "the lamp does not flicker: {dark} of {}",
            signs.len()
        );
    }

    #[test]
    fn whoever_is_defeated_while_the_drill_is_stuck_falls() {
        let (drill, bones, signs) = crashed(|now| (now.down, now.mood) = (Some(now.age - 0.9), Mood::Reel));
        assert!(drill.hole.is_none());
        assert_eq!(signs.iter().filter(|signs| signs.thud.is_some()).count(), 1);
        let hull = bones[HULL].rotation * Vec3::Y;
        assert!(hull.y < 0.3, "it still stands: {hull}");
    }

    /// A steep slope stops it too.
    #[test]
    fn a_rock_holds_the_drill_as_a_trunk_does() {
        for rate in [30.0, 60.0, 144.0] {
            let mut fight = Fight::new(Vec::new(), vec3(0.0, 0.0, -9.0), rate);
            let wall = |_: f32, z: f32| if z < -13.0 { 9.0 } else { 0.0 };
            fight.app.world_mut().resource_mut::<Realm>().solids =
                Solids::new(120.0, 121, wall, Vec::new(), Vec::new());
            let mut stuck = 0;
            for frame in 0..(12.0 * rate) as i32 {
                fight.heroes(|conditions| conditions.untouchable = 1e3);
                let seen = fight.picture(frame as f32 / rate);
                if fight.drill.hole.is_some() {
                    stuck += 1;
                    let tip = seen.place * tip(&fight.bones);
                    assert!(tip.z < -12.0 && tip.y > 0.3, "the tip is at {tip:.2}");
                } else if stuck > 0 {
                    break;
                }
            }
            let seconds = stuck as f32 / rate;
            assert!(
                (1.9..2.4).contains(&seconds),
                "{seconds} s in the rock at {rate} pictures a second"
            );
        }
    }

    /// Without a trunk it stands open only for a moment, and nothing holds it.
    #[test]
    fn a_charge_that_meets_nothing_ends_without_a_hole() {
        for rate in [30.0, 60.0, 144.0] {
            let mut fight = Fight::new(Vec::new(), vec3(0.0, 0.0, -9.0), rate);
            let (mut charges, mut was_running) = (0, false);
            for frame in 0..(12.0 * rate) as i32 {
                fight.heroes(|conditions| conditions.untouchable = 1e3);
                let seen = fight.picture(frame as f32 / rate);
                let runs = seen.mood == Mood::Strike(0);
                charges += i32::from(was_running && !runs);
                was_running = runs;
                assert!(
                    fight.drill.hole.is_none(),
                    "{:?} at {rate} pictures a second",
                    seen.mood
                );
            }
            assert!(charges > 0, "it never ran at {rate} pictures a second");
        }
    }

    /// A whole fight with somebody who hits back: warned, hurt, staggered and defeated.
    #[test]
    fn it_wins_and_loses_fights_between_trunks() {
        let mut rng = Rng::new(6, "trunks");
        let trunks: Vec<Capsule> = (0..60)
            .map(|_| {
                let at = rng.heading() * rng.range(4.0, 30.0);
                trunk(at.x, at.z - 9.0, rng.range(0.3, 1.0))
            })
            .collect();
        for round in 0..3 {
            let mut fight = Fight::new(trunks.clone(), vec3(0.0, 0.0, -9.0), 60.0);
            let (mut life, mut hurt) = (10_000.0, 0);
            let mut furthest = 0.0_f32;
            let mut moods = std::collections::BTreeMap::new();
            for frame in 0..60 * 25 {
                // The hero runs around, and stops for breath now and then.
                let seconds = frame as f32 / 60.0;
                let turn = seconds * 0.6 + round as f32;
                let speed = if seconds % 8.0 < 4.0 { 4.0 } else { 0.0 };
                fight.app.world_mut().resource_mut::<Errand>().go = vec3(turn.cos(), 0.0, turn.sin()) * speed;
                let seen = fight.picture(frame as f32 / 60.0);
                *moods.entry(format!("{:?}", seen.mood)).or_insert(0) += 1;
                let world = fight.app.world_mut();
                let now = world
                    .query_filtered::<&Life, With<Hero>>()
                    .single(world)
                    .map_or(0.0, |life| life.now);
                hurt += i32::from(now < life);
                life = now;
                for bone in &fight.bones {
                    assert!(bone.is_finite() && bone.rotation.is_normalized(), "{bone:?}");
                    furthest = furthest.max(bone.translation.length());
                }
            }
            println!("round {round}: hit {hurt} times, a bone {furthest} m from the middle, {moods:?}");
            assert!(hurt >= 2, "it hits a hero who runs and rests {hurt} times in 25 s");
            assert!(furthest < 2.9, "a bone is {furthest} m away from the middle");
            // One blow that is too much for it.
            let foe = fight.foe;
            let world = fight.app.world_mut();
            world.write_message(Strike {
                to: foe,
                by: None,
                harm: ts_contracts::Harm::Blunt,
                damage: 1e6,
                push: Vec3::ZERO,
                stun: 0.0,
                at: Vec3::Y,
            });
            fight.app.update();
            fight.app.update();
            let world = fight.app.world_mut();
            assert!(!world.resource::<Messages<Defeat>>().is_empty(), "nobody was defeated");
            assert!(world.get::<Foe>(foe).is_some_and(Foe::is_down));
        }
    }
}
