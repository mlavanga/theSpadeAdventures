//! Feet on the ground: standing, walking, running and landing.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use ts_contracts::{Deed, Does};

use super::{Footing, Motion, Now, Shown, ramp, smooth, towards, wrap};
use crate::clips::{Clip, Clips};
use crate::looks::looks;
use crate::pose::{HIPS, Pose, Rig, SPINE, Side};

impl Motion {
    /// Standing, walking and running. The feet move with the ground, because their pace follows the speed.
    pub(super) fn stand(&mut self, rig: &Rig, clips: &Clips, now: &Now) -> Shown {
        let blend = &looks().blend;
        let flat = if now.footing == Footing::Ease {
            Vec3::ZERO
        } else {
            now.velocity.with_y(0.0)
        };
        let flat = self.come_after(now, flat);
        let speed = flat.length();
        self.speed += (speed - self.speed) * towards(blend.steps, now.dt);
        let follow = towards(blend.heading, now.dt);
        if speed > 0.3 {
            // From one side to the other the hips turn past the front. Past the back they would wring the waist.
            let way = self.legs_go(now, flat);
            self.heading += (way - self.heading) * follow;
        } else {
            self.heading -= self.heading * follow;
            (self.is_backwards, self.behind) = (false, 0.0);
        }
        let backs = if self.is_backwards { 1.0 } else { 0.0 };
        self.backs += (backs - self.backs) * follow;
        let mut push = Vec3::ZERO;
        if now.dt > 0.0 {
            // The body has turned since then, but that alone is no change of his speed.
            let before = Quat::from_rotation_y(-self.turned) * self.velocity;
            push = ((flat - before) / now.dt).clamp_length_max(30.0);
            self.push += (push - self.push) * towards(blend.lean, now.dt);
            self.slant += (self.push - self.slant) * towards(2.0 * blend.lean, now.dt);
        }
        self.velocity = flat;
        // While the game is paused, nobody seems to brake.
        if now.dt > 0.0 {
            self.throw(push, now.dt);
            self.set_out_or_stop(now, push);
        }

        // Between two clips the length of a step lies between theirs as well.
        let steps = &looks().steps;
        if self.starts.is_empty() {
            self.starts = steps.iter().map(|step| first_step(rig, clips, step.clip)).collect();
            self.levels = steps.iter().map(|step| level(rig, clips, step.clip)).collect();
        }
        let faster = steps
            .iter()
            .position(|step| step.speed >= self.speed)
            .unwrap_or(steps.len() - 1)
            .max(1);
        let [slow, fast] = [&steps[faster - 1], &steps[faster]];
        let share = ((self.speed - slow.speed) / (fast.speed - slow.speed)).clamp(0.0, 1.0);
        let [short, long] = [slow, fast].map(|step| step.speed * clips.seconds(step.clip));
        let pace = self.speed.max(steps[0].speed) / (short + share * (long - short));
        self.stride += if self.is_backwards { -pace } else { pace } * now.dt;
        self.stride = self.stride.rem_euclid(1.0);

        let people = &looks().people;
        let mut pose = match now.does() {
            Does::Stands => clips.around(Clip::Idle, self.clock / clips.seconds(Clip::Idle)),
            Does::Talks => clips.around(Clip::Talking, self.clock / people.talking),
            Does::Dances => clips.around(Clip::Dance, self.clock / people.dancing),
        };
        if now.manner.is_none() {
            self.home = Some(rig.stand_of(&pose));
        }
        let going = smooth(self.speed / steps[0].speed);
        if going > 0.001 {
            let mut run = clips.around(slow.clip, self.stride + self.starts[faster - 1]);
            if share > 0.0 {
                run.blend(&clips.around(fast.clip, self.stride + self.starts[faster]), share);
            }
            pose.blend(&run, going);
        } else if self.stands {
            self.stride = 0.0;
        }
        self.land(clips, &mut pose);
        // Whoever brakes gives way in his knees.
        self.dip += looks().turn.gives * (-self.bend.y).max(0.0);
        let level = self.levels[faster - 1] + share * (self.levels[faster] - self.levels[faster - 1]);
        self.weigh(rig, &mut pose, level);
        self.live(rig, now, &mut pose);
        if now.does() == Does::Dances {
            self.dance(rig, now, &mut pose);
        }
        // Hips first: the chest follows them a little later, and it is thrown ahead by a start and back by a stop.
        let turn = &looks().turn;
        let behind = (turn.chest * self.turns).clamp(-turn.wound, turn.wound);
        self.wound += (behind - self.wound) * towards(14.0, now.dt);
        for joint in SPINE {
            let bend = Quat::from_rotation_x(self.bend.y / 3.0) * Quat::from_rotation_z(-self.bend.x / 3.0);
            rig.turn(&mut pose, joint, bend * Quat::from_rotation_y(-self.wound / 3.0));
        }
        // Whoever turns while running has to lean towards the inside of the turn.
        let gait = &looks().gait;
        let bank = (now.turning * flat.z * gait.bank).clamp(-gait.widest_bank, gait.widest_bank);
        let rate = if bank.abs() > self.banks.abs() { 1.6 } else { 0.7 } * blend.lean;
        // Nobody falls to the side at once: this goes the same way twice.
        self.banks += (bank - self.banks) * towards(2.0 * rate, now.dt);
        self.bank += (self.banks - self.bank) * towards(2.0 * rate, now.dt);
        let lean = (self.slant * 0.02).clamp_length_max(blend.widest);
        Shown {
            pose,
            place: Vec3::ZERO,
            turn: Quat::from_rotation_y(-self.late)
                * Quat::from_scaled_axis(Vec3::new(lean.z, 0.0, -lean.x - self.bank)),
        }
    }

    /// The legs go where the body moves, the chest looks where the body looks. That also holds for one that strikes on the way.
    pub(super) fn head_for_the_way(&self, rig: &Rig, pose: &mut Pose) {
        if self.heading.abs() < 0.001 {
            return;
        }
        let looks_to = |pose: &Pose, joint: usize| {
            let way = rig.way_from_rest(pose, joint) * Vec3::Z;
            way.x.atan2(way.z)
        };
        // A blow that turns the chest to the other side already leaves the waist less room for that.
        let most = looks().gait.waist;
        let twist = wrap(looks_to(pose, SPINE[2]) - looks_to(pose, HIPS));
        let back = (twist - self.heading).clamp(-most, most) - twist;
        let back = back.clamp((-self.heading).min(0.0), (-self.heading).max(0.0));
        rig.turn(pose, HIPS, Quat::from_rotation_y(self.heading));
        for joint in SPINE {
            rig.turn(pose, joint, Quat::from_rotation_y(back / 3.0));
        }
    }

    /// Which way the legs go that carry him along `flat`, as an angle to the left of where he looks. It is never far behind him.
    fn legs_go(&mut self, now: &Now, flat: Vec3) -> f32 {
        let gait = &looks().gait;
        let way = flat.x.atan2(flat.z);
        let is_behind = way.abs() > if self.is_backwards { 1.3 } else { gait.aside_until };
        self.behind = if is_behind { self.behind + now.dt } else { 0.0 };
        self.is_backwards = is_behind && (self.is_backwards || self.behind > gait.turns_round);
        if self.is_backwards {
            return wrap(way - PI);
        }
        // The hips are never farther ahead of a chest that turns quickly.
        let widest = gait.aside_until - 0.9 * ramp(4.0, 10.0, self.turns.abs());
        // A way that leads back lies on neither side. The hips stay on the one on which they are, or go ahead into the turn.
        let side = if way.abs() < 2.4 {
            way
        } else if self.heading.abs() > 0.3 {
            self.heading
        } else if self.turns.abs() > 1.0 {
            self.turns
        } else {
            way
        };
        way.abs().min(widest) * side.signum()
    }

    /// The rules turn a body within a few steps. The one that is seen follows a little later, or it would turn as on a potter's wheel.
    /// Returns the velocity as this body sees it.
    fn come_after(&mut self, now: &Now, flat: Vec3) -> Vec3 {
        let turn = &looks().turn;
        let before = self.late;
        let turned = now.turning * now.dt;
        self.late = if now.manner.is_none() && now.footing != Footing::Ease {
            // As if he turned evenly from picture to picture, so the length of a picture makes no difference.
            let stays = (-now.dt / turn.lag).exp();
            (before * stays + now.turning * turn.lag * (1.0 - stays)).clamp(-turn.widest, turn.widest)
        } else {
            0.0
        };
        self.turned = turned + before - self.late;
        if now.dt > 0.0 {
            self.turns = self.turned / now.dt;
        }
        let late = Quat::from_rotation_y(self.late);
        self.moved = late * now.moved.with_y(0.0);
        late * flat
    }

    /// The trunk is heavy: it stays behind or goes on when the feet do something else, and swings back.
    fn throw(&mut self, push: Vec3, dt: f32) {
        let turn = &looks().turn;
        // Small steps keep the spring calm however long the frame was.
        for _ in 0..2 {
            let dt = 0.5 * dt.min(0.05);
            let pull = (push.xz() * turn.throws - self.bend) * turn.stiff - self.bend_speed * turn.damp;
            self.bend_speed += pull * dt;
            self.bend += self.bend_speed * dt;
        }
        self.bend = self.bend.clamp_length_max(turn.farthest);
    }

    /// Notices when the feet begin to carry the body away, and when they are to hold it in its place.
    fn set_out_or_stop(&mut self, now: &Now, push: Vec3) {
        let turn = &looks().turn;
        let speed = self.velocity.length();
        // Whoever only runs round a bend gets slower as well, but he is pulled to the side.
        let brakes = push.length() > turn.brakes && push.dot(self.velocity) < -0.85 * push.length() * speed;
        // One step of the rules in which he gets a little slower, as when he lands, is no stop.
        self.lost = if brakes {
            self.lost + push.length() * now.dt
        } else {
            0.0
        };
        let brakes = self.lost > turn.loses;
        // Whoever strikes on the way gets slower by that alone, and his legs go on.
        let is_busy = matches!(now.act.deed, Some(Deed::Windup | Deed::Attack(_) | Deed::Cast(_)));
        let slow = if is_busy { turn.busy } else { turn.slow };
        let stands = if self.stands {
            speed < 2.0 * turn.still || brakes
        } else {
            speed < turn.still || (speed < slow && brakes)
        };
        self.has_changed |= stands != self.stands;
        if self.stands && !stands {
            self.sets_out = true;
            // He pushes himself off with the foot in front, below which the body still has some way to go, and the other one swings ahead.
            // One that is in the air cannot do that.
            let way = self.velocity.normalize_or_zero();
            let far = |side: Side| {
                let foot = &self.feet[side as usize];
                (!foot.is_in_the_air(), foot.ahead(way))
            };
            let foot = if far(Side::Left) >= far(Side::Right) {
                Side::Left
            } else {
                Side::Right
            };
            self.feet[foot as usize].push_off();
            // At the beginning of a round the left foot is farthest in front, and half a round later the right one.
            let is_left_in_front = (foot == Side::Left) != self.is_backwards;
            self.stride = if is_left_in_front { 0.0 } else { 0.5 };
            // Whoever turns back at once has not stood long enough to forget his last step. A blow does not wait for that, only the legs do.
            if self.speed > 0.05 {
                if now.act.deed.is_none() {
                    (self.from, self.since, self.fade) = (self.open, 0.0, looks().blend.usual);
                } else if is_busy {
                    (self.legs_from, self.legs_since) = (self.open.pose, 0.0);
                }
            }
        }
        self.stands = stands;
    }

    /// The weight of a body that runs: the hip above the standing foot is high, the other one drops and goes ahead with its leg,
    /// the shoulders turn against the hips, and the trunk leans into the way. The clip hops, so only a part of its way up and
    /// down around the `level` of the hips is left. The feet stay where the clip has them.
    fn weigh(&self, rig: &Rig, pose: &mut Pose, level: f32) {
        let gait = &looks().gait;
        let share = ramp(0.2, gait.speed, self.speed);
        if share < 0.01 {
            return;
        }
        // At 0 the left foot is farthest in front. It stands below the body a little later.
        let step = TAU * self.stride;
        let stance = TAU * (self.stride - gait.stance);
        let twist = -gait.twist * share * step.cos();
        let drop = gait.drop * share * stance.cos();
        let lean = gait.lean * share * (1.0 - 1.5 * self.backs);
        let stand = rig.stand_of(pose);
        let hop = rig.place_of(pose, HIPS).y - level;
        let shift = Vec3::new(gait.aside * stance.cos(), (gait.hop - 1.0) * hop, 0.0) * share;
        pose.hips += rig.base.rotation.inverse() * shift;
        let turn = |yaw: f32, pitch: f32, roll: f32| Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
        rig.turn(pose, HIPS, turn(twist, 0.3 * lean, drop));
        // The clips throw the chest from side to side. Only a part of that is left, and the arms swing by themselves for the rest.
        let [hips, chest] = [HIPS, SPINE[2]].map(|joint| {
            let way = rig.way_from_rest(pose, joint);
            let ahead = way * Vec3::Z;
            Vec2::new(ahead.x.atan2(ahead.z), (way * Vec3::X).y)
        });
        let calmer = -(1.0 - gait.swivel) * share * Vec2::new(wrap(chest.x - hips.x), chest.y - hips.y);
        let chest = gait.shoulders * share * step.cos() - twist + calmer.x;
        for joint in SPINE {
            rig.turn(
                pose,
                joint,
                turn(chest / 3.0, 0.7 * lean / 3.0, (calmer.y - 1.5 * drop) / 3.0),
            );
        }
        for side in Side::BOTH {
            rig.turn(
                pose,
                side.shoulder(),
                Quat::from_rotation_x(-gait.arms * side.sign() * calmer.x),
            );
        }
        rig.stand_on(pose, &stand);
    }

    /// The life of a body that only stands: its weight goes from one leg to the other, it breathes and looks around.
    fn live(&mut self, rig: &Rig, now: &Now, pose: &mut Pose) {
        let ease = &looks().of(now.who).ease;
        let is_still = self.speed < 0.3 && now.act.deed.is_none() && self.aiming <= 0.0 && now.does() == Does::Stands;
        let rate = if is_still { 0.8 } else { -5.0 };
        self.rest = (self.rest + rate * now.dt).clamp(0.0, 1.0);
        let share = smooth(self.rest);
        let at = self.clock / ease.every;
        self.glance = Vec2::new(ease.glance * wander(1.37 * at + 0.4, 1), 0.12 * wander(0.9 * at, 2)) * share;
        if share < 0.01 {
            return;
        }
        // One leg after the other, never for the same time or by the same way.
        let leg = if (at as u32).is_multiple_of(2) { 1.0 } else { -1.0 };
        let before = -leg * (0.65 + 0.35 * chance(at as u32, 3));
        let after = leg * (0.65 + 0.35 * chance(at as u32 + 1, 3));
        let side = share * (before + (after - before) * smooth(at.fract() / 0.3));
        let stand = rig.stand_of(pose);
        let shift = Vec3::new(ease.shift * side, -0.2 * ease.shift * side.abs(), 0.0);
        pose.hips += rig.base.rotation.inverse() * shift;
        let roll = ease.roll * side;
        rig.turn(
            pose,
            HIPS,
            Quat::from_rotation_z(roll) * Quat::from_rotation_y(-0.6 * roll),
        );
        let breath = share * ease.breath * (TAU * self.clock / 3.7).sin();
        for joint in SPINE {
            let turn = Quat::from_rotation_y((0.3 * self.glance.x + 0.6 * roll) / 3.0);
            rig.turn(
                pose,
                joint,
                turn * Quat::from_rotation_x(-breath / 3.0) * Quat::from_rotation_z(-1.4 * roll / 3.0),
            );
        }
        for side in Side::BOTH {
            rig.turn(pose, side.collar(), Quat::from_rotation_z(0.8 * breath * side.sign()));
        }
        rig.stand_on(pose, &stand);
    }

    /// The knees give way when the feet touch the ground.
    fn land(&mut self, clips: &Clips, pose: &mut Pose) {
        const SECONDS: f32 = 0.45;
        self.dip = 0.0;
        if self.landed > SECONDS || self.impact <= 0.0 {
            return;
        }
        let still = 1.0 - ramp(0.5, 3.0, self.speed);
        let share = self.landed / SECONDS;
        let fall = clips.at(Clip::Land, 0.1 + 0.9 * self.landed);
        pose.blend(&fall, still * self.impact.min(1.0) * (1.0 - ramp(0.55, 1.0, share)));
        self.dip = 0.16 * self.impact * (1.0 - still) * (PI * share.sqrt()).sin();
    }
}

/// Height of the ground at a place, compared to the ground below the middle of the body.
pub(super) fn rise(floor: Vec3, place: Vec3) -> f32 {
    -(floor.x * place.x + floor.z * place.z) / floor.y.max(0.6)
}

/// How much lower than the middle the lower foot has to stand, as a height below zero.
pub(super) fn lowest_step(rig: &Rig, pose: &Pose, floor: Vec3) -> f32 {
    let rises = Side::BOTH.map(|side| rise(floor, rig.place_of(pose, side.foot())));
    rises[0].min(rises[1]).clamp(-0.4, 0.0)
}

/// Sets both feet on sloping ground as they were on level ground, and moves the hips up by `lift`.
pub(super) fn settle(rig: &Rig, pose: &mut Pose, floor: Vec3, lift: f32) {
    if lift.abs() < 0.001 && floor.y > 0.9999 {
        return;
    }
    let tilt = Quat::from_rotation_arc(Vec3::Y, floor);
    let stand = rig
        .stand_of(pose)
        .map(|(ankle, knee, turn)| (ankle + Vec3::Y * rise(floor, ankle), knee, tilt * turn));
    pose.hips += rig.base.rotation.inverse() * Vec3::Y * lift;
    rig.stand_on(pose, &stand);
}

/// Moments of a clip that goes round, to find out what it is like.
const PARTS: usize = 40;

/// Height of the hips in the middle of their way up and down.
fn level(rig: &Rig, clips: &Clips, clip: Clip) -> f32 {
    let height = |i: usize| rig.place_of(&clips.around(clip, i as f32 / PARTS as f32), HIPS).y;
    (0..PARTS).map(height).sum::<f32>() / PARTS as f32
}

/// Share of a clip at which the left foot is farthest in front.
fn first_step(rig: &Rig, clips: &Clips, clip: Clip) -> f32 {
    let ahead = |i: &usize| {
        let pose = clips.around(clip, *i as f32 / PARTS as f32);
        rig.place_of(&pose, Side::Left.foot()).z - rig.place_of(&pose, Side::Right.foot()).z
    };
    let best = (0..PARTS).max_by(|a, b| ahead(a).total_cmp(&ahead(b)));
    best.unwrap_or(0) as f32 / PARTS as f32
}

/// A number from 0 to 1 that belongs to a step.
fn chance(step: u32, salt: u32) -> f32 {
    let mixed = (step ^ salt.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA6B);
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(0xC2B2_AE35);
    ((mixed ^ (mixed >> 16)) & 0xFFFF) as f32 / 65535.0
}

/// Goes from one place between −1 and 1 to the next one and stays there for a while.
fn wander(at: f32, salt: u32) -> f32 {
    let value = |step: u32| 2.0 * chance(step, salt) - 1.0;
    let (from, to) = (value(at as u32), value(at as u32 + 1));
    from + (to - from) * smooth(at.fract() / 0.25)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pose::tests::doll;

    #[test]
    fn both_feet_stand_on_a_slope() {
        let rig = doll();
        for floor in [
            Vec3::new(0.0, 1.0, 0.4),
            Vec3::new(-0.3, 1.0, -0.2),
            Vec3::new(0.5, 1.0, 0.0),
        ] {
            let floor = floor.normalize();
            let mut pose = rig.rest;
            pose.hips.y = 0.85;
            rig.step(&mut pose, Side::Left, Vec3::new(0.12, 0.11, 0.25), Vec3::Z, 1.0);
            rig.step(&mut pose, Side::Right, Vec3::new(-0.12, 0.11, -0.2), Vec3::Z, 1.0);
            let sole = |pose: &Pose, side: Side| rig.way_from_rest(pose, side.foot()) * Vec3::Y;
            let before = Side::BOTH.map(|side| sole(&pose, side));
            let lift = lowest_step(&rig, &pose, floor);
            settle(&rig, &mut pose, floor, lift);
            let tilt = Quat::from_rotation_arc(Vec3::Y, floor);
            for (side, before) in Side::BOTH.into_iter().zip(before) {
                let ankle = rig.place_of(&pose, side.foot());
                let height = ankle.y - rise(floor, ankle);
                assert!((height - 0.11).abs() < 2e-3, "{side:?} on {floor}: {height}");
                let after = sole(&pose, side);
                assert!(after.distance(tilt * before) < 1e-3, "{side:?} on {floor}: {after}");
            }
        }
    }

    #[test]
    fn level_ground_changes_nothing() {
        let rig = doll();
        let mut pose = rig.rest;
        let lift = lowest_step(&rig, &pose, Vec3::Y);
        settle(&rig, &mut pose, Vec3::Y, lift);
        assert!(pose.hips == rig.rest.hips && pose.turns == rig.rest.turns);
    }
}
