//! Skeletons: the pose in which a model was made, and the arithmetic that all movements share.
//!
//! Bones are not nested. Every movement computes where each bone is in the space of the body, from the places of joints, hands and
//! feet. So a foot that stands on the ground stays there, whatever the rest of the body does.

use bevy::prelude::*;
use ts_ai::{Attack, Mood};
use ts_collision::Solids;

use crate::shape::Shape;

/// The model of one kind of enemy as its code makes it, with its origin at the soles, looking along −Z. It becomes a file, and the game reads
/// that (`body`).
pub struct Model {
    pub shape: Shape,
    /// How often the painted surface repeats per metre.
    pub grain: f32,
    /// Every bone in the pose of the model.
    pub bind: Vec<Transform>,
    /// What it throws, 1 m in radius, if it throws anything.
    pub missile: Option<Shape>,
    /// What stays of that on the ground if it does not look like what flies, also 1 m in radius. A tenth of its height is seen.
    pub splash: Option<Shape>,
}

/// What a movement needs to know in this frame.
pub struct Now<'a> {
    /// Length of the frame, and the age of the enemy.
    pub delta: f32,
    pub age: f32,
    /// Where the body is shown.
    pub place: Transform,
    pub velocity: Vec3,
    pub is_grounded: bool,
    pub mood: Mood,
    /// How much of the warning, the strike or the staggering is over.
    pub share: f32,
    /// The attack that belongs to the warning or strike. During a recovery the one that has met nobody, for as long as it stands open.
    pub attack: Option<(u8, &'a Attack)>,
    /// 1 right after a blow, then fading, and the direction of the blow in the space of the body.
    pub hurt: f32,
    pub blow: Vec3,
    pub is_stunned: bool,
    /// Seconds since its defeat, at the time of this picture.
    pub down: Option<f32>,
    /// Where the hero is, in the space of the body.
    pub prey: Option<Vec3>,
    pub solids: Option<&'a Solids>,
}

/// What a movement tells the rest of the game.
#[derive(Clone, Copy, Debug, Default)]
pub struct Signs {
    /// Brightness of eyes and lamps: 1 is usual.
    pub glow: f32,
    /// A heavy foot or body came down here, in the world, with this force from 0 to 1.
    pub thud: Option<(Vec3, f32)>,
    /// Sparks fly here, in the world.
    pub spark: Option<Vec3>,
    /// Between the eyes, in the space of the body: there the gleam of a warning shines.
    pub eyes: Vec3,
}

/// The movements of one enemy.
pub trait Motion: Send + Sync {
    /// How many bones it moves. A body with another number is refused.
    fn bones(&self) -> usize;

    /// Writes the pose of this frame, one place for every bone of the model.
    fn pose(&mut self, now: &Now, bones: &mut [Transform]) -> Signs;
}

impl Now<'_> {
    /// An enemy that stands around: where tests begin.
    #[cfg(test)]
    pub fn calm(place: Transform, age: f32) -> Self {
        Self {
            delta: 1.0 / 60.0,
            age,
            place,
            velocity: Vec3::ZERO,
            is_grounded: true,
            mood: Mood::Guard,
            share: 0.0,
            attack: None,
            hurt: 0.0,
            blow: Vec3::Z,
            is_stunned: false,
            down: None,
            prey: Some(vec3(0.5, 0.0, -4.0)),
            solids: None,
        }
    }

    /// Height of the ground under a place in the world. On a platform or a root this is the height of the soles.
    pub fn ground(&self, at: Vec3) -> f32 {
        let soles = self.place.translation.y;
        let ground = self.solids.map_or(soles, |solids| solids.ground(at.x, at.z));
        if (ground - soles).abs() < 0.9 { ground } else { soles }
    }

    /// Velocity in the space of the body.
    pub fn own_velocity(&self) -> Vec3 {
        self.place.rotation.inverse() * self.velocity
    }
}

/// A bone from one joint to the next. `front` is a direction that the front of the limb faces.
pub fn bone(from: Vec3, to: Vec3, front: Vec3) -> Transform {
    let along = (to - from).normalize_or(Vec3::Y);
    let side = along
        .cross(front)
        .try_normalize()
        .unwrap_or(along.any_orthonormal_vector());
    let turn = Quat::from_mat3(&Mat3::from_cols(side, along, side.cross(along)));
    Transform::from_translation(from).with_rotation(turn)
}

/// The elbow or knee between two joints: `pole` is the direction in which it points. The second place is where the limb ends if
/// the goal is out of its reach.
pub fn bend(from: Vec3, to: Vec3, upper: f32, lower: f32, pole: Vec3) -> (Vec3, Vec3) {
    let way = to - from;
    let length = way
        .length()
        .clamp((upper - lower).abs() + 0.02, (upper + lower) * 0.998);
    let along = way.normalize_or(Vec3::NEG_Y);
    let ahead = (upper * upper - lower * lower + length * length) / (2.0 * length);
    let aside = (upper * upper - ahead * ahead).max(0.0).sqrt();
    let out = (pole - along * pole.dot(along))
        .try_normalize()
        .unwrap_or(along.any_orthonormal_vector());
    (from + along * ahead + out * aside, from + along * length)
}

/// Moves a value towards its goal, faster when it is far away. `rate` is per second.
pub fn ease<T>(value: &mut T, goal: T, rate: f32, delta: f32)
where
    T: Copy + std::ops::Add<Output = T> + std::ops::Sub<Output = T> + std::ops::Mul<f32, Output = T>,
{
    *value = *value + (goal - *value) * (1.0 - (-rate * delta).exp());
}

/// A foot that stands still in the world until it has to take a step.
#[derive(Clone, Copy, Debug)]
pub struct Foot {
    pub at: Vec3,
    from: Vec3,
    /// 1 when it stands.
    pub share: f32,
}

impl Default for Foot {
    fn default() -> Self {
        Self {
            at: Vec3::splat(f32::MAX),
            from: Vec3::ZERO,
            share: 1.0,
        }
    }
}

impl Foot {
    pub fn stands(&self) -> bool {
        self.share >= 1.0
    }

    /// Goes on by one frame. `goal` is where it wants to stand. It begins a step only when it `may`, and when it is farther away
    /// than `slack`. Returns whether it has just come down.
    pub fn step(&mut self, goal: Vec3, slack: f32, may: bool, seconds: f32, lift: f32, delta: f32) -> bool {
        if self.at.distance_squared(goal) > 9.0 {
            // It was put somewhere else.
            *self = Self {
                at: goal,
                ..Self::default()
            };
            return false;
        }
        if self.stands() {
            if may && self.at.distance(goal) > slack {
                self.from = self.at;
                self.share = 0.0;
            } else {
                return false;
            }
        }
        self.share = (self.share + delta / seconds).min(1.0);
        let smooth = self.share * self.share * (3.0 - 2.0 * self.share);
        self.at = self.from.lerp(goal, smooth) + Vec3::Y * (4.0 * lift * self.share * (1.0 - self.share));
        self.stands()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limb_keeps_its_lengths_and_bends_to_its_pole() {
        for to in [vec3(0.5, -0.6, 0.1), vec3(0.0, -5.0, 0.0), vec3(0.01, 0.0, 0.0)] {
            let (knee, foot) = bend(Vec3::ZERO, to, 0.6, 0.5, Vec3::NEG_Z);
            assert!(
                (knee.length() - 0.6).abs() < 1e-3 && (foot.distance(knee) - 0.5).abs() < 1e-3,
                "{to}"
            );
            assert!(knee.z <= 1e-4);
        }
    }

    #[test]
    fn a_bone_has_its_axis_along_the_limb() {
        let bone = bone(Vec3::X, vec3(1.0, 2.0, 1.0), Vec3::NEG_Z);
        assert!((bone.rotation * Vec3::Y).distance(vec3(0.0, 2.0, 1.0).normalize()) < 1e-5);
        assert!(bone.rotation.is_normalized() && bone.translation == Vec3::X);
    }

    #[test]
    fn a_foot_stands_still_until_it_has_to_step() {
        let mut foot = Foot::default();
        foot.step(Vec3::ZERO, 0.3, true, 0.2, 0.1, 0.016);
        assert_eq!(foot.at, Vec3::ZERO);
        assert!(!foot.step(Vec3::X * 0.2, 0.3, true, 0.2, 0.1, 0.016));
        assert_eq!(foot.at, Vec3::ZERO);
        let landed = (0..20)
            .filter(|_| foot.step(Vec3::X * 0.5, 0.3, true, 0.2, 0.1, 0.016))
            .count();
        assert_eq!((landed, foot.at), (1, Vec3::X * 0.5));
    }
}
