//! Poses of a body and the geometry of its joints. Pure mathematics, in the frame of the model file: metres, the body looks
//! along +Z and has its left side at +X.

use bevy::prelude::*;

/// Joints that clips move, in the order of the files in `assets/characters/*.clips`: parents first, left before right.
pub const JOINTS: [&str; 52] = [
    "pelvis",
    "spine_01",
    "spine_02",
    "spine_03",
    "neck_01",
    "Head",
    "clavicle_l",
    "upperarm_l",
    "lowerarm_l",
    "hand_l",
    "index_01_l",
    "index_02_l",
    "index_03_l",
    "middle_01_l",
    "middle_02_l",
    "middle_03_l",
    "pinky_01_l",
    "pinky_02_l",
    "pinky_03_l",
    "ring_01_l",
    "ring_02_l",
    "ring_03_l",
    "thumb_01_l",
    "thumb_02_l",
    "thumb_03_l",
    "clavicle_r",
    "upperarm_r",
    "lowerarm_r",
    "hand_r",
    "index_01_r",
    "index_02_r",
    "index_03_r",
    "middle_01_r",
    "middle_02_r",
    "middle_03_r",
    "pinky_01_r",
    "pinky_02_r",
    "pinky_03_r",
    "ring_01_r",
    "ring_02_r",
    "ring_03_r",
    "thumb_01_r",
    "thumb_02_r",
    "thumb_03_r",
    "thigh_l",
    "calf_l",
    "foot_l",
    "ball_l",
    "thigh_r",
    "calf_r",
    "foot_r",
    "ball_r",
];
pub const COUNT: usize = JOINTS.len();

pub const HIPS: usize = 0;
pub const SPINE: [usize; 3] = [1, 2, 3];
pub const NECK: usize = 4;
pub const HEAD: usize = 5;
const ARM: usize = 6;
const ARM_LENGTH: usize = 19;
const LEG: usize = 44;

/// The left or the right half of the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::Left, Self::Right];

    /// 1 on the left, where +X is, and −1 on the right.
    pub fn sign(self) -> f32 {
        if self == Self::Left { 1.0 } else { -1.0 }
    }

    const fn arm(self) -> usize {
        ARM + if matches!(self, Self::Left) { 0 } else { ARM_LENGTH }
    }

    pub const fn collar(self) -> usize {
        self.arm()
    }

    pub const fn shoulder(self) -> usize {
        self.arm() + 1
    }

    pub const fn elbow(self) -> usize {
        self.arm() + 2
    }

    pub const fn hand(self) -> usize {
        self.arm() + 3
    }

    pub fn fingers(self) -> std::ops::Range<usize> {
        self.hand() + 1..self.arm() + ARM_LENGTH
    }

    pub const fn thigh(self) -> usize {
        LEG + if matches!(self, Self::Left) { 0 } else { 4 }
    }

    pub const fn calf(self) -> usize {
        self.thigh() + 1
    }

    pub const fn foot(self) -> usize {
        self.thigh() + 2
    }

    /// Where the toes begin.
    pub const fn ball(self) -> usize {
        self.thigh() + 3
    }
}

/// Turns of all joints and the place of the hips, each relative to its parent.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub hips: Vec3,
    pub turns: [Quat; COUNT],
}

/// Blends along the short way.
pub fn between(a: Quat, b: Quat, share: f32) -> Quat {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    (a * (1.0 - share) + b * share).normalize()
}

impl Pose {
    /// Goes towards another pose.
    pub fn blend(&mut self, other: &Self, share: f32) {
        self.blend_parts(other, share, share);
    }

    /// One arm goes towards another pose, from the collar to the fingers.
    pub fn blend_arm(&mut self, other: &Self, side: Side, share: f32) {
        let arm = side.arm()..side.arm() + ARM_LENGTH;
        for (turn, other) in self.turns[arm.clone()].iter_mut().zip(&other.turns[arm]) {
            *turn = between(*turn, *other, share);
        }
    }

    /// The legs bend as they do in another pose.
    pub fn blend_legs(&mut self, other: &Self) {
        self.turns[LEG..].copy_from_slice(&other.turns[LEG..]);
    }

    /// The same with one share for the hips and legs and another one for everything above.
    pub fn blend_parts(&mut self, other: &Self, legs: f32, above: f32) {
        self.hips = self.hips.lerp(other.hips, legs);
        for (joint, (turn, other)) in self.turns.iter_mut().zip(&other.turns).enumerate() {
            let share = match joint {
                HIPS | LEG.. => legs,
                1 => legs + 0.4 * (above - legs),
                _ => above,
            };
            if share > 0.0 {
                *turn = between(*turn, *other, share.min(1.0));
            }
        }
    }
}

/// How the joints of one model hang together.
#[derive(Clone, Debug)]
pub struct Rig {
    /// Place and turn of whatever carries the hips.
    pub base: Isometry3d,
    pub parents: [usize; COUNT],
    /// From the parent to the joint, in the frame of the parent.
    pub offsets: [Vec3; COUNT],
    pub rest: Pose,
    /// Where a hand holds things, seen from its joint: left and right.
    pub grips: [Isometry3d; 2],
    /// Where the body wears its two weapons: for each of them, left and right, the joint that carries it and its place there.
    /// `None` for a hand that the weapon does not need.
    pub worn: [[Option<(usize, Isometry3d)>; 2]; 2],
    /// Turns of the joints at rest, seen from outside.
    straight: [Quat; COUNT],
}

/// Where the feet of a pose stand: the ankle, the way in which the knee points, and the turn of the foot.
pub type Stand = [(Vec3, Vec3, Quat); 2];

impl Rig {
    pub fn new(
        base: Isometry3d,
        parents: [usize; COUNT],
        offsets: [Vec3; COUNT],
        rest: Pose,
        grips: [Isometry3d; 2],
    ) -> Self {
        let mut rig = Self {
            base,
            parents,
            offsets,
            rest,
            grips,
            worn: [[None; 2]; 2],
            straight: [Quat::IDENTITY; COUNT],
        };
        for joint in 0..COUNT {
            rig.straight[joint] = rig.turn_of(&rig.rest, joint);
        }
        rig
    }

    /// Turn of a joint, seen from outside.
    pub fn turn_of(&self, pose: &Pose, joint: usize) -> Quat {
        let mut turn = pose.turns[joint];
        let mut at = joint;
        while at != HIPS {
            at = self.parents[at];
            turn = pose.turns[at] * turn;
        }
        self.base.rotation * turn
    }

    /// Place of a joint, seen from outside.
    pub fn place_of(&self, pose: &Pose, joint: usize) -> Vec3 {
        let mut place = Vec3::ZERO;
        let mut at = joint;
        while at != HIPS {
            place = self.offsets[at] + pose.turns[at] * place;
            at = self.parents[at];
        }
        self.base.rotation * (pose.hips + pose.turns[HIPS] * place) + Vec3::from(self.base.translation)
    }

    /// The turn that brings a joint from its rest to the pose, seen from outside.
    pub fn way_from_rest(&self, pose: &Pose, joint: usize) -> Quat {
        self.turn_of(pose, joint) * self.straight[joint].inverse()
    }

    /// Turn of a joint at rest, seen from outside.
    pub fn at_rest(&self, joint: usize) -> Quat {
        self.straight[joint]
    }

    fn turn_above(&self, pose: &Pose, joint: usize) -> Quat {
        if joint == HIPS {
            self.base.rotation
        } else {
            self.turn_of(pose, self.parents[joint])
        }
    }

    /// Turns a joint and everything that hangs on it by a turn that is seen from outside.
    pub fn turn(&self, pose: &mut Pose, joint: usize, by: Quat) {
        let above = self.turn_above(pose, joint);
        pose.turns[joint] = (above.inverse() * by * above * pose.turns[joint]).normalize();
    }

    /// Gives a joint a turn that is seen from outside, by a share.
    pub fn set_turn(&self, pose: &mut Pose, joint: usize, turn: Quat, share: f32) {
        let own = self.turn_above(pose, joint).inverse() * turn;
        pose.turns[joint] = between(pose.turns[joint], own, share);
    }

    /// Length of a straight arm from the shoulder to the middle of the closed hand.
    pub fn arm(&self, side: Side) -> f32 {
        self.offsets[side.elbow()].length()
            + self.offsets[side.hand()].length()
            + self.grips[side as usize].translation.length()
    }

    /// Length of a straight leg from the hip to the ankle.
    pub fn leg(&self, side: Side) -> f32 {
        self.offsets[side.calf()].length() + self.offsets[side.foot()].length()
    }

    /// The axis on which the knee of a posed leg bends.
    pub fn across(&self, pose: &Pose, side: Side) -> Vec3 {
        self.way_from_rest(pose, side.thigh()) * Vec3::X
    }

    /// Place and turn of a weapon that is worn.
    pub fn worn_at(&self, pose: &Pose, slot: u8, side: Side) -> Option<Isometry3d> {
        let (joint, place) = self.worn[usize::from(slot & 1)][side as usize]?;
        Some(Isometry3d::new(self.place_of(pose, joint), self.turn_of(pose, joint)) * place)
    }

    /// Where the feet stand, to put them there again after the hips have moved.
    pub fn stand_of(&self, pose: &Pose) -> Stand {
        Side::BOTH.map(|side| {
            let [hip, knee, ankle] = [side.thigh(), side.calf(), side.foot()].map(|joint| self.place_of(pose, joint));
            // The knee goes on pointing where it does, and to the front in a straight leg.
            let knee = knee - hip.midpoint(ankle) + Vec3::Z * 0.03;
            (ankle, knee, self.turn_of(pose, side.foot()))
        })
    }

    /// Puts both feet where they stood.
    pub fn stand_on(&self, pose: &mut Pose, stand: &Stand) {
        for (side, (ankle, knee, turn)) in Side::BOTH.into_iter().zip(stand) {
            self.step(pose, side, *ankle, *knee, 1.0);
            self.set_turn(pose, side.foot(), *turn, 1.0);
        }
    }

    /// The shoulder comes along when an arm alone is too short for a place.
    pub fn stretch(&self, pose: &mut Pose, side: Side, place: Vec3, share: f32) {
        const MOST: f32 = 0.55;
        let shoulder = self.place_of(pose, side.shoulder());
        let bone = shoulder - self.place_of(pose, side.collar());
        let missing = shoulder.distance(place) - 0.95 * self.arm(side);
        if missing <= 0.0 || bone.length_squared() < 1e-6 {
            return;
        }
        let angle = (missing / bone.length()).min(MOST) * share;
        let axis = bone.cross(place - shoulder).normalize_or_zero();
        self.turn(pose, side.collar(), Quat::from_scaled_axis(axis * angle));
    }

    /// Place and turn of the closed hand.
    pub fn grip_of(&self, pose: &Pose, side: Side) -> Isometry3d {
        let grip = self.grips[side as usize];
        let (place, turn) = (self.place_of(pose, side.hand()), self.turn_of(pose, side.hand()));
        Isometry3d::new(place + turn * Vec3::from(grip.translation), turn * grip.rotation)
    }

    /// Bends an arm so that the closed hand is at a place. `thumb` and `knuckles` say how it is turned there: the ways from
    /// the little finger to the thumb and from the wrist to the fingers. The elbow points towards `elbow`.
    pub fn reach(
        &self,
        pose: &mut Pose,
        side: Side,
        place: Vec3,
        thumb: Vec3,
        knuckles: Vec3,
        elbow: Vec3,
        share: f32,
    ) {
        if share <= 0.0 {
            return;
        }
        let out = Vec3::X * side.sign();
        // How the hand is turned compared to its rest, where the fingers point outwards and the thumb to the front.
        let hand = frame(knuckles, thumb) * frame(out, Vec3::Z).inverse() * self.straight[side.hand()];
        let wrist = place - hand * Vec3::from(self.grips[side as usize].translation);
        let limb = [side.shoulder(), side.elbow(), side.hand()];
        // At rest the forearm would bend to the front.
        let forearm = self.bend(pose, limb, wrist, elbow, out.cross(Vec3::Z), share);
        // The forearm takes over half of the twist of the hand.
        let twist = forearm.inverse() * hand * self.straight[side.hand()].inverse();
        let about = Vec3::new(twist.x, twist.y, twist.z).dot(out);
        let half = between(Quat::IDENTITY, Quat::from_xyzw(out.x * about, 0.0, 0.0, twist.w), 0.5);
        self.set_turn(pose, side.elbow(), forearm * half * self.straight[side.elbow()], share);
        self.set_turn(pose, side.hand(), hand, share);
    }

    /// Bends a leg so that the ankle is at a place. The knee points towards `knee`.
    pub fn step(&self, pose: &mut Pose, side: Side, ankle: Vec3, knee: Vec3, share: f32) {
        self.bend(
            pose,
            [side.thigh(), side.calf(), side.foot()],
            ankle,
            knee,
            Vec3::X,
            share,
        );
    }

    /// Puts the ball of a foot on a place. `turn` is how the foot is turned compared to one that stands flat and looks ahead.
    pub fn tread(&self, pose: &mut Pose, side: Side, ball: Vec3, turn: Quat, knee: Vec3) {
        let [ankle, toes] = [side.foot(), side.ball()].map(|joint| self.place_of(&self.rest, joint));
        self.step(pose, side, ball - turn * (toes - ankle), knee, 1.0);
        self.set_turn(pose, side.foot(), turn * self.straight[side.foot()], 1.0);
    }

    /// Two bones that meet a place with their end. `hinge` is the axis in the middle at rest: the turn from the first bone to
    /// the second one when the limb bends. Returns the way of the second bone from rest.
    fn bend(&self, pose: &mut Pose, limb: [usize; 3], place: Vec3, pole: Vec3, hinge: Vec3, share: f32) -> Quat {
        let [root, middle, end] = limb;
        let start = self.place_of(pose, root);
        let bones = [middle, end].map(|joint| self.offsets[joint]);
        let [upper, lower] = bones.map(Vec3::length);
        let way = place - start;
        let ahead = way.normalize_or(Vec3::NEG_Y);
        let far = way.length().clamp((upper - lower).abs() + 0.02, upper + lower - 0.002);
        let along = (upper * upper - lower * lower + far * far) / (2.0 * far);
        let aside = (pole - ahead * pole.dot(ahead)).normalize_or(ahead.any_orthonormal_vector());
        let first = ahead * along + aside * (upper * upper - along * along).max(0.0).sqrt();
        let second = ahead * far - first;
        // Lies across both bones. Even a straight limb has it, because the length stops a little earlier.
        let across = first.cross(second).normalize_or(hinge);
        let at_rest = [root, middle].map(|joint| self.straight[joint]);
        let turn = |i: usize, way: Vec3| frame(way, across) * frame(at_rest[i] * bones[i], hinge).inverse();
        let [first, second] = [turn(0, first), turn(1, second)];
        self.set_turn(pose, root, first * at_rest[0], share);
        self.set_turn(pose, middle, second * at_rest[1], share);
        second
    }

    /// Closes the fingers: 0 leaves them, 1 makes a fist around a handle.
    pub fn close(&self, pose: &mut Pose, side: Side, share: f32) {
        self.curl(pose, side, 1.0, share);
    }

    /// Bends the fingers: a hand that is `closed` by 0 is stretched out, by 1 it is a fist.
    pub fn curl(&self, pose: &mut Pose, side: Side, closed: f32, share: f32) {
        if share <= 0.0 {
            return;
        }
        let curl = Vec3::NEG_Z * side.sign();
        let fingers = side.hand() + 1;
        for finger in 0..5 {
            let (axis, bends) = if finger == 4 {
                (Vec3::new(0.8, 0.0, -0.6 * side.sign()), [0.35, 0.5, 0.6])
            } else {
                (curl, [0.95, 1.35, 0.8])
            };
            for (i, bend) in bends.into_iter().enumerate() {
                let joint = fingers + 3 * finger + i;
                let own = self.straight[joint].inverse() * axis;
                let turn = self.rest.turns[joint] * Quat::from_axis_angle(own.normalize(), closed * bend);
                pose.turns[joint] = between(pose.turns[joint], turn, share);
            }
        }
    }

    /// The same pose with left and right exchanged.
    pub fn mirror(&self, pose: &Pose) -> Pose {
        let base = self.base.rotation;
        let mut turned = Pose {
            hips: base.inverse() * ((base * pose.hips) * Vec3::new(-1.0, 1.0, 1.0)),
            ..*pose
        };
        let mut world = [Quat::IDENTITY; COUNT];
        for joint in 0..COUNT {
            let above = if joint == HIPS {
                base
            } else {
                world[self.parents[joint]]
            };
            world[joint] = above * pose.turns[joint];
        }
        let mut done = [Quat::IDENTITY; COUNT];
        for joint in 0..COUNT {
            let other = twin(joint);
            // The way from rest to the pose, seen from outside and in the mirror.
            let way = world[other] * self.straight[other].inverse();
            done[joint] = Quat::from_xyzw(way.x, -way.y, -way.z, way.w) * self.straight[joint];
            let above = if joint == HIPS { base } else { done[self.parents[joint]] };
            turned.turns[joint] = (above.inverse() * done[joint]).normalize();
        }
        turned
    }
}

/// The same joint on the other side.
fn twin(joint: usize) -> usize {
    match joint {
        ..ARM => joint,
        joint if joint < ARM + ARM_LENGTH => joint + ARM_LENGTH,
        joint if joint < LEG => joint - ARM_LENGTH,
        joint if joint < LEG + 4 => joint + 4,
        _ => joint - 4,
    }
}

/// The turn that brings X to `along` and Y close to `up`.
fn frame(along: Vec3, up: Vec3) -> Quat {
    let x = along.normalize_or(Vec3::X);
    let z = x.cross(up).normalize_or(x.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A plain body with straight arms and legs.
    pub fn doll() -> Rig {
        let parent = |name: &str| match name {
            "pelvis" => None,
            "spine_01" | "thigh_l" | "thigh_r" => Some("pelvis".to_owned()),
            "spine_02" => Some("spine_01".to_owned()),
            "spine_03" => Some("spine_02".to_owned()),
            "neck_01" | "clavicle_l" | "clavicle_r" => Some("spine_03".to_owned()),
            "Head" => Some("neck_01".to_owned()),
            _ => {
                let (stem, side) = name.rsplit_once('_').expect("a side");
                let above = match stem {
                    "upperarm" => "clavicle".to_owned(),
                    "lowerarm" => "upperarm".to_owned(),
                    "hand" => "lowerarm".to_owned(),
                    "calf" => "thigh".to_owned(),
                    "foot" => "calf".to_owned(),
                    "ball" => "foot".to_owned(),
                    _ => match stem.split_once("_0").expect("a finger") {
                        (_, "1") => "hand".to_owned(),
                        (finger, number) => format!("{finger}_0{}", number.parse::<u8>().expect("a number") - 1),
                    },
                };
                Some(format!("{above}_{side}"))
            }
        };
        let index = |name: &str| JOINTS.iter().position(|joint| *joint == name).expect("a joint");
        let parents = std::array::from_fn(|i| parent(JOINTS[i]).map_or(0, |name| index(&name)));
        let offsets = std::array::from_fn(|i| {
            let side = if JOINTS[i].ends_with("_l") { 1.0 } else { -1.0 };
            match JOINTS[i].trim_end_matches(['l', 'r']) {
                "pelvis" => Vec3::ZERO,
                "clavicle_" => Vec3::new(0.03 * side, 0.15, 0.0),
                "upperarm_" => Vec3::new(0.15 * side, 0.0, 0.0),
                "lowerarm_" | "hand_" => Vec3::new(0.25 * side, 0.0, 0.0),
                "thigh_" => Vec3::new(0.1 * side, 0.0, 0.0),
                "calf_" | "foot_" => Vec3::NEG_Y * 0.42,
                name if name.contains("_0") && !name.starts_with("spine") && !name.starts_with("neck") => {
                    Vec3::new(0.03 * side, 0.0, 0.0)
                }
                _ => Vec3::Y * 0.12,
            }
        });
        let grips = Side::BOTH.map(|side| Isometry3d::from_translation(Vec3::new(0.08 * side.sign(), -0.03, 0.0)));
        let rest = Pose {
            hips: Vec3::Y * 0.95,
            turns: [Quat::IDENTITY; COUNT],
        };
        Rig::new(Isometry3d::IDENTITY, parents, offsets, rest, grips)
    }

    #[test]
    fn a_hand_reaches_a_place_and_holds_it_as_wanted() {
        let rig = doll();
        for side in Side::BOTH {
            let mut pose = rig.rest;
            let shoulder = rig.place_of(&pose, side.shoulder());
            let place = shoulder + Vec3::new(-0.05 * side.sign(), 0.3, 0.35);
            rig.reach(&mut pose, side, place, Vec3::Y, Vec3::Z, Vec3::X * side.sign(), 1.0);
            let grip = rig.grip_of(&pose, side);
            assert!(
                Vec3::from(grip.translation).distance(place) < 1e-3,
                "{side:?}: {grip:?}"
            );
            // At rest the thumb is in front and the fingers point outwards.
            let turn = rig.turn_of(&pose, side.hand());
            assert!((turn * Vec3::Z).distance(Vec3::Y) < 1e-3);
            assert!((turn * Vec3::X * side.sign()).distance(Vec3::Z) < 1e-3);
            let elbow = rig.place_of(&pose, side.elbow());
            assert!(
                (elbow - shoulder).x * side.sign() > 0.05,
                "the elbow points outwards: {elbow}"
            );
        }
    }

    #[test]
    fn a_foot_steps_on_a_place_with_the_knee_in_front() {
        let rig = doll();
        let mut pose = rig.rest;
        let hip = rig.place_of(&pose, Side::Left.thigh());
        let ankle = hip + Vec3::new(0.0, -0.6, 0.3);
        rig.step(&mut pose, Side::Left, ankle, Vec3::Z, 1.0);
        assert!(rig.place_of(&pose, Side::Left.foot()).distance(ankle) < 1e-3);
        assert!(rig.place_of(&pose, Side::Left.calf()).z > 0.3);
    }

    #[test]
    fn a_hand_that_cannot_reach_stretches_towards_the_place() {
        let rig = doll();
        let mut pose = rig.rest;
        let shoulder = rig.place_of(&pose, Side::Left.shoulder());
        rig.reach(
            &mut pose,
            Side::Left,
            shoulder + Vec3::Y * 3.0,
            Vec3::Z,
            Vec3::Y,
            Vec3::X,
            1.0,
        );
        let wrist = rig.place_of(&pose, Side::Left.hand());
        assert!((wrist - shoulder).normalize().dot(Vec3::Y) > 0.99 && (wrist - shoulder).length() > 0.49);
    }

    #[test]
    fn a_mirrored_pose_exchanges_the_hands_and_twice_is_the_same() {
        let rig = doll();
        let mut pose = rig.rest;
        pose.hips.x = 0.1;
        rig.turn(&mut pose, SPINE[1], Quat::from_rotation_y(0.4));
        rig.reach(
            &mut pose,
            Side::Right,
            Vec3::new(-0.3, 1.5, 0.4),
            Vec3::Y,
            Vec3::Z,
            Vec3::NEG_X,
            1.0,
        );
        let other = rig.mirror(&pose);
        for (joint, name) in JOINTS.iter().enumerate() {
            let [a, b] = [rig.place_of(&pose, joint), rig.place_of(&other, twin(joint))];
            assert!((a * Vec3::new(-1.0, 1.0, 1.0)).distance(b) < 1e-4, "{name}");
        }
        let back = rig.mirror(&other);
        assert!((0..COUNT).all(|joint| back.turns[joint].dot(pose.turns[joint]).abs() > 0.9999));
    }

    #[test]
    fn closed_fingers_come_close_to_the_palm() {
        let rig = doll();
        for side in Side::BOTH {
            let mut pose = rig.rest;
            let tip = side.hand() + 6;
            let before = rig.place_of(&pose, tip);
            rig.close(&mut pose, side, 1.0);
            let after = rig.place_of(&pose, tip);
            assert!(after.y < before.y - 0.02, "{side:?}: {before} to {after}");
        }
    }

    #[test]
    fn legs_and_chest_blend_on_their_own() {
        let rig = doll();
        let mut other = rig.rest;
        for joint in [Side::Left.thigh(), Side::Left.shoulder()] {
            other.turns[joint] = Quat::from_rotation_x(1.0);
        }
        let mut pose = rig.rest;
        pose.blend_parts(&other, 0.0, 1.0);
        assert_eq!(pose.turns[Side::Left.thigh()], rig.rest.turns[Side::Left.thigh()]);
        assert!(pose.turns[Side::Left.shoulder()].dot(other.turns[Side::Left.shoulder()]) > 0.9999);
    }
}
