//! Troll di Fango: 2.8 m of muscles, mud and moss, with arms down to the knees.

use std::f32::consts::PI;

use bevy::prelude::*;
use ts_ai::{Form, Mood};
use ts_core::Rng;
use ts_enemies::clay::{Clay, Spot};
use ts_enemies::maths::{self, about_x, about_y, about_z};
use ts_enemies::noise::{self, layers, step};
use ts_enemies::rig::{Model, Motion, Now, Signs, ease};
use ts_enemies::shape::{Hold, Look, Ring, Shape};
use ts_enemies::skin::Grain;

use super::troll_frame::{
    self as frame, ARMS, BELLY, Build, CHEST, DAZED, Frame, Goal, HEAD, HIPS, JAW, Key, LEGS, REEL, sign, tuft,
};

/// Mud in the right hand. It is there only while it is thrown.
const MUD: usize = frame::BONES;
const BONES: usize = frame::BONES + 1;

const NECK: Vec3 = vec3(0.0, 2.12, -0.20);
const BUILD: Build = Build {
    pelvis: vec3(0.0, 1.02, 0.06),
    waist: vec3(0.0, 1.22, 0.05),
    ribs: vec3(0.0, 1.55, 0.06),
    neck: NECK,
    brow: vec3(0.0, 2.31, -0.52),
    chin: vec3(0.0, 2.17, -0.38),
    shoulder: vec3(0.60, 2.02, 0.02),
    hip: vec3(0.25, 1.0, 0.06),
    stance: vec3(0.36, 0.0, -0.02),
    reach: vec3(1.28, 1.10, -0.16),
    upper_arm: 0.64,
    forearm: 0.64,
    palm: 0.17,
    thigh: 0.48,
    shin: 0.46,
    ankle: 0.13,
    back: 0.44,
    grows: 1.0,
    stride: 0.85,
};

fn bind() -> Vec<Transform> {
    let mut bones = BUILD.bind(1);
    bones[MUD] = Transform::from_translation(palm(&bones));
    bones
}

/// Inside the right hand.
fn palm(bones: &[Transform]) -> Vec3 {
    bones[ARMS[0] + 2] * vec3(0.0, 0.19, 0.13)
}

fn skin(at: Vec3) -> f32 {
    // Lumps, folds and lots of small warts.
    let lumps = 0.026 * layers(at * 4.5, 3);
    let folds = 0.014 * noise::noise(vec3(at.x * 3.0, at.y * 17.0 + 2.0 * noise::noise(at * 4.0), at.z * 3.0));
    let warts = 0.02 * step(0.45, 0.8, noise::noise(at * 13.0));
    lumps + folds + warts
}

fn clay(bones: &[Transform]) -> Clay {
    let mut clay = Clay::new(0.10, skin);
    let q = about_x;
    // Trunk: a heavy belly under a broad, hunched back.
    clay.egg(HIPS, vec3(0.0, 1.03, 0.08), vec3(0.42, 0.25, 0.32), Quat::IDENTITY)
        .egg(BELLY, vec3(0.0, 1.30, -0.09), vec3(0.47, 0.37, 0.43), Quat::IDENTITY)
        .egg(CHEST, vec3(0.0, 1.78, 0.06), vec3(0.58, 0.40, 0.38), q(-0.25))
        .egg(CHEST, vec3(0.0, 2.05, 0.20), vec3(0.46, 0.24, 0.27), q(-0.4));
    clay.limb(CHEST, vec3(0.0, 2.02, 0.05), NECK + vec3(0.0, 0.03, -0.06), 0.27, 0.19);
    for s in [1.0, -1.0] {
        // Breast, broad back muscle, flank and neck.
        clay.egg(
            CHEST,
            vec3(0.24 * s, 1.80, -0.24),
            vec3(0.25, 0.19, 0.13),
            about_z(0.25 * s),
        )
        .melting(0.05);
        clay.muscle(
            CHEST,
            vec3(0.50 * s, 1.92, 0.16),
            vec3(0.28 * s, 1.36, 0.22),
            [0.18, 0.20, 0.12],
            0.4,
        )
        .melting(0.06);
        clay.limb(
            CHEST,
            vec3(0.10 * s, 2.24, -0.04),
            vec3(0.50 * s, 2.13, 0.08),
            0.15,
            0.17,
        )
        .melting(0.05);
        clay.egg(HIPS, vec3(0.20 * s, 0.98, 0.26), vec3(0.20, 0.21, 0.17), Quat::IDENTITY)
            .melting(0.05);
    }
    // Knobs of the spine.
    for i in 0..7 {
        let share = i as f32 / 6.0;
        let at = vec3(
            0.0,
            1.25 + 0.95 * share,
            0.40 + 0.09 * maths::sin(share * PI) - 0.10 * share * share,
        );
        let owner = if share < 0.25 { BELLY } else { CHEST };
        clay.egg(owner, at, vec3(0.075, 0.06, 0.06), Quat::IDENTITY)
            .melting(0.08);
    }
    for index in 0..2 {
        let s = sign(index);
        let [upper, fore, hand, fingers] = [0, 1, 2, 3].map(|part| bones[ARMS[index] + part]);
        let on = |bone: Transform, x: f32, y: f32, z: f32| bone * vec3(x * s, y, z);
        let first = ARMS[index];
        // Shoulder, biceps and triceps.
        clay.egg(first, on(upper, 0.0, 0.05, 0.0), vec3(0.21, 0.23, 0.22), upper.rotation)
            .melting(0.08);
        clay.muscle(
            first,
            on(upper, 0.0, 0.12, 0.05),
            on(upper, 0.0, 0.58, 0.03),
            [0.12, 0.155, 0.10],
            0.45,
        )
        .melting(0.05);
        clay.muscle(
            first,
            on(upper, 0.0, 0.10, -0.06),
            on(upper, 0.0, 0.62, -0.05),
            [0.13, 0.14, 0.10],
            0.4,
        )
        .melting(0.05);
        // The forearm is thicker than the upper arm.
        clay.muscle(
            first + 1,
            on(fore, 0.04, 0.0, 0.0),
            on(fore, 0.0, 0.62, 0.0),
            [0.13, 0.185, 0.115],
            0.32,
        )
        .melting(0.07);
        clay.muscle(
            first + 1,
            on(fore, -0.07, 0.03, 0.02),
            on(fore, -0.02, 0.5, 0.0),
            [0.08, 0.12, 0.07],
            0.35,
        )
        .melting(0.05);
        // Hand, three thick fingers and a thumb. In the space of the hand Z is the palm side.
        clay.egg(
            first + 2,
            on(hand, 0.0, 0.10, 0.0),
            vec3(0.135, 0.14, 0.085),
            hand.rotation,
        )
        .melting(0.05);
        for (i, x) in [-0.095, 0.0, 0.095].into_iter().enumerate() {
            let length = [0.26, 0.29, 0.25][i];
            let root = on(fingers, x, 0.0, 0.0);
            let knuckle = on(fingers, x * 1.2, 0.52 * length, 0.025);
            let tip = on(fingers, x * 1.25, length, 0.07);
            clay.limb(first + 3, root, knuckle, 0.058, 0.052).melting(0.02);
            clay.limb(first + 3, knuckle, tip, 0.053, 0.042).melting(0.012);
        }
        let thumb = [(-0.10, 0.03, 0.03), (-0.19, 0.13, 0.08), (-0.18, 0.23, 0.12)].map(|(x, y, z)| on(hand, x, y, z));
        clay.limb(first + 2, thumb[0], thumb[1], 0.066, 0.056).melting(0.025);
        clay.limb(first + 2, thumb[1], thumb[2], 0.055, 0.042).melting(0.012);

        let [thigh, shin, foot] = [0, 1, 2].map(|part| bones[LEGS[index] + part]);
        let first = LEGS[index];
        clay.muscle(
            first,
            on(thigh, 0.02, 0.0, 0.0),
            on(thigh, 0.0, 0.48, 0.0),
            [0.21, 0.22, 0.145],
            0.35,
        )
        .melting(0.08);
        clay.muscle(
            first + 1,
            on(shin, 0.0, 0.0, 0.0),
            on(shin, 0.0, 0.44, 0.0),
            [0.145, 0.16, 0.115],
            0.35,
        )
        .melting(0.06);
        clay.muscle(
            first + 1,
            on(shin, 0.0, 0.05, -0.07),
            on(shin, 0.0, 0.36, -0.05),
            [0.07, 0.11, 0.06],
            0.35,
        )
        .melting(0.05);
        clay.egg(
            first + 2,
            on(foot, 0.0, -0.045, -0.06),
            vec3(0.15, 0.085, 0.21),
            Quat::IDENTITY,
        )
        .melting(0.05);
        for x in [-0.09, 0.0, 0.09] {
            clay.limb(
                first + 2,
                on(foot, x, -0.06, -0.20),
                on(foot, x * 1.3, -0.075, -0.31),
                0.062,
                0.05,
            )
            .melting(0.015);
        }
    }
    // The head hangs forward between the shoulders: low skull, heavy brow, broad nose, huge jaw.
    clay.egg(HEAD, vec3(0.0, 2.34, -0.30), vec3(0.20, 0.17, 0.22), q(0.2))
        .melting(0.06);
    clay.limb(
        HEAD,
        vec3(-0.135, 2.355, -0.475),
        vec3(0.135, 2.355, -0.475),
        0.062,
        0.062,
    )
    .melting(0.035);
    clay.egg(HEAD, vec3(0.0, 2.24, -0.44), vec3(0.155, 0.10, 0.12), Quat::IDENTITY)
        .melting(0.04);
    clay.limb(HEAD, vec3(0.0, 2.33, -0.52), vec3(0.0, 2.255, -0.60), 0.034, 0.056)
        .melting(0.03);
    clay.egg(JAW, vec3(0.0, 2.12, -0.42), vec3(0.185, 0.085, 0.19), q(-0.15))
        .melting(0.025);
    clay.limb(JAW, vec3(-0.09, 2.10, -0.56), vec3(0.09, 2.10, -0.56), 0.065, 0.065)
        .melting(0.03);
    for s in [1.0, -1.0] {
        clay.egg(
            HEAD,
            vec3(0.055 * s, 2.245, -0.60),
            vec3(0.036, 0.03, 0.035),
            Quat::IDENTITY,
        )
        .melting(0.02);
        clay.egg(
            HEAD,
            vec3(0.15 * s, 2.25, -0.40),
            vec3(0.06, 0.055, 0.07),
            Quat::IDENTITY,
        )
        .melting(0.03);
        clay.limb(
            JAW,
            vec3(0.16 * s, 2.20, -0.30),
            vec3(0.15 * s, 2.10, -0.45),
            0.065,
            0.06,
        )
        .melting(0.04);
        // Torn ears.
        clay.egg(
            HEAD,
            vec3(0.27 * s, 2.36, -0.22),
            vec3(0.115, 0.06, 0.036),
            about_z(0.35 * s) * about_y(0.5 * s),
        )
        .melting(0.025);
        // Eye sockets and the corners of the mouth.
        clay.egg(
            HEAD,
            vec3(0.083 * s, 2.305, -0.545),
            vec3(0.052, 0.036, 0.055),
            Quat::IDENTITY,
        )
        .melting(0.02)
        .as_hole();
    }
    clay.egg(HEAD, vec3(0.0, 2.172, -0.58), vec3(0.15, 0.017, 0.12), Quat::IDENTITY)
        .melting(0.015)
        .as_hole();
    clay
}

/// Mud, wet at hands and feet and dried to plates elsewhere, and moss where rain falls.
fn paint(spot: &Spot) -> Look {
    let at = spot.at;
    let hide = Look::new([112, 96, 70], 0.8, 0.0);
    let olive = Look::new([86, 88, 56], 0.82, 0.0);
    let mud = Look::new([62, 45, 30], 0.60, 0.0);
    let dry = Look::new([128, 104, 76], 0.95, 0.0);
    let moss = Look::new([78, 94, 30], 0.95, 0.0);
    let patches = layers(at * 2.3, 3);
    let mut look = hide.mix(olive, step(-0.15, 0.3, patches));
    look = look.mix(dry, 0.65 * step(0.05, 0.35, layers(at * 5.0 + Vec3::splat(9.0), 3)));
    // Feet and hands have just come out of the swamp.
    let is_hand = [
        ARMS[0] + 1,
        ARMS[0] + 2,
        ARMS[0] + 3,
        ARMS[1] + 1,
        ARMS[1] + 2,
        ARMS[1] + 3,
    ]
    .contains(&spot.bone);
    let edge = 0.22 * layers(at * 6.0, 2);
    let wet = (1.0 - step(0.42, 0.85, at.y + edge)).max(if is_hand {
        1.0 - step(1.05, 1.42, at.y + edge)
    } else {
        0.0
    });
    look = look.mix(mud, 0.92 * wet);
    look = look.mix(mud, 0.7 * step(0.12, 0.4, layers(at * 3.1 + Vec3::splat(5.0), 3)));
    // Paler belly, dark lips and sockets.
    if spot.bone == HEAD || spot.bone == JAW {
        look = look.mix(
            Look::new([58, 40, 32], 0.55, 0.0),
            0.8 * (1.0 - step(0.25, 0.7, spot.open)),
        );
    }
    let growth = step(0.25, 0.75, spot.normal.y + 0.35 * layers(at * 5.0, 2)) * step(1.35, 1.75, at.y);
    look = look.mix(
        moss,
        0.9 * growth * step(-0.2, 0.15, layers(at * 2.6 + Vec3::splat(1.0), 3)),
    );
    look.shaded(0.22 + 0.78 * spot.open)
}

/// The skin: trunk and limbs in coarse cells, head, hands and feet in fine ones.
fn flesh(clay: &Clay) -> Shape {
    let mut shape = Shape::default();
    let soft = 0.14;
    let mut cast = |low: Vec3, high: Vec3, cell: f32, soft: f32| clay.cast(&mut shape, low, high, cell, soft, paint);
    cast(vec3(-0.86, 0.42, -0.62), vec3(0.86, 2.02, 0.70), 0.118, soft);
    cast(vec3(-0.86, 2.02, 0.0), vec3(0.86, 2.50, 0.70), 0.105, soft);
    cast(vec3(-0.40, 2.02, -0.76), vec3(0.40, 2.62, 0.0), 0.053, 0.06);
    for sign in [1.0, -1.0] {
        let mirror = |from: f32, to: f32| if sign > 0.0 { (from, to) } else { (-to, -from) };
        let (left, right) = mirror(0.40, 0.86);
        cast(vec3(left, 2.02, -0.62), vec3(right, 2.50, 0.0), 0.105, soft);
        let (left, right) = mirror(0.86, 1.14);
        cast(vec3(left, 0.95, -0.62), vec3(right, 2.20, 0.36), 0.097, soft);
        let (left, right) = mirror(1.14, 1.70);
        cast(vec3(left, 0.60, -0.62), vec3(right, 1.80, 0.36), 0.070, 0.05);
        let (left, right) = mirror(0.10, 0.66);
        cast(vec3(left, -0.04, -0.46), vec3(right, 0.42, 0.32), 0.082, 0.08);
    }
    shape
}

pub fn model() -> Model {
    let bind = bind();
    let clay = clay(&bind);
    let mut shape = flesh(&clay);
    details(&mut shape, &clay, &bind);
    Model {
        shape,
        grain: 1.15,
        bind,
        missile: Some(mud()),
        splash: Some(splash()),
    }
}

/// Eyes, teeth, claws, a mane of moss, roots and mushrooms.
fn details(shape: &mut Shape, clay: &Clay, bind: &[Transform]) {
    let mut rng = Rng::new(11, "troll");
    let head = Hold::by(HEAD);
    let bone = Look::new([188, 166, 118], 0.45, 0.0);
    for s in [1.0, -1.0] {
        shape.ball(vec3(0.080 * s, 2.302, -0.505), 0.034, 10, head, |out| {
            if out.z < -0.80 {
                Look::glowing([255, 200, 90], 0.95)
            } else {
                Look::new([40, 24, 12], 0.15, 0.0)
            }
        });
        // Tusks of the lower jaw, one broken, and smaller teeth.
        let high = if s > 0.0 { 0.20 } else { 0.13 };
        let from = vec3(0.115 * s, 2.13, -0.585);
        shape.horn(
            from,
            from + vec3(0.035 * s, high, -0.035),
            0.030,
            vec3(0.03 * s, 0.0, -0.03),
            7,
            bone,
            Hold::by(JAW),
        );
        for x in [0.035, 0.072] {
            let from = vec3(x * s, 2.14, -0.615);
            shape.horn(
                from,
                from + vec3(0.0, 0.05, -0.008),
                0.013,
                Vec3::ZERO,
                4,
                bone,
                Hold::by(JAW),
            );
            let from = vec3((x + 0.016) * s, 2.20, -0.585);
            shape.horn(from, from - Vec3::Y * 0.045, 0.012, Vec3::ZERO, 4, bone, head);
        }
    }
    let nail = Look::new([54, 44, 34], 0.35, 0.0);
    for index in 0..2 {
        let s = sign(index);
        let fingers = bind[ARMS[index] + 3];
        for (i, x) in [-0.095, 0.0, 0.095].into_iter().enumerate() {
            let length = [0.26, 0.29, 0.25][i];
            let from = fingers * vec3(1.25 * x * s, length + 0.005, 0.055);
            let to = fingers * vec3(1.3 * x * s, length + 0.095, 0.115);
            shape.horn(from, to, 0.026, Vec3::ZERO, 4, nail, Hold::by(ARMS[index] + 3));
            let foot = bind[LEGS[index] + 2] * vec3(1.3 * x * s, -0.07, -0.34);
            shape.horn(
                foot,
                foot + vec3(0.0, -0.035, -0.075),
                0.026,
                Vec3::Y * 0.012,
                4,
                nail,
                Hold::by(LEGS[index] + 2),
            );
        }
    }
    // Moss hangs from the shoulders, the back of the head and the forearms.
    let moss = Look::new([82, 98, 38], 0.95, 0.0);
    let skin = shape.points.len();
    let mut tufts = 0;
    while tufts < 170 {
        let point = shape.points[rng.below(skin)];
        let is_arm = (ARMS[0]..LEGS[0]).contains(&usize::from(point.hold.bones[0]));
        if point.at.y < 1.05 || (point.normal.y < 0.2 && !(is_arm && point.normal.y > -0.1)) || point.at.z < -0.42 {
            continue;
        }
        tufts += 1;
        tuft(shape, &mut rng, &point, moss);
    }
    // Roots wind around the trunk like a belt and over one shoulder.
    let root = Look::new([78, 56, 36], 0.9, 0.0);
    for (from, to, height) in [(0.0, 1.0, 1.08), (0.15, 0.95, 1.15)] {
        let mut rings: Vec<Ring> = Vec::new();
        for i in 0..=22 {
            let turn = (from + (to - from) * i as f32 / 22.0) * 2.0 * PI + height * 4.0;
            let y = height + 0.05 * maths::sin(turn * 2.0 + height);
            let out = vec3(maths::cos(turn), 0.0, maths::sin(turn));
            let (at, normal) = clay.surface(vec3(0.0, y, 0.0) + out * 0.9, -out);
            rings.push(Ring {
                at: at + normal * 0.026,
                radius: 0.026 + 0.008 * maths::sin(turn * 3.0),
                hold: Hold::between(HIPS, BELLY, step(1.0, 1.25, y)),
            });
        }
        shape.tube(&rings, 5, |at, _, _| root.shaded(0.7 + 0.5 * layers(at * 14.0, 2)));
    }
    let mut rings: Vec<Ring> = Vec::new();
    for i in 0..=20 {
        let share = i as f32 / 20.0;
        // From the left hip over the breast to the right shoulder and down the back.
        let path = [
            vec3(-0.75, 1.15, -0.55),
            vec3(-0.1, 1.55, -0.95),
            vec3(0.42, 2.15, -0.55),
            vec3(0.45, 2.75, 0.15),
            vec3(0.15, 1.95, 0.95),
            vec3(-0.45, 1.3, 0.85),
        ];
        let along = share * 5.0;
        let index = (along as usize).min(4);
        let from = path[index].lerp(path[index + 1], along - index as f32);
        let (at, normal) = clay.surface(from, vec3(0.0, 1.6, 0.05).lerp(from, 0.15) - from);
        rings.push(Ring {
            at: at + normal * 0.024,
            radius: 0.024,
            hold: Hold::between(BELLY, CHEST, step(1.25, 1.6, at.y)),
        });
    }
    shape.tube(&rings, 5, |at, _, _| root.shaded(0.6 + 0.6 * layers(at * 14.0, 2)));
    // Mushrooms on the left shoulder.
    let cap = Look::new([176, 92, 44], 0.5, 0.0);
    let stem = Look::new([196, 176, 140], 0.8, 0.0);
    for (x, z, size) in [
        (-0.44, 0.20, 1.0),
        (-0.36, 0.27, 0.7),
        (-0.52, 0.28, 0.6),
        (-0.30, 0.12, 0.5),
    ] {
        let (at, normal) = clay.surface(vec3(x, 2.8, z), Vec3::NEG_Y);
        let up = (normal + Vec3::Y).normalize();
        let place = Transform::from_translation(at)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, up))
            .with_scale(Vec3::splat(size));
        let outline = [
            (-0.02, 0.016),
            (0.06, 0.013),
            (0.055, 0.055),
            (0.075, 0.06),
            (0.10, 0.042),
            (0.112, 0.0),
        ];
        shape.lathe(
            place,
            &outline.map(|(along, far)| vec2(along, far)),
            7,
            Hold::by(CHEST),
            |p| {
                if (p - at).dot(up) > 0.05 * size { cap } else { stem }
            },
        );
    }
    // The mud in the right hand.
    shape.add(&lump(0.42), palm(bind), 0.21, Hold::by(MUD));
}

/// A lump of wet earth, 1 m in radius, in cells of this size.
fn lump(cell: f32) -> Shape {
    let mut rng = Rng::new(5, "mud");
    let mut clay = Clay::new(0.10, |at| 0.13 * layers(at * 2.6, 3));
    clay.egg(0, Vec3::ZERO, vec3(0.62, 0.52, 0.70), Quat::IDENTITY);
    for i in 0..9 {
        let out = (rng.heading() + Vec3::Y * (0.25 * i as f32 - 1.0)).normalize();
        clay.egg(0, out * 0.6, Vec3::splat(rng.range(0.16, 0.34)), Quat::IDENTITY);
    }
    let wet = Look::new([60, 42, 26], 0.5, 0.0);
    let dry = Look::new([112, 84, 52], 0.9, 0.0);
    let mut shape = Shape::default();
    clay.cast(&mut shape, Vec3::splat(-1.1), Vec3::splat(1.1), cell, 0.1, |spot| {
        wet.mix(dry, step(-0.05, 0.4, layers(spot.at * 3.0, 3)))
            .shaded(0.25 + 0.75 * spot.open)
    });
    shape
}

/// What it throws: the lump with roots in it, and drops around it.
fn mud() -> Shape {
    let mut rng = Rng::new(6, "mud");
    let mut shape = lump(0.17);
    let root = Look::new([96, 72, 46], 1.0, 0.0);
    let drop = Look::new([70, 50, 32], 1.0, 0.0);
    for i in 0..8 {
        let out = (rng.heading() + Vec3::Y * rng.range(-0.8, 0.8)).normalize();
        if i < 3 {
            shape.horn(
                out * 0.5,
                out * rng.range(1.15, 1.45),
                0.07,
                rng.heading() * 0.2,
                5,
                root,
                Hold::by(0),
            );
        } else {
            shape.ball(
                out * rng.range(1.0, 1.35),
                rng.range(0.06, 0.14),
                6,
                Hold::by(0),
                |_| drop,
            );
        }
    }
    shape
}

/// What is left of it where it lands: a flat heap that has run in all directions.
fn splash() -> Shape {
    let mut rng = Rng::new(7, "splash");
    let mut shape = Shape::default();
    let mut drop = |at: Vec3, radius: f32| {
        shape.ball(at, radius, 8, Hold::by(0), |_| Look::new([46, 33, 22], 1.0, 0.0));
    };
    drop(Vec3::ZERO, 0.6);
    for _ in 0..13 {
        let away = rng.range(0.45, 0.95);
        drop(rng.heading() * away, rng.range(0.36, 0.46) * (1.15 - away));
    }
    shape
}

pub fn grain() -> Grain {
    let bends = noise::Tile::new(6, 3, 13);
    let cracks = noise::Cells::new(9, 5);
    let plates = noise::Tile::new(4, 3, 17);
    let holes = noise::Cells::new(46, 8);
    let wrinkles = noise::Tile::new(22, 3, 23);
    let mud = noise::Tile::new(9, 4, 29);
    let paint = move |at: Vec2| {
        // Dried mud that has cracked into plates, over wrinkled skin with pores.
        let bent = at + Vec2::splat(0.03) * bends.at(at);
        let (near, next) = cracks.at(bent);
        let crack = 1.0 - step(0.02, 0.12, next - near);
        let crack = crack * step(-0.1, 0.25, plates.at(at));
        let (pore, _) = holes.at(at);
        let pores = 1.0 - step(0.12, 0.34, pore);
        let wrinkle = wrinkles.at(vec2(at.x * 0.6 + bent.x * 0.4, at.y));
        let clumps = mud.at(at);
        let light = 0.80 + 0.22 * clumps + 0.12 * wrinkle - 0.42 * crack - 0.2 * pores;
        let color = vec3(1.0, 0.97, 0.92) * light.clamp(0.2, 1.0);
        (color, 0.5 * clumps + 0.35 * wrinkle - 0.8 * crack - 0.3 * pores)
    };
    Grain {
        paint: Box::new(paint),
        relief: 3.2,
    }
}

const REST: Key = Key {
    hands: [vec3(0.86, 0.92, -0.26), vec3(-0.86, 0.92, -0.26)],
    lean: 0.10,
    twist: 0.0,
    low: 0.0,
    curl: 0.75,
};

const PULL: Key = Key {
    hands: [vec3(1.12, 2.25, 0.62), vec3(-0.55, 1.45, -0.85)],
    lean: -0.05,
    twist: -0.75,
    low: 0.06,
    curl: 1.5,
};
const HIT: Key = Key {
    hands: [vec3(0.15, 1.30, -1.45), vec3(-0.98, 1.35, 0.25)],
    lean: 0.42,
    twist: 0.45,
    low: 0.14,
    curl: 1.6,
};
const THROUGH: Key = Key {
    hands: [vec3(-0.85, 1.05, -0.95), vec3(-1.05, 1.15, 0.4)],
    lean: 0.45,
    twist: 0.95,
    low: 0.18,
    curl: 1.6,
};
const LIFT: Key = Key {
    hands: [vec3(0.36, 3.12, 0.12), vec3(-0.36, 3.12, 0.12)],
    lean: -0.28,
    twist: 0.0,
    low: -0.05,
    curl: 1.6,
};
const SLAM: Key = Key {
    hands: [vec3(0.34, 0.34, -1.22), vec3(-0.34, 0.34, -1.22)],
    lean: 1.0,
    twist: 0.0,
    low: 0.34,
    curl: 1.6,
};
const SCOOP: Key = Key {
    hands: [vec3(0.80, 0.24, -0.62), vec3(-0.75, 1.15, -0.45)],
    lean: 0.85,
    twist: -0.35,
    low: 0.36,
    curl: 0.9,
};
const AIM: Key = Key {
    hands: [vec3(0.98, 2.62, 0.55), vec3(-0.75, 1.75, -0.95)],
    lean: -0.22,
    twist: -0.65,
    low: 0.0,
    curl: 0.9,
};
const TOSS: Key = Key {
    hands: [vec3(0.42, 2.35, -1.02), vec3(-0.9, 1.15, 0.2)],
    lean: 0.45,
    twist: 0.4,
    low: 0.05,
    curl: 0.2,
};
const ROAR: Key = Key {
    hands: [vec3(1.25, 1.35, -0.1), vec3(-1.25, 1.35, -0.1)],
    lean: -0.15,
    twist: 0.0,
    low: 0.05,
    curl: 0.4,
};
pub struct Troll {
    frame: Frame,
    mud: f32,
    /// How much of its strike was over in the picture before.
    struck: f32,
}

impl Default for Troll {
    fn default() -> Self {
        Self {
            frame: Frame::new(REST),
            mud: 0.0,
            struck: 0.0,
        }
    }
}

impl Motion for Troll {
    fn bones(&self) -> usize {
        BONES
    }

    fn pose(&mut self, now: &Now, bones: &mut [Transform]) -> Signs {
        let form = now.attack.map(|(_, attack)| attack.form);
        let mut signs = Signs {
            glow: 1.0 + 0.1 * (now.age * 1.9).sin(),
            ..default()
        };
        let is_slam = matches!(form, Some(Form::Swipe { arc }) if arc > 2.0);
        let mut goal = Goal {
            key: REST,
            rate: 7.0,
            jaw: 0.06 + 0.04 * (now.age * 1.6).sin(),
        };
        let mut mud = 0.0;
        if !matches!(now.mood, Mood::Strike(_)) {
            self.struck = 0.0;
        }
        match now.mood {
            Mood::Windup(_) => {
                (goal.jaw, goal.rate) = (0.55, 11.0);
                signs.glow = 1.4 + 2.2 * now.share;
                goal.key = match form {
                    Some(Form::Throw { .. }) => {
                        mud = step(0.3, 0.42, now.share);
                        Key::along(&[(0.0, REST), (0.36, SCOOP), (0.48, SCOOP), (0.95, AIM)], now.share)
                    }
                    _ if is_slam => Key::along(&[(0.0, REST), (0.25, ROAR), (0.75, LIFT)], now.share),
                    _ => Key::along(&[(0.0, REST), (0.65, PULL)], now.share),
                };
            }
            Mood::Strike(_) => {
                (goal.jaw, goal.rate) = (0.4, 30.0);
                goal.key = match form {
                    Some(Form::Throw { .. }) => {
                        mud = if now.share < 0.35 { 1.0 } else { 0.0 };
                        Key::along(&[(0.0, AIM), (0.38, TOSS), (0.7, TOSS), (1.0, REST)], now.share)
                    }
                    _ if is_slam => Key::along(&[(0.0, LIFT), (0.33, SLAM), (0.75, SLAM), (1.0, REST)], now.share),
                    _ => Key::along(&[(0.0, PULL), (0.35, HIT), (0.6, THROUGH), (1.0, REST)], now.share),
                };
                // Once, however many pictures show this moment.
                if is_slam && self.struck < 0.33 && now.share >= 0.33 {
                    signs.thud = Some((now.place * vec3(0.0, 0.0, -1.2), 0.8));
                }
                self.struck = now.share;
            }
            Mood::Recover => (goal.key, goal.jaw, goal.rate) = (REST.mix(DAZED, 0.5), 0.25, 5.0),
            Mood::Reel => (goal.key, goal.jaw, goal.rate) = (REEL, 0.45, 13.0),
            _ => {}
        }
        self.frame.succumb(&BUILD, now, DAZED, &mut goal, &mut signs);
        ease(&mut self.mud, mud, 25.0, now.delta);
        self.frame.stand(&BUILD, now, &goal, &mut signs, bones);
        bones[MUD] = Transform::from_translation(palm(bones)).with_scale(Vec3::splat(self.mud.max(0.001)));
        BUILD.lay_down(now, bones);
        signs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slam_shakes_the_ground_once_also_when_a_shock_holds_it_up() {
        let attacks = &ts_ai::species(ts_core::EnemyKind::TrollDiFango).attacks;
        let slam = attacks
            .iter()
            .position(|attack| matches!(attack.form, Form::Swipe { arc } if arc > 2.0));
        let index = slam.unwrap_or_else(|| panic!("no slam"));
        for rate in [30.0, 60.0, 144.0] {
            // The shock comes at every moment around the one in which the fists land.
            for held in 28..40 {
                let mut troll = Troll::default();
                let mut bones = bind();
                let (mut frame, mut left, mut thuds) = (0.0, 0.18, 0);
                let mut share = 0.0;
                while share < 1.0 {
                    let now = Now {
                        delta: 1.0 / rate,
                        mood: Mood::Strike(index as u8),
                        share,
                        attack: Some((index as u8, &attacks[index])),
                        ..Now::calm(Transform::default(), frame / rate)
                    };
                    let thud = troll.pose(&now, &mut bones).thud;
                    thuds += u32::from(thud.is_some_and(|(_, force)| force > 0.7));
                    frame += 1.0;
                    if share * 100.0 >= held as f32 && left > 0.0 {
                        left -= 1.0 / rate;
                    } else {
                        share += 1.0 / rate / attacks[index].lasts;
                    }
                }
                assert_eq!(thuds, 1, "{rate} pictures per second, held up at {held} %");
            }
        }
    }

    #[test]
    fn the_skin_has_no_holes() {
        let clay = clay(&bind());
        let holes = clay.holes(&flesh(&clay));
        assert!(holes.is_empty(), "{} holes: {holes:.2?}", holes.len());
    }
}
