//! Decides how a hero is posed: by its speed, its way through the forest and its deed. Pure: [`Now`] holds everything it has
//! to know, in the frame of the model (left at +X, ahead at +Z, sizes of the file).
//!
//! `gait` stands, walks and runs, `feet` turns on the spot, `dance` dances, `vine` leaps and swings, `ladder` climbs, `arms` holds the weapons,
//! and here everything comes together.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use ts_contracts::{Act, Deed, Does};
use ts_core::{HeroId, PersonId};

use crate::clips::{Clip, Clips};
use crate::looks::{Blow, Handling, Style, looks};
use crate::pose::{COUNT, HEAD, HIPS, NECK, Pose, Rig, SPINE, Side, Stand, between};

mod arms;
mod dance;
mod feet;
mod gait;
mod ladder;
mod vine;

pub use dance::spin;
pub use feet::Foot;
pub use ladder::Rungs;

/// Height at which the hands take hold of a vine, in the frame of the model.
pub const HANDS: f32 = 1.9;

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

impl Footing {
    /// Both hands are on a rope, and the weapons on the back.
    pub fn is_hanging(&self) -> bool {
        matches!(self, Self::Swing(_) | Self::Climb(..))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rope {
    pub end: Vec3,
    /// Direction from the end to the anchor.
    pub up: Vec3,
    /// Of a ladder.
    pub rungs: Option<Rungs>,
}

/// What somebody of the village is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manner {
    pub does: Does,
    /// Whether there is a weapon in the hands. Otherwise all of them are worn.
    pub is_armed: bool,
    /// Where the eyes of the hero are, to the left and up, if somebody looks at him.
    pub sees: Option<Vec2>,
}

#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub dt: f32,
    pub who: PersonId,
    /// Whose body, weapons and powers these are.
    pub hero: HeroId,
    /// Only for the people of the village.
    pub manner: Option<Manner>,
    /// Which of its two weapons the hero wants in hand.
    pub held: u8,
    pub footing: Footing,
    pub velocity: Vec3,
    /// How far the body has come in the picture since the last frame. Its velocity does not say that exactly: bodies are shown between two
    /// steps of the rules.
    pub moved: Vec3,
    /// How quickly the body turns to its left, in radians per second.
    pub turning: f32,
    pub act: Act,
    /// Height of the target as an angle.
    pub aim: f32,
    /// A rope that the hero flies to. There is one only in the air.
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
    /// The same place seen from the shifted model.
    fn inside(&self, place: Vec3) -> Vec3 {
        self.turn.inverse() * (place - self.place)
    }
}

impl Now {
    fn does(&self) -> Does {
        self.manner.map_or(Does::Stands, |manner| manner.does)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Scene {
    base: Base,
    deed: Option<Deed>,
    does: Does,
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
    /// The weapon that is seen in the hands. It follows the wish of the hero as soon as a hand is there to take it.
    pub held: u8,
    /// Whether it is in the hands and not on the back.
    pub is_armed: bool,
    /// How far the bow is drawn, and whether its arrow is on the string.
    pub drawn: f32,
    pub has_arrow: bool,
    /// Lean of the front and the back cloth, one angle for each piece from above.
    pub tails: [[f32; 3]; 2],
    /// Seconds that have passed for this body. The people of the village have the same time, so they dance to the same beat.
    pub clock: f32,
    /// The feet of somebody who stands or turns on the spot, left and right.
    pub feet: [Foot; 2],
    /// Whether they carry a body that stays in its place, and where they belong then.
    stands: bool,
    home: Option<Stand>,
    /// This has changed in this frame, and he has begun to go away.
    has_changed: bool,
    sets_out: bool,
    /// How far the hips give way to them, and how far they are turned with them.
    sinks: f32,
    lags: f32,
    /// How far a dancer lifts the free foot, as a share.
    steps: f32,
    /// The same before the feet and the left hand on the weapon took their places.
    open: Shown,
    /// Where the present movement began to blend from.
    from: Shown,
    fade: f32,
    since: f32,
    /// The same for the legs alone, of somebody who sets out while he strikes.
    legs_from: Pose,
    legs_since: f32,
    scene: Scene,
    deed_seconds: f32,
    /// Share of the present double step, and the shares at which the left foot is in front in the clips.
    stride: f32,
    starts: Vec<f32>,
    /// Height of the hips in the clips.
    levels: Vec<f32>,
    speed: f32,
    heading: f32,
    /// Seconds for which he has gone where he does not look, whether his legs go backwards by now, and the same as a share.
    behind: f32,
    is_backwards: bool,
    backs: f32,
    velocity: Vec3,
    /// Metres per second that he has lost since he began to brake.
    lost: f32,
    push: Vec3,
    /// The same a little later: nobody leans at once.
    slant: Vec3,
    /// Lean into a turn, to the left, and where it is going.
    bank: f32,
    banks: f32,
    /// How far the shown body still has to turn to the left until it looks where the rules have it, and how far it has turned and moved
    /// in this frame.
    late: f32,
    turned: f32,
    moved: Vec3,
    /// How quickly the shown body turns, in radians per second.
    turns: f32,
    /// How far the chest is behind the hips in a turn to the left.
    wound: f32,
    /// The trunk is thrown to the side and ahead by whatever starts or stops the body, and swings back.
    bend: Vec2,
    bend_speed: Vec2,
    /// Where the eyes go: to the left and up, and how much the head follows them.
    look: Vec2,
    looks: f32,
    /// How long the body has only stood there, as a share, and where it looks meanwhile.
    rest: f32,
    glance: Vec2,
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
    /// How far the weight pulls the arms straight.
    load: f32,
    /// The leg that goes ahead in a leap.
    lead: Side,
    /// Which hands and feet, left before right, hold a rung of a ladder.
    pub holds: [bool; 4],
    /// How long he has rested on a ladder, as a share, the rungs that he has taken for that, and which way he climbs: 1 is up.
    still: f32,
    rests: [Option<f32>; 4],
    climbs: f32,
    aiming: f32,
    aimed: f32,
    kick: f32,
    /// The left hand on a weapon for both hands, and the weapon on its place in front of the body.
    second: Grasp,
    carried: Grasp,
    /// Which way round both hands go to where the weapon is carried, the left one to its place on it, and both of them up to aim.
    rounds: [Round; 5],
    /// The same for all of him, from the movement before into this one.
    passage: Passage,
    /// While both hands hold a weapon: the way from the right shoulder to the hand, and to which side of it the elbow points, seen from the
    /// chest.
    elbow: Option<(Dir3, Dir3)>,
    /// How far the right hand is at the string of the bow, and how far behind it: 1 is as far as the string goes.
    nocks: f32,
    pulls: f32,
    /// Seconds since a hand went for the other weapon.
    fetching: Option<f32>,
    /// How far the hands stretch out for a rope, and where its end was seen last.
    reaching: f32,
    rope_end: Vec3,
    flinch: Flinch,
    tails_speed: [f32; 2],
}

/// How far a hand has got to where it has to be, before [`smooth`]. On its way it does not turn round within one frame.
#[derive(Clone, Copy, Debug, Default)]
struct Grasp {
    share: f32,
    /// Change of the share per second.
    speed: f32,
}

impl Grasp {
    const WHOLE: Self = Self { share: 1.0, speed: 0.0 };

    /// Goes on for `dt` seconds. The whole way takes some `seconds`.
    fn follow(&mut self, goal: f32, seconds: f32, dt: f32) {
        // While the game is paused, no time passes.
        if dt <= 0.0 {
            return;
        }
        let most = 1.0 / seconds;
        let wish = ((goal - self.share) / dt).clamp(-most, most);
        let is_on_its_way = 0.0 < self.share && self.share < 1.0;
        self.speed = if is_on_its_way {
            let change = 18.0 * most * dt;
            wish.clamp(self.speed - change, self.speed + change)
        } else {
            wish
        };
        self.share = (self.share + self.speed * dt).clamp(0.0, 1.0);
    }
}

/// Seconds in which the arms come up to aim.
const DRAWS: f32 = 0.09;

/// The places in `Motion::rounds` behind the two of the hands that carry something.
const SECOND: usize = 2;
const AIMS: usize = 3;

/// Which way round a joint goes from one turn to another. Both turns move on while it is on its way, so the short way may be on the other
/// side a moment later, and nobody can change sides in the middle of a movement.
#[derive(Clone, Copy, Debug, Default)]
struct Way {
    /// Both turns as they were last, as long as the joint is between them.
    last: Option<[Quat; 2]>,
}

impl Way {
    /// Where the joint is after a share of the way from its own turn to the one `there`.
    fn between(&mut self, own: Quat, there: Quat, share: f32) -> Quat {
        if share <= 0.0 || share >= 1.0 {
            self.last = None;
            return between(own, there, share);
        }
        let same = |turn: Quat, last: Quat| if turn.dot(last) < 0.0 { -turn } else { turn };
        let (own, there) = match self.last {
            None => (own, same(there, own)),
            Some([before, after]) => {
                let (own, there) = (same(own, before), same(there, after));
                // Almost a whole turn apart is almost the same.
                (own, if own.dot(there) < -0.9 { -there } else { there })
            }
        };
        self.last = Some([own, there]);
        let angle = own.dot(there).clamp(-1.0, 1.0).acos();
        if angle < 0.01 {
            return between(own, there, share);
        }
        (own * ((1.0 - share) * angle).sin() + there * (share * angle).sin()).normalize()
    }
}

/// An arm goes to another pose: collar, shoulder, elbow, hand.
#[derive(Clone, Copy, Debug, Default)]
struct Round([Way; 4]);

impl Round {
    /// The arm goes a share of the way.
    fn blend(&mut self, pose: &mut Pose, other: &Pose, side: Side, share: f32) {
        let joints = [side.collar(), side.shoulder(), side.elbow(), side.hand()];
        let own = joints.map(|joint| pose.turns[joint]);
        // The fingers take the short way.
        pose.blend_arm(other, side, share);
        for ((way, joint), own) in self.0.iter_mut().zip(joints).zip(own) {
            pose.turns[joint] = way.between(own, other.turns[joint], share);
        }
    }
}

/// The whole body goes over from one movement into the next.
#[derive(Clone, Copy, Debug)]
struct Passage {
    joints: [Way; COUNT],
    body: Way,
}

impl Default for Passage {
    fn default() -> Self {
        Self {
            joints: [Way::default(); COUNT],
            body: Way::default(),
        }
    }
}

impl Passage {
    /// A share of what is shown still comes `from` the movement before.
    fn blend(&mut self, shown: &mut Shown, from: &Shown, share: f32) {
        shown.pose.hips = shown.pose.hips.lerp(from.pose.hips, share);
        for (way, (turn, from)) in self
            .joints
            .iter_mut()
            .zip(shown.pose.turns.iter_mut().zip(&from.pose.turns))
        {
            *turn = way.between(*turn, *from, share);
        }
        shown.place = shown.place.lerp(from.place, share);
        shown.turn = self.body.between(shown.turn, from.turn, share);
    }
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

pub fn smooth(x: f32) -> f32 {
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

pub fn wrap(angle: f32) -> f32 {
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
            held: 0,
            is_armed: true,
            drawn: 0.0,
            has_arrow: false,
            tails: [[0.0; 3]; 2],
            clock: 0.0,
            feet: [Foot::default(); 2],
            stands: true,
            home: None,
            has_changed: true,
            sets_out: false,
            sinks: 0.0,
            lags: 0.0,
            steps: 0.0,
            open: shown,
            from: shown,
            fade: 0.0,
            since: 0.0,
            legs_from: rig.rest,
            legs_since: 9.0,
            scene: Scene {
                base: Base::Stand,
                deed: None,
                does: Does::Stands,
            },
            deed_seconds: 0.0,
            stride: 0.0,
            starts: Vec::new(),
            levels: Vec::new(),
            speed: 0.0,
            heading: 0.0,
            behind: 0.0,
            is_backwards: false,
            backs: 0.0,
            velocity: Vec3::ZERO,
            lost: 0.0,
            push: Vec3::ZERO,
            slant: Vec3::ZERO,
            bank: 0.0,
            banks: 0.0,
            late: 0.0,
            turned: 0.0,
            moved: Vec3::ZERO,
            turns: 0.0,
            wound: 0.0,
            bend: Vec2::ZERO,
            bend_speed: Vec2::ZERO,
            look: Vec2::ZERO,
            looks: 1.0,
            rest: 0.0,
            glance: Vec2::ZERO,
            fall: 0.0,
            landed: 9.0,
            impact: 0.0,
            dip: 0.0,
            floor: Vec3::Y,
            sunk: 0.0,
            legs: Vec2::ZERO,
            legs_speed: Vec2::ZERO,
            load: 0.0,
            lead: Side::Left,
            holds: [false; 4],
            still: 0.0,
            rests: [None; 4],
            climbs: 0.0,
            aiming: 0.0,
            aimed: 0.0,
            kick: 0.0,
            second: Grasp::default(),
            carried: Grasp::WHOLE,
            rounds: Default::default(),
            passage: Passage::default(),
            elbow: None,
            nocks: 0.0,
            pulls: 0.0,
            fetching: None,
            reaching: 0.0,
            rope_end: Vec3::Y * HANDS,
            flinch: Flinch::default(),
            tails_speed: [0.0; 2],
        }
    }

    /// Goes on by one frame.
    pub fn advance(&mut self, rig: &Rig, clips: &Clips, now: &Now) {
        if self.clock == 0.0 {
            self.held = now.held & 1;
        }
        self.clock += now.dt;
        self.since += now.dt;
        self.legs_since += now.dt;
        self.fetch(now);
        let handling = self.handling(now);
        self.watch(now, handling.style);
        self.flinch.advance(now.dt);
        self.reach_out(now);
        self.holds = [false; 4];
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
                /// From the first moment on the knees are drawn to the chest, as the clip has them at this second.
                const TUCKED: f32 = 0.6;
                let roll = &looks().roll;
                let seconds = roll.seconds(now.act.share());
                next.pose = clips.at(roll.clip, seconds);
                next.pose.blend_legs(&clips.at(roll.clip, seconds.max(TUCKED)));
                if self.scene.base == Base::Stand {
                    lie_down(rig, &mut next.pose);
                }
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
                let mut blow = looks().casts[&now.hero.powers()[usize::from(slot & 1)]];
                blow.mirrored ^= is_with_the_left(&blow, handling);
                strike(rig, clips, &mut next, &blow, now.act.share(), legs);
            }
            Some(Deed::Windup | Deed::Attack(_)) if handling.style != Style::Blade => {}
            Some(Deed::Windup) => {
                let share = 0.85 * Act::LANDS * ramp(0.0, 1.0, now.act.share());
                strike(rig, clips, &mut next, &handling.blows[0], share, legs);
            }
            Some(Deed::Attack(number)) => {
                let blow = handling.blows[usize::from(number) % handling.blows.len()];
                strike(rig, clips, &mut next, &blow, now.act.share(), legs);
            }
            None => {}
        }
        if is_free && !matches!(now.act.deed, Some(Deed::Down | Deed::Dodge)) {
            if self.scene.base == Base::Stand {
                self.head_for_the_way(rig, &mut next.pose);
            }
            self.flinch.apply(rig, &mut next.pose);
        }
        self.hold(rig, now, handling, &mut next.pose, moving);
        self.face(rig, now, &mut next);
        self.floor = self.floor.lerp(now.floor, towards(12.0, now.dt)).normalize_or(Vec3::Y);
        if self.scene.base == Base::Stand {
            if matches!(now.act.deed, Some(Deed::Down | Deed::Dodge)) {
                next.turn = Quat::from_rotation_arc(Vec3::Y, self.floor) * next.turn;
            } else {
                let floor = next.turn.inverse() * self.floor;
                let lower = gait::lowest_step(rig, &next.pose, floor);
                self.sunk += (lower - self.sunk) * towards(12.0, now.dt);
                gait::settle(rig, &mut next.pose, floor, self.sunk - self.dip);
            }
        }
        let is_planted = self.scene.base == Base::Stand
            && !matches!(now.act.deed, Some(Deed::Down | Deed::Dodge))
            && (now.manner.is_some() || now.footing == Footing::Ground);
        let stand = is_planted.then(|| self.standing(rig, now, &next));
        if self.since < self.fade {
            let share = 1.0 - smooth(self.since / self.fade);
            self.passage.blend(&mut next, &self.from, share);
        }
        let fade = looks().blend.usual;
        if self.legs_since < fade {
            let share = 1.0 - smooth(self.legs_since / fade);
            next.pose.blend_parts(&self.legs_from, share, 0.0);
        }
        self.open = next;
        match stand {
            Some(stand) => self.plant(rig, now, &stand, &mut next),
            None => self.lift_feet(rig, now, &next),
        }
        self.take_with_both(rig, handling, &mut next.pose, now.dt);
        self.shown = next;
        self.sway(rig, now);
    }

    #[cfg(test)]
    pub fn stands(&self) -> bool {
        self.stands
    }

    /// How the weapon in the hands is held and moved.
    fn handling(&self, now: &Now) -> &'static Handling {
        looks().handling(now.hero.weapons()[usize::from(self.held)])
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
            does: now.does(),
        };
        let is_again = scene.deed.is_some() && now.act.seconds < self.deed_seconds;
        if scene != self.scene || is_again {
            if self.scene.base == Base::Air && base == Base::Stand {
                self.landed = 0.0;
                self.impact = ramp(1.0, 9.0, -self.fall);
                // Arms that were stretched out for a vine blend into those that carry the weapon.
                if now.act.deed.is_none() {
                    self.carried = Grasp::WHOLE;
                }
            }
            if self.scene.base != Base::Air && base == Base::Air {
                // The leg that is on its way to the front goes on.
                self.lead = if (0.25..0.75).contains(&self.stride) {
                    Side::Right
                } else {
                    Side::Left
                };
            }
            self.from = self.shown;
            if holds_weapons(base, now) && scene.deed != Some(Deed::Dodge) {
                if base == Base::Stand {
                    self.from = self.open;
                } else {
                    // Nothing brings the feet to the ground any more. They leave it from where they are.
                    for side in Side::BOTH {
                        self.from.pose.blend_arm(&self.open.pose, side, 1.0);
                    }
                }
            }
            self.since = 0.0;
            self.has_changed = true;
            self.rounds = Default::default();
            self.passage = Passage::default();
            self.fade = match (scene.deed, self.scene.deed) {
                _ if scene.does != self.scene.does => looks().people.calm,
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
            let step = now.dt / if is_aimed { DRAWS } else { 0.25 };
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
        // After the shot this hand stays back for a moment. For the next arrow it needs some time to get to the string.
        let goal = if self.has_arrow {
            1.0
        } else {
            (2.2 * self.kick).clamp(0.0, 1.0)
        };
        let step = now.dt / DRAWS;
        self.nocks += (goal - self.nocks).clamp(-step, step);
        let goal = if self.has_arrow { self.drawn } else { 1.2 };
        let step = if self.nocks > step { 1.5 * step } else { 9.0 };
        self.pulls += (goal - self.pulls).clamp(-step, step);
    }

    fn impact_side(&self) -> bool {
        self.clock % 1.0 > 0.5
    }

    /// The eyes go ahead into a turn, and the head stays upright while the body below it leans and runs. Whoever sees the hero of the
    /// player looks at him, but the head still nods to what he says or dances.
    fn face(&mut self, rig: &Rig, now: &Now, next: &mut Shown) {
        let gait = &looks().gait;
        let is_calm = now.act.deed.is_none() && matches!(self.scene.base, Base::Stand | Base::Air);
        let goal = f32::from(u8::from(is_calm)) * (1.0 - self.aiming.clamp(0.0, 1.0));
        let goal = goal * if now.does() == Does::Stands { 1.0 } else { 0.65 };
        self.looks += (goal - self.looks) * towards(12.0, now.dt);
        // Nobody keeps his eyes ahead while he turns over.
        if now.act.deed == Some(Deed::Dodge) {
            self.looks = 0.0;
        }
        let into = (now.turning * gait.look + 0.5 * self.heading).clamp(-gait.widest, gait.widest);
        let glance = Vec2::new(into * ramp(0.3, 2.0, self.speed), 0.0) + self.glance;
        let goal = now.manner.and_then(|manner| manner.sees).unwrap_or(glance);
        self.look += (goal - self.look) * towards(9.0, now.dt);
        if self.looks < 0.01 {
            return;
        }
        let ahead = Quat::from_rotation_y(self.look.x) * Quat::from_rotation_x(-self.look.y);
        let upright = next.turn.inverse() * ahead;
        for (joint, share) in [(NECK, 0.45), (HEAD, 0.8)] {
            let way = between(rig.way_from_rest(&next.pose, joint), upright, share * self.looks);
            rig.set_turn(&mut next.pose, joint, way * rig.at_rest(joint), 1.0);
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

/// Whether the hands may be on a weapon: not on a vine, and not when the body falls down. Then they let go of it at once, and whatever
/// they did blends into the new movement. Otherwise the left hand goes on with it on top of that.
fn holds_weapons(base: Base, now: &Now) -> bool {
    matches!(base, Base::Stand | Base::Air) && now.act.deed != Some(Deed::Down)
}

/// Whether a cast comes from the left hand because the right one holds a crossbow.
fn is_with_the_left(blow: &Blow, handling: &Handling) -> bool {
    blow.free && handling.style == Style::Crossbow
}

/// A recorded blow. While the body runs, the legs go on.
fn strike(rig: &Rig, clips: &Clips, next: &mut Shown, blow: &Blow, share: f32, legs: f32) {
    let mut strike = clips.at(blow.clip, blow.seconds(share));
    if blow.both {
        let other = rig.mirror(&strike);
        strike.blend_arm(&other, Side::Left, 1.0);
    }
    if blow.mirrored {
        strike = rig.mirror(&strike);
    }
    // Bent to one side the body leads the weapon on a flatter or on a steeper way.
    let bend = blow.tilt * ramp(0.0, 0.6 * Act::LANDS, share) * (1.0 - ramp(0.6, 1.0, share));
    if bend != 0.0 {
        for joint in SPINE {
            rig.turn(&mut strike, joint, Quat::from_rotation_z(bend / 3.0));
        }
        rig.turn(&mut strike, HEAD, Quat::from_rotation_z(-0.8 * bend));
    }
    next.pose.blend_parts(&strike, legs, 1.0);
    // Around with the momentum. The weapon passes the front again when the blow lands.
    if blow.spins {
        next.turn *= Quat::from_rotation_y(TAU * ramp(0.02, 1.35 * Act::LANDS, share));
    }
}

/// Nobody flies in a roll: whatever is lowest touches the ground.
fn lie_down(rig: &Rig, pose: &mut Pose) {
    /// How thick the body is around its joints.
    const FLESH: f32 = 0.09;
    let ends = Side::BOTH.map(|side| [side.foot(), side.calf(), side.hand(), side.elbow(), side.shoulder()]);
    let joints = ends.into_iter().flatten().chain([HIPS, SPINE[2], HEAD]);
    let lowest = joints.map(|joint| rig.place_of(pose, joint).y).fold(f32::MAX, f32::min);
    pose.hips -= rig.base.rotation.inverse() * Vec3::Y * (lowest - FLESH);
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
    fn a_hand_takes_as_long_with_every_frame_rate_and_waits_in_a_pause() {
        for rate in [30.0, 60.0, 144.0] {
            let mut grasp = Grasp::default();
            let dt = 1.0 / rate;
            let mut seconds = 0.0;
            while grasp.share < 1.0 {
                grasp.follow(1.0, 0.2, dt);
                let before = grasp.share;
                grasp.follow(1.0, 0.2, 0.0);
                assert_eq!(grasp.share, before, "it moves although no time passes");
                seconds += dt;
                assert!(seconds < 0.2 + 1.5 * dt, "it takes more than {seconds} s at {rate} Hz");
            }
            assert!(seconds > 0.19, "it takes only {seconds} s at {rate} Hz");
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
}
