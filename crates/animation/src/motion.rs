//! Decides how a hero is posed: by its speed, its way through the forest and its deed. Pure: [`Now`] holds everything it has
//! to know, in the frame of the model (left at +X, ahead at +Z, sizes of the file).

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use ts_contracts::{Act, Deed};
use ts_core::{PowerId, WeaponId};

use crate::clips::{Clip, Clips};
use crate::looks::{Blow, Style, looks};
use crate::pose::{HEAD, HIPS, NECK, Pose, Rig, SPINE, Side, between};

/// How the body gets around.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Footing {
    /// Stands there to be looked at.
    Ease,
    Ground,
    Air,
    /// Hangs on the end of a rope.
    Swing(Rope),
    /// Climbs a rope with this speed.
    Climb(Rope, f32),
    /// Rushes ahead.
    Dash,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rope {
    pub end: Vec3,
    /// Direction from the end to the anchor.
    pub up: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub dt: f32,
    pub footing: Footing,
    pub velocity: Vec3,
    pub act: Act,
    pub weapon: WeaponId,
    pub powers: [PowerId; 2],
    /// Which hands hold something: left and right.
    pub is_full: [bool; 2],
    /// Height of the target as an angle.
    pub aim: f32,
    /// A rope that the hero flies to.
    pub ahead: Option<Rope>,
    /// Upwards from the ground below the feet.
    pub floor: Vec3,
    /// Middle of the bow string at rest, seen from the hand that holds the bow.
    pub string: Vec3,
}

/// What is to be seen: the pose, and where the whole model is shifted and turned to.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub pose: Pose,
    pub place: Vec3,
    pub turn: Quat,
}

impl Shown {
    fn blend(&mut self, other: &Self, share: f32) {
        self.pose.blend(&other.pose, share);
        self.place = self.place.lerp(other.place, share);
        self.turn = between(self.turn, other.turn, share);
    }

    /// The same place seen from the shifted model.
    fn inside(&self, place: Vec3) -> Vec3 {
        self.turn.inverse() * (place - self.place)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Scene {
    base: Base,
    deed: Option<Deed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Base {
    Stand,
    Air,
    Swing,
    Climb,
}

#[derive(Clone, Debug)]
pub struct Motion {
    pub shown: Shown,
    /// How far the bow is drawn, and whether its arrow is on the string.
    pub drawn: f32,
    pub has_arrow: bool,
    /// Lean of the front and the back cloth, one angle for each piece from above.
    pub tails: [[f32; 3]; 2],
    from: Shown,
    fade: f32,
    since: f32,
    scene: Scene,
    deed_seconds: f32,
    clock: f32,
    /// Share of the present double step, and the shares at which the left foot is in front in the clips.
    stride: f32,
    starts: Vec<f32>,
    speed: f32,
    heading: f32,
    is_backwards: bool,
    velocity: Vec3,
    push: Vec3,
    fall: f32,
    /// Seconds since the feet touched the ground, and how hard.
    landed: f32,
    impact: f32,
    /// How far the knees give way, and what the ground is like: its normal and how much lower the lower foot stands.
    dip: f32,
    floor: Vec3,
    sunk: f32,
    legs: Vec2,
    legs_speed: Vec2,
    climbed: f32,
    aiming: f32,
    aimed: f32,
    kick: f32,
    second: f32,
    carried: f32,
    reaching: f32,
    flinch: Flinch,
    tails_speed: [f32; 2],
}

/// The upper body gives way to a blow and swings back.
#[derive(Clone, Copy, Debug, Default)]
struct Flinch {
    /// Axis times angle, and its change per second.
    turn: Vec3,
    speed: Vec3,
}

impl Flinch {
    fn begin(&mut self, way: Vec3) {
        let most = looks().flinch.speed;
        let across = Vec3::Y.cross(way.with_y(0.0).normalize_or_zero());
        self.speed = (self.speed + across * most).clamp_length_max(most);
    }

    fn advance(&mut self, dt: f32) {
        let spring = &looks().flinch;
        let dt = dt.min(0.03);
        self.speed -= (self.turn * spring.stiff + self.speed * spring.damp) * dt;
        self.turn += self.speed * dt;
    }

    fn apply(&self, rig: &Rig, pose: &mut Pose) {
        if self.turn.length_squared() < 1e-6 {
            return;
        }
        for joint in SPINE {
            rig.turn(pose, joint, Quat::from_scaled_axis(self.turn / 3.0));
        }
        rig.turn(pose, HEAD, Quat::from_scaled_axis(-0.35 * self.turn));
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn ramp(from: f32, to: f32, x: f32) -> f32 {
    smooth((x - from) / (to - from))
}

/// Share of the way to a goal that is covered in `dt`, at a rate per second.
fn towards(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

impl Motion {
    pub fn new(rig: &Rig) -> Self {
        let shown = Shown {
            pose: rig.rest,
            place: Vec3::ZERO,
            turn: Quat::IDENTITY,
        };
        Self {
            shown,
            drawn: 0.0,
            has_arrow: false,
            tails: [[0.0; 3]; 2],
            from: shown,
            fade: 0.0,
            since: 0.0,
            scene: Scene {
                base: Base::Stand,
                deed: None,
            },
            deed_seconds: 0.0,
            clock: 0.0,
            stride: 0.0,
            starts: Vec::new(),
            speed: 0.0,
            heading: 0.0,
            is_backwards: false,
            velocity: Vec3::ZERO,
            push: Vec3::ZERO,
            fall: 0.0,
            landed: 9.0,
            impact: 0.0,
            dip: 0.0,
            floor: Vec3::Y,
            sunk: 0.0,
            legs: Vec2::ZERO,
            legs_speed: Vec2::ZERO,
            climbed: 0.0,
            aiming: 0.0,
            aimed: 0.0,
            kick: 0.0,
            second: 0.0,
            carried: 1.0,
            reaching: 0.0,
            flinch: Flinch::default(),
            tails_speed: [0.0; 2],
        }
    }

    /// Goes on by one frame.
    pub fn advance(&mut self, rig: &Rig, clips: &Clips, now: &Now) {
        let handling = looks().handling(now.weapon);
        self.clock += now.dt;
        self.watch(now, handling.style);
        let mut next = match now.footing {
            Footing::Swing(rope) => self.swing(rig, clips, now, rope),
            Footing::Climb(rope, speed) => self.climb(rig, clips, now, rope, speed),
            Footing::Air => self.fly(rig, clips, now),
            _ => self.stand(rig, clips, now),
        };
        let moving = ramp(0.3, 1.6, self.speed);
        let is_free = matches!(self.scene.base, Base::Stand | Base::Air);
        let legs = if self.scene.base == Base::Stand {
            1.0 - moving
        } else {
            0.0
        };
        match now.act.deed {
            _ if !is_free && now.act.deed != Some(Deed::Down) => {}
            Some(Deed::Down) => {
                next.pose = clips.at(Clip::Death, 1.25 * now.act.seconds);
            }
            Some(Deed::Dodge) => {
                next.pose = clips.at(looks().roll.clip, looks().roll.seconds(now.act.share()));
                let way = now.velocity.with_y(0.0);
                if way.length() > 0.5 {
                    next.turn = Quat::from_rotation_y(way.x.atan2(way.z));
                }
            }
            Some(Deed::Stagger) => {
                let clip = if self.impact_side() {
                    Clip::HitHead
                } else {
                    Clip::HitChest
                };
                let hit = clips.at(clip, clips.seconds(clip) * now.act.share());
                next.pose.blend_parts(&hit, legs, 1.0);
            }
            Some(Deed::Cast(slot)) => {
                let blow = looks().casts[&now.powers[usize::from(slot & 1)]];
                self.strike(rig, clips, &mut next.pose, &blow, now.act.share(), legs);
            }
            Some(Deed::Windup | Deed::Attack(_)) if handling.style != Style::Blade => {}
            Some(Deed::Windup) => {
                let blow = handling.blows[0];
                let share = 0.85 * Act::LANDS * ramp(0.0, 1.0, now.act.share());
                self.strike(rig, clips, &mut next.pose, &blow, share, legs);
            }
            Some(Deed::Attack(number)) => {
                let blow = handling.blows[usize::from(number) % handling.blows.len()];
                self.strike(rig, clips, &mut next.pose, &blow, now.act.share(), legs);
            }
            None => {}
        }
        self.flinch.advance(now.dt);
        if is_free && !matches!(now.act.deed, Some(Deed::Down | Deed::Dodge)) {
            self.flinch.apply(rig, &mut next.pose);
        }
        self.hold(rig, now, &mut next.pose, moving);
        self.floor = self.floor.lerp(now.floor, towards(12.0, now.dt)).normalize_or(Vec3::Y);
        if self.scene.base == Base::Stand {
            if matches!(now.act.deed, Some(Deed::Down | Deed::Dodge)) {
                next.turn = Quat::from_rotation_arc(Vec3::Y, self.floor) * next.turn;
            } else {
                let floor = next.turn.inverse() * self.floor;
                let lower = lowest_step(rig, &next.pose, floor);
                self.sunk += (lower - self.sunk) * towards(12.0, now.dt);
                settle(rig, &mut next.pose, floor, self.sunk - self.dip);
            }
        }
        if self.since < self.fade {
            next.blend(&self.from, 1.0 - smooth(self.since / self.fade));
        }
        self.since += now.dt;
        self.shown = next;
        self.sway(rig, now);
    }

    /// A blow that goes this way has hurt the body.
    pub fn hurt(&mut self, way: Vec3) {
        self.flinch.begin(way);
    }

    /// Notices what has changed, and begins to blend from what is shown to something new.
    fn watch(&mut self, now: &Now, style: Style) {
        let blend = &looks().blend;
        let base = match now.footing {
            Footing::Ease | Footing::Ground | Footing::Dash => Base::Stand,
            Footing::Air => Base::Air,
            Footing::Swing(_) => Base::Swing,
            Footing::Climb(..) => Base::Climb,
        };
        // Arms that aim follow a weight of their own.
        let is_aimed = style != Style::Blade && matches!(now.act.deed, Some(Deed::Windup | Deed::Attack(_)));
        let scene = Scene {
            base,
            deed: now.act.deed.filter(|_| !is_aimed),
        };
        let is_again = scene.deed.is_some() && now.act.seconds < self.deed_seconds;
        if scene != self.scene || is_again {
            if self.scene.base == Base::Air && base == Base::Stand {
                self.landed = 0.0;
                self.impact = ramp(1.0, 9.0, -self.fall);
            }
            self.from = self.shown;
            self.since = 0.0;
            self.fade = match (scene.deed, self.scene.deed) {
                (Some(Deed::Down), _) => blend.usual,
                (Some(_), _) => blend.quick,
                (None, Some(_)) => blend.slow,
                _ => blend.usual,
            };
            self.scene = scene;
        }
        self.deed_seconds = if now.act.deed.is_some() { now.act.seconds } else { 0.0 };
        if base == Base::Air {
            self.fall = now.velocity.y;
        }
        self.landed += now.dt;
        let goal = if is_aimed { 1.0 } else { 0.0 };
        self.aimed = if is_aimed { 0.0 } else { self.aimed + now.dt };
        // The bow stays up for a moment, for the next shot.
        if is_aimed || self.aimed > 0.3 || base != Base::Stand {
            let step = now.dt / if is_aimed { 0.09 } else { 0.25 };
            self.aiming += (goal - self.aiming).clamp(-step, step);
        }
        let lands = Act::LANDS;
        let has_shot = matches!(now.act.deed, Some(Deed::Attack(_))) && now.act.share() >= lands;
        self.has_arrow = is_aimed && !has_shot;
        if self.has_arrow {
            let goal = match now.act.deed {
                Some(Deed::Windup) => smooth(now.act.seconds / 0.35),
                _ => smooth(now.act.share() / (0.8 * lands)),
            };
            self.drawn = self.drawn.max(goal);
        } else {
            self.drawn = 0.0;
        }
        self.kick = if has_shot && self.kick < 0.0 { 1.0 } else { self.kick };
        self.kick = if self.has_arrow {
            -1.0
        } else {
            self.kick - 5.0 * self.kick.max(0.0) * now.dt
        };
    }

    fn impact_side(&self) -> bool {
        self.clock % 1.0 > 0.5
    }

    /// Standing, walking and running. The feet move with the ground, because their pace follows the speed.
    fn stand(&mut self, rig: &Rig, clips: &Clips, now: &Now) -> Shown {
        let blend = &looks().blend;
        let flat = if now.footing == Footing::Ease {
            Vec3::ZERO
        } else {
            now.velocity.with_y(0.0)
        };
        let speed = flat.length();
        self.speed += (speed - self.speed) * towards(blend.steps, now.dt);
        let follow = towards(blend.heading, now.dt);
        if speed > 0.3 {
            let way = flat.x.atan2(flat.z);
            self.is_backwards = way.abs() > if self.is_backwards { 1.3 } else { 1.9 };
            let way = if self.is_backwards { wrap(way - PI) } else { way };
            self.heading += wrap(way - self.heading) * follow;
        } else {
            self.heading -= self.heading * follow;
        }
        if now.dt > 0.0 {
            let push = ((flat - self.velocity) / now.dt).clamp_length_max(30.0);
            self.push += (push - self.push) * towards(blend.lean, now.dt);
        }
        self.velocity = flat;

        // Between two clips the length of a step lies between theirs as well.
        let steps = &looks().steps;
        if self.starts.is_empty() {
            self.starts = steps.iter().map(|step| first_step(rig, clips, step.clip)).collect();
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

        let mut pose = clips.around(Clip::Idle, self.clock / clips.seconds(Clip::Idle));
        let going = smooth(self.speed / steps[0].speed);
        if going > 0.001 {
            let mut run = clips.around(slow.clip, self.stride + self.starts[faster - 1]);
            if share > 0.0 {
                run.blend(&clips.around(fast.clip, self.stride + self.starts[faster]), share);
            }
            pose.blend(&run, going);
        } else {
            self.stride = 0.0;
        }
        self.land(clips, &mut pose);
        // The legs go where the body moves, the chest looks where the body looks.
        if self.heading.abs() > 0.01 {
            rig.turn(&mut pose, HIPS, Quat::from_rotation_y(self.heading));
            for joint in SPINE {
                rig.turn(&mut pose, joint, Quat::from_rotation_y(-self.heading / 3.0));
            }
        }
        let lean = (self.push * 0.02).clamp_length_max(blend.widest);
        Shown {
            pose,
            place: Vec3::ZERO,
            turn: Quat::from_scaled_axis(Vec3::new(lean.z, 0.0, -lean.x)),
        }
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

    fn fly(&mut self, rig: &Rig, clips: &Clips, now: &Now) -> Shown {
        self.speed += (now.velocity.with_y(0.0).length() - self.speed) * towards(4.0, now.dt);
        self.velocity = now.velocity.with_y(0.0);
        // The legs follow the arc: a knee goes up, both are drawn in at the top, and stretch towards the ground.
        let leap = &looks().leap;
        let share = (now.velocity.y / leap.speed).clamp(-1.0, 1.0);
        let end = if share > 0.0 { leap.rises } else { leap.falls };
        let mut pose = clips.at(leap.clip, leap.turns + (end - leap.turns) * share.abs());
        let long = clips.around(Clip::Jump, self.clock / clips.seconds(Clip::Jump));
        pose.blend(&long, ramp(1.0, 1.6, -now.velocity.y / leap.speed));
        let goal = now.ahead.map_or(0.0, |rope| {
            let hands = Vec3::Y * 1.9;
            1.0 - ramp(0.5, looks().vine.reach, rope.end.distance(hands))
        });
        self.reaching += (goal - self.reaching) * towards(18.0, now.dt);
        if let Some(rope) = now.ahead
            && self.reaching > 0.01
        {
            for side in Side::BOTH {
                let shoulder = rig.place_of(&pose, side.shoulder());
                let out = Vec3::X * side.sign();
                let way = (rope.end - shoulder).normalize_or(Vec3::Y);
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
            turn: Quat::IDENTITY,
        }
    }

    /// Both hands hold the end of the rope, the body hangs in line with it and the legs trail behind.
    fn swing(&mut self, rig: &Rig, clips: &Clips, now: &Now, rope: Rope) -> Shown {
        let vine = &looks().vine;
        self.speed = 0.0;
        self.velocity = now.velocity.with_y(0.0);
        let wish = (Vec2::new(now.velocity.x, now.velocity.z) * vine.trail).clamp_length_max(vine.widest);
        // Small steps keep the spring calm however long the frame was.
        for _ in 0..2 {
            let dt = 0.5 * now.dt;
            let pull = (wish - self.legs) * vine.stiff - self.legs_speed * vine.damp;
            self.legs_speed += pull * dt;
            self.legs += self.legs_speed * dt;
        }
        let mut pose = clips.around(Clip::Idle, self.clock / clips.seconds(Clip::Idle));
        let lean = self.legs.y;
        for (side, thigh, knee) in [(Side::Left, -0.34, 0.75), (Side::Right, 0.04, 0.5)] {
            pose.turns[side.thigh()] = rig.rest.turns[side.thigh()];
            pose.turns[side.calf()] = rig.rest.turns[side.calf()];
            pose.turns[side.foot()] = rig.rest.turns[side.foot()];
            let aside = Quat::from_rotation_z(-0.8 * self.legs.x + 0.06 * side.sign());
            rig.turn(
                &mut pose,
                side.thigh(),
                aside * Quat::from_rotation_x(0.75 * lean + thigh),
            );
            let across = rig.across(&pose, side);
            rig.turn(
                &mut pose,
                side.calf(),
                Quat::from_axis_angle(across, knee + 0.35 * lean.abs()),
            );
            rig.turn(&mut pose, side.foot(), Quat::from_axis_angle(across, 0.55));
        }
        rig.turn(&mut pose, HIPS, Quat::from_rotation_x(0.3 * lean));
        rig.turn(&mut pose, SPINE[1], Quat::from_rotation_x(-0.22 * lean - 0.06));
        rig.turn(&mut pose, SPINE[2], Quat::from_rotation_x(-0.12 * lean - 0.06));
        let turn = Quat::from_rotation_arc(Vec3::Y, rope.up);
        // The head stays upright and looks ahead.
        let level = between(Quat::IDENTITY, turn.inverse(), 0.6);
        rig.turn(
            &mut pose,
            NECK,
            between(Quat::IDENTITY, level, 0.5) * Quat::from_rotation_x(-0.1),
        );
        rig.turn(
            &mut pose,
            HEAD,
            between(Quat::IDENTITY, level, 0.5) * Quat::from_rotation_x(-0.1),
        );
        let mut lowest: f32 = 0.0;
        for side in Side::BOTH {
            rig.turn(&mut pose, side.collar(), Quat::from_rotation_z(0.42 * side.sign()));
            lowest = lowest.max(rig.place_of(&pose, side.shoulder()).y);
        }
        // Seen from the body, the rope is straight above and a little in front of the chest.
        let chest = rig.place_of(&pose, SPINE[2]).with_y(0.0);
        let hold = chest + Vec3::new(0.0, lowest + vine.bend * rig.arm(Side::Left), vine.ahead);
        for (side, above) in [(Side::Right, 0.0), (Side::Left, vine.apart)] {
            let out = Vec3::X * side.sign();
            let place = hold + Vec3::Y * above + out * vine.palm;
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
        Shown {
            pose,
            place: rope.end - turn * hold,
            turn,
        }
    }

    /// Hand over hand along a rope in front of the body, the feet step after them.
    fn climb(&mut self, rig: &Rig, clips: &Clips, now: &Now, rope: Rope, speed: f32) -> Shown {
        let ladder = &looks().climb;
        self.speed = 0.0;
        self.velocity = Vec3::ZERO;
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
        Shown { pose, place, turn }
    }

    /// A recorded blow. While the body runs, the legs go on.
    fn strike(&self, rig: &Rig, clips: &Clips, pose: &mut Pose, blow: &Blow, share: f32, legs: f32) {
        let mut strike = clips.at(blow.clip, blow.seconds(share));
        if blow.mirrored {
            strike = rig.mirror(&strike);
        }
        pose.blend_parts(&strike, legs, 1.0);
    }

    /// Hands on the weapon.
    fn hold(&mut self, rig: &Rig, now: &Now, pose: &mut Pose, moving: f32) {
        if !matches!(self.scene.base, Base::Stand | Base::Air) || now.act.deed == Some(Deed::Down) {
            return;
        }
        let handling = looks().handling(now.weapon);
        for side in Side::BOTH {
            if now.is_full[side as usize] {
                rig.close(pose, side, 1.0);
            }
        }
        if self.aiming > 0.0 {
            let share = smooth(self.aiming);
            match handling.style {
                Style::Bow => self.draw_bow(rig, now, pose, share),
                Style::Crossbow => self.aim_crossbow(rig, now, pose, share, handling.second),
                Style::Blade => {}
            }
        }
        let step = now.dt / 0.14;
        let is_calm = now.act.deed.is_none();
        if let Some(carry) = &handling.carry {
            let goal = if !is_calm {
                0.0
            } else if carry.runs {
                1.0
            } else {
                1.0 - moving
            };
            self.carried += (goal - self.carried).clamp(-step, step);
            // The weapon goes with the chest.
            let chest = rig.way_from_rest(pose, SPINE[2]);
            let place = rig.place_of(pose, SPINE[2]) + chest * (carry.place - rig.place_of(&rig.rest, SPINE[2]));
            let shaft = carry.shaft.normalize();
            let knuckles = carry.ahead - shaft * carry.ahead.dot(shaft);
            let elbow = Vec3::new(-1.0, -0.7, -0.3);
            rig.reach(
                pose,
                Side::Right,
                place,
                chest * shaft,
                chest * knuckles,
                elbow,
                smooth(self.carried),
            );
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
        let Some(second) = handling.second.filter(|_| handling.style == Style::Blade) else {
            return;
        };
        let wants = match now.act.deed {
            None => handling.carry.as_ref().is_none_or(|carry| carry.both),
            Some(deed) => matches!(deed, Deed::Attack(_) | Deed::Windup),
        };
        self.second += (f32::from(u8::from(wants)) - self.second).clamp(-step, step);
        if self.second > 0.0 {
            let right = rig.grip_of(pose, Side::Right);
            let place = Vec3::from(right.translation) + right.rotation * second;
            let shaft = right.rotation * Vec3::Y;
            let share = smooth(self.second);
            rig.reach(
                pose,
                Side::Left,
                place,
                shaft,
                right.rotation * Vec3::Z,
                Vec3::new(1.0, -0.8, -0.2),
                share,
            );
            rig.close(pose, Side::Left, share);
        }
    }

    /// The left arm holds the bow towards the target, the right one draws the string to the cheek.
    fn draw_bow(&self, rig: &Rig, now: &Now, pose: &mut Pose, share: f32) {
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
        rig.reach(pose, Side::Left, bow, tilt, aim, Vec3::new(1.0, -0.6, 0.0), share);
        rig.close(pose, Side::Left, share);
        // The string runs through the fingers of the right hand. After the shot the hand opens and stays back for a moment.
        let held = rig.grip_of(pose, Side::Left);
        let string = Vec3::from(held.translation) + held.rotation * now.string;
        let (pull, hand, grip) = if self.has_arrow {
            (self.drawn, share, 0.8)
        } else {
            (1.2, share * smooth(2.2 * self.kick), 0.25)
        };
        let hook = string - aim * (0.36 * pull + 0.02);
        rig.reach(
            pose,
            Side::Right,
            hook,
            Vec3::new(0.35, 1.0, 0.0),
            aim,
            Vec3::new(-1.0, 0.25, -0.5),
            hand,
        );
        rig.close(pose, Side::Right, grip * hand);
    }

    /// Both hands bring the crossbow up to the shoulder.
    fn aim_crossbow(&self, rig: &Rig, now: &Now, pose: &mut Pose, share: f32, second: Option<Vec3>) {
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
        rig.reach(
            pose,
            Side::Right,
            place,
            aim.cross(Vec3::X),
            aim,
            Vec3::new(-1.0, -0.9, 0.0),
            share,
        );
        if let Some(second) = second {
            let held = rig.grip_of(pose, Side::Right);
            let place = Vec3::from(held.translation) + held.rotation * second;
            rig.reach(
                pose,
                Side::Left,
                place,
                Vec3::new(0.6, 0.4, 0.0),
                aim,
                Vec3::new(0.5, -1.0, 0.0),
                share,
            );
            rig.close(pose, Side::Left, 0.8 * share);
        }
    }

    /// Cloth in front and behind hangs down, is lifted by the thighs and follows a little late.
    fn sway(&mut self, rig: &Rig, now: &Now) {
        let pose = &self.shown.pose;
        let lean = Side::BOTH.map(|side| {
            let way = rig.place_of(pose, side.calf()) - rig.place_of(pose, side.thigh());
            way.z.atan2(-way.y)
        });
        let wind = -0.05 * now.velocity.z.clamp(-4.0, 9.0) + 0.05 * now.velocity.y.clamp(-8.0, 4.0).abs() * 0.5;
        for (i, tail) in self.tails.iter_mut().enumerate() {
            let is_front = i == 0;
            let limit = if is_front {
                lean[0].max(lean[1]) + 0.04
            } else {
                lean[0].min(lean[1]) - 0.04
            };
            let goal = if is_front { limit.max(wind) } else { limit.min(wind) };
            let dt = now.dt.min(0.03);
            self.tails_speed[i] += ((goal - tail[0]) * 160.0 - self.tails_speed[i] * 16.0) * dt;
            tail[0] += self.tails_speed[i] * dt;
            tail[0] = if is_front {
                tail[0].max(limit)
            } else {
                tail[0].min(limit)
            };
            tail[1] += (0.6 * tail[0] + 0.4 * wind - tail[1]) * towards(14.0, dt);
            tail[2] += (0.25 * tail[0] + 0.75 * wind - tail[2]) * towards(9.0, dt);
        }
    }
}

impl Rig {
    /// The axis on which the knee of a posed leg bends.
    fn across(&self, pose: &Pose, side: Side) -> Vec3 {
        self.way_from_rest(pose, side.thigh()) * Vec3::X
    }
}

/// Height of the ground at a place, compared to the ground below the middle of the body.
fn rise(floor: Vec3, place: Vec3) -> f32 {
    -(floor.x * place.x + floor.z * place.z) / floor.y.max(0.6)
}

/// How much lower than the middle the lower foot has to stand, as a height below zero.
fn lowest_step(rig: &Rig, pose: &Pose, floor: Vec3) -> f32 {
    let rises = Side::BOTH.map(|side| rise(floor, rig.place_of(pose, side.foot())));
    rises[0].min(rises[1]).clamp(-0.4, 0.0)
}

/// Sets both feet on sloping ground as they were on level ground, and moves the hips up by `lift`.
fn settle(rig: &Rig, pose: &mut Pose, floor: Vec3, lift: f32) {
    if lift.abs() < 0.001 && floor.y > 0.9999 {
        return;
    }
    let feet = Side::BOTH.map(|side| {
        let [hip, knee, ankle] = [side.thigh(), side.calf(), side.foot()].map(|joint| rig.place_of(pose, joint));
        // The knee goes on pointing where it does, and to the front in a straight leg.
        (
            ankle,
            knee - hip.midpoint(ankle) + Vec3::Z * 0.03,
            rig.turn_of(pose, side.foot()),
        )
    });
    pose.hips += rig.base.rotation.inverse() * Vec3::Y * lift;
    let tilt = Quat::from_rotation_arc(Vec3::Y, floor);
    for (side, (ankle, knee, turn)) in Side::BOTH.into_iter().zip(feet) {
        rig.step(pose, side, ankle + Vec3::Y * rise(floor, ankle), knee, 1.0);
        rig.set_turn(pose, side.foot(), tilt * turn, 1.0);
    }
}

/// Share of a clip at which the left foot is farthest in front.
fn first_step(rig: &Rig, clips: &Clips, clip: Clip) -> f32 {
    const PARTS: usize = 40;
    let ahead = |i: &usize| {
        let pose = clips.around(clip, *i as f32 / PARTS as f32);
        rig.place_of(&pose, Side::Left.foot()).z - rig.place_of(&pose, Side::Right.foot()).z
    };
    let best = (0..PARTS).max_by(|a, b| ahead(a).total_cmp(&ahead(b)));
    best.unwrap_or(0) as f32 / PARTS as f32
}

/// The pose of a clip as it was recorded, to find the moment at which a blow lands.
pub fn recorded(clips: &Clips, clip: Clip, seconds: f32) -> Shown {
    Shown {
        pose: clips.at(clip, seconds),
        place: Vec3::ZERO,
        turn: Quat::IDENTITY,
    }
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
    fn a_blow_bends_the_body_away_and_lets_it_come_back() {
        let rig = doll();
        let mut flinch = Flinch::default();
        flinch.begin(Vec3::new(0.0, 2.0, -5.0));
        let mut most = 0.0_f32;
        let mut last = 0.0;
        for _ in 0..60 {
            flinch.advance(1.0 / 60.0);
            let mut pose = rig.rest;
            flinch.apply(&rig, &mut pose);
            let up = rig.way_from_rest(&pose, SPINE[2]) * Vec3::Y;
            assert!(up.x.abs() < 1e-4, "it bends aside: {up}");
            last = -up.z;
            most = most.max(last);
        }
        assert!((0.1..0.5).contains(&most), "it bends by {most}");
        assert!(last.abs() < 0.01, "it stays bent by {last}");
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
