//! The dance of the village. The recorded one only sways on the spot. Here the hips swing, the free foot leaves the ground, arms go up,
//! and now and then somebody turns around once. All of it falls on the beat of the clip.

use std::f32::consts::TAU;

use bevy::prelude::*;
use ts_core::PersonId;

use super::{Motion, Now, ramp, smooth, wrap};
use crate::looks::looks;
use crate::pose::{HIPS, Pose, Rig, SPINE, Side};

/// Share of the clip at which its hips are farthest over the right foot. Half a round later they are over the left one.
const RIGHT: f32 = 0.12;

/// Rounds of the clip since this dancer has begun with his figures. Everybody is at another one.
fn figure(who: PersonId, clock: f32) -> f32 {
    let people = &looks().people;
    (clock / people.dancing + 1.7 * who as usize as f32).rem_euclid(people.dance.round)
}

/// How far a dancer turns around himself in the `dt` seconds before a moment.
pub fn spin(who: PersonId, clock: f32, dt: f32) -> f32 {
    let [from, to] = looks().people.dance.spin.to_array();
    let turned = |clock: f32| TAU * smooth((figure(who, clock) - from) / (to - from));
    wrap(turned(clock) - turned(clock - dt))
}

impl Motion {
    pub(super) fn dance(&mut self, rig: &Rig, now: &Now, pose: &mut Pose) {
        let people = &looks().people;
        let dance = &people.dance;
        // 1 while the weight is on the left foot, −1 while it is on the right one.
        let side = -(TAU * (self.clock / people.dancing - RIGHT)).cos();
        // Whoever turns around has his feet busy with that, until both of them stand where they belong.
        let is_busy = now.turning.abs() > 0.2 || self.feet.iter().any(|foot| foot.step.is_some());
        let rate = if is_busy { -7.0 } else { 3.0 };
        self.steps = (self.steps + rate * now.dt).clamp(0.0, 1.0);
        let mut stand = rig.stand_of(pose);
        for (foot, (ankle, ..)) in Side::BOTH.into_iter().zip(&mut stand) {
            let free = (-side * foot.sign()).max(0.0).powi(2) * smooth(self.steps);
            *ankle += Vec3::new(0.0, dance.lift, dance.ahead) * free;
        }
        pose.hips += rig.base.rotation.inverse() * Vec3::X * dance.sway * side;
        rig.turn(pose, HIPS, Quat::from_rotation_z(dance.roll * side));
        for joint in SPINE {
            rig.turn(pose, joint, Quat::from_rotation_z(-dance.roll * side / 3.0));
        }
        rig.stand_on(pose, &stand);

        let at = figure(now.who, self.clock);
        let within = |[from, to]: [f32; 2]| ramp(from, from + 0.4, at) * ramp(to, to - 0.4, at);
        let both = within(dance.both.to_array());
        let one = within(dance.one.to_array());
        let rounds = self.clock / people.dancing / dance.round;
        let single = Side::BOTH[(rounds as usize + now.who as usize) % 2];
        let holds = now.manner.is_some_and(|manner| manner.is_armed);
        for hand in Side::BOTH {
            // The right hand may have to hold something.
            let share = if hand == single { both.max(one) } else { both };
            if share <= 0.0 || (holds && hand == Side::Right) {
                continue;
            }
            rig.turn(pose, hand.collar(), Quat::from_rotation_z(0.3 * hand.sign() * share));
            let out = |way: Vec3| way * Vec3::new(hand.sign(), 1.0, 1.0);
            let wave = dance.waves * side;
            // The hand that comes inwards goes over the head, and the other one down beside it.
            let higher = -0.5 * wave * hand.sign();
            let place = rig.place_of(pose, hand.shoulder()) + out(dance.hand) + Vec3::new(wave, higher, 0.0);
            // Open hands with the palms to each other, which lean the way they go.
            let knuckles = Vec3::new(2.5 * wave, 1.0, 0.1);
            let elbow = out(Vec3::new(1.0, -0.2, 0.4));
            rig.reach(
                pose,
                hand,
                place,
                out(Vec3::new(-0.4, 0.1, -1.0)),
                knuckles,
                elbow,
                share,
            );
            rig.curl(pose, hand, 0.12, share);
        }
    }
}
