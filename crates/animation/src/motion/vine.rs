//! Off the ground: leaping, swinging on a vine and climbing one.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use ts_contracts::{Act, Deed};

use super::{Footing, HANDS, Motion, Now, Rope, Shown, ramp, smooth, towards};
use crate::clips::{Clip, Clips};
use crate::looks::looks;
use crate::pose::{HEAD, HIPS, NECK, Pose, Rig, SPINE, Side, between};

/// The hand that lets go of a vine for a power.
const FREE: Side = Side::Right;

impl Motion {
    /// How far the hands stretch out for a vine. Nobody does that on the ground or with one in the hands already, however near the next
    /// one is: from there on the arms blend into what they do now.
    pub(super) fn reach_out(&mut self, now: &Now) {
        if now.footing != Footing::Air {
            self.reaching = 0.0;
            return;
        }
        let goal = now.ahead.map_or(0.0, |rope| {
            // They are a little late, so that they do not whip round when the end flies past close above them.
            let share = if self.reaching < 0.01 {
                1.0
            } else {
                towards(20.0, now.dt)
            };
            self.rope_end = self.rope_end.lerp(rope.end, share);
            1.0 - ramp(0.5, looks().vine.reach, rope.end.distance(Vec3::Y * HANDS))
        });
        // They are quick to stretch out, but from a vine that he has missed they do not come back with a jerk.
        let change = (goal - self.reaching) * towards(18.0, now.dt);
        self.reaching += change.max(-now.dt / 0.6);
    }

    pub(super) fn fly(&mut self, rig: &Rig, clips: &Clips, now: &Now) -> Shown {
        let flat = now.velocity.with_y(0.0);
        self.speed += (flat.length() - self.speed) * towards(4.0, now.dt);
        self.velocity = flat;
        self.bank -= self.bank * towards(6.0, now.dt);
        self.glance = Vec2::ZERO;
        // The arms follow the arc.
        let leap = &looks().leap;
        let share = (now.velocity.y / leap.speed).clamp(-1.0, 1.0);
        let end = if share > 0.0 { leap.rises } else { leap.falls };
        let mut pose = clips.at(leap.clip, leap.turns + (end - leap.turns) * share.abs());
        // A wide step into the air, both legs drawn in at the top, and then they reach for the ground.
        let wide = ramp(0.5, 3.5, flat.length());
        let long = ramp(1.0, 1.6, -now.velocity.y / leap.speed);
        for side in Side::BOTH {
            let [rises, turns, falls] = if side == self.lead { leap.lead } else { leap.trail };
            let end = if share > 0.0 { rises } else { falls };
            let mut foot = turns.lerp(end, share.abs());
            // Whoever falls for a long time runs in the air.
            let step = TAU * 1.3 * self.clock + if side == self.lead { 0.0 } else { PI };
            foot += Vec2::new(0.24 * step.cos(), -0.12 * step.sin().max(0.0)) * long;
            let hip = rig.place_of(&pose, side.thigh());
            let place = Vec3::new(0.05 * side.sign(), -foot.y, foot.x * (0.35 + 0.65 * wide)) * rig.leg(side);
            rig.step(
                &mut pose,
                side,
                hip + place,
                Vec3::Z + Vec3::X * 0.15 * side.sign(),
                0.9,
            );
        }
        let twist = 0.22 * wide * share.max(0.0) * self.lead.sign();
        for joint in SPINE {
            let lean = (0.05 + 0.13 * wide * (1.0 - share.abs()) - 0.12 * share) / 3.0;
            rig.turn(
                &mut pose,
                joint,
                Quat::from_euler(EulerRot::YXZ, twist / 3.0, lean, 0.0),
            );
        }
        if self.reaching > 0.01 {
            for side in Side::BOTH {
                let shoulder = rig.place_of(&pose, side.shoulder());
                let out = Vec3::X * side.sign();
                let way = (self.rope_end - shoulder).normalize_or(Vec3::Y);
                let place = shoulder + way * 0.93 * rig.arm(side) + out * 0.04;
                rig.reach(
                    &mut pose,
                    side,
                    place,
                    Vec3::Y - way * 0.5,
                    way,
                    out + Vec3::NEG_Y,
                    self.reaching,
                );
            }
        }
        Shown {
            pose,
            place: Vec3::ZERO,
            turn: Quat::from_rotation_z(-self.bank),
        }
    }

    /// Both hands hold the end of the rope. The body hangs in line with it, but it is no log: on the way up the legs fly ahead
    /// and lift it, on the way down they stay behind, and at the bottom the weight pulls the arms straight.
    pub(super) fn swing(&mut self, rig: &Rig, clips: &Clips, now: &Now, rope: Rope) -> Shown {
        let vine = &looks().vine;
        self.leave_the_ground(now.velocity.with_y(0.0));
        let speed = now.velocity.length();
        let quick = (speed / vine.quick).min(1.0);
        let rising = now.velocity.y / speed.max(1.0);
        let aside = (now.velocity.x * vine.trail).clamp(-0.5, 0.5);
        let wish = Vec2::new(aside, -vine.kick * quick * (1.6 * rising).clamp(-1.0, 1.0));
        // Small steps keep the spring calm however long the frame was.
        for _ in 0..2 {
            let dt = 0.5 * now.dt;
            let pull = (wish - self.legs) * vine.stiff - self.legs_speed * vine.damp;
            self.legs_speed += pull * dt;
            self.legs += self.legs_speed * dt;
        }
        self.load += (ramp(0.25, 1.0, quick) - self.load) * towards(5.0, now.dt);
        let mut pose = clips.around(Clip::Idle, self.clock / clips.seconds(Clip::Idle));
        let lean = self.legs.y;
        let [ahead, behind] = [-lean, lean].map(|way| (way / vine.kick).clamp(0.0, 1.0));
        for (side, thigh, knee, late) in [(Side::Left, -0.36, 0.8, 0.0), (Side::Right, 0.06, 0.5, 1.3)] {
            for joint in [side.thigh(), side.calf(), side.foot()] {
                pose.turns[joint] = rig.rest.turns[joint];
            }
            // Legs that hang are never quite still.
            let play = 0.07 * (1.9 * self.clock + late).sin();
            let out = Quat::from_rotation_z(-0.8 * self.legs.x + 0.06 * side.sign());
            let thigh = thigh * (1.0 - 0.45 * ahead) + play;
            rig.turn(&mut pose, side.thigh(), out * Quat::from_rotation_x(lean + thigh));
            let across = rig.across(&pose, side);
            let bend = knee * (1.0 - 0.6 * ahead) + 0.6 * behind - play;
            rig.turn(&mut pose, side.calf(), Quat::from_axis_angle(across, bend));
            rig.turn(&mut pose, side.foot(), Quat::from_axis_angle(across, 0.55));
        }
        rig.turn(&mut pose, HIPS, Quat::from_rotation_x(0.42 * lean));
        rig.turn(&mut pose, SPINE[1], Quat::from_rotation_x(-0.3 * lean - 0.06));
        rig.turn(&mut pose, SPINE[2], Quat::from_rotation_x(-0.16 * lean - 0.06));
        // The whole body turns a little around its hands, and gives way there when something hits it.
        let hit = Quat::from_scaled_axis(vine.give * self.flinch.turn);
        let turn = hit * Quat::from_rotation_arc(Vec3::Y, rope.up) * Quat::from_rotation_x(vine.tip * lean);
        self.flinch.apply(rig, &mut pose);
        let gesture = Gesture::of(now);
        gesture.lead(rig, &mut pose);
        // The head stays upright and looks ahead, up where the way goes up.
        let level = between(Quat::IDENTITY, turn.inverse(), 0.7);
        let up = -0.1 - 0.16 * rising * quick;
        for joint in [NECK, HEAD] {
            rig.turn(
                &mut pose,
                joint,
                between(Quat::IDENTITY, level, 0.5) * Quat::from_rotation_x(up),
            );
        }
        let mut lowest: f32 = 0.0;
        for side in Side::BOTH {
            rig.turn(&mut pose, side.collar(), Quat::from_rotation_z(0.42 * side.sign()));
            lowest = lowest.max(rig.place_of(&pose, side.shoulder()).y);
        }
        // Seen from the body, the rope is straight above and a little in front of the chest.
        let chest = rig.place_of(&pose, SPINE[2]).with_y(0.0);
        let bend = vine.bend + (vine.stretch - vine.bend) * self.load.max(0.4 * gesture.free);
        let hold = chest + Vec3::new(0.0, lowest + bend * rig.arm(Side::Left), vine.ahead);
        let open = pose;
        for (side, above) in [(Side::Right, 0.0), (Side::Left, vine.apart)] {
            let out = Vec3::X * side.sign();
            let place = hold + Vec3::Y * above + out * vine.palm;
            rig.stretch(&mut pose, side, place, 1.0);
            rig.reach(
                &mut pose,
                side,
                place,
                Vec3::new(0.0, 0.9, -0.45),
                Vec3::new(0.0, 0.45, 0.9),
                out + Vec3::new(0.0, -0.4, 0.5),
                1.0,
            );
            rig.close(&mut pose, side, vine.fist);
        }
        gesture.stretch(rig, &mut pose, &open, turn, now.aim);
        Shown {
            pose,
            place: rope.end - turn * hold,
            turn,
        }
    }

    /// What belongs to running is over.
    fn leave_the_ground(&mut self, velocity: Vec3) {
        self.speed = 0.0;
        self.velocity = velocity;
        self.bank = 0.0;
        self.glance = Vec2::ZERO;
    }

    /// Hand over hand along a rope in front of the body, the feet step after them.
    pub(super) fn climb(&mut self, rig: &Rig, clips: &Clips, now: &Now, rope: Rope, speed: f32) -> Shown {
        let ladder = &looks().climb;
        self.leave_the_ground(Vec3::ZERO);
        self.climbed += speed * now.dt / ladder.cycle;
        let share = self.climbed.rem_euclid(1.0);
        let mut pose = clips.around(Clip::Idle, self.clock / clips.seconds(Clip::Idle));
        // The rope beside the body, at a height.
        let at = |height: f32| rope.end + rope.up * ((height - rope.end.y) / rope.up.y.max(0.2));
        let chest = rig.place_of(&pose, SPINE[2]);
        let way = (at(chest.y) - chest).with_y(0.0);
        // Comes close to the rope, with the chest a forearm away, and looks at it.
        let far = way.length();
        let place = way.normalize_or(Vec3::Z) * (far - 0.3).max(0.0);
        let turn = Quat::from_rotation_y(way.x.atan2(way.z));
        let shown = Shown { pose, place, turn };
        let rock = (TAU * share).sin();
        rig.turn(
            &mut pose,
            HIPS,
            Quat::from_rotation_z(0.07 * rock) * Quat::from_rotation_x(0.12),
        );
        rig.turn(
            &mut pose,
            SPINE[1],
            Quat::from_rotation_y(0.12 * rock) * Quat::from_rotation_x(-0.05),
        );
        rig.turn(&mut pose, SPINE[2], Quat::from_rotation_y(0.12 * rock));
        rig.turn(
            &mut pose,
            HEAD,
            Quat::from_rotation_x(-0.32 * speed.signum() * f32::from(speed != 0.0)),
        );
        self.flinch.apply(rig, &mut pose);
        let gesture = Gesture::of(now);
        gesture.lead(rig, &mut pose);
        let open = pose;
        // Three fifths of the time a hand holds and goes down with the rope, then it reaches up again.
        let hand = |share: f32| {
            let share = share.rem_euclid(1.0);
            if share < 0.6 {
                (1.0 - share / 0.6, 0.0)
            } else {
                (smooth((share - 0.6) / 0.4), (PI * (share - 0.6) / 0.4).sin())
            }
        };
        for (side, phase) in [(Side::Left, 0.0), (Side::Right, 0.5)] {
            let out = Vec3::X * side.sign();
            let shoulder = rig.place_of(&pose, side.shoulder()).y;
            let (high, off) = hand(share + phase);
            let height = shoulder + ladder.low + (ladder.high - ladder.low) * high;
            let place = shown.inside(at(height)) + out * looks().vine.palm + (out * 0.5 - Vec3::Z) * 0.12 * off;
            rig.reach(
                &mut pose,
                side,
                place,
                Vec3::new(0.0, 0.95, -0.3),
                Vec3::new(0.0, 0.3, 0.95),
                out + Vec3::NEG_Y,
                1.0,
            );
            rig.close(&mut pose, side, looks().vine.fist - 0.4 * off);
            // The foot of the other side goes with the hand.
            let (high, off) = hand(share + phase + 0.5);
            let foot = ladder.foot + ladder.lift * high;
            let ankle = shown.inside(at(foot)) + out * 0.075 - Vec3::Z * (0.1 + 0.08 * off);
            rig.step(&mut pose, side, ankle.with_y(foot), Vec3::Z + out * 0.7, 1.0);
        }
        gesture.stretch(rig, &mut pose, &open, turn, now.aim);
        Shown { pose, place, turn }
    }
}

/// One hand lets go of the vine for a power, draws back and thrusts towards the enemy. The other one holds.
struct Gesture {
    /// How far the hand is away from the vine, and how far it is stretched out.
    free: f32,
    push: f32,
}

impl Gesture {
    fn of(now: &Now) -> Self {
        let lands = Act::LANDS;
        match now.act.deed {
            Some(Deed::Cast(_) | Deed::Attack(_) | Deed::Windup) => {
                let share = now.act.share();
                Self {
                    free: ramp(0.0, 0.45 * lands, share) * (1.0 - ramp(0.75, 1.0, share)),
                    push: ramp(0.4 * lands, lands, share),
                }
            }
            _ => Self { free: 0.0, push: 0.0 },
        }
    }

    /// The chest leads the hand: back with it, and then ahead.
    fn lead(&self, rig: &Rig, pose: &mut Pose) {
        let turn = -FREE.sign() * self.free * (0.75 * self.push - 0.3);
        for joint in SPINE {
            rig.turn(pose, joint, Quat::from_rotation_y(turn / 3.0));
        }
    }

    /// `open` holds the fingers as they are without a vine, and `turn` is how the body hangs.
    fn stretch(&self, rig: &Rig, pose: &mut Pose, open: &Pose, turn: Quat, aim: f32) {
        if self.free <= 0.0 {
            return;
        }
        let out = Vec3::X * FREE.sign();
        let within = turn.inverse();
        let ahead = within * Quat::from_rotation_x(-aim) * Vec3::Z;
        let up = within * Vec3::Y;
        let shoulder = rig.place_of(pose, FREE.shoulder());
        let arm = rig.arm(FREE);
        let back = shoulder + (0.3 * ahead + 0.12 * up) * arm + 0.12 * out;
        let place = back.lerp(shoulder + (0.94 * ahead + 0.3 * out + 0.08 * up) * arm, self.push);
        // The palm shows to the enemy.
        let fingers = up + ahead * (0.9 - 0.6 * self.push);
        let mut wide = *pose;
        rig.stretch(&mut wide, FREE, place, 1.0);
        rig.reach(&mut wide, FREE, place, -out, fingers, out - up, 1.0);
        for joint in FREE.fingers() {
            wide.turns[joint] = open.turns[joint];
        }
        pose.blend_arm(&wide, FREE, self.free);
    }
}
