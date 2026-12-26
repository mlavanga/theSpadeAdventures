//! The hands and what they hold: weapons that are carried, aimed, thrust, held with both hands and exchanged.

use std::f32::consts::TAU;

use bevy::prelude::*;
use ts_contracts::{Act, Deed, Does};

use super::{AIMS, Base, Grasp, Motion, Now, Round, SECOND, holds_weapons, is_with_the_left, ramp, smooth};
use crate::looks::{Carry, Handling, Second, Style, looks};
use crate::pose::{HEAD, NECK, Pose, Rig, SPINE, Side, between};

/// How far both hands stay in front of the chest at least.
const IN_FRONT: f32 = 0.16;

/// Seconds that a hand takes to a weapon, or with it to where it is carried.
const QUICK: f32 = 0.14;

impl Motion {
    /// Another weapon is wanted: a hand goes where it is worn, and from then on it is seen in the hand.
    pub(super) fn fetch(&mut self, now: &Now) {
        let fetch = &looks().fetch;
        let wanted = now.held & 1;
        if wanted != self.held && self.fetching.is_none() {
            self.fetching = Some(0.0);
        }
        let Some(seconds) = &mut self.fetching else {
            return;
        };
        *seconds += now.dt;
        // A blow does not wait for its weapon, and on a vine both of them are worn.
        if now.act.deed.is_some() || now.footing.is_hanging() {
            *seconds = seconds.max(fetch.there);
        }
        if *seconds >= fetch.there {
            self.held = wanted;
        }
        if *seconds >= fetch.there + fetch.back {
            self.fetching = None;
        }
    }

    /// Hands on the weapon.
    pub(super) fn hold(&mut self, rig: &Rig, now: &Now, handling: &Handling, pose: &mut Pose, moving: f32) {
        /// Whoever stretches out this far for a vine has put the weapon away.
        const AWAY: f32 = 0.4;
        /// How far the fingers of a loose hand are bent, and how much of that is left of what a clip does with them.
        const LOOSE: (f32, f32) = (0.3, 0.85);
        let has_loose_hands = now.act.deed.is_none() && now.does() == Does::Stands;
        if now.manner.is_some_and(|manner| !manner.is_armed) {
            self.is_armed = false;
            for side in Side::BOTH.into_iter().filter(|_| has_loose_hands) {
                rig.curl(pose, side, LOOSE.0, LOOSE.1);
            }
            return;
        }
        let is_free = matches!(self.scene.base, Base::Stand | Base::Air);
        self.is_armed = is_free && (self.reaching < AWAY || now.act.deed.is_some());
        if !holds_weapons(self.scene.base, now) {
            self.second = Grasp::default();
            return;
        }
        let worn = &rig.worn[usize::from(self.held)];
        let full = || Side::BOTH.into_iter().filter(|side| worn[*side as usize].is_some());
        // Without it they open on their way to the vine.
        let closed = if self.is_armed { 1.0 } else { smooth(self.carried.share) };
        for side in full() {
            rig.close(pose, side, closed);
        }
        // An empty hand is loose, and nobody runs with fists of stone either.
        for side in Side::BOTH.into_iter().filter(|side| worn[*side as usize].is_none()) {
            let share = if has_loose_hands { LOOSE.1 } else { 0.0 };
            rig.curl(pose, side, LOOSE.0 + 0.25 * moving, share * (1.0 - self.reaching));
        }
        // At the end of a blow the weapon comes back to where it is carried.
        let ends = now.act.share() > 0.72;
        let is_busy = match now.act.deed {
            None => false,
            Some(Deed::Windup | Deed::Attack(_)) => handling.style == Style::Blade && !ends,
            Some(Deed::Cast(slot)) => {
                let power = now.hero.powers()[usize::from(slot & 1)];
                !is_with_the_left(&looks().casts[&power], handling)
            }
            Some(_) => true,
        };
        let goal = if is_busy { 0.0 } else { 1.0 - self.reaching / AWAY };
        self.carried.follow(goal.max(0.0), QUICK, now.dt);
        // Hands do not go back on their own from a chest that turns over: they would not know which way round. The whole pose blends into
        // the roll.
        let is_rolling = now.act.deed == Some(Deed::Dodge);
        if is_rolling {
            (self.carried, self.second) = (Grasp::default(), Grasp::default());
        }
        if handling.aside > 0.0 && now.act.deed != Some(Deed::Dodge) {
            let aside = handling.aside * smooth(self.carried.share) * Side::Right.sign();
            rig.turn(pose, Side::Right.shoulder(), Quat::from_rotation_z(aside));
        }
        if let Some(carry) = &handling.carry {
            for side in full() {
                // Whoever turns over in a roll takes the weapon along.
                let still = match now.act.deed {
                    Some(Deed::Dodge) => 0.0,
                    Some(Deed::Cast(_)) => 1.0,
                    _ => moving,
                };
                self.carry(rig, carry, pose, side, moving, still);
            }
        }
        if self.aiming > 0.0 {
            let share = smooth(self.aiming);
            match handling.style {
                Style::Bow => self.draw_bow(rig, now, pose, share),
                Style::Crossbow => self.aim_crossbow(rig, now, pose, share),
                Style::Blade => {}
            }
        }
        if let (Some(thrust), Some(Deed::Attack(_) | Deed::Windup)) = (&handling.thrust, now.act.deed) {
            let done = now.act.share();
            let push = ramp(0.4 * Act::LANDS, Act::LANDS, done);
            let aim = Quat::from_rotation_x(-now.aim);
            let place = thrust.place - Vec3::Z * thrust.back * (1.0 - push);
            let shaft = thrust.shaft.normalize();
            rig.reach(
                pose,
                Side::Right,
                rig.place_of(pose, Side::Right.shoulder()) + aim * place,
                aim * shaft,
                aim * (thrust.ahead - shaft * thrust.ahead.dot(shaft)),
                Vec3::new(-0.7, -0.6, -1.0),
                ramp(0.0, 0.4 * Act::LANDS, done) * ramp(1.0, 0.7, done),
            );
        }
        let is_carried_with_both = handling.carry.as_ref().is_some_and(|carry| carry.both);
        let wants = self.fetching.is_none()
            && match now.act.deed {
                None => is_carried_with_both && self.reaching < 0.2,
                Some(deed) => matches!(deed, Deed::Attack(_) | Deed::Windup) && (!ends || is_carried_with_both),
            };
        // In peace the left hand takes its time to come back.
        let seconds = if wants && now.act.deed.is_none() { 0.25 } else { QUICK };
        self.second.follow(f32::from(u8::from(wants)), seconds, now.dt);
        self.exchange(rig, now, pose);
    }

    /// How a weapon is held between two fights. A weapon for both hands is held the same way on both sides.
    fn carry(&mut self, rig: &Rig, carry: &Carry, pose: &mut Pose, side: Side, moving: f32, still: f32) {
        if self.carried.share <= 0.0 {
            self.rounds[side as usize] = Round::default();
            return;
        }
        let same = |way: Vec3| {
            if side == Side::Left {
                way * Vec3::new(-1.0, 1.0, 1.0)
            } else {
                way
            }
        };
        let (place, turn) = carry.at(moving);
        // It goes with the chest, and with the arms that swing: the right one is in front together with the left foot.
        let swing = -side.sign() * carry.swing * moving * (TAU * self.stride).cos();
        let place = same(place) + Vec3::new(0.0, 0.4 * swing.abs(), swing);
        let chest = rig.way_from_rest(pose, SPINE[2]);
        // The chest of a runner leans, but the arm hangs down from the shoulder, and the hand stays in front of the elbow. While the
        // other hand casts, the weapon stays close in front of the body instead of turning aside with the shoulders.
        let is_casting = matches!(self.scene.deed, Some(Deed::Cast(_)));
        let (steady, near) = if is_casting { (0.6, 0.09) } else { (0.0, 0.0) };
        let hangs = between(upright(chest, still), Quat::IDENTITY, steady);
        let way = place - rig.place_of(&rig.rest, side.shoulder()) - near * Vec3::Z;
        let place = rig.place_of(pose, side.shoulder()) + hangs * way;
        // The wrist keeps the weapon calm while the shoulders turn to and fro.
        let calm = between(chest, Quat::IDENTITY, carry.calm * still);
        let mut there = *pose;
        rig.reach(
            &mut there,
            side,
            place,
            calm * same(turn * Vec3::Y),
            calm * same(turn * Vec3::Z),
            same(carry.elbow),
            1.0,
        );
        self.rounds[side as usize].blend(pose, &there, side, smooth(self.carried.share));
    }

    /// The left hand takes its place on the weapon. If its arm is too short, the right hand brings the weapon closer.
    pub(super) fn take_with_both(&mut self, rig: &Rig, handling: &Handling, pose: &mut Pose, dt: f32) {
        let share = smooth(self.second.share);
        let Some(second) = handling.second.as_ref().filter(|_| share > 0.0) else {
            self.rounds[SECOND] = Round::default();
            self.elbow = None;
            return;
        };
        // Nobody gets behind the own head with both hands.
        let ahead = rig.way_from_rest(pose, SPINE[2]) * Vec3::Z;
        let right = Vec3::from(rig.grip_of(pose, Side::Right).translation);
        let behind = IN_FRONT - (right - rig.place_of(pose, SPINE[2])).dot(ahead);
        shift(rig, pose, ahead * behind.max(0.0), share);
        for _ in 0..8 {
            let missing = grasp(rig, second, &mut pose.clone());
            if missing.length() < 0.002 {
                break;
            }
            shift(rig, pose, -missing, share);
        }
        self.swing_the_elbow(rig, pose, dt);
        let mut both = *pose;
        grasp(rig, second, &mut both);
        rig.close(&mut both, Side::Left, 1.0);
        self.rounds[SECOND].blend(pose, &both, Side::Left, share);
    }

    /// While the right hand passes close before its shoulder, the elbow belongs on one side of the arm now and on the other one a moment
    /// later. It swings there, and the hand stays where it is.
    fn swing_the_elbow(&mut self, rig: &Rig, pose: &mut Pose, dt: f32) {
        /// Radians per second.
        const SWINGS: f32 = 30.0;
        let side = Side::Right;
        let chest = rig.way_from_rest(pose, SPINE[2]);
        let [shoulder, elbow, hand] =
            [side.shoulder(), side.elbow(), side.hand()].map(|joint| rig.place_of(pose, joint));
        let (Ok(along), Ok(goal)) = (Dir3::new(chest.inverse() * (hand - shoulder)), {
            let way = hand - shoulder;
            let out = elbow - shoulder;
            Dir3::new(chest.inverse() * (out - way * (out.dot(way) / way.length_squared().max(1e-9))))
        }) else {
            return;
        };
        let mut aside = goal;
        if let Some((before, last)) = self.elbow {
            // Where it would be if it had only gone along with the arm.
            let last = Quat::from_rotation_arc(*before, *along) * *last;
            let left = last.cross(*goal).dot(*along).atan2(last.dot(*goal));
            let most = SWINGS * dt;
            if left.abs() > most
                && let Ok(way) = Dir3::new(Quat::from_axis_angle(*along, left.signum() * most) * last)
            {
                aside = way;
                let place = Vec3::from(rig.grip_of(pose, side).translation);
                let turn = rig.way_from_rest(pose, side.hand());
                rig.reach(
                    pose,
                    side,
                    place,
                    turn * Vec3::Z,
                    turn * Vec3::X * side.sign(),
                    chest * *aside,
                    1.0,
                );
            }
        }
        self.elbow = Some((along, aside));
    }

    /// The hands go over the shoulders to the weapon that is wanted, and come back with it. One that only has to put its own away
    /// does that. The weapons themselves glide between there and their places on the back.
    fn exchange(&self, rig: &Rig, now: &Now, pose: &mut Pose) {
        let Some(seconds) = self.fetching else {
            return;
        };
        let fetch = &looks().fetch;
        let share = if seconds < fetch.there {
            seconds / fetch.there
        } else {
            1.0 - (seconds - fetch.there) / fetch.back
        };
        // Whoever stretches out for a vine has no hand for that.
        let share = share * (1.0 - self.reaching);
        let wanted = usize::from(now.held & 1);
        for side in Side::BOTH {
            if [wanted, 1 - wanted]
                .iter()
                .all(|slot| rig.worn[*slot][side as usize].is_none())
            {
                continue;
            }
            // Behind the shoulder, also when the chest of a runner is bent far ahead.
            let chest = upright(rig.way_from_rest(pose, SPINE[2]), 0.6);
            let way = |x: f32, y: f32, z: f32| chest * Vec3::new(x * side.sign(), y, z);
            let shoulder = rig.place_of(pose, side.shoulder());
            // On its way up the hand passes in front of the shoulder. Without this place the arm would not know which way round.
            let mut before = *pose;
            let place = shoulder + way(0.0, 0.1, 0.36);
            rig.reach(
                &mut before,
                side,
                place,
                way(-0.3, 1.0, -0.3),
                way(0.0, 0.5, 0.8),
                way(0.7, -0.7, 0.2),
                1.0,
            );
            let mut there = *pose;
            let place = shoulder + way(fetch.over.x, fetch.over.y, fetch.over.z);
            rig.reach(
                &mut there,
                side,
                place,
                way(-0.5, -0.3, -0.6),
                way(-0.3, -0.8, -0.5),
                way(0.7, 1.0, 0.5),
                1.0,
            );
            pose.blend_arm(&before, side, ramp(0.0, 0.6, share));
            pose.blend_arm(&there, side, ramp(0.3, 1.0, share));
        }
    }

    /// The left arm holds the bow towards the target, the right one draws the string to the cheek.
    fn draw_bow(&mut self, rig: &Rig, now: &Now, pose: &mut Pose, share: f32) {
        let aim = Quat::from_rotation_x(-now.aim) * Vec3::Z;
        for (joint, turn) in SPINE.into_iter().zip([0.22, 0.32, 0.36]) {
            rig.turn(
                pose,
                joint,
                Quat::from_rotation_y(-turn * share) * Quat::from_rotation_x(-0.25 * now.aim * share),
            );
        }
        for joint in [NECK, HEAD] {
            rig.turn(
                pose,
                joint,
                Quat::from_rotation_y(0.4 * share) * Quat::from_rotation_z(-0.06 * share),
            );
        }
        let left = rig.place_of(pose, Side::Left.shoulder());
        let bow = left + aim * 0.95 * rig.arm(Side::Left) + Vec3::Y * (0.02 + 0.03 * self.kick.max(0.0));
        let tilt = Vec3::new(-0.16, 1.0, 0.0);
        let mut there = *pose;
        rig.reach(&mut there, Side::Left, bow, tilt, aim, Vec3::new(1.0, -0.6, 0.0), 1.0);
        self.rounds[AIMS + Side::Left as usize].blend(pose, &there, Side::Left, share);
        rig.close(pose, Side::Left, share);
        // The string runs through the fingers of the right hand. After the shot the hand opens and stays back for a moment.
        let held = rig.grip_of(pose, Side::Left);
        let string = Vec3::from(held.translation) + held.rotation * now.string;
        let hand = share.min(smooth(self.nocks));
        let grip = if self.has_arrow { 0.8 } else { 0.25 };
        let hook = string - aim * (0.36 * self.pulls + 0.02);
        let mut there = *pose;
        rig.reach(
            &mut there,
            Side::Right,
            hook,
            Vec3::new(0.35, 1.0, 0.0),
            aim,
            Vec3::new(-1.0, 0.25, -0.5),
            1.0,
        );
        self.rounds[AIMS + Side::Right as usize].blend(pose, &there, Side::Right, hand);
        rig.close(pose, Side::Right, grip * hand);
    }

    /// The right hand brings the crossbow up to the shoulder.
    fn aim_crossbow(&mut self, rig: &Rig, now: &Now, pose: &mut Pose, share: f32) {
        let kick = self.kick.max(0.0);
        let aim = Quat::from_rotation_x(-now.aim - 0.12 * kick) * Vec3::Z;
        for joint in SPINE {
            rig.turn(
                pose,
                joint,
                Quat::from_rotation_y(0.14 * share) * Quat::from_rotation_x(0.05 * share),
            );
        }
        rig.turn(
            pose,
            HEAD,
            Quat::from_rotation_y(-0.4 * share) * Quat::from_rotation_z(0.1 * share),
        );
        let right = rig.place_of(pose, Side::Right.shoulder());
        let place = right + aim * (0.3 - 0.07 * kick) + Vec3::new(0.09, -0.07, 0.0);
        let mut there = *pose;
        rig.reach(
            &mut there,
            Side::Right,
            place,
            aim.cross(Vec3::X),
            aim,
            Vec3::new(-1.0, -0.9, 0.0),
            1.0,
        );
        self.rounds[AIMS + Side::Right as usize].blend(pose, &there, Side::Right, share);
    }
}

/// A share of the way from a turn of the chest to one that only looks in the same direction.
fn upright(chest: Quat, share: f32) -> Quat {
    let ahead = chest * Vec3::Z;
    between(chest, Quat::from_rotation_y(ahead.x.atan2(ahead.z)), share)
}

/// Moves the right hand and what it holds by a share of this way.
fn shift(rig: &Rig, pose: &mut Pose, by: Vec3, share: f32) {
    let by = by * share;
    if by.length_squared() < 1e-8 {
        return;
    }
    let side = Side::Right;
    let place = Vec3::from(rig.grip_of(pose, side).translation) + by;
    let [shoulder, elbow, hand] = [side.shoulder(), side.elbow(), side.hand()].map(|joint| rig.place_of(pose, joint));
    // The hand is turned as before. Its grip does not say that exactly.
    let turn = rig.way_from_rest(pose, side.hand());
    // The elbow stays on the side of the arm on which it is, wherever the arm goes, and points outwards from a straight one.
    let [before, after] = [hand - shoulder, hand + by - shoulder].map(|way| way.normalize_or(Vec3::NEG_Y));
    let bent = Quat::from_rotation_arc(before, after) * (elbow - shoulder.midpoint(hand));
    rig.reach(
        pose,
        side,
        place,
        turn * Vec3::Z,
        turn * Vec3::X * side.sign(),
        bent + Vec3::new(-0.02, -0.02, 0.0) * (20.0 * share).min(1.0),
        1.0,
    );
}

/// Puts the left hand on its place of the weapon, and returns what it lacks to get there.
fn grasp(rig: &Rig, second: &Second, pose: &mut Pose) -> Vec3 {
    let right = rig.grip_of(pose, Side::Right);
    let place = Vec3::from(right.translation) + right.rotation * second.place;
    rig.stretch(pose, Side::Left, place, 1.0);
    rig.reach(
        pose,
        Side::Left,
        place,
        right.rotation * second.shaft,
        right.rotation * second.ahead,
        Vec3::new(1.0, -0.8, -0.2),
        1.0,
    );
    place - Vec3::from(rig.grip_of(pose, Side::Left).translation)
}
