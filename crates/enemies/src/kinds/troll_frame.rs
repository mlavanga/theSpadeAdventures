//! What all trolls have in common: their bones, the walk of a heavy body, its breath, and how it staggers, sways when it is dazed and falls on
//! its back. Each kind brings its measures ([`Build`]), its skin and its blows.
//!
//! A movement goes through three calls: [`Frame::succumb`] once the kind knows what it wants, [`Frame::stand`], and [`Build::lay_down`] after
//! the kind has put its own bones in place.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;
use ts_core::Rng;
use ts_enemies::maths::{about_x, about_y, about_z, atan2, cos, sin};
use ts_enemies::noise::step;
use ts_enemies::rig::{Foot, Now, Signs, bend, bone, ease};
use ts_enemies::shape::{Look, Point, Shape};

pub const HIPS: usize = 0;
pub const BELLY: usize = 1;
pub const CHEST: usize = 2;
pub const HEAD: usize = 3;
pub const JAW: usize = 4;
/// Upper arm, forearm, hand and fingers, first on the right.
pub const ARMS: [usize; 2] = [5, 9];
/// Thigh, shin and foot.
pub const LEGS: [usize; 2] = [13, 16];
/// Every troll has these. What a kind adds begins with this number.
pub const BONES: usize = 19;

/// Seconds from the last blow until the back hits the ground.
const LANDS: f32 = 0.85;

/// The measures of a kind: the joints of its model and how long its limbs are, in metres. Of what there is twice, that on the right.
pub struct Build {
    pub pelvis: Vec3,
    pub waist: Vec3,
    pub ribs: Vec3,
    pub neck: Vec3,
    /// Between the eyes.
    pub brow: Vec3,
    pub chin: Vec3,
    pub shoulder: Vec3,
    pub hip: Vec3,
    pub stance: Vec3,
    /// The wrist in the model: the arms are spread, so that nothing melts together that does not belong together.
    pub reach: Vec3,
    pub upper_arm: f32,
    pub forearm: f32,
    /// From the wrist to the joint of the fingers.
    pub palm: f32,
    pub thigh: f32,
    pub shin: f32,
    pub ankle: f32,
    /// How far the back is behind the middle: so high lies the troll after its fall.
    pub back: f32,
    /// So many times as long as they are the arms can grow to get to where they want.
    pub grows: f32,
    /// How far in front of its place a foot comes down: the way of the body during one step, times this.
    pub stride: f32,
}

pub fn sign(index: usize) -> f32 {
    if index == 0 { 1.0 } else { -1.0 }
}

/// A place on the right side, or the same on the left one.
pub fn on(sign: f32, at: Vec3) -> Vec3 {
    at * vec3(sign, 1.0, 1.0)
}

impl Build {
    /// Every bone in the pose of the model, with room for some more of the kind.
    pub fn bind(&self, more: usize) -> Vec<Transform> {
        let mut bones = vec![Transform::IDENTITY; BONES + more];
        for (index, at) in [
            (HIPS, self.pelvis),
            (BELLY, self.waist),
            (CHEST, self.ribs),
            (HEAD, self.neck),
            (JAW, self.chin),
        ] {
            bones[index] = Transform::from_translation(at);
        }
        for index in 0..2 {
            let sign = sign(index);
            let [shoulder, wrist] = [self.shoulder, self.reach].map(|at| on(sign, at));
            self.arm(
                &mut bones,
                index,
                [shoulder, wrist],
                vec3(0.3 * sign, 0.0, 1.0),
                Vec3::NEG_Z,
                0.0,
            );
            let [hip, sole] = [self.hip, self.stance].map(|at| on(sign, at));
            self.leg(&mut bones, index, hip, sole, Quat::IDENTITY);
        }
        bones
    }

    /// Bones of an arm between the shoulder and the wrist. `curl` closes the fingers.
    fn arm(
        &self,
        bones: &mut [Transform],
        index: usize,
        [shoulder, wrist]: [Vec3; 2],
        pole: Vec3,
        front: Vec3,
        curl: f32,
    ) {
        let whole = 0.98 * (self.upper_arm + self.forearm);
        let long = (shoulder.distance(wrist) / whole).clamp(1.0, self.grows);
        let (elbow, wrist) = bend(shoulder, wrist, self.upper_arm * long, self.forearm * long, pole);
        let grown = |bone: Transform| bone.with_scale(vec3(1.0, long, 1.0));
        let first = ARMS[index];
        bones[first] = grown(bone(shoulder, elbow, front));
        bones[first + 1] = grown(bone(elbow, wrist, front));
        let hand = grown(bone(wrist, wrist + (wrist - elbow), front));
        bones[first + 2] = hand;
        // Fingers begin at the knuckles.
        bones[first + 3] = hand * Transform::from_xyz(0.0, self.palm, 0.0).with_rotation(about_x(curl));
    }

    fn leg(&self, bones: &mut [Transform], index: usize, hip: Vec3, sole: Vec3, turn: Quat) {
        let ankle = sole + Vec3::Y * self.ankle;
        let pole = turn * vec3(0.25 * sign(index), 0.0, -1.0);
        let (knee, ankle) = bend(hip, ankle, self.thigh, self.shin, pole);
        let first = LEGS[index];
        bones[first] = bone(hip, knee, turn * Vec3::NEG_Z);
        bones[first + 1] = bone(knee, ankle, turn * Vec3::NEG_Z);
        bones[first + 2] = Transform::from_translation(ankle).with_rotation(turn);
    }

    /// On its back. What lies behind it here is the ground.
    fn limp(&self) -> Key {
        let ground = self.back - 0.13;
        Key {
            hands: [vec3(1.60, 1.55, ground), vec3(-1.30, 2.75, ground)],
            lean: 0.0,
            twist: 0.0,
            low: 0.1,
            curl: 0.55,
        }
    }

    /// Lets a beaten troll fall around its heels, and down until its back lies on the ground.
    pub fn lay_down(&self, now: &Now, bones: &mut [Transform]) {
        let Some(down) = now.down else {
            return;
        };
        // Faster and faster.
        let share = (down / LANDS).min(1.0);
        let fall = share * share;
        let bounce = 0.06 * step(0.85, 0.95, down) * (1.0 - step(0.95, 1.15, down));
        let shift = Transform::from_translation(vec3(0.0, (self.back - 0.25) * fall + bounce, 0.25))
            .with_rotation(about_x(fall * (FRAC_PI_2 - 0.06)))
            * Transform::from_translation(vec3(0.0, 0.0, -0.25));
        for bone in bones.iter_mut() {
            *bone = shift * *bone;
        }
    }
}

/// Where the hands and the trunk are at a moment of a movement, in the space of the body.
#[derive(Clone, Copy, Debug)]
pub struct Key {
    /// Right and left wrist.
    pub hands: [Vec3; 2],
    /// Trunk: bent forward, turned to the left, and lowered.
    pub lean: f32,
    pub twist: f32,
    pub low: f32,
    pub curl: f32,
}

impl Key {
    pub fn mix(self, other: Self, share: f32) -> Self {
        let share = share.clamp(0.0, 1.0);
        self.toward(other, share * share * (3.0 - 2.0 * share))
    }

    fn toward(self, other: Self, share: f32) -> Self {
        Self {
            hands: [0, 1].map(|i| self.hands[i].lerp(other.hands[i], share)),
            lean: self.lean.lerp(other.lean, share),
            twist: self.twist.lerp(other.twist, share),
            low: self.low.lerp(other.low, share),
            curl: self.curl.lerp(other.curl, share),
        }
    }

    /// The key at a share of a movement that passes through some others.
    pub fn along(keys: &[(f32, Self)], share: f32) -> Self {
        let next = keys.iter().position(|(at, _)| share < *at).unwrap_or(keys.len());
        match next {
            0 => keys[0].1,
            next if next == keys.len() => keys[next - 1].1,
            next => {
                let ((from, one), (to, other)) = (keys[next - 1], keys[next]);
                one.mix(other, (share - from) / (to - from))
            }
        }
    }
}

pub const REEL: Key = Key {
    hands: [vec3(1.15, 1.75, -0.3), vec3(-1.1, 1.5, -0.35)],
    lean: -0.4,
    twist: 0.35,
    low: 0.1,
    curl: 0.3,
};
const FLUNG: Key = Key {
    hands: [vec3(1.35, 1.9, -0.25), vec3(-1.35, 1.75, -0.1)],
    lean: 0.0,
    ..REEL
};
pub const DAZED: Key = Key {
    hands: [vec3(0.72, 0.72, -0.5), vec3(-0.72, 0.72, -0.5)],
    lean: 0.45,
    twist: 0.0,
    low: 0.24,
    curl: 0.4,
};

/// What a kind wants to look like at the moment.
pub struct Goal {
    pub key: Key,
    /// How quickly it gets there: the difference shrinks to a third in one part of a second out of so many.
    pub rate: f32,
    /// How far the mouth is open, in radians.
    pub jaw: f32,
}

/// The movements that all kinds share.
pub struct Frame {
    key: Key,
    feet: [Foot; 2],
    /// Which foot steps next.
    turn: usize,
    /// Sway of the hips and swing of the arms.
    stride: f32,
    gaze: Vec2,
    jaw: f32,
    ahead: f32,
    /// Seconds since its defeat in the picture before.
    down: f32,
}

impl Frame {
    pub fn new(rest: Key) -> Self {
        Self {
            key: rest,
            feet: default(),
            turn: 0,
            stride: 0.0,
            gaze: Vec2::ZERO,
            jaw: 0.0,
            ahead: 0.0,
            down: 0.0,
        }
    }

    /// Whoever is beaten or dazed forgets what it was about to do. `dazed` is how it stands there in a shock: [`DAZED`], unless it is in the middle
    /// of something that no shock ends, such as pulling at arms that are stuck.
    pub fn succumb(&mut self, build: &Build, now: &Now, dazed: Key, goal: &mut Goal, signs: &mut Signs) {
        if now.is_stunned {
            goal.key = dazed;
            goal.key.twist += 0.3 * sin(now.age * 2.6);
            goal.key.lean += 0.12 * sin(now.age * 3.7);
            goal.jaw = 0.35;
            signs.glow = 0.3 + 0.25 * sin(now.age * 13.0);
        }
        if let Some(down) = now.down {
            // The arms fly up while it falls, and drop to the ground right after the body.
            goal.key = if down < 0.7 { FLUNG } else { build.limp() };
            (goal.jaw, goal.rate) = (0.5, 9.0);
            signs.glow = (1.0 - down).max(0.0);
            // Once, however many pictures show this moment.
            if self.down < LANDS && down >= LANDS {
                signs.thud = Some((now.place * vec3(0.0, 0.0, 1.3), 1.0));
            }
        }
        self.down = now.down.unwrap_or(0.0);
    }

    /// Goes on towards the goal, and writes the bones that every troll has, on its legs.
    pub fn stand(&mut self, build: &Build, now: &Now, goal: &Goal, signs: &mut Signs, bones: &mut [Transform]) {
        let delta = now.delta;
        let velocity = now.own_velocity();
        let speed = velocity.with_y(0.0).length();
        let down = now.down.unwrap_or(0.0);
        let limp = step(0.7, 1.05, down);
        let mut share = 0.0;
        ease(&mut share, 1.0, goal.rate, delta);
        self.key = self.key.toward(goal.key, share);
        ease(&mut self.jaw, goal.jaw, 12.0, delta);
        ease(&mut self.ahead, velocity.z.clamp(-4.0, 4.0), 5.0, delta);

        if let Some(at) = self.walk(build, now, velocity, speed) {
            signs.thud = signs.thud.or(Some((at, 0.12 + 0.05 * speed)));
        }
        let back = now.place.rotation.inverse();
        let soles = [0, 1].map(|i| back * (self.feet[i].at - now.place.translation));
        // The weight goes over the foot that stands.
        let lifted = [0, 1].map(|i| {
            if self.feet[i].stands() {
                0.0
            } else {
                sin(self.feet[i].share * PI)
            }
        });
        ease(&mut self.stride, lifted[1] - lifted[0], 10.0, delta);

        let key = self.key;
        let breath = 0.012 * sin(now.age * 1.7);
        let middle = soles[0].midpoint(soles[1]);
        let lean = key.lean - 0.05 * self.ahead + 0.02 * sin(now.age * 1.7) - 0.22 * now.hurt * now.blow.z;
        let twist = key.twist + 0.13 * self.stride * (speed / 3.0).min(1.0);
        let sway = 0.09 * self.stride;
        let jerk = now.blow * (0.10 * now.hurt * now.hurt);
        let hips = Transform::from_translation(
            build.pelvis
                + vec3(
                    0.5 * middle.x + sway,
                    0.5 * middle.y - key.low - 0.05 * self.stride.abs() + 0.5 * breath,
                    0.35 * middle.z + 0.20 * key.lean.max(0.0),
                )
                + jerk,
        )
        .with_rotation(about_y(0.4 * twist) * about_z(0.06 * self.stride) * about_x(-0.25 * lean));
        let turn = |share: f32| {
            about_y(share * twist) * about_z(-0.05 * self.stride + 0.2 * now.hurt * now.blow.x) * about_x(-share * lean)
        };
        let belly = hips * Transform::from_translation(build.waist - build.pelvis).with_rotation(turn(0.35));
        let chest = belly
            * Transform::from_translation(build.ribs - build.waist)
                .with_rotation(turn(0.45))
                .with_scale(vec3(1.0, 1.0, 1.0 + 2.0 * breath));
        bones[HIPS] = hips;
        bones[BELLY] = belly;
        bones[CHEST] = chest;
        // The head looks at the hero.
        let gaze = now
            .prey
            .filter(|_| now.down.is_none() && !now.is_stunned)
            .map_or(Vec2::ZERO, |prey| {
                let way = chest.rotation.inverse() * (prey + Vec3::Y * 1.3 - chest.translation);
                let up = way.y - (build.neck.y - build.ribs.y);
                vec2(
                    atan2(-way.x, -way.z).clamp(-0.9, 0.9),
                    atan2(up, vec2(way.x, way.z).length()).clamp(-0.6, 0.7),
                )
            });
        // It falls back and to the side when nobody holds it any longer.
        let gaze = if down > 0.7 { vec2(0.45, 0.85) } else { gaze };
        ease(&mut self.gaze, gaze, 5.0, delta);
        let nod = if now.is_stunned {
            -0.5 + 0.2 * cos(now.age * 3.0)
        } else {
            0.0
        };
        let head = chest
            * Transform::from_translation(build.neck - build.ribs)
                .with_rotation(about_y(self.gaze.x) * about_x(self.gaze.y + nod + 0.5 * self.jaw - 0.1))
                .with_scale(vec3(1.0, 1.0, 1.0 / chest.scale.z));
        bones[HEAD] = head;
        signs.eyes = head * (build.brow - build.neck);
        bones[JAW] = head * Transform::from_translation(build.chin - build.neck).with_rotation(about_x(-self.jaw));
        for index in 0..2 {
            let s = sign(index);
            let at = chest * (on(s, build.shoulder) - build.ribs);
            // Arms swing against the legs.
            let swing = vec3(0.0, 0.05 * self.stride.abs(), 0.42 * s * self.stride) * (speed / 2.5).min(1.0);
            let hand = key.hands[index] + swing + vec3(sway, -0.4 * key.low, 0.0) + jerk;
            let pole = chest.rotation * vec3(0.55 * s, -0.25, 1.0 - 1.2 * limp);
            let front = chest.rotation * vec3(0.35 * -s, 0.35, -1.0);
            build.arm(bones, index, [at, hand], pole, front, key.curl);
            let at = hips * (on(s, build.hip) - build.pelvis);
            // The heels drop to the ground, one leg stays bent.
            let sole = vec3(0.44 * s, 0.04 + 0.26 * index as f32, build.back - 0.16);
            build.leg(
                bones,
                index,
                at,
                soles[index].lerp(sole, limp),
                about_y(-(0.16 + 0.5 * limp) * s) * about_x(-0.5 * lifted[index]),
            );
        }
    }

    /// Moves the feet, one after the other. Returns where one has just come down.
    fn walk(&mut self, build: &Build, now: &Now, velocity: Vec3, speed: f32) -> Option<Vec3> {
        let seconds = (0.95 / speed.max(0.5)).clamp(0.3, 0.46);
        let slack = if speed > 0.3 { 0.12 } else { 0.22 };
        let mut thud = None;
        for index in 0..2 {
            let stance = on(sign(index), build.stance);
            let goal = now.place * (stance + velocity.with_y(0.0) * (build.stride * seconds));
            let goal = goal.with_y(now.ground(goal));
            let may = index == self.turn && self.feet[1 - index].stands() && now.down.is_none();
            if self.feet[index].step(goal, slack, may, seconds, 0.16 + 0.03 * speed, now.delta) {
                self.turn = 1 - index;
                thud = Some(self.feet[index].at);
            } else if self.feet[index].stands() && index == self.turn && may {
                // It stands well already, so it is the turn of the other one.
                self.turn = 1 - index;
            }
        }
        thud.filter(|_| speed > 0.8)
    }
}

/// Some strands of moss: narrow, pointed, hanging down.
pub fn tuft(shape: &mut Shape, rng: &mut Rng, root: &Point, look: Look) {
    let along = root.normal.cross(Vec3::Y).normalize_or(Vec3::X);
    for _ in 0..4 {
        let from = root.at + along * rng.range(-0.05, 0.05) - root.normal * 0.012;
        let out = (root.normal + rng.heading() * 0.4).normalize();
        let length = rng.range(0.07, 0.24);
        let across = (along + rng.heading() * 0.6).normalize() * rng.range(0.006, 0.013);
        let tip = from + out * (0.03 + 0.22 * length) - Vec3::Y * length;
        let shade = rng.range(0.3, 1.0);
        let ids = [(from - across, 0.8), (from + across, 0.8), (tip, 1.25)].map(|(at, light)| {
            shape.point(Point {
                at,
                look: look.shaded(light * shade),
                ..*root
            })
        });
        shape.triangles.push(ids);
    }
}
