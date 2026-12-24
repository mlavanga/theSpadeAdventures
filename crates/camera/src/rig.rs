//! Behind the hero (plan 5.8). A point that follows him smoothly, and an arm from there to the camera that gives way to everything
//! solid. No engine in here but its mathematics.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use serde::Deserialize;
use ts_collision::{Nearby, Solids};
use ts_contracts::{FrameInput, Way};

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
    pub patience: f32,
    pub radius: f32,
}

#[derive(Deserialize, Clone, Copy, Debug)]
pub struct Swing {
    pub wider: f32,
    pub lag: f32,
    pub lag_up: f32,
    pub turn: f32,
    pub blend: f32,
}

/// What the camera sees of the hero in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub soles: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    pub is_on_ground: bool,
    pub way: Way,
    /// Defeated or done: the camera circles slowly.
    pub is_over: bool,
}

/// Speed at which the camera turns as fast as it may.
const FULL_SPEED: f32 = 6.0;
/// A hero who has gone this far from one frame to the next was put there.
const JUMP: f32 = 5.0;
/// With less room than this behind the hero, in metres over the ground, the camera looks down from above.
const TIGHT: f32 = 1.7;
/// How steep it looks down then, and from how much higher.
const STEEP: f32 = 1.1;
const LIFT: f32 = 1.6;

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
    /// Seconds for which a trunk has been between it and the hero
    hidden: f32,
    /// Seconds until it follows by itself again
    rest: f32,
    /// By itself, in radians per second
    turning: f32,
    /// Side on which it passes what is in the way: -1, 1 or 0
    side: f32,
    /// From 0 on the ground to 1 on a vine
    swing: f32,
    /// How much it looks down from above for want of room, from 0 to 1
    steep: f32,
    nearby: Nearby,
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
            hidden: 0.0,
            rest: 0.0,
            turning: 0.0,
            side: 0.0,
            swing: 0.0,
            steep: (1.0 - free * pitch.cos() / TIGHT).clamp(0.0, 1.0),
            nearby,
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
        follow: &Follow,
        swing: &Swing,
    ) -> Transform {
        self.soles = hero.soles;
        let is_swinging = matches!(hero.way, Way::Vine(_));
        // In the air it stays as it is: calm after a vine, and close in a small leap.
        if is_swinging || hero.is_on_ground || matches!(hero.way, Way::Climb(..)) {
            let goal = f32::from(u8::from(is_swinging));
            self.swing += (goal - self.swing) * ease(seconds, swing.blend);
        }
        self.obey(input, follow);
        self.turn(hero, seconds, follow, swing);
        let head = hero.soles + Vec3::Y * follow.height;
        self.approach(solids, head, seconds, follow, swing);

        let wanted = self.wanted * 1.0_f32.lerp(swing.wider, self.swing);
        self.distance += (wanted - self.distance) * ease(seconds, 0.2);
        // With no room behind the hero it looks over his head from above.
        let steep = smooth(self.steep);
        let pitch = self.pitch.lerp(STEEP.max(self.pitch), steep);
        let lift = Vec3::Y * LIFT * steep;
        let from = self.focus + lift.normalize_or_zero() * self.probe(solids, self.focus, lift, follow.radius);
        let arm = arm(self.yaw, pitch);
        // Under a platform the arm ends below it, unless the hero is on the way through.
        let ceiling = if hero.is_on_ground {
            ceiling(solids, from, arm)
        } else {
            f32::MAX
        };
        let length = self.distance;
        let hit = solids.cast(&mut self.nearby, from, arm * length, follow.radius);
        let mut free = (length * hit.map_or(1.0, |hit| hit.time)).min(ceiling);
        self.give_way(solids, hero, free, pitch, follow);
        let is_hidden = free < self.reach - 0.05 && hit.is_some_and(|hit| hit.capsule.is_some());
        self.hidden = if is_hidden { self.hidden + seconds } else { 0.0 };
        // A trunk that only passes by does not move the camera, as long as it has room where it is: in a moment it sees the hero
        // again. Otherwise it would jump to and fro at every trunk.
        if is_hidden
            && self.hidden < follow.patience
            && self.reach < ceiling
            && has_room(solids, from + arm * self.reach, follow.radius)
        {
            free = self.reach;
        }
        self.reach += (free - self.reach) * ease(seconds, follow.back);
        // Whatever comes, never into something solid
        self.reach = self.reach.min(free);
        let room = (1.0 - free * pitch.cos() / TIGHT).clamp(0.0, 1.0);
        self.steep += (room - self.steep) * ease(seconds, 0.25);

        let mut eye = from + arm * self.reach;
        // Beyond the border of the forest nothing solid is left to stop it.
        eye.y = eye.y.max(solids.ground(eye.x, eye.z) + follow.radius);
        let ahead = Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos()) * steep;
        let looks_at = self.focus + Vec3::Y * follow.above * self.reach * (1.0 - steep) + ahead;
        Transform::from_translation(eye).looking_at(looks_at, Vec3::Y)
    }

    /// What the player does with the camera.
    fn obey(&mut self, input: &FrameInput, follow: &Follow) {
        self.wanted = (self.wanted * input.zoom).clamp(follow.nearest, follow.farthest);
        if input.orbit != Vec2::ZERO {
            self.yaw = wrap(self.yaw - input.orbit.x);
            // Looking up means going down.
            let pitch = self.pitch - input.orbit.y;
            self.pitch = pitch.clamp(follow.lowest.to_radians(), follow.highest.to_radians());
            (self.rest, self.turning) = (follow.rest, 0.0);
        }
    }

    /// Turns behind a hero who is on his way. Most when he runs across the picture, not at all when he runs towards the camera:
    /// then he wants to see what is there.
    fn turn(&mut self, hero: &Seen, seconds: f32, follow: &Follow, swing: &Swing) {
        self.rest = (self.rest - seconds).max(0.0);
        let way = hero.velocity.with_y(0.0);
        let speed = (way.length() / FULL_SPEED).min(1.2);
        let mut rate = 0.0;
        if hero.is_over {
            rate = 0.12;
        } else if self.rest <= 0.0 {
            // Turning after him would keep the trunk that hides him between the two for longer.
            if speed > 0.08 && self.hidden == 0.0 {
                let aside = wrap((-way.x).atan2(-way.z) - self.yaw);
                rate = follow.turn * aside.sin() * speed;
                if self.swing > 0.5 {
                    // Swinging back must not turn it round.
                    rate *= if aside.cos() > 0.0 { swing.turn } else { 0.0 };
                }
                let level = follow.pitch.to_radians();
                self.pitch += (level - self.pitch) * ease(seconds, follow.level) * speed.min(1.0);
            }
            rate += self.side * follow.around;
        }
        self.turning += (rate - self.turning) * ease(seconds, 0.14);
        if self.rest <= 0.0 {
            self.yaw = wrap(self.yaw + self.turning * seconds);
        }
    }

    /// Brings the focus closer to the head of the hero.
    fn approach(&mut self, solids: &Solids, head: Vec3, seconds: f32, follow: &Follow, swing: &Swing) {
        let lag = follow.lag.lerp(swing.lag, self.swing);
        let lag_up = follow.lag_up.lerp(swing.lag_up, self.swing);
        let share = Vec3::new(ease(seconds, lag), ease(seconds, lag_up), ease(seconds, lag));
        self.focus += (head - self.focus) * share;
        // Around a trunk the way that lies behind may lead through it.
        let behind = (self.focus - head).clamp_length_max(follow.most);
        let way = solids.probe(&mut self.nearby, head, behind, follow.radius);
        self.focus = head + behind.normalize_or_zero() * way;
    }

    /// Chooses a side on which to pass what is in the way of the arm, and stays with it.
    fn give_way(&mut self, solids: &Solids, hero: &Seen, free: f32, pitch: f32, follow: &Follow) {
        let is_running = hero.velocity.with_y(0.0).length() > 1.0;
        // A hero who stands still is only left alone as long as he can be seen well.
        let least = if is_running || self.side != 0.0 {
            self.distance * 0.75
        } else {
            TIGHT * 1.3
        };
        if free > least {
            self.side = 0.0;
        } else if self.side == 0.0 {
            // How long it takes until nothing is in the way, turning to this side. The hero's own way helps on one side and
            // hinders on the other.
            let aside = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
            let passing = hero.velocity.dot(aside) / (free + 1.0);
            let mut seconds = |side: f32| {
                let rate = follow.around + side * passing;
                let is_free = |angle: &&f32| {
                    let arm = arm_beside(self.yaw, pitch, side * **angle) * self.distance;
                    solids.probe(&mut self.nearby, self.focus, arm, follow.radius) > least.max(free + 0.5)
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

    fn probe(&mut self, solids: &Solids, from: Vec3, way: Vec3, radius: f32) -> f32 {
        solids.probe(&mut self.nearby, from, way, radius)
    }
}

/// Whether the camera touches no trunk there. This looks at all of them, but only while one of them hides the hero.
fn has_room(solids: &Solids, eye: Vec3, radius: f32) -> bool {
    let eye = eye.with_y(eye.y.max(solids.ground(eye.x, eye.z) + radius));
    solids.capsules().iter().all(|trunk| {
        let (foot, line) = (trunk.segment.a, trunk.segment.b - trunk.segment.a);
        let share = (eye - foot).dot(line) / line.length_squared().max(1e-6);
        eye.distance(foot + line * share.clamp(0.0, 1.0)) > trunk.radius + radius
    })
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

fn smooth(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}
