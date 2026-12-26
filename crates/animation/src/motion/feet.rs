//! Feet that stay where they are while the body above them turns, stops or stands differently, and follow it one after the other. And
//! the foot from which somebody pushes himself off.
//!
//! All places are seen from the body that is shown, but without its lean: the ground is level there, or as steep as it is.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::gait::rise;
use super::{Motion, Now, Shown, ramp, smooth, towards, wrap};
use crate::looks::{Pivot, looks};
use crate::pose::{HIPS, Rig, SPINE, Side, Stand, between};

/// A leg that carries somebody is never straighter than this share of its length.
const REACHES: f32 = 0.985;
/// Metres per second below which a skidding foot stands.
const SKIDS: f32 = 0.2;

/// One foot, compared to where the pose has it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Foot {
    /// How far it is turned to the left of it, around the middle of the body, and then shifted on the ground.
    pub away: f32,
    apart: Vec3,
    /// How far it still is above the ground, or below it, because of the movement before.
    high: f32,
    /// Share of its step that is done, and how high this step goes.
    pub step: Option<f32>,
    height: f32,
    /// Whether it came down from the air, where nothing says to which place it has to go.
    falls: bool,
    /// How the foot is still turned compared to one that stands, because of the movement before.
    tilt: Quat,
    /// How far its heel is up.
    heel: f32,
    /// Its ankle as it was shown last, and its turn.
    shown: Option<(Vec3, Quat)>,
    /// How fast it is above the ground.
    speed: Vec3,
    /// Of the foot in front of somebody who stops: it goes on with this speed, which fades at this rate per second.
    glides: Vec3,
    fades: f32,
    /// Of somebody who sets out: seconds for which it still pushes him off, how much it stays where it was, and where that is: its ball and
    /// the direction of its toes, also compared to where the pose has them.
    push: f32,
    held: f32,
    ball: (Vec3, f32),
    twist: f32,
    /// It was in the air when he set out.
    flies: bool,
}

impl Foot {
    /// Whether it is on its way. Otherwise it stands on the ground and stays where it is.
    #[cfg(test)]
    pub fn is_off(&self) -> bool {
        self.step.is_some() || self.high.abs() > 0.01 || self.glides != Vec3::ZERO
    }

    /// Whether the ground still holds it although the body runs on.
    #[cfg(test)]
    pub fn is_held(&self) -> bool {
        self.held > 0.0
    }

    /// How far its step lifts it.
    fn lift(&self) -> f32 {
        self.step.map_or(0.0, |share| self.height * (PI * share).sin())
    }

    /// Where it belongs, but in a quick turn it passes near the other leg.
    fn near(&self, ankle: Vec3, share: f32) -> Vec3 {
        let share = self.step.map_or(0.0, |step| share * (PI * step).sin());
        ankle * Vec3::new(1.0 - share, 1.0, 1.0 - share)
    }

    /// Comes nearer to its place by a share of the way.
    fn approach(&mut self, goal: f32, share: f32) {
        self.away += (goal - self.away) * share;
        self.apart *= 1.0 - share;
    }

    /// How far it stands ahead on somebody's way.
    pub(super) fn ahead(&self, way: Vec3) -> f32 {
        self.shown.map_or(0.0, |(ankle, _)| ankle.dot(way))
    }

    pub(super) fn is_in_the_air(&self) -> bool {
        self.high + self.lift() > 0.02
    }

    pub(super) fn push_off(&mut self) {
        self.push = looks().turn.push;
    }

    /// The body begins to go away. Whether it stands or is on its way, the foot goes on from where and how it was shown last. `ahead` is
    /// where the pose has its toes.
    fn let_go(&mut self, rig: &Rig, side: Side, (ankle, shown): (Vec3, Quat), ahead: f32) {
        let flat = shown * rig.at_rest(side.foot()).inverse();
        self.ball = (ankle + flat * sole(rig, side), toes(rig, side, shown));
        self.twist = wrap(self.ball.1 - ahead);
        self.held = 1.0;
        self.flies = self.is_in_the_air();
        if self.flies {
            // Nobody pushes himself off with it, and it does not stop there.
            (self.push, self.heel) = (0.0, 0.0);
            (self.glides, self.fades) = (self.speed, looks().turn.fades);
        }
        self.tilt = Quat::from_rotation_y(-self.ball.1) * flat * Quat::from_rotation_x(-self.heel);
    }
}

/// Direction in which the toes of a turned foot point, as an angle to the left. Also for a runner's foot with the heel high above the
/// toes: what lies across it stays level then.
fn toes(rig: &Rig, side: Side, turn: Quat) -> f32 {
    let across = turn * rig.at_rest(side.foot()).inverse() * Vec3::X;
    (-across.z).atan2(across.x)
}

/// How far the leg goes along with a foot which is twisted by this angle compared to the pose. For a foot that points backwards nobody
/// could say to which side.
fn goes_along(twist: f32) -> f32 {
    const MOST: f32 = 1.2;
    let far = wrap(twist).abs();
    far.min((PI - far) * MOST / (PI - MOST)) * wrap(twist).signum()
}

/// Where the knee above such a foot points.
fn along(knee: Vec3, twist: f32) -> Vec3 {
    Quat::from_rotation_y(0.7 * goes_along(twist)) * knee
}

/// From the ankle to the ball of a foot that stands flat and looks ahead.
fn sole(rig: &Rig, side: Side) -> Vec3 {
    rig.place_of(&rig.rest, side.ball()) - rig.place_of(&rig.rest, side.foot())
}

/// Share of a step at which a foot has this speed already: so many times the way that is left in the time of a whole step.
fn begun(speed: f32) -> f32 {
    let pace = |share: f32| 6.0 * share * (1.0 - share) / (1.0 - smooth(share));
    let (mut low, mut high) = (0.0, 0.6);
    for _ in 0..7 {
        let middle = 0.5 * (low + high);
        *if pace(middle) < speed { &mut low } else { &mut high } = middle;
    }
    low
}

/// The ankle and the turn of a foot that stands on its ball, with the heel up by this angle.
fn on_its_ball(rig: &Rig, side: Side, (ankle, turn): (Vec3, Quat), heel: f32) -> (Vec3, Quat) {
    let flat = turn * rig.at_rest(side.foot()).inverse();
    let sole = flat * sole(rig, side);
    let up = Quat::from_axis_angle(flat * Vec3::X, heel);
    (ankle + sole - up * sole, up * turn)
}

/// How far the heel has to come up until the leg is long enough.
fn heel_for(rig: &Rig, side: Side, foot: (Vec3, Quat), hip: Vec3) -> f32 {
    let (mut low, mut high) = (0.0, 1.1);
    let far = |heel: f32| on_its_ball(rig, side, foot, heel).0.distance(hip);
    let misses = |heel: f32| far(heel) > REACHES * rig.leg(side);
    if !misses(low) || far(high) > far(low) {
        return 0.0;
    }
    for _ in 0..7 {
        let middle = 0.5 * (low + high);
        *if misses(middle) { &mut low } else { &mut high } = middle;
    }
    high
}

impl Motion {
    /// Turns what the rules see into what the shown body sees.
    fn seen(&self) -> Quat {
        Quat::from_rotation_y(self.late)
    }

    /// From the frame of the pose to the one of the feet. The people of the village stand on level ground and do not lean, and whoever
    /// spins in a dance takes his feet along.
    fn upright(&self, now: &Now, next: &Shown) -> (Quat, Vec3) {
        if now.manner.is_some() {
            (Quat::IDENTITY, Vec3::ZERO)
        } else {
            (self.seen() * next.turn, self.seen() * next.place)
        }
    }

    fn stand_of(&self, rig: &Rig, now: &Now, next: &Shown) -> Stand {
        let (turn, place) = self.upright(now, next);
        let stand = rig.stand_of(&next.pose);
        stand.map(|(ankle, knee, foot)| (place + turn * ankle, turn * knee, turn * foot))
    }

    /// Where the feet belong as soon as nothing blends.
    pub(super) fn standing(&self, rig: &Rig, now: &Now, next: &Shown) -> Stand {
        // Drawing a bow leaves the legs alone.
        let is_calm = self.stands && self.scene.deed.is_none() && now.manner.is_none();
        let Some(home) = self.home.filter(|_| is_calm) else {
            return self.stand_of(rig, now, next);
        };
        // Whoever has just stopped still blends from his run, but his feet know where they want to get.
        let floor = self.seen() * self.floor;
        let tilt = Quat::from_rotation_arc(Vec3::Y, floor);
        home.map(|(ankle, knee, turn)| (ankle + Vec3::Y * rise(floor, ankle), knee, tilt * turn))
    }

    /// Nothing holds the feet, but where they are counts as soon as they stand again.
    pub(super) fn lift_feet(&mut self, rig: &Rig, now: &Now, next: &Shown) {
        let stand = self.stand_of(rig, now, next);
        for (side, foot) in Side::BOTH.into_iter().zip(&mut self.feet) {
            let (ankle, _, turn) = stand[side as usize];
            *foot = Foot {
                shown: Some((ankle, turn)),
                ..Foot::default()
            };
        }
        self.stands = self.velocity.length() < 1.0;
        // Whoever comes out of a roll or a dash has set out long ago.
        (self.has_changed, self.sets_out) = (false, false);
    }

    /// Puts the feet of a body that may have turned and moved since the last frame. `stand` is where they belong as soon as nothing
    /// blends.
    pub(super) fn plant(&mut self, rig: &Rig, now: &Now, stand: &Stand, next: &mut Shown) {
        let has_changed = std::mem::take(&mut self.has_changed);
        let (back, turned, moved) = (Quat::from_rotation_y(-self.turned), self.turned, self.moved);
        // The ground goes on below the body.
        for foot in &mut self.feet {
            foot.away -= turned;
            foot.apart = back * foot.apart - moved;
            // The less it is held, the less the ground takes it along.
            foot.ball = (back * foot.ball.0 - moved * foot.held, foot.ball.1 - turned);
            if let Some((ankle, turn)) = &mut foot.shown {
                (*ankle, *turn) = (back * *ankle - moved, back * *turn);
            }
            (foot.speed, foot.glides) = (back * foot.speed, back * foot.glides);
        }
        let own = self.stand_of(rig, now, next);
        let mut there = if self.stands {
            self.step(rig, now, stand, has_changed);
            self.places(rig, now, stand, &own)
        } else {
            self.leave(rig, now, &own, next, has_changed)
        };
        if self.stands || self.feet.iter().any(|foot| foot.held > 0.0) {
            self.bear(rig, now, &own, &mut there, next);
        } else {
            (self.sinks, self.lags) = (0.0, 0.0);
        }
        // A leg that is too short has not got there.
        let seen = self.stand_of(rig, now, next);
        for (side, foot) in Side::BOTH.into_iter().zip(&mut self.feet) {
            let (ankle, _, turn) = seen[side as usize];
            if let Some((before, _)) = foot.shown.filter(|_| now.dt > 0.0) {
                foot.speed = (ankle - before).with_y(0.0) / now.dt;
            }
            foot.shown = Some((ankle, turn));
        }
    }

    /// The body goes with its feet: the hips turn a little with them and sink, and where a leg is too short its heel comes up.
    fn bear(&mut self, rig: &Rig, now: &Now, own: &Stand, there: &mut Stand, next: &mut Shown) {
        let pivot = self.pivot(now);
        let is_hero = now.manner.is_none();
        let twists = Side::BOTH.map(|side| {
            let [now, before] = [&*there, own].map(|stand| toes(rig, side, stand[side as usize].2));
            if self.stands { goes_along(now - before) } else { 0.0 }
        });
        // The hips stay behind the shoulders and go with the feet.
        let lag = 0.35 * 0.5 * (twists[0] + twists[1]);
        self.lags += (lag - self.lags) * if is_hero { towards(30.0, now.dt) } else { 1.0 };
        rig.turn(&mut next.pose, HIPS, Quat::from_rotation_y(self.lags));
        for joint in SPINE {
            rig.turn(&mut next.pose, joint, Quat::from_rotation_y(-self.lags / 3.0));
        }
        // They sink a little, so that no leg is stretched to its limit and its knee snaps when the foot leaves the ground.
        let is_wide = is_hero && self.stands;
        let wide = |foot: &Foot| {
            if is_wide { foot.apart.length() / pivot.span } else { 0.0 }
        };
        let farthest = twists[0]
            .abs()
            .max(twists[1].abs())
            .max(0.4 * wide(&self.feet[0]).max(wide(&self.feet[1])));
        let sinks = pivot.sinks * (farthest / 0.4).min(1.0);
        self.sinks = if is_hero {
            self.sinks + (sinks - self.sinks) * towards(16.0, now.dt)
        } else {
            sinks
        };
        next.pose.hips -= rig.base.rotation.inverse() * Vec3::Y * self.sinks;
        let (turn, place) = self.upright(now, next);
        if is_hero && self.stands {
            let mut deeper = 0.0_f32;
            for (side, foot) in Side::BOTH.into_iter().zip(&mut self.feet) {
                let hip = place + turn * rig.place_of(&next.pose, side.thigh());
                let (ankle, _, points) = &mut there[side as usize];
                let goal = if foot.step.is_none() {
                    heel_for(rig, side, (*ankle, *points), hip)
                } else {
                    0.0
                };
                // It does not snap up as soon as that helps the leg.
                let comes = foot.heel + (goal - foot.heel) * towards(16.0, now.dt);
                foot.heel = comes.max(goal.min(foot.heel + looks().turn.heels * now.dt));
                (*ankle, *points) = on_its_ball(rig, side, (*ankle, *points), foot.heel);
                if foot.step.is_some() {
                    continue;
                }
                // It does not help a foot in front. That one comes back as long as it is in the air, and as soon as it stands there, the
                // hips stay low until the leg is long enough.
                let way = *ankle - hip;
                let (flat, length) = (way.with_y(0.0), REACHES * rig.leg(side));
                let other = |one: f32| (length * length - one * one).max(0.0).sqrt();
                if foot.high > 0.02 {
                    let beyond = flat.length() - other(way.y - foot.high);
                    foot.glides -= flat.normalize_or_zero() * beyond.max(0.0) * looks().turn.pulls * now.dt;
                } else {
                    deeper = deeper.max(-way.y - other(flat.length()));
                }
            }
            // They come down half as fast as a foot.
            let deeper = deeper.min(0.5 * looks().turn.lands * now.dt);
            self.sinks += deeper;
            next.pose.hips -= rig.base.rotation.inverse() * Vec3::Y * deeper;
        }
        let within = turn.inverse();
        let within = there.map(|(ankle, knee, foot)| (within * (ankle - place), within * knee, within * foot));
        rig.stand_on(&mut next.pose, &within);
    }

    fn pivot(&self, now: &Now) -> &'static Pivot {
        if now.manner.is_some() {
            &looks().people.step
        } else {
            &looks().turn.step
        }
    }

    /// Whoever stands brings his feet to where they belong, one after the other.
    fn step(&mut self, rig: &Rig, now: &Now, stand: &Stand, has_changed: bool) {
        let is_hero = now.manner.is_none();
        let pivot = self.pivot(now);
        let turn = &looks().turn;
        let speed = self.turns;
        // The quicker he turns, the quicker he steps, and each foot is put to where it will be right for as long as it carries him.
        let (seconds, goal, late) = if is_hero {
            let seconds = (1.6 / speed.abs().max(0.1)).clamp(turn.quick, pivot.seconds);
            let goal = (0.5 * speed * seconds).clamp(-turn.twist, turn.twist);
            (seconds, goal, pivot.late * (3.0 / speed.abs().max(0.1)).min(1.0))
        } else {
            (pivot.seconds, (now.turning * pivot.ahead).clamp(-0.6, 0.6), pivot.late)
        };
        let floor = self.seen() * self.floor;
        // Whoever stops sets down the foot in front, and the other one comes after it.
        let velocity = if is_hero { self.velocity } else { Vec3::ZERO };
        let near = self.nears(now);
        let is_stopping = velocity.length() > turn.still;
        let last = self.feet[0].ahead(velocity) < self.feet[1].ahead(velocity);
        let last = if last { Side::Left } else { Side::Right };
        for (side, foot) in Side::BOTH.into_iter().zip(&mut self.feet) {
            let (ankle, _, points) = stand[side as usize];
            if let Some((place, shown)) = foot.shown.filter(|_| has_changed) {
                foot.away = wrap(toes(rig, side, shown) - toes(rig, side, points));
                let back = Quat::from_rotation_y(-foot.away);
                foot.tilt = if is_hero {
                    back * shown * points.inverse()
                } else {
                    Quat::IDENTITY
                };
                (foot.held, foot.push, foot.heel) = (0.0, 0.0, 0.0);
                foot.falls = !is_stopping;
                foot.glides = Vec3::ZERO;
                let mut apart = place - back.inverse() * foot.near(ankle, near);
                // Neither of them changes its speed at once, and one on its way takes the time that it needs to get to another place.
                let way = apart.with_y(0.0).length().max(0.05);
                let is_last = is_stopping && side == last;
                if is_last || (!is_stopping && foot.step.is_some() && way > 0.05) {
                    let pace = -foot.speed.dot(apart) / way * seconds / way;
                    foot.step = Some(begun(pace));
                    foot.height = if is_last { 0.5 * pivot.lift } else { foot.height };
                    apart = place - back.inverse() * foot.near(ankle, near);
                } else if is_stopping {
                    let ahead = place.dot(velocity.normalize());
                    foot.glides = foot.speed;
                    foot.fades = (foot.speed.length() / (turn.reach - ahead).max(0.03)).max(turn.fades);
                }
                foot.apart = apart.with_y(0.0);
                foot.high = apart.y - foot.lift() - (rise(floor, place) - rise(floor, ankle));
                if !is_hero {
                    foot.high = foot.high.max(0.0);
                }
            }
            // Nothing holds a foot that is in the air.
            if foot.high > 0.01 && foot.falls {
                foot.approach(goal, towards(12.0, now.dt));
            }
            // It may skid for a moment.
            foot.apart += foot.glides * now.dt;
            foot.glides *= (-foot.fades * now.dt).exp();
            if foot.glides.length() < SKIDS {
                foot.glides = Vec3::ZERO;
            }
            let falls = foot.high.abs() * towards(12.0, now.dt);
            let is_landing = is_hero && foot.step.is_none();
            let least = if is_landing { turn.lands * now.dt } else { 0.0 };
            foot.high -= falls.max(least).min(foot.high.abs()) * foot.high.signum();
            // Whoever comes down with his toes or his heel first stands flat as soon as he is there.
            if foot.step.is_none() {
                foot.tilt = between(foot.tilt, Quat::IDENTITY, towards(20.0, now.dt));
            }
            if let Some(before) = foot.step {
                let after = (before + now.dt / seconds).min(1.0);
                // The share of what is still left of the way.
                let left = |done: f32| (1.0 - smooth(done)).max(1e-6);
                let share = if after < 1.0 {
                    1.0 - left(after) / left(before)
                } else {
                    1.0
                };
                // The place on the ground where it comes down does not turn with the body.
                let turns = if is_hero { speed * seconds * (1.0 - after) } else { 0.0 };
                foot.approach(goal + turns, share);
                foot.tilt = between(foot.tilt, Quat::IDENTITY, share);
                foot.step = Some(after).filter(|after| *after < 1.0);
            } else if is_hero && foot.away.abs() > turn.twist {
                // Before the leg is twisted too far, the foot turns on its ball. One that comes from a run may be far beyond that.
                let most = turn.twist.max(foot.away.abs() - turn.heels * now.dt);
                let near = foot.away.clamp(-most, most);
                let flat = points * rig.at_rest(side.foot()).inverse();
                let ball = ankle + flat * sole(rig, side);
                foot.apart +=
                    (Quat::from_rotation_y(foot.away) * ball - Quat::from_rotation_y(near) * ball).with_y(0.0);
                foot.away = near;
            }
        }
        if self.feet.iter().any(|foot| foot.step.is_some()) || now.dt <= 0.0 {
            return;
        }
        // As soon as the body rests, they are brought into order.
        let patience = if speed.abs() > 0.2 { 1.0 } else { 0.35 };
        let lateness = |side: Side| {
            let foot = &self.feet[side as usize];
            let late = (foot.away - goal).abs().max(foot.apart.length() / pivot.span);
            // The foot on the side to which the body turns is the first one.
            let is_first = side.sign() * speed > 0.0;
            late + if is_first { 1e-3 } else { 0.0 }
        };
        let [left, right] = Side::BOTH.map(lateness);
        let (side, most) = if left > right {
            (Side::Left, left)
        } else {
            (Side::Right, right)
        };
        // Nobody stands on a foot that is in the air.
        let other = if side == Side::Left { Side::Right } else { Side::Left };
        let ankle = stand[other as usize].0;
        let high = ankle.y - rise(floor, ankle) - rig.place_of(&rig.rest, other.foot()).y;
        if most > patience * late && high < 0.02 && self.feet[other as usize].high.abs() < 0.01 {
            let foot = &mut self.feet[side as usize];
            foot.step = Some(0.0);
            foot.height = pivot.lift * (most / pivot.late).clamp(0.4, 1.0);
        }
    }

    /// By which share a foot on its way comes nearer to the middle of a quick turn.
    fn nears(&self, now: &Now) -> f32 {
        if now.manner.is_none() {
            looks().turn.near * ramp(4.0, 12.0, self.turns.abs())
        } else {
            0.0
        }
    }

    /// Where the feet of somebody who stands are at the moment. `own` is where the pose has them that is shown now, which may still blend.
    fn places(&self, rig: &Rig, now: &Now, stand: &Stand, own: &Stand) -> Stand {
        let floor = self.seen() * self.floor;
        let near = self.nears(now);
        let mut there = *stand;
        for (side, foot) in Side::BOTH.into_iter().zip(&self.feet) {
            let (ankle, knee, turn) = &mut there[side as usize];
            let away = Quat::from_rotation_y(foot.away);
            let place = away * foot.near(*ankle, near) + foot.apart;
            let height = rise(floor, place) - rise(floor, *ankle) + foot.lift() + foot.high;
            *ankle = place + Vec3::Y * height;
            *turn = away * foot.tilt * *turn;
            // How far the leg is twisted.
            let (_, bends, points) = own[side as usize];
            let twist = wrap(toes(rig, side, *turn) - toes(rig, side, points));
            *knee = along(bends, twist);
        }
        there
    }

    /// Whoever sets out leaves the place where he has stood: one foot pushes him off, and both go over into his steps.
    fn leave(&mut self, rig: &Rig, now: &Now, own: &Stand, next: &Shown, has_changed: bool) -> Stand {
        let turn = &looks().turn;
        let way = self.velocity.normalize_or(Vec3::Z);
        let (body, place) = self.upright(now, next);
        let floor = Quat::from_rotation_arc(Vec3::Y, self.seen() * self.floor);
        let mut there = *own;
        for (side, foot) in Side::BOTH.into_iter().zip(&mut self.feet) {
            let (ankle, knee, points) = &mut there[side as usize];
            let ahead = toes(rig, side, *points);
            if let Some(shown) = foot.shown.filter(|_| has_changed && self.sets_out) {
                foot.let_go(rig, side, shown, ahead);
            }
            (foot.away, foot.apart, foot.high, foot.step) = (0.0, Vec3::ZERO, 0.0, None);
            if foot.held <= 0.0 {
                (foot.heel, foot.tilt, foot.glides) = (0.0, Quat::IDENTITY, Vec3::ZERO);
                continue;
            }
            foot.ball.0 += foot.glides * now.dt;
            foot.glides *= (-foot.fades * now.dt).exp();
            // The body turns above it. Before the leg is twisted too far, the foot turns on its ball.
            let twist = foot.twist + wrap(foot.ball.1 - ahead - foot.twist);
            let most = turn.twist.max(foot.twist.abs() - turn.heels * now.dt);
            foot.twist = twist.clamp(-most, most);
            foot.ball.1 = ahead + foot.twist;

            let rest = rig.at_rest(side.foot());
            let sole = sole(rig, side);
            let flat = Quat::from_rotation_y(foot.ball.1);
            if !foot.flies {
                let hip = place + body * rig.place_of(&next.pose, side.thigh());
                let stands = (foot.ball.0 - flat * sole, flat * rest);
                let lifts = heel_for(rig, side, stands, hip);
                // It pushes for as long as the leg reaches the ground.
                let reaches = hip.distance(on_its_ball(rig, side, stands, lifts).0) < 0.99 * rig.leg(side);
                foot.push = if reaches { foot.push - now.dt } else { 0.0 };
                // Its heel comes up as soon as it leaves, and earlier where the leg is too short.
                let heel = turn.heel * ramp(0.0, 0.45, -foot.ball.0.dot(way)) * (1.0 - foot.held);
                let most = turn.heels * now.dt;
                foot.heel += (heel.max(lifts) - foot.heel).clamp(-most, most);
                foot.tilt = between(foot.tilt, flat.inverse() * floor * flat, towards(20.0, now.dt));
            }
            if foot.push <= 0.0 {
                foot.held = (foot.held - now.dt / turn.leaves).max(0.0);
            }
            // How steep it is and where its toes point are two things: a foot that points backwards does not turn over on its way.
            let share = smooth(foot.held);
            let steep = foot.tilt * Quat::from_rotation_x(foot.heel);
            *ankle = ankle.lerp(foot.ball.0 - flat * steep * sole, share);
            let own = Quat::from_rotation_y(-ahead) * *points * rest.inverse();
            let twist = share * foot.twist;
            *points = Quat::from_rotation_y(ahead + twist) * between(own, steep, share) * rest;
            *knee = along(*knee, twist);
        }
        self.sets_out = false;
        there
    }
}
