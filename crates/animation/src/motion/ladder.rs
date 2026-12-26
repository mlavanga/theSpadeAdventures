//! Up and down a ladder. Every hand and every foot holds a rung while the body passes it, and then goes on to one farther along. All of
//! that follows from where the body is on the ladder, so what holds never slides, and down is the same way back.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::vine::Gesture;
use super::{Motion, Now, Rope, Shown, ramp, smooth, towards};
use crate::clips::{Clip, Clips};
use crate::looks::looks;
use crate::pose::{HEAD, HIPS, NECK, Rig, SPINE, Side};

/// The rungs of a ladder in the frame of the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rungs {
    /// Upper end of the ladder: rung 1 is one `step` below it, and `count` is the number of the lowest one.
    pub top: Vec3,
    pub step: f32,
    pub count: usize,
    /// Horizontal, along the rungs, of length 1, and half the length of a rung.
    pub aside: Vec3,
    pub half: f32,
    /// Height of the platform to which it leads.
    pub floor: Option<f32>,
}

impl Rungs {
    /// The middle of a rung.
    fn middle(&self, number: f32) -> Vec3 {
        self.top - Vec3::Y * number * self.step
    }
}

/// Where a hand or a foot is on its way along the ladder.
#[derive(Clone, Copy, Debug)]
struct Climber {
    /// Number of its rung, a broken one on the way from one to another.
    at: f32,
    /// How far it is away from the ladder on this way, as a share. At 0 it holds.
    off: f32,
    /// Share of the whole round since it took hold.
    round: f32,
    /// Share of the way to the next rung.
    way: f32,
}

impl Climber {
    /// `at` is the number of the rung, as a broken one, that is just where this hand or foot takes hold on the way up. It goes from
    /// every `each`th rung, beginning with number `first`, to the next one, and holds for a `share` of the time. Only the rungs `there`
    /// can be held, from the highest one to the lowest one.
    fn new(at: f32, first: f32, each: f32, share: f32, there: [f32; 2]) -> Self {
        let rounds = (at - first) / each;
        let round = rounds.ceil() - rounds;
        let way = ((round - share) / (1.0 - share)).max(0.0);
        let from = first + each * rounds.ceil();
        let [from, to] = [from, from - each].map(|rung| rung.clamp(there[0], there[1]));
        Self {
            at: from + (to - from) * smooth(way),
            off: if from == to { 0.0 } else { (PI * way).sin().max(0.0) },
            round,
            way,
        }
    }

    /// Whoever stops takes the nearest rung between these numbers instead of the next one: that one is still too far away. He goes on
    /// from there, so it stays the same `rung` until he has begun to climb again.
    fn rest(mut self, still: f32, reach: [f32; 2], rung: &mut Option<f32>) -> Self {
        if still <= 0.0 {
            *rung = None;
        } else {
            let [highest, lowest] = [reach[0].ceil(), reach[1].floor()];
            let nearest = if self.holds() {
                self.at
            } else {
                self.at.round().min(lowest).max(highest)
            };
            self.at += (*rung.get_or_insert(nearest) - self.at) * still;
            // Between two rungs nobody holds one.
            self.off =
                (self.off * (1.0 - still)).max((PI * self.at).sin().abs().min(4.0 * (self.at - self.at.round()).abs()));
        }
        self
    }

    fn holds(&self) -> bool {
        self.off <= 0.0
    }
}

impl Motion {
    pub(super) fn climb(&mut self, rig: &Rig, clips: &Clips, now: &Now, rope: Rope, speed: f32) -> Shown {
        let climb = &looks().climb;
        self.leave_the_ground(Vec3::ZERO);
        // A rope without rungs is climbed as if it had some, right in its middle.
        let rungs = rope.rungs.unwrap_or(Rungs {
            top: rope.end + Vec3::Y * 20.0 * climb.step,
            step: climb.step,
            count: 20,
            aside: Vec3::X,
            half: 0.0,
            floor: None,
        });
        let goal = f32::from(u8::from(speed.abs() < 0.1));
        self.still += (goal - self.still).clamp(-8.0 * now.dt, 5.0 * now.dt);
        self.climbs += (speed.clamp(-1.0, 1.0) - self.climbs) * towards(7.0, now.dt);

        // Number of the rung at a height, as a broken one. The rungs are the same for everybody, so nobody begins his own count.
        let number = |height: f32| (rungs.top.y - height) / rungs.step;
        let each = climb.every as f32;
        let shoulder = rig.place_of(&rig.rest, Side::Left.shoulder()).y;
        let share = |high: f32, low: f32| ((high - low) / rungs.step / each).min(0.9);
        let lowest = rungs.count as f32;
        let still = smooth(self.still);
        let [left, right, left_foot, right_foot] = &mut self.rests;
        let mut rests = [[left, right], [left_foot, right_foot]];
        let hands = Side::BOTH.map(|side| {
            let first = if side == Side::Left { 0.0 } else { 0.5 * each };
            let reach = [climb.hands.x, climb.hands.y].map(|high| number(shoulder + high));
            // At the upper end one hand has the last rung and the other one the rung below it.
            let there = [if side == Side::Left { 1.0 } else { 2.0 }, lowest];
            let hand = Climber::new(reach[0], first, each, share(climb.hands.x, climb.hands.y), there);
            hand.rest(still, reach, rests[0][side as usize])
        });
        // A foot goes together with the hand of the other side.
        let below = ((shoulder + climb.hands.x - climb.feet.x) / rungs.step).round();
        let feet = Side::BOTH.map(|side| {
            let first = below + if side == Side::Left { 0.5 * each } else { 0.0 };
            let reach = [climb.feet.x, climb.feet.y].map(number);
            // Nobody finds a rung below the lowest one, nor one above the planks of the platform.
            let highest = rungs.floor.map_or(1.0, |floor| (number(floor) + 0.2).ceil().max(1.0));
            let there = [highest.min(lowest), lowest];
            let foot = Climber::new(reach[0], first, each, share(climb.feet.x, climb.feet.y), there);
            foot.rest(still, reach, rests[1][side as usize])
        });

        // The body: close to the ladder, hips and shoulders go with hands and feet.
        let mut pose = clips.around(Clip::Idle, self.clock / clips.seconds(Clip::Idle));
        let chest = rig.place_of(&pose, SPINE[2]);
        let way = (rungs.middle(number(chest.y)) - chest).with_y(0.0);
        let far = way.length();
        let turn = Quat::from_rotation_y(way.x.atan2(way.z));
        let round = TAU * hands[0].round;
        let pull = round.cos();
        let surge = climb.surge * (2.0 * (round - TAU * 0.5 * climb.push)).sin();
        let place = way.normalize_or(Vec3::Z) * (far - climb.near) + Vec3::Y * surge * (1.0 - smooth(self.still));
        let shown = Shown { pose, place, turn };
        let sway = -climb.sway * (round - TAU * 0.5 * climb.push).cos();
        pose.hips += rig.base.rotation.inverse() * Vec3::new(sway, 0.0, -climb.back);
        rig.turn(
            &mut pose,
            HIPS,
            Quat::from_rotation_z(-climb.roll * pull) * Quat::from_rotation_x(0.16),
        );
        for joint in SPINE {
            let turn = Quat::from_euler(
                EulerRot::YXZ,
                -climb.twist * pull / 3.0,
                -0.1 / 3.0,
                2.0 * climb.roll * pull / 3.0,
            );
            rig.turn(&mut pose, joint, turn);
        }
        // The eyes are where he goes: up along the ladder, or down past his shoulder.
        for (joint, share) in [(NECK, 0.4), (HEAD, 0.6)] {
            let down = (-self.climbs).max(0.0);
            let up = climb.look * self.climbs - 0.1;
            let aside = Quat::from_rotation_y(0.5 * share * down + 0.7 * climb.twist * pull * share);
            rig.turn(&mut pose, joint, aside * Quat::from_rotation_x(-up * share));
        }
        self.flinch.apply(rig, &mut pose);
        let gesture = Gesture::of(now);
        gesture.lead(rig, &mut pose);
        let open = pose;

        let within = turn.inverse();
        let along = within * rungs.aside;
        let along = if along.x < 0.0 { -along } else { along };
        for (side, hand) in Side::BOTH.into_iter().zip(hands) {
            let out = Vec3::X * side.sign();
            let off = hand.off;
            let wide = (rungs.half - climb.inside).clamp(0.0, 0.2) * side.sign();
            let rung = shown.inside(rungs.middle(hand.at)) + along * wide;
            let place = rung - (Vec3::Z - 0.35 * out) * climb.off.x * off;
            // High above him he hangs on it, and lower down he leans on it.
            let high = ramp(-0.3, 0.3, place.y - rig.place_of(&pose, side.shoulder()).y);
            let knuckles = Vec3::new(0.0, 0.15 + 0.95 * high, 1.0 - 0.55 * high);
            rig.stretch(&mut pose, side, place, 1.0);
            rig.reach(
                &mut pose,
                side,
                place,
                -along * side.sign(),
                knuckles,
                out + Vec3::new(0.0, -0.6, 0.0),
                1.0,
            );
            rig.close(&mut pose, side, climb.fist * (1.0 - 0.7 * off));
            self.holds[side as usize] = hand.holds();
        }

        for (side, foot) in Side::BOTH.into_iter().zip(feet) {
            let out = Vec3::X * side.sign();
            let wide = climb.apart.min(rungs.half) * side.sign();
            let rung = shown.inside(rungs.middle(foot.at)) + along * wide + Vec3::Y * climb.sole;
            let mut ball = rung - Vec3::Z * climb.off.y * foot.off;
            // It pushes the body up until the heel is high.
            let push = smooth(foot.round / climb.push);
            let mut heel = climb.heel.x + (climb.heel.y - climb.heel.x) * push * (1.0 - smooth(foot.way));
            let mut holds = foot.holds();

            // Below the lowest rung the leg hangs until that one is within reach.
            let hangs = ramp(climb.feet.x + 0.02, climb.feet.x + 0.5, rung.y - climb.sole);
            if hangs > 0.0 {
                ball = ball.lerp(shown.inside(Vec3::Y * 0.05) + Vec3::new(wide, 0.0, -0.05), hangs);
                heel += (0.5 - heel) * hangs;
                holds = false;
            }
            // From the last rungs he steps onto the planks beside the ladder, where he is going to stand.
            if let Some(floor) = rungs.floor {
                let arrives = ramp(climb.feet.x + 0.36, 0.03, floor);
                if arrives > 0.0 {
                    let rest = rig.place_of(&rig.rest, side.ball());
                    let there = shown.inside(rest.with_y(floor + rest.y));
                    let lift = Vec3::new(0.0, 0.10, -0.06) * (PI * arrives).sin();
                    ball = ball.lerp(there, arrives) + lift;
                    heel *= 1.0 - arrives;
                    holds = arrives >= 1.0;
                }
            }
            let tread = Quat::from_rotation_y(0.18 * side.sign()) * Quat::from_rotation_x(heel);
            rig.tread(&mut pose, side, ball, tread, Vec3::Z + out * climb.knees);
            self.holds[2 + side as usize] = holds;
        }
        if gesture.is_free() {
            self.holds[Side::Right as usize] = false;
        }
        gesture.stretch(rig, &mut pose, &open, turn, now.aim);
        Shown { pose, place, turn }
    }
}
