//! Behind the hero (plan 5.8). A point that follows him smoothly, and an arm from there to the camera that gives way to everything
//! solid. No engine in here but its mathematics.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use serde::Deserialize;
use ts_collision::{Capsule, Nearby, Solids};
use ts_contracts::{FrameInput, Way};

use super::Tuning;
use super::crowd::{Crowd, Foe, View, over};
use super::fight::{Fight, Rival};

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Follow {
    pub height: f32,
    pub above: f32,
    pub distance: f32,
    pub nearest: f32,
    pub farthest: f32,
    pub pitch: f32,
    pub lowest: f32,
    pub highest: f32,
    pub lag: f32,
    pub lag_up: f32,
    pub most: f32,
    pub turn: f32,
    pub rest: f32,
    pub around: f32,
    pub level: f32,
    pub back: f32,
    pub closer: f32,
    pub soon: f32,
    pub patience: f32,
    pub glimpse: f32,
    pub seen: f32,
    pub tight: f32,
    pub lift: f32,
    pub steep: f32,
    pub lower: f32,
    pub radius: f32,
}

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Swing {
    pub wider: f32,
    pub lag: f32,
    pub lag_up: f32,
    pub turn: f32,
    pub blend: f32,
    /// Seconds, and metres at most.
    pub ahead: (f32, f32),
    pub fast: (f32, f32),
    pub open: f32,
}

/// The fight with the lord of a zone.
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Duel {
    pub farther: f32,
    pub blend: f32,
    pub free: f32,
    pub haste: f32,
    pub turn: f32,
    pub soon: f32,
    pub rest: f32,
    pub hurry: f32,
    pub steepest: f32,
    pub up: f32,
    pub glimpse: f32,
    pub leaves: f32,
    pub halts: f32,
}

/// For players who feel sick when the view moves much (`Settings::is_calm`). All but the first one are shares of what it does otherwise.
#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Calm {
    pub turn: f32,
    pub ahead: f32,
    pub wider: f32,
    pub shake: f32,
    pub flight: f32,
}

/// What the camera sees of the hero in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub soles: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    /// Where the player wants him to go. A trunk may turn him aside and a blow throw him about.
    pub wish: Vec3,
    pub is_on_ground: bool,
    pub way: Way,
    /// Defeated or done: the camera circles slowly.
    pub is_over: bool,
    /// The lord of the zone while the hero fights him: where he stands and how fast he goes.
    pub lord: Option<(Vec3, Vec3)>,
    /// Anybody else whom he fights
    pub rival: Option<Rival>,
}

/// Speed at which the camera turns as fast as it may.
const FULL_SPEED: f32 = 6.0;
/// A hero who has gone this far from one frame to the next was put there.
const JUMP: f32 = 5.0;
/// Whoever moves slower than this, in metres per second, stands.
const STANDS: f32 = 1.0;
/// The hand of the player rests if it has not turned the view for so many seconds. A slow one does not in every frame.
const STILL: f32 = 0.1;

pub struct Rig {
    /// Behind this point it hangs.
    focus: Vec3,
    soles: Vec3,
    /// Where it looks, as the yaw of a body, and how far down
    pub yaw: f32,
    pitch: f32,
    /// Distance the player wants, the one for the moment, and the one there is room for
    wanted: f32,
    distance: f32,
    reach: f32,
    /// How fast the last one changes
    pull: f32,
    /// Seconds for which a trunk has been between it and the hero
    hidden: f32,
    /// Seconds until it follows by itself again, and those for which the hand of the player has not turned it
    rest: f32,
    still: f32,
    /// By itself and by the player, in radians per second
    turning: f32,
    hand: f32,
    /// The player turns it over a trunk that hides the hero for long, so it stays before that
    is_passing: bool,
    /// The player has turned it to where it looks, and the hero has not left since. And by which angle a trunk in its way has pushed it
    /// aside, which it gives back as soon as it can
    is_chosen: bool,
    pushed: f32,
    /// Side on which it passes what is in the way: -1, 1 or 0. And whether that is an enemy
    side: f32,
    is_around_foe: bool,
    /// The sides on which it did not get past the enemy who hides him now, or past a trunk without losing the one whom he fights: -1 and 1
    closed: [bool; 2],
    /// From 0 on the ground to 1 on a vine
    swing: f32,
    /// From 0 to 1 while the hero fights the lord of a zone, and the seconds for which he still counts as running away from him, or from
    /// anybody else whom he fights
    duel: f32,
    flight: f32,
    /// From 0 to 1 while anybody else whom he fights stands about where it looks
    facing: f32,
    /// From 0 to 1 while it may turn after that one, and the side to which it does: -1, 1 or 0
    heed: f32,
    towards: f32,
    /// The way to that one as a yaw, and how far beside it the view may look
    keeps: Option<(f32, f32)>,
    /// Metres over the ground from the hero to the last place of the camera
    behind: f32,
    /// How much it looks down from above for want of room, from 0 to 1
    pub steep: f32,
    /// How much farther it looks down than the player wants, to see him over the enemies, and how fast that changes
    rise: f32,
    rising: f32,
    /// The enemies in this frame. Whoever moves the camera writes them before each step.
    pub foes: Vec<Foe>,
    /// The beam near his head that holds a ladder, from end to end. It is not solid, but from above it hides him. Whoever moves the camera
    /// writes it before each step.
    pub beam: Option<[Vec3; 2]>,
    /// How far to the right it has gone to look past that
    aside: f32,
    /// How far ahead of the hero it looks while he swings or flies
    pub ahead: Vec3,
    /// How fast the hero flies, from 0 to 1. The angle of view opens with it.
    pub rush: f32,
    /// The view of the last picture for whoever wants it calm
    calm: Option<Shown>,
    nearby: Nearby,
    /// Trunks around the camera, only while it looks for room
    trunks: Vec<Capsule>,
}

/// A view that never turns fast.
#[derive(Clone, Copy, Debug)]
struct Shown {
    yaw: f32,
    down: f32,
    /// How much of its distance to the hero is free, from 0 to 1
    share: f32,
}

impl Rig {
    /// Behind a hero who has just appeared, or beside him if there is no room.
    pub fn behind(solids: &Solids, hero: &Seen, follow: &Follow) -> Self {
        const ENOUGH: f32 = 0.8;
        let (focus, pitch) = (hero.soles + Vec3::Y * follow.height, follow.pitch.to_radians());
        let mut nearby = Nearby::default();
        let mut room = |aside: f32| {
            let way = arm(hero.yaw + aside, pitch) * follow.distance;
            solids.probe(&mut nearby, focus, way, follow.radius)
        };
        let sides = [0.0, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.7, -1.7, 2.3, -2.3, PI];
        let mut best = (0.0, 0.0);
        for side in sides {
            let free = room(side);
            if free > best.0 + 0.1 {
                best = (free, side);
            }
            if free > follow.distance * ENOUGH {
                break;
            }
        }
        let (free, side) = best;
        Self {
            focus,
            soles: hero.soles,
            yaw: wrap(hero.yaw + side),
            pitch,
            wanted: follow.distance,
            distance: follow.distance,
            reach: free,
            pull: 0.0,
            hidden: 0.0,
            rest: 0.0,
            still: f32::INFINITY,
            turning: 0.0,
            hand: 0.0,
            is_passing: false,
            is_chosen: false,
            pushed: 0.0,
            side: 0.0,
            is_around_foe: false,
            closed: [false; 2],
            swing: 0.0,
            duel: 0.0,
            flight: 0.0,
            facing: 0.0,
            heed: 0.0,
            towards: 0.0,
            keeps: None,
            behind: free * pitch.cos(),
            steep: (1.0 - free * pitch.cos() / follow.tight).clamp(0.0, 1.0),
            rise: 0.0,
            rising: 0.0,
            foes: Vec::with_capacity(16),
            beam: None,
            aside: 0.0,
            ahead: Vec3::ZERO,
            rush: 0.0,
            calm: None,
            nearby,
            trunks: Vec::with_capacity(32),
        }
    }

    /// Whether the hero was put somewhere else, for example after a defeat.
    pub fn is_lost(&self, hero: &Seen) -> bool {
        self.soles.distance(hero.soles) > JUMP
    }

    /// The place of the camera after so many seconds.
    pub fn step(
        &mut self,
        solids: &Solids,
        hero: &Seen,
        input: &FrameInput,
        seconds: f32,
        tuning: &Tuning,
        is_calm: bool,
    ) -> Transform {
        let Tuning {
            follow, swing, crowd, ..
        } = tuning;
        let calm = is_calm.then_some(&tuning.calm);
        self.soles = hero.soles;
        let is_swinging = matches!(hero.way, Way::Vine(_));
        // In the air it stays as it is: calm after a vine, and close in a small leap.
        if is_swinging || hero.is_on_ground || matches!(hero.way, Way::Climb(..)) {
            let goal = f32::from(u8::from(is_swinging));
            self.swing += (goal - self.swing) * ease(seconds, swing.blend);
        }
        // Whoever swings away from him has to see where he flies.
        let is_on_foot = !is_swinging && self.swing < 0.5;
        let lord = hero.lord.filter(|_| is_on_foot);
        let rival = hero
            .rival
            .filter(|_| is_on_foot && hero.lord.is_none() && matches!(hero.way, Way::Free | Way::Dash));
        let hero = &Seen { lord, rival, ..*hero };
        let goal = f32::from(u8::from(lord.is_some()));
        self.duel += (goal - self.duel) * ease(seconds, tuning.lord.blend);
        let before = (self.yaw, self.pitch);
        let rest = lord.map_or(follow.rest, |_| tuning.lord.rest);
        self.obey(input, seconds, follow, rest);
        let hand = Vec2::new(wrap(self.yaw - before.0), self.pitch - before.1);
        self.flee(hero, hand.x, seconds, &tuning.lord);
        self.leave(hero, hand.x, seconds, &tuning.fight);
        self.turn(hero, seconds, tuning, calm);
        // Around whoever leaves it would bend his way, because the keys lead where it looks, and in the calm view it would take too long. It
        // looks over the lord then, as over others.
        let crowd = &lord.map_or(*crowd, |_| Crowd {
            steepest: if self.is_fleeing() || is_calm {
                crowd.steepest
            } else {
                tuning.lord.steepest
            },
            up: tuning.lord.up,
            ..*crowd
        });
        self.fly_along(hero, seconds, swing, calm.map_or(1.0, |calm| calm.ahead));
        let head = hero.soles + Vec3::Y * follow.height;
        self.approach(solids, head, seconds, follow, swing);

        let wanted = self.wanted * 1.0_f32.lerp(swing.wider, self.swing) * 1.0_f32.lerp(tuning.lord.farther, self.duel);
        self.distance += (wanted - self.distance) * ease(seconds, 0.2);
        let is_blocked = self.look_over(solids, hero, seconds, follow, crowd);
        let (mut from, mut pitch) = self.aim(solids, follow, &tuning.fight);
        let mut arm = arm(self.yaw, pitch);
        // Under a platform the arm ends below it, unless the hero is on the way through.
        let below = |from: Vec3, arm: Vec3| {
            if hero.is_on_ground {
                ceiling(solids, from, arm)
            } else {
                f32::MAX
            }
        };
        let ceiling = below(from, arm);
        // Beside a trunk it may be farther away than it wants to be.
        let length = self.distance.max(self.reach);
        let hit = solids.cast(&mut self.nearby, from, arm * length, follow.radius);
        let mut free = (length * hit.map_or(1.0, |hit| hit.time)).min(ceiling);
        let is_hidden = free < self.reach - 0.05 && hit.is_some_and(|hit| hit.capsule.is_some());
        self.hidden = if is_hidden { self.hidden + seconds } else { 0.0 };
        // The camera gives way to what comes between the two before it is there.
        let soon = self.look_ahead(solids, from, pitch, hero, follow);
        let turned = self.turned_into(solids, from, pitch, hero, follow);
        self.give_way(solids, hero, (free.min(soon), is_blocked), pitch, tuning, crowd);
        // A trunk that only passes by does not move the camera: in a moment it sees the hero again. Otherwise it would jump to and
        // fro at every trunk. If there is another one where it is, it slides past that. On its way around what hides the hero it is
        // more patient still.
        let kept = (is_hidden && self.reach < ceiling && self.is_patient(solids, from, pitch, follow))
            .then(|| self.slide(solids, from, arm * self.reach, follow.radius))
            .flatten();
        let mut is_jump = false;
        let mut eye = if let Some(eye) = kept {
            let way = (eye - from).with_y(0.0);
            let yaw = way.x.atan2(way.z);
            self.pushed += wrap(yaw - self.yaw);
            self.yaw = yaw;
            (self.reach, self.pull) = (way.length() / pitch.cos(), 0.0);
            eye
        } else {
            // It has to come closer now. Rather than into the neck of the hero it jumps to a place beside the trunk. Not when it circles at the
            // end: the nearest place lies behind it, and it would come back to the same trunk for ever.
            let is_tight = is_hidden && free < follow.nearest && self.rest <= 0.0 && !hero.is_over;
            let is_tight = is_tight && self.towards == 0.0;
            if let Some((aside, room)) = is_tight.then(|| self.beside(solids, from, pitch, follow)).flatten() {
                self.yaw = wrap(self.yaw + aside);
                arm = arm_beside(self.yaw, pitch, 0.0);
                free = room.min(below(from, arm));
            }
            let goal = free.min(turned).min(self.distance);
            let lag = match goal < self.reach {
                true if turned <= free => follow.closer * self.farness(follow),
                true => follow.closer,
                false => follow.back,
            };
            glide(&mut self.reach, &mut self.pull, goal, seconds, lag);
            // Whatever comes, never into something solid. There it stands: with the speed of such a jump it would fly on through the
            // hero and look back at him from the other side.
            is_jump = self.reach > free + 0.5;
            if self.reach > free {
                (self.reach, self.pull) = (free, 0.0);
            }
            // Nor does it swing closer than it has to.
            let least = goal.min(0.5 * follow.tight / pitch.cos());
            if self.reach < least {
                (self.reach, self.pull) = (least, self.pull.max(0.0));
            }
            // So close behind him it looks over his head, and at once after a jump or while the hand turns it: nobody wants to see his
            // neck instead.
            let away = self.reach * pitch.cos();
            let steep = 1.0 - away / follow.tight;
            if steep > self.steep && (is_jump || self.is_chosen) {
                self.steep = steep;
                (from, pitch) = self.aim(solids, follow, &tuning.fight);
                arm = arm_beside(self.yaw, pitch, 0.0);
                let room = self.probe(solids, from, arm * away / pitch.cos(), follow.radius);
                self.reach = room.min(below(from, arm));
            }
            from + arm * self.reach
        };
        let looks_at = self.focus + Vec3::Y * follow.above * self.reach * (1.0 - smooth(self.steep));
        let lower = follow.lower.to_radians() * self.steep;
        let room = (1.0 - self.reach * pitch.cos() / follow.tight).clamp(0.0, 1.0);
        self.steep += (room - self.steep) * ease(seconds, 0.25);

        // From one side of the beam to the other it goes calmly: this fast, in metres per second.
        const PASSES: f32 = 3.5;
        let goal = if room > 0.0 { self.past_beam(hero, eye) } else { 0.0 };
        let way = (goal - self.aside) * ease(seconds, 0.12);
        let most = PASSES * seconds;
        self.aside = if is_jump {
            goal
        } else {
            self.aside + way.clamp(-most, most)
        };
        if self.aside.abs() > 1e-3 {
            let way = eye + Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin()) * self.aside - from;
            eye = from + way.normalize_or_zero() * self.probe(solids, from, way, follow.radius);
        }
        // Beyond the border of the forest nothing solid is left to stop it.
        eye.y = eye.y.max(solids.ground(eye.x, eye.z) + follow.radius);
        self.behind = (eye - hero.soles).with_y(0.0).length();
        // Not `looking_at`: right over his head it still looks where the player has turned it.
        let away = (eye - looks_at).dot(Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos()));
        let down = (eye.y - looks_at.y).atan2(away) - lower;
        let down = self.look_up(hero, eye, down, &tuning.fight);
        let view = Transform::from_translation(eye).with_rotation(looking(self.yaw, down));
        let Some(calm) = calm else {
            self.calm = None;
            return view;
        };
        self.calmed(solids, view, down, hand, seconds, calm.turn, follow)
    }

    /// The same view, but turned around the head of the hero no faster than `most`, in radians per second. What the hand of the player turns
    /// counts at once.
    fn calmed(
        &mut self,
        solids: &Solids,
        view: Transform,
        down: f32,
        hand: Vec2,
        seconds: f32,
        most: f32,
        follow: &Follow,
    ) -> Transform {
        let shown = self.calm.unwrap_or(Shown {
            yaw: self.yaw,
            down,
            share: 1.0,
        });
        let from = Vec2::new(shown.yaw, shown.down) + hand;
        let whole = Vec2::new(wrap(self.yaw - from.x), down - from.y);
        let way = whole.clamp_length_max(most * seconds);
        let is_behind = way != whole;
        let (yaw, down) = if is_behind {
            (wrap(from.x + way.x), from.y + way.y)
        } else {
            (self.yaw, down)
        };
        let (mut eye, mut share) = (view.translation, shown.share);
        if is_behind || share < 1.0 {
            // He stays where he is in the picture.
            let arm = looking(yaw, down) * (view.rotation.inverse() * (eye - self.focus));
            // A trunk may pass by between the two. The camera only gives way to one that it would get into.
            let beside = self.slide(solids, self.focus, arm, follow.radius);
            if let (Some(beside), true) = (beside, share >= 1.0) {
                eye = beside;
            } else {
                let free = self.probe(solids, self.focus, arm, follow.radius) / arm.length().max(0.01);
                share = free.min(share + (free - share) * ease(seconds, follow.back));
                if share > 0.999 {
                    share = 1.0;
                }
                eye = self.focus + arm * share;
            }
            eye.y = eye.y.max(solids.ground(eye.x, eye.z) + follow.radius);
        }
        self.calm = Some(Shown { yaw, down, share });
        Transform::from_translation(eye).with_rotation(looking(yaw, down))
    }

    /// How far to the right the camera has to go from there, looking in the same direction, until the beam does not hide the hero.
    fn past_beam(&self, hero: &Seen, eye: Vec3) -> f32 {
        /// From the middle of the beam to the middle of his head
        const CLEAR: f32 = 0.22;
        const LOOKS: u8 = 8;
        let Some([from, to]) = self.beam else { return 0.0 };
        let right = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let is_clear = |aside: f32| {
            [0.9, 1.6].into_iter().all(|height| {
                let part = hero.soles + Vec3::Y * height;
                (0..LOOKS).all(|look| {
                    let place = part.lerp(eye + right * aside, f32::from(look) / f32::from(LOOKS));
                    let along = (place - from).dot(to - from) / from.distance_squared(to);
                    place.distance(from.lerp(to, along.clamp(0.0, 1.0))) > CLEAR
                })
            })
        };
        // Where it is already, it stays.
        let side = if self.aside < 0.0 { -1.0 } else { 1.0 };
        let ways = [0.0, 0.3, 0.6, 0.9, 1.2]
            .into_iter()
            .flat_map(|way| [way * side, -way * side]);
        ways.into_iter().find(|aside| is_clear(*aside)).unwrap_or(0.0)
    }

    /// The upper end of the arm, and how far down it leads. With no room behind the hero it looks over his head from above.
    fn aim(&mut self, solids: &Solids, follow: &Follow, fight: &Fight) -> (Vec3, f32) {
        let steep = smooth(self.steep);
        let pitch = self.pitch + self.rise;
        let lift = Vec3::Y * follow.lift.lerp(fight.lift, self.facing) * steep;
        let from = self.focus + lift.normalize_or_zero() * self.probe(solids, self.focus, lift, follow.radius);
        (from, pitch.lerp(follow.steep.to_radians().max(pitch), steep))
    }

    /// How far down it looks from there. The enemy whom the hero fights would stand above the upper edge otherwise. The head of the hero stays in the
    /// picture.
    fn look_up(&self, hero: &Seen, eye: Vec3, down: f32, fight: &Fight) -> f32 {
        /// Above the soles: about the middle of an enemy, and the head of the hero.
        const MIDDLE: f32 = 0.7;
        const HEAD: f32 = 1.6;
        let Some(rival) = hero.rival else { return down };
        let ahead = -arm(self.yaw, 0.0);
        let below = |place: Vec3| (eye.y - place.y).atan2((place - eye).dot(ahead));
        let least = below(hero.soles + Vec3::Y * HEAD) - fight.lower.to_radians();
        let most = (below(rival.place + Vec3::Y * MIDDLE) + fight.upper.to_radians()).max(least);
        down.lerp(down.min(most), self.facing * (2.0 * self.steep).min(1.0))
    }

    /// Whether the enemy whom the hero fights is about to leave the picture if it turns on to this side by such an angle.
    fn loses_him(&self, side: f32, turn: f32) -> bool {
        self.keeps
            .is_some_and(|(there, free)| wrap(there - self.yaw - turn) * side < -free)
    }

    /// Whether it waits until the trunk that hides the hero has passed by.
    fn is_patient(&mut self, solids: &Solids, from: Vec3, pitch: f32, follow: &Follow) -> bool {
        /// The most by which a trunk may push the view aside
        const MOST: f32 = 0.5;
        const LOOKS: u8 = 4;
        if self.hidden > follow.patience * if self.side == 0.0 { 1.0 } else { 2.0 } {
            return false;
        }
        if !self.is_chosen {
            return true;
        }
        // The hand of the player has turned the view behind the trunk. Where the hand rests, the trunk stays.
        if self.still > STILL || self.pushed.abs() > MOST {
            return false;
        }
        // Nor is it worth the wait if he is still hidden after a glimpse. At first nobody knows how fast the hand is.
        self.hidden < STILL
            || (1..=LOOKS).any(|look| {
                let turn = self.hand * follow.glimpse * f32::from(look) / f32::from(LOOKS);
                let arm = arm(self.yaw + turn, pitch) * self.distance;
                let hit = solids.cast(&mut self.nearby, from, arm, follow.radius);
                hit.is_none_or(|hit| hit.capsule.is_none())
            })
    }

    /// What the player does with the camera.
    fn obey(&mut self, input: &FrameInput, seconds: f32, follow: &Follow, rest: f32) {
        self.hand += (-input.orbit.x / seconds.max(1e-3) - self.hand) * ease(seconds, 0.1);
        self.wanted = (self.wanted * input.zoom).clamp(follow.nearest, follow.farthest);
        self.still += seconds;
        if input.orbit != Vec2::ZERO {
            self.still = seconds;
            self.yaw = wrap(self.yaw - input.orbit.x);
            // Looking up means going down.
            let pitch = self.pitch - input.orbit.y;
            self.pitch = pitch.clamp(follow.lowest.to_radians(), follow.highest.to_radians());
            (self.rest, self.turning, self.is_chosen) = (rest, 0.0, true);
        }
    }

    /// Turns behind a hero who is on his way. Most when he runs across the picture, not at all when he runs towards the camera:
    /// then he wants to see what is there.
    fn turn(&mut self, hero: &Seen, seconds: f32, tuning: &Tuning, calm: Option<&Calm>) {
        /// Cosine of the angle beside the way that it looks, seen from the hero, up to which somebody close by is in a wide picture.
        const AHEAD: f32 = 0.6;
        let Tuning { follow, swing, .. } = tuning;
        let way = hero.velocity.with_y(0.0);
        // A lord who hides the hero does not wait until the hand has rested for long, unless it has just turned the view away from him and the
        // hero is about to run.
        let is_about_to_run = self.is_fleeing() && way.length() < STANDS;
        let hurry = if hero.lord.is_some() && self.is_around_foe && !is_about_to_run {
            tuning.lord.hurry
        } else {
            1.0
        };
        self.rest = (self.rest - hurry * seconds).max(0.0);
        let speed = (way.length() / FULL_SPEED).min(1.2);
        self.is_chosen &= hero.velocity.length() < 0.08 * FULL_SPEED;
        if self.is_chosen {
            let back = self.pushed * ease(seconds, 0.15);
            (self.yaw, self.pushed) = (wrap(self.yaw - back), self.pushed - back);
        } else {
            self.pushed = 0.0;
        }
        let mut rate = 0.0;
        let rival = hero.rival.filter(|rival| self.heeds(hero, rival, &tuning.fight));
        let step = seconds / tuning.fight.eases;
        // Whoever stands beside the picture is not lost because it looks down too far.
        let look = -arm(self.yaw, 0.0);
        let is_ahead = hero.rival.is_some_and(|rival| {
            let way = (rival.place - hero.soles).with_y(0.0);
            way.dot(look) > AHEAD * way.length()
        });
        self.facing = (self.facing + if is_ahead { step } else { -step }).clamp(0.0, 1.0);
        // Whatever keeps it from turning after him for a moment does not let it begin anew.
        let fading = (self.heed - step).max(0.0);
        self.heed = rival.map_or(fading, |rival| {
            (self.heed + step).min(rival.since / tuning.fight.eases).min(1.0)
        });
        (self.towards, self.keeps) = (0.0, None);
        if hero.is_over {
            rate = 0.12;
        } else if self.rest <= 0.0 {
            // Of whoever runs away from the lord it only loses sight until it has gone around him.
            let faced = hero.lord.filter(|_| !self.is_fleeing() || self.is_around_foe);
            if let Some((lord, velocity)) = faced {
                let soon = (velocity - hero.velocity) * tuning.lord.soon;
                rate = self.face(lord - hero.soles + soon, &tuning.lord);
            }
            if let Some(rival) = rival {
                let soon = (rival.velocity - hero.velocity) * tuning.fight.soon;
                rate = self.heed * self.keep(rival.place - hero.soles + soon, &tuning.fight);
            }
            // Turning after him would keep the trunk that hides him between the two for longer.
            if speed > 0.08 && self.hidden == 0.0 {
                if faced.is_none() && rival.is_none() {
                    let aside = wrap((-way.x).atan2(-way.z) - self.yaw);
                    rate = follow.turn * aside.sin() * speed;
                    if self.swing > 0.5 {
                        // Swinging back must not turn it round.
                        rate *= if aside.cos() > 0.0 { swing.turn } else { 0.0 };
                    }
                }
                let level = follow.pitch.to_radians();
                self.pitch += (level - self.pitch) * ease(seconds, follow.level) * speed.min(1.0);
            }
            // The longer it has not seen him, the faster it goes around.
            let around = self.side * follow.around * (1.0 + (self.hidden / follow.patience).min(1.0));
            rate = if rival.is_none() {
                rate + around
            } else if around == 0.0 || (rate * around > 0.0 && rate.abs() > around.abs()) {
                rate
            } else {
                // What hides the hero goes before an enemy, and both together would be too fast.
                around
            };
        }
        if let Some(calm) = calm {
            rate = rate.clamp(-calm.turn, calm.turn);
        }
        self.turning += (rate - self.turning) * ease(seconds, 0.14);
        if self.rest <= 0.0 {
            self.yaw = wrap(self.yaw + self.turning * seconds);
        }
    }

    /// Whether he runs away from the lord. The keys lead where the camera looks, so if it turned back to the lord, he would too. It begins when
    /// the hand of the player turns the view away from the lord, or to where the hero runs from him, or when he is far away already. A dash past
    /// the lord is part of the fight.
    ///
    /// On his way he halts for a sip, is struck, stunned and thrown about, and rolls. So it only ends when he has not run on for `halts` seconds,
    /// and at once if the hand shows the lord again or the player wants to go back to him.
    fn flee(&mut self, hero: &Seen, hand: f32, seconds: f32, duel: &Duel) {
        /// Cosines of the angle between the middle of the view and the lord: he is behind it, or well in the picture.
        const BEHIND: f32 = -0.25;
        const SHOWN: f32 = 0.5;
        /// Cosines of the angle between the way of the hero and another one: it leads to the lord, or where the view looks.
        const BACK: f32 = 0.2;
        const AHEAD: f32 = 0.5;
        let Some((lord, _)) = hero.lord else {
            if hero.rival.is_none() {
                self.flight = 0.0;
            }
            return;
        };
        let apart = (lord - hero.soles).with_y(0.0);
        let to_him = apart.normalize_or_zero();
        let look = |yaw: f32| -arm(yaw, 0.0);
        let shown = look(self.yaw).dot(to_him);
        let has_turned_away = hand != 0.0 && shown < BEHIND.min(look(self.yaw - hand).dot(to_him));
        let wish = hero.wish.with_y(0.0).normalize_or_zero();
        let velocity = hero.velocity.with_y(0.0);
        let way = if wish == Vec3::ZERO && velocity.length() > STANDS {
            velocity.normalize()
        } else {
            wish
        };
        let is_getting_away = way.dot(to_him) < 0.0;
        let is_ahead = way.dot(look(self.yaw)) > AHEAD;
        let is_wanted = self.rest > 0.0 && shown < 0.0 && is_ahead;
        // He may roll to every side on his way.
        let is_coming_back = wish.dot(to_him) > BACK && hero.way != Way::Dash;
        self.flight = if has_turned_away || is_getting_away && (is_wanted || apart.length() > duel.leaves) {
            duel.halts
        } else if hand != 0.0 && shown > SHOWN || is_coming_back {
            0.0
        } else if is_getting_away && is_ahead && self.is_fleeing() {
            (self.flight + seconds).min(duel.halts)
        } else {
            (self.flight - seconds).max(0.0)
        };
    }

    fn is_fleeing(&self) -> bool {
        self.flight > 0.0
    }

    /// How fast it turns, so that the lord whom the hero fights stays ahead of him: then he never stands between the two. Beside the middle of
    /// the picture he may be as far as he likes up to a point.
    fn face(&self, way: Vec3, duel: &Duel) -> f32 {
        let aside = wrap((-way.x).atan2(-way.z) - self.yaw);
        let beyond = (aside.abs() - duel.free.to_radians()).max(0.0);
        self.side_to(aside) * (duel.haste * beyond).min(duel.turn)
    }

    /// The side to which it turns after somebody who stands by this angle beside the way that it looks, seen from the hero.
    fn side_to(&self, aside: f32) -> f32 {
        /// From so far beside the middle on both ways round are about as long, and it goes on the way it goes already.
        const BEHIND: f32 = 2.4;
        // Where he hides the hero it has chosen a side already, and one on which no trunk stands.
        if self.is_around_foe && self.side != 0.0 {
            self.side
        } else if aside.abs() > BEHIND && self.turning.abs() > 0.3 {
            self.turning.signum()
        } else {
            aside.signum()
        }
    }

    /// How fast it turns after any other enemy. He stays small and may stand anywhere in the picture, so what counts is the angle that the
    /// camera sees and not that of the hero: whoever is close to him is in the picture long before he stands ahead of him.
    fn keep(&mut self, way: Vec3, fight: &Fight) -> f32 {
        /// Less than this it may be too much where a trunk needs the room.
        const NEARLY: f32 = 0.15;
        let there = (-way.x).atan2(-way.z);
        let aside = wrap(there - self.yaw);
        let free = fight.free.to_radians();
        let more = self.behind * free.sin() / way.with_y(0.0).length().max(0.01);
        let free = free + more.min(1.0).asin();
        let beyond = (aside.abs() - free).max(0.0);
        let side = self.side_to(aside);
        self.keeps = Some((there, free + NEARLY));
        if beyond > NEARLY {
            // From now on it looks where the enemy is, and not where the hand has turned it.
            (self.towards, self.is_chosen) = (side, false);
        }
        side * (fight.haste * beyond).min(fight.turn)
    }

    /// Whether it may turn after the enemy whom the hero fights now. Whoever stands sees who comes. Whoever runs steers by what he sees: only if he
    /// has just struck the view keeps his enemy. Whoever goes by himself, after a click, has to be on his way to him or strike on his way. In
    /// the air he leaps to somewhere.
    fn heeds(&self, hero: &Seen, rival: &Rival, fight: &Fight) -> bool {
        /// Cosines of the angle between the way of a hero who goes by himself and the one to the enemy: he makes for him, or away from him.
        const THERE: f32 = 0.5;
        const AWAY: f32 = 0.0;
        /// Seconds between two blows
        const PAUSE: f32 = 0.5;
        if self.is_fleeing() || self.rest > 0.0 {
            return false;
        }
        let has_struck = rival.idle <= fight.strikes;
        if hero.way == Way::Dash {
            return has_struck || self.heed > 0.0;
        }
        let way = hero.velocity.with_y(0.0);
        if !hero.is_on_ground {
            return false;
        }
        if way.length() < STANDS {
            return true;
        }
        let to_him = (rival.place - hero.soles).with_y(0.0).normalize_or_zero();
        let there = way.normalize().dot(to_him);
        if hero.wish != Vec3::ZERO {
            has_struck
        } else {
            rival.idle <= PAUSE || there > if has_struck { AWAY } else { THERE }
        }
    }

    /// The same as [`Self::flee`] for whoever runs away from any other enemy: he does as soon as a key leads him to where the camera looks and away
    /// from that one. It ends when he goes back to him, when the hand shows him again, when the hero stands and strikes at him, or when he has not
    /// run on for `halts` seconds.
    fn leave(&mut self, hero: &Seen, hand: f32, seconds: f32, fight: &Fight) {
        /// Cosines, as in [`Self::flee`].
        const SHOWN: f32 = 0.5;
        const BACK: f32 = 0.2;
        const AHEAD: f32 = 0.5;
        // A roll says nothing about where he wants to go.
        let Some(rival) = hero.rival.filter(|_| hero.way != Way::Dash) else {
            return;
        };
        let to_him = (rival.place - hero.soles).with_y(0.0).normalize_or_zero();
        let look = -arm(self.yaw, 0.0);
        let wish = hero.wish.with_y(0.0).normalize_or_zero();
        self.flight = if wish.dot(to_him) < 0.0 && wish.dot(look) > AHEAD {
            fight.halts
        } else if wish.dot(to_him) > BACK
            || (hand != 0.0 && look.dot(to_him) > SHOWN)
            || (rival.idle <= 0.0 && wish == Vec3::ZERO)
        {
            0.0
        } else {
            (self.flight - seconds).max(0.0)
        };
    }

    /// On a vine and in the air it looks a little ahead to where the hero flies, and sees more at high speed.
    fn fly_along(&mut self, hero: &Seen, seconds: f32, swing: &Swing, share: f32) {
        let way = hero.velocity.with_y(0.0);
        let goal = (way * swing.ahead.0).clamp_length_max(swing.ahead.1) * self.swing * share;
        self.ahead += (goal - self.ahead) * ease(seconds, swing.open);
        let is_flying = !hero.is_on_ground && !matches!(hero.way, Way::Climb(..) | Way::Dash);
        let (slow, fast) = swing.fast;
        let speed = if is_flying { hero.velocity.length() } else { 0.0 };
        let rush = smooth(((speed - slow) / (fast - slow)).clamp(0.0, 1.0));
        self.rush += (rush - self.rush) * ease(seconds, swing.open);
    }

    /// Brings the focus closer to the head of the hero.
    fn approach(&mut self, solids: &Solids, head: Vec3, seconds: f32, follow: &Follow, swing: &Swing) {
        let lag = follow.lag.lerp(swing.lag, self.swing);
        let lag_up = follow.lag_up.lerp(swing.lag_up, self.swing);
        let share = Vec3::new(ease(seconds, lag), ease(seconds, lag_up), ease(seconds, lag));
        self.focus += (head + self.ahead - self.focus) * share;
        // Around a trunk the way that lies behind may lead through it. What lies below the head does not matter: a platform through
        // which the hero climbs would stop the view for a moment and then let it jump.
        let behind = (self.focus - head).clamp_length_max(follow.most);
        let level = behind.with_y(behind.y.max(0.0));
        let way = solids.probe(&mut self.nearby, head, level, follow.radius);
        self.focus = head + level.normalize_or_zero() * way + Vec3::Y * behind.y.min(0.0);
    }

    fn view(&self, hero: &Seen, yaw: f32, crowd: &Crowd) -> View {
        View {
            chest: hero.soles + Vec3::Y * crowd.chest,
            way: arm(yaw, 0.0),
            far: self.distance,
        }
    }

    /// Rises until it sees the hero over the enemies. Tells whether one of them hides him from everywhere up to where it can go.
    fn look_over(&mut self, solids: &Solids, hero: &Seen, seconds: f32, follow: &Follow, crowd: &Crowd) -> bool {
        /// So much of its way up lies ahead of it when it has to stop.
        const AHEAD: f32 = 0.12;
        let view = self.view(hero, self.yaw, crowd);
        let steepest = crowd.steepest.to_radians().max(self.pitch);
        let needed = |room: f32, soon: f32| over(&self.foes, &view, self.pitch, room, soon);
        let least = needed(crowd.room, follow.soon);
        // As long as it sees him well it stays where it is, whatever steps they take.
        let most = needed(crowd.room + crowd.spare, follow.soon).max(least);
        let is_too_close = needed(crowd.room, 0.0) > steepest;
        let mut goal = self
            .rise
            .clamp(least.min(steepest) - self.pitch, most.min(steepest) - self.pitch);
        // Not into a branch or the wider part of a trunk: it would lose him there.
        let mut is_under_wood = false;
        if goal > self.rise {
            let arm = arm(self.yaw, (self.pitch + self.rise + AHEAD).min(steepest)) * self.reach;
            is_under_wood = self.probe(solids, self.focus, arm, follow.radius) < self.reach - 0.05;
            if is_under_wood {
                goal = self.rise;
            }
        }
        let lag = if goal > self.rise || is_under_wood {
            crowd.up
        } else {
            crowd.down
        };
        glide(&mut self.rise, &mut self.rising, goal, seconds, lag);
        is_too_close || is_under_wood
    }

    /// How far the camera sees the hero in a moment, if he goes on like this and the camera too.
    fn look_ahead(&mut self, solids: &Solids, from: Vec3, pitch: f32, hero: &Seen, follow: &Follow) -> f32 {
        let way = hero.velocity.with_y(0.0) * follow.soon;
        if way.length() < 1.0 * follow.soon {
            return f32::MAX;
        }
        let from = from + way.normalize() * self.probe(solids, from, way, follow.radius);
        let arm = arm(self.yaw + self.turning * follow.soon, pitch) * self.distance;
        let hit = solids.cast(&mut self.nearby, from, arm, follow.radius);
        // The ground rises and falls slowly. Only trunks come suddenly.
        let hit = hit.filter(|hit| hit.capsule.is_some());
        hit.map_or(f32::MAX, |hit| hit.time * self.distance)
    }

    /// The player or an enemy turns it towards a trunk that will hide the hero for longer than a glimpse: how far it sees the hero there. It
    /// comes closer now, because later it would have to jump over the trunk, and stays so until the trunk is behind it.
    fn turned_into(&mut self, solids: &Solids, from: Vec3, pitch: f32, hero: &Seen, follow: &Follow) -> f32 {
        /// In radians per second. Slower than this it stands.
        const SLOW: f32 = 0.05;
        const LOOKS: u8 = 4;
        let pace = if self.towards != 0.0 {
            self.turning
        } else if self.rest > 0.0 {
            self.hand
        } else {
            0.0
        };
        if pace.abs() < SLOW {
            self.is_passing = false;
            return f32::MAX;
        }
        let (way, soon) = (hero.velocity.with_y(0.0), follow.soon * self.farness(follow));
        let long = if self.is_chosen || self.towards != 0.0 {
            follow.glimpse
        } else {
            follow.patience
        };
        let room = self.probe(solids, from, way * (soon + long), follow.radius);
        let mut see = |seconds: f32| {
            let from = from + (way * seconds).clamp_length_max(room);
            let arm = arm(self.yaw + pace * seconds, pitch) * self.distance;
            let hit = solids.cast(&mut self.nearby, from, arm, follow.radius);
            hit.filter(|hit| hit.capsule.is_some())
                .map(|hit| hit.time * self.distance)
        };
        let shares = (0..=LOOKS).map(|look| f32::from(look) / f32::from(LOOKS));
        let near = shares.clone().filter_map(|share| see(soon * share)).reduce(f32::min);
        self.is_passing =
            near.is_some() && (self.is_passing || shares.into_iter().all(|share| see(soon + long * share).is_some()));
        near.filter(|_| self.is_passing).unwrap_or(f32::MAX)
    }

    /// How many times as long it takes to come closer from so far away.
    fn farness(&self, follow: &Follow) -> f32 {
        (self.distance / follow.distance).max(1.0)
    }

    /// The smallest turn after which it sees the hero from a good distance, and that distance.
    fn beside(&mut self, solids: &Solids, from: Vec3, pitch: f32, follow: &Follow) -> Option<(f32, f32)> {
        /// Not more, because the keys lead where the camera looks.
        const TURNS: [f32; 6] = [0.15, 0.3, 0.45, 0.6, 0.8, 1.0];
        let first = if self.side < 0.0 { -1.0 } else { 1.0 };
        let turns = TURNS.iter().flat_map(|turn| [turn * first, turn * -first]);
        turns.into_iter().find_map(|turn| {
            let arm = arm_beside(self.yaw, pitch, turn) * self.distance;
            let room = solids.probe(&mut self.nearby, from, arm, follow.radius);
            (room > follow.nearest).then_some((turn, room))
        })
    }

    /// The place beside all trunks that is closest to this one, if there is one near by.
    fn slide(&mut self, solids: &Solids, from: Vec3, arm: Vec3, radius: f32) -> Option<Vec3> {
        /// Farther than this it would be seen as a jump.
        const MOST: f32 = 0.35;
        /// The eye may still be lifted out of the ground, so trunks of every height count.
        const HIGH: f32 = 1.0e4;
        let eye = from + arm;
        let around = Vec3::new(radius + MOST, HIGH, radius + MOST);
        self.trunks.clear();
        self.trunks.extend(solids.capsules_in(eye - around, eye + around));
        let mut place = eye;
        for _ in 0..4 {
            let mut is_open = true;
            place.y = place.y.max(solids.ground(place.x, place.z) + radius);
            for trunk in &self.trunks {
                let (foot, line) = (trunk.segment.a, trunk.segment.b - trunk.segment.a);
                let share = (place - foot).dot(line) / line.length_squared().max(1e-6);
                let out = place - (foot + line * share.clamp(0.0, 1.0));
                let inside = trunk.radius + radius - out.length();
                if inside > 0.0 {
                    place += out.normalize_or(Vec3::Y) * (inside + 0.01);
                    is_open = false;
                }
            }
            if is_open {
                // Close to the hero a small step may lead around him.
                let (way, before) = ((place - from).with_y(0.0), arm.with_y(0.0));
                let is_same = way.dot(before) > 0.6 * before.length_squared();
                return (is_same && place.distance(eye) < MOST).then_some(place);
            }
        }
        None
    }

    /// Chooses a side on which to pass what is in the way of the arm, and stays with it: a trunk that leaves only so much free, or an
    /// enemy whom it cannot look over.
    fn give_way(
        &mut self,
        solids: &Solids,
        hero: &Seen,
        (free, is_blocked): (f32, bool),
        pitch: f32,
        tuning: &Tuning,
        crowd: &Crowd,
    ) {
        let (follow, glimpse) = (&tuning.follow, tuning.lord.glimpse);
        // The side that led around an enemy may lead behind a trunk, and the other way round.
        if is_blocked != self.is_around_foe {
            (self.side, self.is_around_foe, self.closed) = (0.0, is_blocked, [false; 2]);
        }
        if is_blocked {
            self.side = self.side_of_foes(solids, hero, pitch, follow, crowd);
            return;
        }
        // The player looks where he likes. And on its way to an enemy no trunk turns it back: it lets a thin one pass and comes closer before
        // the others.
        if self.is_chosen || self.towards != 0.0 {
            self.side = 0.0;
            return;
        }
        let is_running = hero.velocity.with_y(0.0).length() > STANDS;
        if is_running || self.keeps.is_none() {
            self.closed = [false; 2];
        } else if self.side != 0.0 && self.loses_him(self.side, 0.0) {
            self.closed[usize::from(self.side > 0.0)] = true;
            self.side = 0.0;
        }
        // A hero who stands still is only left alone as long as he can be seen well.
        let least = if self.duel > 0.5 && self.hidden > glimpse {
            // From so far away it would be a long jump over a trunk that stands close before it, and the lord strikes meanwhile.
            self.distance
        } else if is_running || self.side != 0.0 || self.hidden > 0.0 {
            self.distance * 0.75
        } else {
            follow.seen
        };
        if free > least {
            self.side = 0.0;
        } else if self.side == 0.0 {
            // How long it takes until nothing is in the way, turning to this side. The hero's own way helps on one side and
            // hinders on the other.
            let aside = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
            let passing = hero.velocity.dot(aside) / (free + 1.0);
            let enough = least.max(free + 0.5);
            let steepest = crowd.steepest.to_radians().max(self.pitch);
            let mut seconds = |side: f32| {
                let rate = follow.around + side * passing;
                if self.closed[usize::from(side > 0.0)] {
                    return f32::MAX;
                }
                let is_free = |angle: &&f32| {
                    let turn = side * **angle;
                    if self.loses_him(side, turn) {
                        return false;
                    }
                    let view = self.view(hero, self.yaw + turn, crowd);
                    let arm = arm_beside(self.yaw, pitch, turn) * self.distance;
                    over(&self.foes, &view, self.pitch, crowd.room, follow.soon) <= steepest
                        && solids.probe(&mut self.nearby, self.focus, arm, follow.radius) > enough
                };
                let angle = [0.15, 0.3, 0.45, 0.6, 0.8, 1.0, 1.25, 1.5].iter().find(is_free);
                angle.filter(|_| rate > 0.1).map_or(f32::MAX, |angle| angle / rate)
            };
            let (left, right) = (seconds(1.0), seconds(-1.0));
            if left.min(right) < f32::MAX {
                self.side = if left < right { 1.0 } else { -1.0 };
            }
        }
    }

    /// The side on which it sees the hero past the enemies after the smaller turn, or 0. It stays with the side it has chosen, and
    /// tries each one only once.
    fn side_of_foes(&mut self, solids: &Solids, hero: &Seen, pitch: f32, follow: &Follow, crowd: &Crowd) -> f32 {
        let chosen = self.side;
        if chosen != 0.0 {
            if self.turns_past(chosen, solids, hero, pitch, follow, crowd).is_some() {
                return chosen;
            }
            self.closed[usize::from(chosen > 0.0)] = true;
        }
        let mut best = (0.0, usize::MAX);
        for side in [-1.0, 1.0] {
            if self.closed[usize::from(side > 0.0)] {
                continue;
            }
            let turns = self.turns_past(side, solids, hero, pitch, follow, crowd);
            if let Some(turns) = turns.filter(|turns| *turns < best.1) {
                best = (side, turns);
            }
        }
        best.0
    }

    /// After how many small turns to this side it sees the hero past the enemies. Nothing solid may stand on the way there: it would
    /// get stuck, lose him and jump.
    fn turns_past(
        &mut self,
        side: f32,
        solids: &Solids,
        hero: &Seen,
        pitch: f32,
        follow: &Follow,
        crowd: &Crowd,
    ) -> Option<usize> {
        const TURN: f32 = 0.15;
        /// So many turns more until it stands still.
        const MORE: usize = 2;
        let (reach, steepest) = (self.reach, crowd.steepest.to_radians().max(self.pitch));
        let mut found = None;
        for turn in 1..=12 {
            let yaw = self.yaw + side * TURN * turn as f32;
            let view = self.view(hero, yaw, crowd);
            let needed = over(&self.foes, &view, self.pitch, crowd.room, follow.soon);
            // There it may have to be higher than here, and a trunk may be wider up there.
            let up = if needed > steepest { pitch } else { pitch.max(needed) };
            if self.probe(solids, self.focus, arm(yaw, up) * reach, follow.radius) < reach - 0.05 {
                return None;
            }
            if needed <= steepest {
                found = found.or(Some(turn));
            }
            if found.is_some_and(|found| turn >= found + MORE) {
                break;
            }
        }
        found
    }

    fn probe(&mut self, solids: &Solids, from: Vec3, way: Vec3, radius: f32) -> f32 {
        solids.probe(&mut self.nearby, from, way, radius)
    }
}

/// How long an arm may be under the floors above the hero. For the collision they are open from below.
fn ceiling(solids: &Solids, from: Vec3, arm: Vec3) -> f32 {
    const THICKNESS: f32 = 0.6;
    if arm.y <= 0.0 {
        return f32::MAX;
    }
    let limits = solids.floors().iter().filter_map(|floor| {
        let up = floor.center.y - THICKNESS - from.y;
        let length = up / arm.y;
        let aside = (from + arm * length - floor.center).with_y(0.0).length();
        (up > 0.0 && aside < floor.radius + 0.3).then_some(length)
    });
    limits.fold(f32::MAX, f32::min)
}

/// The way that a camera looks, with the yaw of a body and so far down.
fn looking(yaw: f32, down: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, -down, 0.0)
}

/// From the hero to a camera that looks along `yaw` and down by `pitch`.
fn arm(yaw: f32, pitch: f32) -> Vec3 {
    Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos())
}

fn arm_beside(yaw: f32, pitch: f32, angle: f32) -> Vec3 {
    arm(yaw + angle, pitch)
}

/// Share of the way to a goal after some seconds, when most of it takes `lag` seconds.
fn ease(seconds: f32, lag: f32) -> f32 {
    1.0 - (-seconds / lag).exp()
}

/// The same for a value that keeps its speed, so that it neither starts nor stops with a jerk.
fn glide(value: &mut f32, speed: &mut f32, goal: f32, seconds: f32, lag: f32) {
    let rate = 2.0 / lag;
    let kept = (-rate * seconds).exp();
    let away = *value - goal;
    let pull = *speed + rate * away;
    *value = goal + (away + pull * seconds) * kept;
    *speed = (*speed - rate * pull * seconds) * kept;
}

fn smooth(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}
