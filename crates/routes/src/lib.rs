//! `ts_routes` (pure, no engine dependency): the ways through the trees. Platforms around giant trunks, a vine to swing on
//! between two neighbours, and ladder vines that lead up.
//!
//! Every place of the forest gets a platform. Neighbouring places are joined by a chain of platforms, and the chains form a net
//! without crossings in which every place can be reached from every other one, however many places there are.
//!
//! The next place is one entry more in `assets/data/world.ron`, and its ways follow. They keep away from arenas, streams, altars and seeds
//! and from each other, for which they make a detour where they have to. [`Routes::rules`] says whether all went well, and the example `seeds`
//! asks this for many forests.

mod net;
mod plan;
mod rules;

pub use rules::Rule;

use glam::{Vec2, Vec3, vec2, vec3};
use ts_worldgen::Near;

/// A platform around a trunk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// Where the trunk meets the ground, and its radius.
    pub foot: Vec3,
    pub trunk: f32,
    /// Middle of the upper side of the platform.
    pub center: Vec3,
    pub radius: f32,
    /// The place it belongs to.
    pub place: Option<usize>,
}

/// A vine between two platforms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    pub stops: [usize; 2],
    pub anchor: Vec3,
    pub length: f32,
    /// Horizontal direction from the first platform to the second.
    pub along: Vec2,
    /// Half of the gap between the edges of the platforms.
    pub half: f32,
}

/// A vine along a trunk that is climbed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ladder {
    pub stop: usize,
    pub anchor: Vec3,
    pub length: f32,
    /// Horizontal direction from the trunk to the vine.
    pub out: Vec2,
}

pub struct Routes {
    pub stops: Vec<Stop>,
    pub swings: Vec<Swing>,
    pub ladders: Vec<Ladder>,
    /// What is near each block, up to [`NEAR`].
    near_stops: Near,
    near_swings: Near,
    near_ladders: Near,
}

/// Farther away than this from a block, a way does not matter there.
const NEAR: f32 = 12.0;

/// Distance from a point to a line between two others.
fn beside([a, b]: [Vec2; 2], point: Vec2) -> f32 {
    let share = ((point - a).dot(b - a) / a.distance_squared(b).max(1e-6)).clamp(0.0, 1.0);
    a.lerp(b, share).distance(point)
}

/// Whether two lines cross, seen from above. Lines that only touch do not.
fn cross([a, b]: [Vec2; 2], [c, d]: [Vec2; 2]) -> bool {
    let are_apart = |from: Vec2, to: Vec2, one: Vec2, other: Vec2| {
        (to - from).perp_dot(one - from) * (to - from).perp_dot(other - from) < 0.0
    };
    are_apart(a, b, c, d) && are_apart(c, d, a, b)
}

impl Swing {
    pub fn tip(&self) -> Vec3 {
        self.anchor - Vec3::Y * self.length
    }

    /// Distance from a point to the body of a hero who swings from one platform to the other: from a little above the hands
    /// down to the feet, all along the arc.
    pub fn clearance(&self, point: Vec3) -> f32 {
        let offset = point - self.anchor;
        let level = vec2(offset.x, offset.z);
        let (along, across) = (level.dot(self.along), level.perp_dot(self.along));
        let end = self.half + 0.4;
        let nearest = (-3..=3).map(|step| {
            let at = (along + 0.4 * step as f32).clamp(-end, end);
            let hands = -(self.length * self.length - at * at).max(0.0).sqrt();
            let beside = (offset.y - offset.y.clamp(hands - 1.9, hands + 0.3)).abs();
            let ahead = along - at;
            ahead * ahead + across * across + beside * beside
        });
        nearest.fold(f32::MAX, f32::min).sqrt()
    }
}

impl Swing {
    /// Distance from a point to the vine while somebody swings on it from one platform to the other.
    pub fn rope_clearance(&self, point: Vec3) -> f32 {
        let offset = point - self.anchor;
        let level = vec2(offset.x, offset.z);
        let (along, across) = (level.dot(self.along), level.perp_dot(self.along));
        let down = (-offset.y).clamp(0.0, self.length);
        let end = (self.half + 0.4) * down / self.length;
        let (beside, ahead) = (-offset.y - down, along - along.clamp(-end, end));
        (ahead * ahead + across * across + beside * beside).sqrt()
    }
}

impl Stop {
    /// Distance from a point to whoever stands somewhere on the platform.
    pub fn clearance(&self, point: Vec3) -> f32 {
        let offset = point - self.center;
        let aside = (vec2(offset.x, offset.z).length() - self.radius).max(0.0);
        let beside = offset.y - offset.y.clamp(0.0, 1.9);
        (aside * aside + beside * beside).sqrt()
    }
}

impl Ladder {
    /// From one rung to the next. The first one is as far below the anchor.
    pub const STEP: f32 = 0.42;
    /// Half the length of a rung.
    pub const HALF: f32 = 0.21;

    /// The beam that holds it, from its free end to the trunk of its platform.
    pub fn beam(&self, stop: &Stop) -> [Vec3; 2] {
        let out = vec3(self.out.x, 0.0, self.out.y);
        let away = vec2(self.anchor.x - stop.center.x, self.anchor.z - stop.center.z).length();
        [
            self.anchor + out * 0.12,
            self.anchor - out * (away - 0.5 * stop.trunk) + Vec3::Y * 0.7,
        ]
    }

    /// Distance from a point to the vine.
    pub fn clearance(&self, point: Vec3) -> f32 {
        let height = point.y.clamp(self.anchor.y - self.length, self.anchor.y);
        point.distance(self.anchor.with_y(height))
    }
}

impl Routes {
    /// Distance from a point to the nearest body on a vine, on a platform or on a ladder. Far away from all of them it is just a
    /// large number.
    pub fn clearance(&self, point: Vec3) -> f32 {
        let at = vec2(point.x, point.z);
        let swings = self.near_swings.at(at).map(|swing| self.swings[swing].clearance(point));
        let stops = self.near_stops.at(at).map(|stop| self.stops[stop].clearance(point));
        let ladders = self.near_ladders.at(at);
        let ladders = ladders.map(|ladder| self.ladders[ladder].clearance(point));
        swings.chain(stops).chain(ladders).fold(f32::MAX, f32::min)
    }

    /// Distance from a point to the nearest vine that swings between two platforms.
    pub fn rope_clearance(&self, point: Vec3) -> f32 {
        let swings = self.near_swings.at(vec2(point.x, point.z));
        let swings = swings.map(|swing| self.swings[swing].rope_clearance(point));
        swings.fold(f32::MAX, f32::min)
    }

    /// The same for a trunk, which stands in the way at every height: seen from above.
    pub fn room(&self, at: Vec2) -> f32 {
        let swings = self.near_swings.at(at).map(|swing| {
            let swing = &self.swings[swing];
            let offset = at - vec2(swing.anchor.x, swing.anchor.z);
            let along = offset.dot(swing.along).clamp(-swing.half, swing.half);
            (offset - swing.along * along).length()
        });
        let stops = self.near_stops.at(at).map(|stop| {
            let stop = &self.stops[stop];
            vec2(stop.center.x, stop.center.z).distance(at) - stop.radius
        });
        let ladders = self.near_ladders.at(at).map(|ladder| {
            let anchor = self.ladders[ladder].anchor;
            vec2(anchor.x, anchor.z).distance(at)
        });
        swings.chain(stops).chain(ladders).fold(f32::MAX, f32::min)
    }

    /// Distance to the trail that leads along below the vines.
    pub fn trail(&self, at: Vec2) -> f32 {
        let swings = self.near_swings.at(at).map(|swing| {
            let swing = &self.swings[swing];
            let [a, b] = swing
                .stops
                .map(|stop| vec2(self.stops[stop].foot.x, self.stops[stop].foot.z));
            let way = b - a;
            let share = ((at - a).dot(way) / way.length_squared()).clamp(0.0, 1.0);
            // Around the trunks, not through them.
            let aside = way.normalize_or_zero().perp() * 2.6;
            (a + way * share + aside).distance(at)
        });
        swings.fold(f32::MAX, f32::min)
    }

    /// The platform of a place.
    pub fn stop_of(&self, place: usize) -> usize {
        let is_there = |stop: &Stop| stop.place == Some(place);
        self.stops.iter().position(is_there).unwrap_or(0)
    }

    /// The platforms that can be reached by vine from one of them.
    pub fn reachable(&self, from: usize) -> Vec<bool> {
        let mut is_reached = vec![false; self.stops.len()];
        let mut next = vec![from];
        while let Some(stop) = next.pop() {
            if !std::mem::replace(&mut is_reached[stop], true) {
                let ways = self.swings.iter().filter(|swing| swing.stops.contains(&stop));
                next.extend(ways.flat_map(|swing| swing.stops));
            }
        }
        is_reached
    }
}
