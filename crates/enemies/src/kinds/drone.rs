//! Drone Segatore: a worn forestry machine with four rotors, one red eye and a circular saw.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use ts_ai::{Form, Mood};
use ts_core::Rng;
use ts_enemies::maths::{self, about_x, about_y, about_z};
use ts_enemies::noise::{self, layers, step};
use ts_enemies::rig::{Model, Motion, Now, Signs, ease};
use ts_enemies::shape::{Hold, Look, Point, Ring, Shape};
use ts_enemies::skin::Grain;

const HULL: usize = 0;
const EYE: usize = 1;
const ARM: usize = 2;
const SAW: usize = 3;
const ROTORS: usize = 4;
const CLAWS: [usize; 2] = [8, 9];
const BONES: usize = 10;

/// Middle of the hull, around which it tilts.
const HEART: Vec3 = vec3(0.0, 0.62, 0.06);
const SOCKET: Vec3 = vec3(0.0, 0.66, -0.36);
/// Hinge of the arm and axle of the saw.
const HINGE: Vec3 = vec3(0.0, 0.47, -0.14);
const AXLE: Vec3 = vec3(0.0, 0.30, -0.66);
const BLADE: f32 = 0.34;

fn rotor(index: usize) -> Vec3 {
    let (x, z) = [(1.0, -1.0), (-1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][index];
    vec3(0.52 * x, 0.72, 0.06 + 0.47 * z)
}

fn claw(sign: f32) -> Vec3 {
    vec3(0.20 * sign, 0.50, -0.30)
}

fn steel() -> Look {
    Look::new([112, 112, 108], 0.42, 0.85)
}

fn iron() -> Look {
    Look::new([52, 50, 48], 0.6, 0.6)
}

/// Rust where the noise says so, and grime below.
fn worn(look: Look, amount: f32) -> impl Fn(Vec3) -> Look {
    move |at| {
        let rust = Look::new([112, 54, 24], 0.92, 0.15);
        let share = step(0.22 - amount, 0.5 - amount, layers(at * 6.0 + Vec3::splat(3.0), 3));
        let grime = 0.75 + 0.35 * layers(at * 3.0, 2);
        look.mix(rust, share).shaded(grime)
    }
}

/// Yellow paint with black warning stripes on the flanks.
fn painted(at: Vec3) -> Look {
    let yellow = Look::new([196, 138, 28], 0.55, 0.05);
    let black = Look::new([24, 23, 22], 0.6, 0.05);
    let stripe = ((at.z + at.y) * 9.0).rem_euclid(1.0);
    let flank = step(0.17, 0.2, at.x.abs()) * step(-0.36, -0.33, at.z) * (1.0 - step(0.0, 0.04, at.z));
    let look = yellow.mix(black, flank * step(0.45, 0.5, stripe) * (1.0 - step(0.95, 1.0, stripe)));
    // Moss has settled on top.
    let moss = Look::new([68, 80, 32], 0.95, 0.0);
    let look = look.mix(
        moss,
        0.85 * step(0.77, 0.82, at.y) * step(0.0, 0.35, layers(at * 5.0, 3)),
    );
    worn(look, 0.12)(at)
}

pub fn model() -> Model {
    let mut shape = Shape::default();
    let hull = Hold::by(HULL);
    let at = Transform::from_translation;
    let one = Vec2::ONE;

    // The hull: a tapered body, a hood, a keel and cheeks around the eye.
    shape.slab(
        at(vec3(0.0, 0.64, 0.02)),
        vec3(0.23, 0.125, 0.36),
        0.05,
        vec2(0.72, 0.78),
        hull,
        painted,
    );
    shape.slab(
        at(vec3(0.0, 0.775, 0.10)),
        vec3(0.165, 0.055, 0.24),
        0.03,
        vec2(0.8, 0.6),
        hull,
        painted,
    );
    shape.slab(
        at(vec3(0.0, 0.50, 0.04)),
        vec3(0.14, 0.07, 0.26),
        0.03,
        vec2(0.7, 0.7),
        hull,
        worn(iron(), 0.1),
    );
    for sign in [1.0, -1.0] {
        let cheek = at(vec3(0.165 * sign, 0.65, -0.30)).with_rotation(about_y(0.32 * sign));
        shape.slab(cheek, vec3(0.045, 0.10, 0.14), 0.02, vec2(0.7, 0.6), hull, painted);
        // Side boxes with cooling ribs.
        shape.slab(
            at(vec3(0.255 * sign, 0.62, 0.17)),
            vec3(0.04, 0.075, 0.14),
            0.015,
            one,
            hull,
            worn(iron(), 0.05),
        );
        for i in 0..5 {
            let rib = at(vec3(0.30 * sign, 0.62, 0.07 + 0.05 * i as f32));
            shape.slab(rib, vec3(0.012, 0.065, 0.008), 0.003, one, hull, worn(steel(), 0.08));
        }
        // Exhausts, black inside.
        let pipe = at(vec3(0.10 * sign, 0.70, 0.34)).with_rotation(about_x(1.05));
        let outline = [
            (0.0, 0.045),
            (0.05, 0.05),
            (0.05, 0.042),
            (0.17, 0.042),
            (0.17, 0.052),
            (0.20, 0.052),
            (0.20, 0.036),
            (0.08, 0.034),
        ];
        shape.lathe(pipe, &outline.map(|(along, far)| vec2(along, far)), 12, hull, |p| {
            worn(iron(), 0.35)(p).shaded(if (p - pipe.translation).length() > 0.19 {
                0.35
            } else {
                1.0
            })
        });
        // Mandibles that hold the wood.
        let hold = Hold::by(CLAWS[usize::from(sign < 0.0)]);
        let root = claw(sign);
        let path = [
            root,
            root + vec3(0.10 * sign, -0.07, -0.14),
            root + vec3(0.10 * sign, -0.15, -0.34),
            root + vec3(0.01 * sign, -0.19, -0.50),
        ];
        let rings: Vec<Ring> = path
            .iter()
            .zip([0.034, 0.030, 0.024, 0.006])
            .map(|(at, radius)| Ring { at: *at, radius, hold })
            .collect();
        shape.tube(&rings, 6, |p, _, _| worn(steel(), 0.12)(p));
        for i in 0..3 {
            let from = path[1].lerp(path[3], 0.25 + 0.25 * i as f32);
            shape.horn(
                from,
                from + vec3(-0.055 * sign, -0.01, -0.02),
                0.014,
                Vec3::ZERO,
                4,
                steel(),
                hold,
            );
        }
        shape.lathe(
            at(root - Vec3::X * 0.03).with_rotation(about_z(-FRAC_PI_2)),
            &[vec2(0.0, 0.0), vec2(0.0, 0.045), vec2(0.06, 0.045), vec2(0.06, 0.0)],
            10,
            hold,
            worn(iron(), 0.1),
        );
        // Antennas.
        let foot = vec3(0.12 * sign, 0.80, 0.26);
        let rings = [
            (foot, 0.008),
            (foot + vec3(0.03 * sign, 0.18, 0.06), 0.005),
            (foot + vec3(0.07 * sign, 0.34, 0.16), 0.003),
        ];
        shape.tube(
            &rings.map(|(at, radius)| Ring { at, radius, hold: hull }),
            5,
            |p, _, _| worn(iron(), 0.0)(p),
        );
    }
    // Vents and handles on the hood, bolts along the seams.
    for i in 0..4 {
        let vent = at(vec3(0.0, 0.832, 0.02 + 0.055 * i as f32)).with_rotation(about_x(0.5));
        shape.slab(vent, vec3(0.10, 0.004, 0.022), 0.002, one, hull, worn(iron(), 0.1));
    }
    for i in 0..7 {
        for sign in [1.0, -1.0] {
            let z = -0.24 + 0.09 * i as f32;
            let wide = 0.23 * 0.72_f32.lerp(1.0, (z + 0.34) / 0.72);
            shape.ball(
                vec3((wide - 0.012) * sign, 0.745, z),
                0.013,
                6,
                hull,
                worn(steel(), 0.05),
            );
        }
    }

    // The eye in its socket.
    let ahead = at(SOCKET).with_rotation(about_x(-FRAC_PI_2));
    let ring = [
        (-0.10, 0.105),
        (0.02, 0.112),
        (0.05, 0.106),
        (0.055, 0.092),
        (0.02, 0.080),
        (0.0, 0.076),
    ];
    shape.lathe(
        ahead,
        &ring.map(|(along, far)| vec2(along, far)),
        20,
        Hold::by(EYE),
        worn(iron(), 0.05),
    );
    shape.ball(SOCKET + vec3(0.0, 0.0, 0.025), 0.08, 18, Hold::by(EYE), |out| {
        let ahead = -out.z;
        let glass = Look::new([14, 8, 8], 0.08, 0.0);
        // A bright pupil in a dim ring.
        if ahead > 0.93 {
            Look::glowing([255, 210, 190], 1.0)
        } else if ahead > 0.72 {
            Look::glowing([255, 90, 60], 0.35)
        } else {
            glass
        }
    });
    // A visor above it gives the machine an angry look.
    for sign in [1.0, -1.0] {
        let brow = at(SOCKET + vec3(0.065 * sign, 0.105, -0.045)).with_rotation(about_z(0.38 * sign));
        shape.slab(
            brow,
            vec3(0.085, 0.014, 0.075),
            0.006,
            vec2(0.8, 1.0),
            Hold::by(EYE),
            painted,
        );
    }

    // Rotors in their ducts.
    for index in 0..4 {
        let center = rotor(index);
        let inward = vec3(center.x.signum() * 0.17, 0.66, center.z * 0.45);
        for (lift, radius) in [(0.0, 0.034), (-0.05, 0.018)] {
            let way = (center - inward).with_y(0.0).normalize();
            let rings = [
                (inward, 1.25),
                (inward.lerp(center, 0.5) + Vec3::Y * 0.03, 1.0),
                (center - way * 0.2, 0.9),
            ];
            shape.tube(
                &rings.map(|(at, wide)| Ring {
                    at: at + Vec3::Y * lift,
                    radius: radius * wide,
                    hold: hull,
                }),
                7,
                |p, _, _| worn(iron(), 0.14)(p),
            );
        }
        let duct = [
            (-0.055, 0.205),
            (-0.06, 0.232),
            (0.0, 0.246),
            (0.05, 0.236),
            (0.058, 0.215),
            (0.0, 0.202),
            (-0.055, 0.205),
        ];
        shape.lathe(at(center), &duct.map(|(along, far)| vec2(along, far)), 22, hull, |p| {
            let turn = maths::atan2(p.x - center.x, p.z - center.z);
            let yellow = Look::new([188, 130, 28], 0.55, 0.05);
            let black = Look::new([26, 25, 24], 0.6, 0.05);
            // Eight stripes, and a little more: with exactly eight a border runs through two points, and the last digit decides their colour.
            let stripes = (turn / TAU * 8.04).rem_euclid(1.0);
            let look = if index < 2 && stripes < 0.5 { black } else { yellow };
            worn(look, 0.16)(p)
        });
        let hub = [(-0.05, 0.0), (-0.05, 0.03), (-0.01, 0.042), (0.03, 0.036), (0.05, 0.0)];
        shape.lathe(
            at(center),
            &hub.map(|(along, far)| vec2(along, far)),
            10,
            hull,
            worn(iron(), 0.1),
        );
        for i in 0..3 {
            let strut = about_y(i as f32 * TAU / 3.0 + 0.5);
            let bar = Transform::from_translation(center + strut * vec3(0.12, -0.045, 0.0)).with_rotation(strut);
            shape.slab(bar, vec3(0.095, 0.006, 0.009), 0.002, one, hull, worn(iron(), 0.1));
            let blade = about_y(i as f32 * TAU / 3.0);
            let wing = Transform::from_translation(center + blade * vec3(0.115, 0.012, 0.0))
                .with_rotation(blade * about_x(0.35));
            shape.slab(
                wing,
                vec3(0.08, 0.003, 0.026),
                0.001,
                one,
                Hold::by(ROTORS + index),
                |_| Look::new([38, 38, 40], 0.45, 0.3),
            );
        }
    }

    // The arm: a fork, a piston and the motor of the saw.
    let arm = Hold::by(ARM);
    let along = AXLE - HINGE;
    let tilt = Quat::from_rotation_arc(Vec3::NEG_Z, along.normalize());
    for sign in [1.0, -1.0] {
        let bar = Transform::from_translation(HINGE.midpoint(AXLE) + Vec3::X * (0.062 * sign)).with_rotation(tilt);
        shape.slab(
            bar,
            vec3(0.014, 0.038, 0.5 * along.length() + 0.03),
            0.008,
            vec2(1.0, 0.7),
            arm,
            |p| worn(Look::new([188, 130, 28], 0.55, 0.05), 0.18)(p),
        );
    }
    let piston = [
        (HINGE + vec3(0.0, 0.10, -0.02), 0.026),
        (HINGE.lerp(AXLE, 0.45) + Vec3::Y * 0.09, 0.026),
        (HINGE.lerp(AXLE, 0.46) + Vec3::Y * 0.088, 0.013),
        (HINGE.lerp(AXLE, 0.8) + Vec3::Y * 0.03, 0.013),
    ];
    shape.tube(
        &piston.map(|(at, radius)| Ring { at, radius, hold: arm }),
        8,
        |p, _, share| {
            if share > 0.5 { steel() } else { worn(iron(), 0.1)(p) }
        },
    );
    let cross = about_z(-FRAC_PI_2);
    let axis = |half: f32, far: f32| [vec2(-half, 0.0), vec2(-half, far), vec2(half, far), vec2(half, 0.0)];
    shape.lathe(
        at(HINGE).with_rotation(cross),
        &axis(0.10, 0.055),
        12,
        arm,
        worn(iron(), 0.12),
    );
    let motor = [
        (0.055, 0.0),
        (0.055, 0.085),
        (0.075, 0.095),
        (0.13, 0.095),
        (0.145, 0.08),
        (0.145, 0.0),
    ];
    shape.lathe(
        at(AXLE).with_rotation(cross),
        &motor.map(|(along, far)| vec2(along, far)),
        14,
        arm,
        worn(iron(), 0.1),
    );
    shape.lathe(
        at(AXLE).with_rotation(cross),
        &axis(0.085, 0.03),
        10,
        arm,
        worn(steel(), 0.0),
    );
    // The guard above the blade.
    let rim = |turn: f32, far: f32, x: f32| AXLE + vec3(x, maths::sin(turn) * far, maths::cos(turn) * far);
    const PARTS: usize = 9;
    for i in 0..PARTS {
        let turn = |i: usize| 0.35 + i as f32 / PARTS as f32 * 1.75;
        let (from, to) = (turn(i), turn(i + 1));
        let middle = 0.5 * (from + to);
        let place =
            Transform::from_translation(rim(middle, BLADE + 0.035, 0.0)).with_rotation(about_x(FRAC_PI_2 - middle));
        shape.slab(place, vec3(0.036, 0.008, 0.04), 0.003, one, arm, painted);
    }
    // A hose from the hull to the motor.
    let hose = [
        vec3(0.13, 0.55, -0.1),
        vec3(0.19, 0.38, -0.22),
        vec3(0.17, 0.27, -0.45),
        vec3(0.11, 0.30, -0.64),
    ];
    let rings: Vec<Ring> = (0..9)
        .map(|i| {
            let share = i as f32 / 8.0;
            let (a, b) = (hose[0].lerp(hose[1], share), hose[1].lerp(hose[2], share));
            let c = hose[2].lerp(hose[3], share);
            Ring {
                at: a.lerp(b, share).lerp(b.lerp(c, share), share),
                radius: 0.016,
                hold: Hold::between(HULL, ARM, step(0.1, 0.7, share)),
            }
        })
        .collect();
    shape.tube(&rings, 6, |_, _, _| Look::new([20, 19, 18], 0.7, 0.0));
    saw(&mut shape);
    // Vines have caught on it.
    let mut rng = Rng::new(9, "drone");
    for i in 0..3 {
        let from = vec3([0.21, -0.23, 0.05][i], [0.72, 0.56, 0.80][i], [0.28, 0.1, 0.33][i]);
        let mut at = from;
        let rings: Vec<Ring> = (0..7)
            .map(|k| {
                at += vec3(rng.range(-0.02, 0.02), -0.055, rng.range(-0.02, 0.03));
                Ring {
                    at,
                    radius: 0.009 - 0.001 * k as f32,
                    hold: hull,
                }
            })
            .collect();
        shape.tube(&rings, 5, |_, _, _| Look::new([70, 86, 34], 0.85, 0.0));
        for ring in rings.iter().skip(1) {
            leaf(&mut shape, &mut rng, ring.at, hull);
        }
    }

    let mut bind = vec![Transform::from_translation(HEART); BONES];
    bind[EYE] = at(SOCKET);
    bind[ARM] = at(HINGE);
    bind[SAW] = at(AXLE);
    for index in 0..4 {
        bind[ROTORS + index] = at(rotor(index));
    }
    for (i, sign) in [1.0, -1.0].into_iter().enumerate() {
        bind[CLAWS[i]] = at(claw(sign));
    }
    Model {
        shape,
        grain: 1.7,
        bind,
        missile: None,
        splash: None,
    }
}

/// The blade: a steel disc with hooked teeth, brighter where it cuts.
fn saw(shape: &mut Shape) {
    const TEETH: usize = 22;
    let hold = Hold::by(SAW);
    let place = |turn: f32, far: f32, x: f32| AXLE + vec3(x, maths::sin(turn) * far, maths::cos(turn) * far);
    let mut rng = Rng::new(2, "saw");
    for x in [0.006_f32, -0.006] {
        let normal = Vec3::X * x.signum();
        let mut rings: Vec<Vec<u32>> = Vec::new();
        for (far, tint, rough) in [(0.05, 70, 0.5), (0.17, 120, 0.42), (0.262, 104, 0.5), (0.29, 176, 0.25)] {
            rings.push(
                (0..TEETH)
                    .map(|i| {
                        let turn = i as f32 / TEETH as f32 * TAU;
                        // Streaks from the last cuts.
                        let shade = rng.range(0.75, 1.1);
                        let look = Look::new([tint, tint, tint - 6], rough, 0.9).shaded(shade);
                        shape.point(Point {
                            at: place(turn, far, x),
                            normal,
                            look,
                            hold,
                        })
                    })
                    .collect(),
            );
        }
        for pair in rings.windows(2) {
            for i in 0..TEETH {
                let next = (i + 1) % TEETH;
                shape.quad([pair[0][i], pair[0][next], pair[1][next], pair[1][i]]);
            }
        }
        let edge = &rings[3];
        for i in 0..TEETH {
            let turn = (i as f32 + 0.95) / TEETH as f32 * TAU;
            let look = Look::new([208, 208, 202], 0.2, 0.95);
            let tip = shape.point(Point {
                at: place(turn, BLADE + 0.012, x * 0.4),
                normal,
                look,
                hold,
            });
            shape.triangle([edge[i], edge[(i + 1) % TEETH], tip]);
        }
    }
    // Red paint on the hub.
    let cross = about_z(-FRAC_PI_2);
    let outline = [
        vec2(-0.016, 0.0),
        vec2(-0.016, 0.07),
        vec2(0.016, 0.07),
        vec2(0.016, 0.0),
    ];
    shape.lathe(
        Transform::from_translation(AXLE).with_rotation(cross),
        &outline,
        12,
        hold,
        |p| worn(Look::new([140, 34, 22], 0.5, 0.2), 0.1)(p),
    );
}

fn leaf(shape: &mut Shape, rng: &mut Rng, at: Vec3, hold: Hold) {
    let out = rng.heading();
    let across = out.cross(Vec3::Y) * 0.022;
    let normal = (Vec3::Y + out * 0.4).normalize();
    let look = Look::new([66, 98, 36], 0.7, 0.0).shaded(rng.range(0.6, 1.2));
    let corners = [
        at,
        at + out * 0.035 + across,
        at + out * 0.085 - Vec3::Y * 0.03,
        at + out * 0.035 - across,
    ];
    let ids = corners.map(|at| shape.point(Point { at, normal, look, hold }));
    shape.triangles.push([ids[0], ids[1], ids[2]]);
    shape.triangles.push([ids[0], ids[2], ids[3]]);
}

pub fn grain() -> Grain {
    let flakes = noise::Tile::new(7, 5, 21);
    let holes = noise::Tile::new(34, 3, 27);
    let streaks = noise::Tile::new(48, 2, 31);
    let scratches = noise::Tile::new(11, 2, 35);
    let dust = noise::Tile::new(80, 2, 5);
    let paint = move |at: Vec2| {
        // Scratched paint with flakes of rust and streaks where the rain ran down.
        let rust = step(0.12, 0.3, flakes.at(at));
        let pits = step(0.18, 0.34, holes.at(at));
        let streak = streaks.at(vec2(at.x, at.y * 0.15));
        let scratch = 1.0 - step(0.0, 0.035, scratches.at(at + vec2(0.3 * at.y, 0.0)).abs());
        let fine = dust.at(at);
        let paint = Vec3::splat((0.86 + 0.16 * streak + 0.08 * fine).clamp(0.0, 1.0));
        let color = paint.lerp(vec3(0.62, 0.36, 0.2) * (0.8 + 0.5 * fine), 0.85 * rust.max(0.7 * pits));
        let color = color.lerp(Vec3::splat(1.0), 0.35 * scratch * (1.0 - rust));
        (color, -0.35 * rust - 0.3 * pits - 0.12 * scratch + 0.12 * fine * rust)
    };
    Grain {
        paint: Box::new(paint),
        relief: 2.0,
    }
}

#[derive(Default)]
pub struct Drone {
    pitch: f32,
    roll: f32,
    lift: f32,
    lunge: f32,
    /// Angle and speed of the saw and of the rotors.
    saw: (f32, f32),
    rotors: (f32, f32),
    /// How far the arm is raised, and how far the mandibles are open.
    arm: f32,
    claws: f32,
    gaze: Vec2,
    tumble: f32,
    was_grounded: bool,
}

impl Motion for Drone {
    fn bones(&self) -> usize {
        BONES
    }

    fn pose(&mut self, now: &Now, bones: &mut [Transform]) -> Signs {
        let delta = now.delta;
        let velocity = now.own_velocity();
        let mut signs = Signs {
            glow: 1.0 + 0.25 * (now.age * 4.0).sin(),
            ..default()
        };
        // It leans into its flight.
        let mut pitch = (0.055 * velocity.z).clamp(-0.5, 0.35);
        let mut roll = (-0.06 * velocity.x).clamp(-0.5, 0.5);
        let (mut lift, mut lunge, mut arm, mut claws) = (0.0, 0.0, -0.1, 0.1);
        let (mut spin, mut rotors, mut rate) = (9.0, 62.0, 6.0);
        let mut shake = 0.004;
        let is_dive = matches!(now.attack, Some((_, attack)) if matches!(attack.form, Form::Dive { .. }));
        match now.mood {
            Mood::Windup(_) => {
                // Rears back while the saw howls.
                (pitch, lift, lunge) = (0.55, 0.22 * now.share, -0.3 * now.share);
                (arm, claws, spin, rate) = (0.85, 1.0, 20.0 + 45.0 * now.share, 7.0);
                shake = 0.006 + 0.014 * now.share;
                signs.glow = 1.8 + 3.0 * now.share * (0.7 + 0.3 * (now.age * 38.0).sin().signum());
            }
            Mood::Strike(_) if is_dive => {
                pitch = if now.share < 0.55 { -0.75 } else { 0.25 };
                (arm, claws, spin, rate, shake) = (0.05, 0.6, 65.0, 16.0, 0.015);
                signs.glow = 4.0;
            }
            Mood::Strike(_) => {
                let swing = (now.share * PI).sin();
                (pitch, lunge, roll) = (-0.45 * swing, 0.55 * swing, 0.7 * (now.share * TAU).sin());
                (arm, claws, spin, rate, shake) = (0.1, 0.3, 65.0, 20.0, 0.015);
                signs.glow = 4.0;
            }
            Mood::Recover => (arm, spin) = (-0.25, 5.0),
            Mood::Reel => (pitch, roll, shake, rate) = (0.5, 0.6 * now.blow.x.signum(), 0.03, 14.0),
            _ => {}
        }
        if now.is_stunned {
            // The motors stutter, the eye flickers.
            let flicker = noise::noise(vec3(now.age * 14.0, 0.0, 3.0));
            (spin, rotors, arm, claws) = (0.0, 16.0 + 18.0 * flicker, -0.45, 0.7);
            (pitch, roll, shake) = (0.2 * (now.age * 3.0).sin(), 0.35 * (now.age * 4.1).sin(), 0.02);
            signs.glow = if flicker > 0.1 { 1.2 } else { 0.08 };
            // Sparks fly from the hull now and then.
            if (now.age * 3.0).fract() < 3.0 * delta {
                signs.spark = Some(now.place * (HEART + vec3(0.2 * (now.age * 7.0).sin(), 0.1, 0.0)));
            }
        }
        if let Some(down) = now.down {
            (spin, rotors, arm, claws, rate, shake) = (0.0, 0.0, 1.35, 0.9, 5.0, 0.0);
            signs.glow = if down < 0.7 && noise::noise(vec3(now.age * 30.0, 0.0, 0.0)) > 0.0 {
                1.5
            } else {
                0.0
            };
            if !now.is_grounded {
                self.tumble += delta * 5.0;
            } else if !self.was_grounded {
                signs.thud = Some((now.place.translation, 0.4));
            }
            // It lies on its side with the saw in the air.
            (pitch, roll) = (-0.12, 0.5);
            lift = if now.is_grounded { -0.13 } else { 0.0 };
        }
        self.was_grounded = now.is_grounded;
        ease(&mut self.pitch, pitch, rate, delta);
        ease(&mut self.roll, roll, rate, delta);
        ease(&mut self.lift, lift, rate, delta);
        ease(&mut self.lunge, lunge, rate, delta);
        ease(&mut self.arm, arm, rate, delta);
        ease(&mut self.claws, claws, rate, delta);
        ease(&mut self.saw.1, spin, 3.5, delta);
        ease(&mut self.rotors.1, rotors, 3.0, delta);
        self.saw.0 = (self.saw.0 + self.saw.1 * delta) % TAU;
        self.rotors.0 = (self.rotors.0 + self.rotors.1 * delta) % TAU;

        let is_up = now.down.is_none();
        let hover = if is_up {
            0.035 * (now.age * 2.3).sin() + 0.02 * (now.age * 3.7).sin()
        } else {
            0.0
        };
        let tremor = shake * vec3((now.age * 91.0).sin(), (now.age * 113.0).sin(), (now.age * 77.0).sin());
        let jerk = now.blow * (0.25 * now.hurt * now.hurt);
        let turn = Quat::from_rotation_y(self.tumble)
            * Quat::from_rotation_z(self.roll + 0.5 * now.hurt * now.blow.x)
            * Quat::from_rotation_x(self.pitch + 0.03 * (now.age * 1.9).sin() + 0.4 * now.hurt * now.blow.z);
        let hull = Transform::from_translation(HEART + vec3(0.0, hover + self.lift, -self.lunge) + tremor + jerk)
            .with_rotation(turn);
        bones[HULL] = hull;
        let child = |parent: &Transform, own: Vec3, base: Vec3, turn: Quat| {
            *parent * Transform::from_translation(own - base).with_rotation(turn)
        };
        // The eye follows the hero.
        let gaze = now
            .prey
            .filter(|_| is_up && !now.is_stunned)
            .map_or(Vec2::ZERO, |prey| {
                let way = hull.rotation.inverse() * (prey + Vec3::Y * 1.2 - hull.translation);
                vec2(
                    (-way.x).atan2(-way.z).clamp(-0.6, 0.6),
                    way.y.atan2(vec2(way.x, way.z).length()).clamp(-0.5, 0.5),
                )
            });
        ease(&mut self.gaze, gaze, 9.0, delta);
        let look = Quat::from_rotation_y(self.gaze.x) * Quat::from_rotation_x(self.gaze.y);
        bones[EYE] = child(&hull, SOCKET, HEART, look);
        signs.eyes = bones[EYE].translation;
        let arm = child(&hull, HINGE, HEART, Quat::from_rotation_x(self.arm));
        bones[ARM] = arm;
        bones[SAW] = child(&arm, AXLE, HINGE, Quat::from_rotation_x(-self.saw.0));
        for index in 0..4 {
            let way = if index == 0 || index == 3 { 1.0 } else { -1.0 };
            let turn = Quat::from_rotation_y(way * self.rotors.0 + index as f32);
            bones[ROTORS + index] = child(&hull, rotor(index), HEART, turn);
        }
        for (i, sign) in [1.0, -1.0].into_iter().enumerate() {
            let snap = self.claws + 0.05 * (now.age * 6.0).sin();
            bones[CLAWS[i]] = child(&hull, claw(sign), HEART, Quat::from_rotation_y(-0.6 * sign * snap));
        }
        signs
    }
}
