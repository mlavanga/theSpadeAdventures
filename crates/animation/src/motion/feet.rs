//! Feet that stay where they are while the body above them turns or stands differently, and follow it one after the other.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::gait::rise;
use super::{Motion, Now, smooth, towards, wrap};
use crate::looks::looks;
use crate::pose::{HIPS, Pose, Rig, SPINE, Side, Stand};

/// One foot, compared to where the pose has it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Foot {
    /// How far it is turned to the left of it, around the middle of the body, and then shifted on the ground.
    pub away: f32,
    apart: Vec3,
    /// How far it still is above the ground because the movement before has lifted it.
    high: f32,
    /// Share of its step that is done, and how high this step goes.
    pub step: Option<f32>,
    height: f32,
    /// Its ankle as it was shown last, and the direction of its toes as an angle.
    shown: Option<(Vec3, f32)>,
}

impl Foot {
    /// How far its step lifts it.
    fn lift(&self) -> f32 {
        self.step.map_or(0.0, |share| self.height * (PI * share).sin())
    }

    /// Comes nearer to its place by a share of the way.
    fn approach(&mut self, goal: f32, share: f32) {
        self.away += (goal - self.away) * share;
        self.apart *= 1.0 - share;
    }
}

impl Motion {
    /// Puts the feet of a body that may have turned since the last frame. `stand` is where they belong as soon as nothing blends.
    pub(super) fn plant(&mut self, rig: &Rig, now: &Now, stand: &Stand, pose: &mut Pose) {
        let pivot = &looks().people.step;
        let turned = now.turning * now.dt;
        let back = Quat::from_rotation_y(-turned);
        let has_changed = self.since == 0.0;
        let toes = |side: Side, turn: Quat| {
            let ahead = turn * rig.at_rest(side.foot()).inverse() * Vec3::Z;
            ahead.x.atan2(ahead.z)
        };
        for (side, foot) in Side::BOTH.into_iter().zip(&mut self.feet) {
            foot.away -= turned;
            foot.apart = back * foot.apart;
            let (ankle, _, turn) = stand[side as usize];
            if let Some((place, ahead)) = foot.shown.filter(|_| has_changed) {
                foot.away = wrap(ahead - turned - toes(side, turn));
                let apart = back * place - Quat::from_rotation_y(foot.away) * ankle;
                foot.apart = apart.with_y(0.0);
                foot.high = (apart.y - foot.lift()).max(0.0);
            }
        }
        // Where the body will be when it has turned a little farther.
        let goal = (now.turning * pivot.ahead).clamp(-0.6, 0.6);
        for foot in &mut self.feet {
            // Nothing holds a foot that is in the air.
            if foot.high > 0.01 {
                foot.approach(goal, towards(12.0, now.dt));
            }
            foot.high -= foot.high * towards(12.0, now.dt);
            let Some(before) = foot.step else { continue };
            let after = (before + now.dt / pivot.seconds).min(1.0);
            // The share of what is still left of the way.
            let left = |done: f32| (1.0 - smooth(done)).max(1e-6);
            let share = if after < 1.0 {
                1.0 - left(after) / left(before)
            } else {
                1.0
            };
            foot.approach(goal, share);
            foot.step = Some(after).filter(|after| *after < 1.0);
        }
        if self.feet.iter().all(|foot| foot.step.is_none()) && now.dt > 0.0 {
            // As soon as the body rests, they are brought into order.
            let patience = if now.turning.abs() > 0.2 { 1.0 } else { 0.35 };
            let lateness = |side: Side| {
                let foot = &self.feet[side as usize];
                let late = (foot.away - goal).abs().max(foot.apart.length() / pivot.span);
                // The foot on the side to which the body turns is the first one.
                let is_first = side.sign() * now.turning > 0.0;
                late + if is_first { 1e-3 } else { 0.0 }
            };
            let [left, right] = Side::BOTH.map(lateness);
            let (side, late) = if left > right {
                (Side::Left, left)
            } else {
                (Side::Right, right)
            };
            // Nobody stands on a foot that is in the air.
            let ankle = |side: Side| stand[side as usize].0.y - rig.place_of(&rig.rest, side.foot()).y;
            let other = if side == Side::Left { Side::Right } else { Side::Left };
            if late > patience * pivot.late && ankle(other) < 0.02 {
                let foot = &mut self.feet[side as usize];
                foot.step = Some(0.0);
                foot.height = pivot.lift * (late / pivot.late).clamp(0.4, 1.0);
            }
        }
        let own = rig.stand_of(pose);
        let floor = self.floor;
        let mut there = *stand;
        let mut twists = [0.0; 2];
        for (side, foot) in Side::BOTH.into_iter().zip(&self.feet) {
            let (ankle, knee, turn) = &mut there[side as usize];
            let away = Quat::from_rotation_y(foot.away);
            let place = away * *ankle + foot.apart;
            let height = rise(floor, place) - rise(floor, *ankle) + foot.lift() + foot.high;
            *ankle = place + Vec3::Y * height;
            *turn = away * *turn;
            // How far the leg is twisted compared to the pose that is shown now, which may still blend.
            let (_, bends, points) = own[side as usize];
            let twist = wrap(toes(side, *turn) - toes(side, points));
            *knee = Quat::from_rotation_y(0.7 * twist) * bends;
            twists[side as usize] = twist;
        }
        // The hips stay behind the shoulders and go with the feet.
        let lag = 0.35 * 0.5 * (twists[0] + twists[1]);
        rig.turn(pose, HIPS, Quat::from_rotation_y(lag));
        for joint in SPINE {
            rig.turn(pose, joint, Quat::from_rotation_y(-lag / 3.0));
        }
        // They sink a little, so that no leg is stretched to its limit and its knee snaps when the foot leaves the ground.
        let farthest = twists[0].abs().max(twists[1].abs());
        pose.hips -= rig.base.rotation.inverse() * Vec3::Y * pivot.sinks * (farthest / 0.4).min(1.0);
        rig.stand_on(pose, &there);
        for (side, foot) in Side::BOTH.into_iter().zip(&mut self.feet) {
            let (ankle, _, turn) = there[side as usize];
            foot.shown = Some((ankle, toes(side, turn)));
        }
    }
}
