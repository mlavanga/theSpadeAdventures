//! Ragno Tessitore: a hairy hunting spider as large as a calf.

use bevy::prelude::*;
use ts_ai::{Form, Mood};
use ts_core::Rng;
use ts_enemies::clay::{Clay, Spot};
use ts_enemies::maths::{self, about_x};
use ts_enemies::noise::{self, layers, step};
use ts_enemies::rig::{Foot, Model, Motion, Now, Signs, bend, bone, ease};
use ts_enemies::shape::{Hold, Look, Point, Ring, Shape};
use ts_enemies::skin::Grain;

const BODY: usize = 0;
const ABDOMEN: usize = 1;
const FANGS: [usize; 2] = [2, 3];
const FEELERS: [usize; 2] = [4, 5];
/// First of the 24 bones of the legs: thigh, shin and foot of each.
const LEGS: usize = 6;
const BONES: usize = LEGS + 24;

/// Joint between the two halves of the body.
const WAIST: Vec3 = vec3(0.0, 0.66, 0.02);
const JAW: Vec3 = vec3(0.085, 0.60, -0.60);
const BROW: Vec3 = vec3(0.0, 0.74, -0.72);
/// Lengths of thigh, shin and foot, and a factor for each pair of legs from front to back.
const LENGTHS: [f32; 3] = [0.62, 0.62, 0.56];
const PAIRS: [f32; 4] = [1.08, 0.98, 0.92, 1.12];
/// Where the feet stand at rest: angle from straight ahead and distance from the middle.
const STANCE: [(f32, f32); 4] = [(0.62, 1.34), (1.22, 1.18), (1.88, 1.14), (2.52, 1.42)];

fn side(leg: usize) -> f32 {
    if leg.is_multiple_of(2) { 1.0 } else { -1.0 }
}

fn hip(leg: usize) -> Vec3 {
    let pair = (leg / 2) as f32;
    vec3(
        side(leg) * (0.21 + 0.03 * (1.5 - (pair - 1.5).abs())),
        0.57,
        -0.47 + 0.155 * pair,
    )
}

fn stance(leg: usize) -> Vec3 {
    let (angle, far) = STANCE[leg / 2];
    vec3(
        side(leg) * maths::sin(angle) * far,
        0.0,
        -maths::cos(angle) * far - 0.12,
    )
}

/// The joints of a leg from hip to toe.
fn leg(leg: usize, hip: Vec3, toe: Vec3, up: Vec3) -> [Vec3; 4] {
    let [thigh, shin, foot] = LENGTHS.map(|length| length * PAIRS[leg / 2]);
    let out = (toe - hip).reject_from(up).normalize_or(Vec3::X * side(leg));
    let ankle = toe + (up * 0.95 - out * 0.32).normalize() * foot;
    let (knee, ankle) = bend(hip, ankle, thigh, shin, up + out * 0.25);
    [hip, knee, ankle, ankle + (toe - ankle).normalize_or(-up) * foot]
}

fn leg_bones(bones: &mut [Transform], index: usize, joints: [Vec3; 4], up: Vec3) {
    for part in 0..3 {
        bones[LEGS + 3 * index + part] = bone(joints[part], joints[part + 1], up);
    }
}

/// Draws a leg in, as fallen spiders do that lie on their back: out from the body, up, and back over the belly. Returns the
/// joints and the direction that the upper side of each part faces.
fn fold(joints: [Vec3; 4], up: Vec3, aside: Vec3, share: f32, twitch: f32) -> ([Vec3; 4], [Vec3; 3]) {
    let (mut at, mut fronts) = (joints, [up; 3]);
    for (i, (out, rise)) in [(0.88, 0.45 + twitch), (-0.22, 0.97), (-0.86, -0.42 + twitch)]
        .into_iter()
        .enumerate()
    {
        let way = joints[i + 1] - joints[i];
        let folded = aside * out + Vec3::Y * rise;
        at[i + 1] = at[i] + way.normalize_or(Vec3::Y).lerp(folded, share).normalize_or(Vec3::Y) * way.length();
        fronts[i] = up.lerp(aside * rise - Vec3::Y * out, share);
    }
    (at, fronts)
}

fn bind() -> Vec<Transform> {
    let mut bones = vec![Transform::IDENTITY; BONES];
    bones[ABDOMEN] = Transform::from_translation(WAIST);
    for (i, sign) in [1.0, -1.0].into_iter().enumerate() {
        bones[FANGS[i]] = Transform::from_translation(JAW * vec3(sign, 1.0, 1.0));
        bones[FEELERS[i]] = Transform::from_translation(vec3(0.15 * sign, 0.58, -0.56));
    }
    for index in 0..8 {
        leg_bones(
            &mut bones,
            index,
            leg(index, hip(index), stance(index), Vec3::Y),
            Vec3::Y,
        );
    }
    bones
}

fn clay() -> Clay {
    let mut clay = Clay::new(0.07, |at| 0.012 * layers(at * 8.0, 2));
    // The front half: a flat shield with a raised head.
    clay.egg(BODY, vec3(0.0, 0.61, -0.28), vec3(0.27, 0.15, 0.33), Quat::IDENTITY)
        .egg(BODY, vec3(0.0, 0.69, -0.47), vec3(0.17, 0.14, 0.19), about_x(0.25));
    for sign in [1.0, -1.0] {
        // Ridges that run together in the middle of the shield.
        for i in 0..3 {
            let turn = 1.1 + 0.6 * i as f32;
            let out = vec3(sign * maths::sin(turn) * 0.24, 0.66, -0.26 - maths::cos(turn) * 0.26);
            clay.limb(BODY, vec3(0.0, 0.735, -0.22), out, 0.028, 0.05).melting(0.05);
        }
        clay.egg(
            BODY,
            vec3(0.1 * sign, 0.765, -0.57),
            vec3(0.06, 0.045, 0.06),
            Quat::IDENTITY,
        )
        .melting(0.04);
    }
    for index in 0..8 {
        let hip = hip(index);
        clay.limb(BODY, hip * vec3(0.4, 1.0, 1.0) - Vec3::Y * 0.02, hip, 0.075, 0.068)
            .melting(0.03);
    }
    clay.limb(BODY, vec3(0.0, 0.62, -0.05), WAIST, 0.10, 0.075)
        .melting(0.04);
    // The heavy abdomen.
    clay.limb(ABDOMEN, WAIST, vec3(0.0, 0.72, 0.16), 0.07, 0.12)
        .melting(0.05)
        .egg(ABDOMEN, vec3(0.0, 0.78, 0.56), vec3(0.37, 0.33, 0.50), about_x(0.12))
        .egg(ABDOMEN, vec3(0.0, 0.93, 0.40), vec3(0.27, 0.22, 0.30), about_x(0.3))
        .melting(0.16);
    for sign in [1.0, -1.0] {
        clay.egg(
            ABDOMEN,
            vec3(0.17 * sign, 1.03, 0.45),
            vec3(0.075, 0.07, 0.09),
            Quat::IDENTITY,
        )
        .melting(0.07);
        clay.egg(
            ABDOMEN,
            vec3(0.13 * sign, 1.0, 0.72),
            vec3(0.06, 0.055, 0.07),
            Quat::IDENTITY,
        )
        .melting(0.07);
        clay.limb(
            ABDOMEN,
            vec3(0.05 * sign, 0.66, 1.0),
            vec3(0.075 * sign, 0.60, 1.15),
            0.045,
            0.018,
        )
        .melting(0.03);
        // Jaws.
        let (i, jaw) = if sign > 0.0 {
            (0, JAW)
        } else {
            (1, JAW * vec3(-1.0, 1.0, 1.0))
        };
        clay.muscle(
            FANGS[i],
            jaw,
            jaw + vec3(0.02 * sign, -0.17, -0.16),
            [0.085, 0.092, 0.062],
            0.5,
        )
        .melting(0.018);
    }
    clay
}

/// Dark fur with rusty rings and pale chevrons on the back, some moss on top.
fn paint(spot: &Spot) -> Look {
    let at = spot.at;
    let fur = Look::new([58, 41, 29], 0.82, 0.0);
    let dark = Look::new([27, 20, 17], 0.62, 0.0);
    let pale = Look::new([140, 104, 66], 0.85, 0.0);
    let rust = Look::new([128, 62, 26], 0.8, 0.0);
    let moss = Look::new([74, 84, 34], 0.95, 0.0);
    let patches = layers(at * 5.0, 3);
    let mut look = dark.mix(fur, 0.55 + 0.9 * patches);
    if spot.bone == ABDOMEN {
        let along = at.z - 0.56;
        // Chevrons beside a dark line in the middle, fading towards the belly.
        let wave = maths::sin(26.0 * (along + 0.75 * at.x.abs()) + 2.0 * patches);
        let top = step(0.72, 0.98, at.y);
        look = look.mix(pale, 0.75 * top * step(0.35, 0.8, wave) * step(0.03, 0.07, at.x.abs()));
        look = look.mix(rust, 0.55 * step(0.1, 0.5, noise::noise(at * 7.0)) * (1.0 - top));
    } else if FANGS.contains(&spot.bone) {
        look = dark.mix(rust, 0.6 * step(-0.2, 0.4, patches));
    } else {
        look = look.mix(pale, 0.35 * step(0.70, 0.78, at.y) * step(0.0, 0.4, patches));
    }
    let growth = step(0.55, 0.95, spot.normal.y) * step(0.05, 0.4, layers(at * 3.4 + Vec3::splat(4.0), 3));
    look.mix(moss, 0.8 * growth).shaded(0.25 + 0.75 * spot.open)
}

/// The skin of the body, finer in front than behind.
fn flesh(clay: &Clay) -> Shape {
    let mut shape = Shape::default();
    clay.cast(
        &mut shape,
        vec3(-0.5, 0.36, -0.88),
        vec3(0.5, 1.20, -0.06),
        0.047,
        0.08,
        paint,
    );
    clay.cast(
        &mut shape,
        vec3(-0.55, 0.36, -0.06),
        vec3(0.55, 1.20, 1.20),
        0.066,
        0.08,
        paint,
    );
    shape
}

pub fn model() -> Model {
    let clay = clay();
    let mut shape = flesh(&clay);
    let mut rng = Rng::new(4, "spider");
    let bristle = Look::new([122, 92, 62], 0.9, 0.0);
    let skin = shape.points.len();
    let chosen: Vec<Point> = (0..600).map(|_| shape.points[rng.below(skin)]).collect();
    for point in chosen.iter().filter(|point| point.look.tint.length() > 0.0) {
        let back = if usize::from(point.hold.bones[0]) == ABDOMEN {
            Vec3::Z
        } else {
            Vec3::NEG_Z * 0.3
        };
        let length = rng.range(0.05, 0.12);
        hair(&mut shape, &mut rng, point, back, length, bristle);
    }

    // Eyes: two large ones, two beside them and four on the forehead.
    for sign in [1.0, -1.0] {
        for (x, y, radius, glow, sides) in [
            (0.056, 0.70, 0.045, 0.75, 12),
            (0.128, 0.735, 0.031, 0.5, 9),
            (0.052, 0.79, 0.022, 0.4, 7),
            (0.12, 0.81, 0.019, 0.4, 7),
        ] {
            let (at, normal) = clay.surface(vec3(x * sign, y, -0.95), Vec3::Z);
            let center = at - normal * radius * 0.25;
            shape.ball(center, radius, sides, Hold::by(BODY), |out| {
                // Embers inside a dark, wet ball.
                let depth = step(0.52, 1.0, out.dot(normal));
                Look::glowing([12, 6, 4], 0.02).mix(Look::glowing([150, 48, 10], glow), depth * depth)
            });
        }
    }
    // Fangs, curved inwards.
    let horn = Look::new([44, 14, 9], 0.22, 0.0);
    for (i, sign) in [1.0, -1.0].into_iter().enumerate() {
        let from = JAW * vec3(sign, 1.0, 1.0) + vec3(0.025 * sign, -0.18, -0.175);
        let to = from + vec3(-0.06 * sign, -0.19, 0.035);
        shape.horn(
            from,
            to,
            0.034,
            vec3(0.03 * sign, 0.0, -0.05),
            7,
            horn,
            Hold::by(FANGS[i]),
        );
        // Feelers beside the jaws.
        let root = vec3(0.15 * sign, 0.58, -0.56);
        let joints = [
            root,
            root + vec3(0.1 * sign, 0.1, -0.2),
            root + vec3(0.12 * sign, -0.06, -0.38),
            root + vec3(0.08 * sign, -0.24, -0.44),
        ];
        let rings: Vec<Ring> = smooth(&joints, 9)
            .into_iter()
            .enumerate()
            .map(|(i, at)| Ring {
                at,
                radius: [0.045, 0.05, 0.044, 0.04, 0.042, 0.036, 0.04, 0.036, 0.02][i],
                hold: Hold::by(FEELERS[usize::from(sign < 0.0)]),
            })
            .collect();
        let first = shape.points.len();
        shape.tube(&rings, 7, |at, _, share| limb_look(at, share * 3.0));
        fuzz(&mut shape, &mut rng, first, 26, 0.05);
    }
    for index in 0..8 {
        let first = shape.points.len();
        add_leg(&mut shape, index);
        fuzz(&mut shape, &mut rng, first, 74, 0.075);
    }
    Model {
        shape,
        grain: 2.2,
        bind: bind(),
        missile: Some(web()),
        splash: None,
    }
}

/// Points on a smooth curve through some joints.
fn smooth(joints: &[Vec3], count: usize) -> Vec<Vec3> {
    let last = joints.len() - 1;
    (0..count)
        .map(|i| {
            let at = i as f32 / (count - 1) as f32 * last as f32;
            let index = (at as usize).min(last - 1);
            let get = |i: isize| joints[(index as isize + i).clamp(0, last as isize) as usize];
            CubicSegmentPoints(get(-1), get(0), get(1), get(2)).at(at - index as f32)
        })
        .collect()
}

/// A piece of a curve through its two middle points.
struct CubicSegmentPoints(Vec3, Vec3, Vec3, Vec3);

impl CubicSegmentPoints {
    fn at(&self, t: f32) -> Vec3 {
        let Self(a, b, c, d) = *self;
        0.5 * (2.0 * b
            + (c - a) * t
            + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
            + (3.0 * b - a - 3.0 * c + d) * t * t * t)
    }
}

/// Colour of a leg: rusty rings at the joints, dark in between. `along` counts its parts from the hip.
fn limb_look(at: Vec3, along: f32) -> Look {
    let dark = Look::new([36, 26, 21], 0.7, 0.0);
    let fur = Look::new([82, 58, 39], 0.85, 0.0);
    let ring = Look::new([148, 80, 34], 0.85, 0.0);
    let near = (along - along.round()).abs();
    let look = dark.mix(fur, 0.5 + 0.8 * layers(at * 9.0, 2));
    let look = look.mix(ring, 0.85 * (1.0 - step(0.07, 0.17, near)) * step(0.5, 0.9, along));
    look.mix(dark, step(2.55, 2.9, along))
}

fn add_leg(shape: &mut Shape, index: usize) {
    let joints = leg(index, hip(index), stance(index), Vec3::Y);
    let first = LEGS + 3 * index;
    // Share of each part, radius, and how much of the next bone holds the ring.
    let outline: [&[(f32, f32, f32)]; 3] = [
        &[
            (-0.04, 0.060, 0.0),
            (0.14, 0.070, 0.0),
            (0.42, 0.082, 0.0),
            (0.72, 0.070, 0.0),
            (0.9, 0.060, 0.12),
        ],
        &[
            (0.0, 0.066, 0.5),
            (0.08, 0.071, 0.85),
            (0.2, 0.058, 1.0),
            (0.5, 0.056, 0.0),
            (0.8, 0.045, 0.0),
            (0.94, 0.042, 0.2),
        ],
        &[
            (0.0, 0.046, 0.5),
            (0.1, 0.044, 0.9),
            (0.35, 0.034, 1.0),
            (0.7, 0.027, 0.0),
            (0.94, 0.021, 0.0),
            (1.0, 0.012, 0.0),
        ],
    ];
    let mut rings = Vec::with_capacity(18);
    let mut along = Vec::with_capacity(18);
    for (part, rows) in outline.iter().enumerate() {
        for (share, radius, blend) in *rows {
            let bow = Vec3::Y * (0.05 * (1.0 - (2.0 * share - 1.0).powi(2)).max(0.0)) * [1.0, 0.7, -0.35][part];
            let hold = match (part, *share < 0.3) {
                // Around a joint two bones share the skin.
                (0, _) => Hold::between(first, first + 1, *blend),
                (_, true) => Hold::between(first + part - 1, first + part, *blend),
                (1, false) => Hold::between(first + 1, first + 2, *blend),
                _ => Hold::by(first + part),
            };
            rings.push(Ring {
                at: joints[part].lerp(joints[part + 1], *share) + bow,
                radius: *radius * 1.12,
                hold,
            });
            along.push(part as f32 + share);
        }
    }
    let last = (rings.len() - 1) as f32;
    shape.tube(&rings, 8, |at, _, share| {
        limb_look(at, along[(share * last).round() as usize])
    });
    let claw = Look::new([20, 13, 11], 0.3, 0.0);
    let toe = joints[3];
    let out = (toe - joints[0]).with_y(0.0).normalize();
    let across = out.cross(Vec3::Y);
    for sign in [1.0, -1.0] {
        let tip = toe + out * 0.055 + across * (0.028 * sign) - Vec3::Y * 0.012;
        shape.horn(
            toe + Vec3::Y * 0.018,
            tip,
            0.012,
            Vec3::Y * 0.02,
            3,
            claw,
            Hold::by(first + 2),
        );
    }
}

/// Hair on everything that was added since the point `first`.
fn fuzz(shape: &mut Shape, rng: &mut Rng, first: usize, count: usize, length: f32) {
    let fresh = shape.points.len() - first;
    for _ in 0..count {
        let point = shape.points[first + rng.below(fresh)];
        let look = Look::new([132, 98, 64], 0.9, 0.0);
        let length = length * rng.range(0.6, 1.3);
        hair(shape, rng, &point, Vec3::NEG_Y * 0.5, length, look);
    }
}

/// One hair: a single narrow triangle.
fn hair(shape: &mut Shape, rng: &mut Rng, root: &Point, lean: Vec3, length: f32, look: Look) {
    let stray = vec3(rng.range(-0.3, 0.3), rng.range(-0.3, 0.3), rng.range(-0.3, 0.3));
    let along = (root.normal + lean * 0.5 + stray).normalize();
    let across = along.cross(vec3(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)));
    let across = across.normalize_or(Vec3::X) * rng.range(0.003, 0.0055);
    let foot = root.at - root.normal * 0.01;
    let shade = rng.range(0.5, 1.25);
    let corners = [
        (foot - across, 0.45),
        (foot + across, 0.45),
        (foot + along * length, 1.0),
    ]
    .map(|(at, light)| {
        shape.point(Point {
            at,
            look: look.shaded(light * shade),
            ..*root
        })
    });
    shape.triangles.push(corners);
}

/// A torn net of threads, 1 m in radius.
fn web() -> Shape {
    const SPOKES: usize = 11;
    let mut shape = Shape::default();
    let look = Look::new([204, 210, 196], 0.6, 0.0);
    let spoke = |i: usize, far: f32| {
        let turn = i as f32 / SPOKES as f32 * std::f32::consts::TAU + 0.25 * layers(Vec3::splat(i as f32 * 1.7), 1);
        let far = far * (0.85 + 0.35 * layers(vec3(i as f32, 0.0, 9.0), 1));
        vec3(
            maths::cos(turn) * far,
            0.18 * far * far * layers(vec3(i as f32 * 0.9, far, 3.0), 2),
            maths::sin(turn) * far,
        )
    };
    let mut thread = |from: Vec3, to: Vec3, wide: f32| {
        let along = (to - from).normalize_or(Vec3::X);
        for across in [along.cross(Vec3::Y).normalize_or(Vec3::X), Vec3::Y] {
            let across = across * wide;
            let ids = [from - across, from + across, to + across, to - across].map(|at| {
                shape.point(Point {
                    at,
                    normal: Vec3::Y,
                    look,
                    hold: Hold::by(0),
                })
            });
            shape
                .triangles
                .extend([[ids[0], ids[1], ids[2]], [ids[0], ids[2], ids[3]]]);
        }
    };
    for i in 0..SPOKES {
        thread(Vec3::ZERO, spoke(i, 1.0), 0.015);
        for far in [0.22, 0.38, 0.54, 0.70, 0.86] {
            // Threads between the spokes sag towards the middle.
            let (from, to) = (spoke(i, far), spoke((i + 1) % SPOKES, far + 0.04));
            let middle = from.midpoint(to) * 0.9;
            thread(from, middle, 0.009);
            thread(middle, to, 0.009);
        }
    }
    shape
}

pub fn grain() -> Grain {
    let bends = noise::Tile::new(6, 2, 3);
    let fur = noise::Tile::new(96, 2, 11);
    let hairs = noise::Tile::new(64, 2, 5);
    let tufts = noise::Tile::new(12, 3, 9);
    let paint = move |at: Vec2| {
        // Short fur that lies in strands.
        let bent = at + Vec2::splat(0.018) * bends.at(at);
        let strands = fur.at(vec2(bent.x, bent.y * 0.25));
        let fine = hairs.at(at);
        let clumps = tufts.at(at);
        let light = 0.72 + 0.45 * strands + 0.18 * fine + 0.25 * clumps;
        let color = vec3(1.0, 0.95, 0.9) * light.clamp(0.25, 1.0);
        (color, 0.6 * strands + 0.35 * clumps + 0.2 * fine)
    };
    Grain {
        paint: Box::new(paint),
        relief: 2.2,
    }
}

#[derive(Default)]
pub struct Spider {
    feet: [Foot; 8],
    /// How far the body is lowered, how far it rears up, how far it leans aside and lunges ahead.
    low: f32,
    rear: f32,
    lean: f32,
    lunge: f32,
    curl: f32,
    open: f32,
    raise: f32,
    turn: usize,
}

impl Motion for Spider {
    fn bones(&self) -> usize {
        BONES
    }

    fn pose(&mut self, now: &Now, bones: &mut [Transform]) -> Signs {
        let delta = now.delta;
        let velocity = now.own_velocity();
        let speed = velocity.with_y(0.0).length();
        let form = now.attack.map(|(_, attack)| attack.form);
        let mut signs = Signs {
            glow: 1.0 + 0.15 * (now.age * 3.0).sin(),
            ..default()
        };
        // Goals of the body: low, rear, lunge, curl of the abdomen, open fangs, raised front legs.
        let (mut low, mut rear, mut lunge, mut curl, mut open, mut raise) = (0.0, 0.0, 0.0, 0.0, 0.15, 0.0);
        let mut rate = 9.0;
        let mut tremble = 0.0;
        match (now.mood, form) {
            (Mood::Windup(_), Some(Form::Leap { .. })) => {
                // Crouches like a cat before the jump, with the abdomen in the air.
                (low, rear, lunge, open) = (0.2, -0.2, -0.32 * now.share, 0.9);
                curl = -0.85 + 0.12 * (now.age * 19.0).sin();
                tremble = 0.012 * now.share;
                signs.glow = 1.5 + 2.5 * now.share;
            }
            (Mood::Windup(_), Some(Form::Throw { .. })) => {
                (rear, curl, open, low) = (0.42, 1.0, 0.4, -0.12);
                tremble = 0.01;
                signs.glow = 1.5 + 2.5 * now.share;
            }
            (Mood::Windup(_), _) => {
                // The threatening pose of tarantulas: front legs up, fangs apart.
                (rear, open, raise, low) = (0.62, 1.2, 1.0, -0.1);
                tremble = 0.008;
                signs.glow = 1.5 + 2.5 * now.share;
            }
            (Mood::Strike(_), Some(Form::Leap { .. })) => (rear, open, raise, rate) = (0.35, 1.2, 0.8, 16.0),
            (Mood::Strike(_), Some(Form::Throw { .. })) => {
                (rear, curl, rate) = if now.share < 0.5 {
                    (0.2, 1.4, 22.0)
                } else {
                    (0.0, 0.2, 9.0)
                };
            }
            (Mood::Strike(_), _) => {
                (rear, lunge, open, rate) = if now.share < 0.55 {
                    (-0.24, 0.5, 0.0, 24.0)
                } else {
                    (0.0, 0.1, 0.2, 8.0)
                };
            }
            (Mood::Recover, _) => (low, open) = (0.08, 0.3),
            (Mood::Reel, _) => (low, rear, lunge, rate) = (0.12, 0.3, -0.25, 18.0),
            _ => {}
        }
        let mut lean = -0.03 * velocity.x;
        if now.is_stunned {
            (low, rear, open, raise) = (0.3, -0.08, 0.9, 0.0);
            lean = 0.16 * (now.age * 5.0).sin();
            signs.glow = 0.25 + 0.4 * noise::noise(vec3(now.age * 9.0, 0.0, 0.0)).abs();
        }
        ease(&mut self.low, low, rate, delta);
        ease(&mut self.rear, rear, rate, delta);
        ease(&mut self.lunge, lunge, rate, delta);
        ease(&mut self.curl, curl, rate, delta);
        ease(&mut self.open, open, rate, delta);
        ease(&mut self.raise, raise, rate, delta);
        ease(&mut self.lean, lean, 10.0, delta);

        // On its back when it is defeated, with the legs drawn in.
        let down = now.down.unwrap_or(0.0);
        let flip = step(0.05, 0.6, down);
        if now.down.is_some() {
            signs.glow = 1.0 - flip;
            if down >= 0.55 && down - delta < 0.55 {
                signs.thud = Some((now.place.translation, 0.35));
            }
        }
        let jerk = now.blow * (0.16 * now.hurt * now.hurt);
        let shiver = tremble * vec3((now.age * 71.0).sin(), (now.age * 83.0).sin(), 0.0);
        let bob = 0.012 * (now.age * 2.2).sin() + 0.02 * (speed / 6.0) * (now.age * 26.0).sin();
        let hop = 0.5 * (flip * std::f32::consts::PI).sin();
        let heart = Vec3::Y * 0.6;
        let turn = Quat::from_rotation_z(self.lean + 0.25 * now.hurt * now.blow.x + flip * 3.05)
            * Quat::from_rotation_x(self.rear + 0.3 * now.hurt * now.blow.z);
        let shift = vec3(0.0, bob - self.low + hop - 0.06 * flip, -self.lunge) + jerk + shiver;
        let body = Transform::from_translation(heart + shift - turn * heart).with_rotation(turn);

        bones[BODY] = body;
        signs.eyes = body * BROW;
        let sway = -0.05 * velocity.x + 0.03 * (now.age * 1.7).sin();
        let droop = Quat::from_rotation_y(sway) * Quat::from_rotation_x(0.05 * (now.age * 2.2).sin() + 1.0 * self.curl);
        bones[ABDOMEN] = body * Transform::from_translation(WAIST).with_rotation(droop);
        for (i, sign) in [1.0, -1.0].into_iter().enumerate() {
            let twitch = 0.08 * (now.age * 7.0 + i as f32 * 2.0).sin();
            let gape = Quat::from_rotation_x(0.55 * self.open + twitch) * Quat::from_rotation_z(0.3 * sign * self.open);
            bones[FANGS[i]] = body * Transform::from_translation(JAW * vec3(sign, 1.0, 1.0)).with_rotation(gape);
            let grope = Quat::from_rotation_x(0.25 * (now.age * 5.0 + i as f32 * 3.0).sin() + 0.8 * self.raise);
            bones[FEELERS[i]] = body * Transform::from_translation(vec3(0.15 * sign, 0.58, -0.56)).with_rotation(grope);
        }
        self.walk(now, &body, flip, velocity, speed, bones);
        signs
    }
}

impl Spider {
    fn walk(&mut self, now: &Now, body: &Transform, flip: f32, velocity: Vec3, speed: f32, bones: &mut [Transform]) {
        let seconds = (0.55 / speed.max(0.1)).clamp(0.075, 0.2);
        let slack = if speed > 0.5 { 0.16 + 0.03 * speed } else { 0.12 };
        // Four legs step while the other four stand.
        let group = |leg: usize| (leg / 2 + leg) % 2;
        let stands = [0, 1].map(|own| {
            (0..8)
                .filter(|leg| group(*leg) == own)
                .all(|leg| self.feet[leg].stands())
        });
        if stands[self.turn] {
            self.turn = 1 - self.turn;
        }
        let back = now.place.rotation.inverse();
        let up = (body.rotation * Vec3::Y)
            .lerp(Vec3::Y, 0.65 * (1.0 - flip))
            .normalize_or(Vec3::Y);
        let is_flying = !now.is_grounded && now.down.is_none();
        for index in 0..8 {
            let rest = stance(index);
            let ahead = rest + velocity.with_y(0.0) * (0.55 * seconds) + Vec3::NEG_Z * (0.35 * self.lunge.max(0.0));
            let spread = if now.is_stunned { 1.12 } else { 1.0 };
            let goal = now.place * (ahead * spread);
            let goal = goal.with_y(now.ground(goal));
            let may = group(index) == self.turn && stands[1 - self.turn];
            self.feet[index].step(goal, slack, may, seconds, 0.09 + 0.012 * speed, now.delta);
            let mut toe = back * (self.feet[index].at - now.place.translation);
            let hip = *body * hip(index);
            if is_flying {
                // In a jump the front legs reach for the prey and the others trail behind.
                toe = if index < 4 {
                    hip + vec3(
                        side(index) * 0.55,
                        0.12 - 0.1 * (index / 2) as f32,
                        -1.15 + 0.35 * (index / 2) as f32,
                    )
                } else {
                    hip + vec3(side(index) * 0.6, -0.35, 0.75 + 0.3 * (index / 2 - 2) as f32)
                };
                self.feet[index].at = now.place * toe;
            } else if index < 2 && self.raise > 0.02 {
                let wave = 0.06 * (now.age * 11.0 + index as f32 * 1.7).sin();
                let high = hip + vec3(side(index) * 0.62, 0.85 + wave, -0.72);
                toe = toe.lerp(high, self.raise.min(1.0));
            } else if index < 4 && self.raise > 0.02 {
                let high = hip + vec3(side(index) * 0.95, 0.38, -0.55);
                toe = toe.lerp(high, 0.55 * self.raise.min(1.0));
            }
            let mut joints = leg(index, hip, toe, up);
            let mut fronts = [up; 3];
            if flip > 0.0 {
                let twitch =
                    0.12 * (now.age * 23.0 + index as f32).sin() * (1.0 - step(0.8, 1.6, now.down.unwrap_or(0.0)));
                let aside = (body.rotation * vec3(side(index), 0.0, 0.0))
                    .with_y(0.0)
                    .normalize_or(Vec3::X);
                let along = body.rotation * Vec3::Z * (0.16 * (index / 2) as f32 - 0.24);
                (joints, fronts) = fold(joints, up, aside + along, step(0.1, 0.95, flip), twitch);
            }
            for part in 0..3 {
                bones[LEGS + 3 * index + part] = bone(joints[part], joints[part + 1], fronts[part]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skin_has_no_holes() {
        let clay = clay();
        let holes = clay.holes(&flesh(&clay));
        assert!(holes.is_empty(), "{} holes: {holes:.2?}", holes.len());
    }

    #[test]
    fn feet_stand_still_on_the_ground_while_it_walks() {
        let toe = |bones: &[Transform], leg: usize| bones[LEGS + 3 * leg + 2] * (Vec3::Y * LENGTHS[2] * PAIRS[leg / 2]);
        for speed in [1.0, 2.6, 6.6] {
            let (mut spider, mut bones) = (Spider::default(), bind());
            let mut place = Transform::IDENTITY;
            let mut before = [Vec3::ZERO; 8];
            for frame in 0..240 {
                place.translation.z -= speed / 60.0;
                let now = Now {
                    velocity: Vec3::NEG_Z * speed,
                    mood: Mood::Chase,
                    ..Now::calm(place, frame as f32 / 60.0)
                };
                spider.pose(&now, &mut bones);
                let toes: [Vec3; 8] = std::array::from_fn(|leg| place * toe(&bones, leg));
                let stands = |leg: &usize| toes[*leg].y.abs() < 0.03 && toes[*leg].distance(before[*leg]) < 0.02;
                let still = (0..8).filter(stands).count();
                assert!(
                    frame < 30 || still >= 3,
                    "only {still} feet carry it at {speed} m/s in frame {frame}: {toes:.2?}"
                );
                before = toes;
            }
        }
    }
}
