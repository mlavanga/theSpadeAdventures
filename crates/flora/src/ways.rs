//! The ways of the heroes, as a tree sees them: which of them are so near that it has to grow around them. Most trees are near none.
//! Arenas count as well, because nothing hangs low over them.

use glam::{Vec2, Vec3, vec2};
use ts_routes::{Ladder, Routes, Stop, Swing};
use ts_worldgen::{Land, Near, Place};

/// Up to this height above an arena no wood grows into it, and no vine hangs: its lord needs the room, and so does the camera that looks at him.
pub(crate) const OVER_ARENA: f32 = 8.0;

/// Finds the ways around a place, however many there are in the forest.
pub(crate) struct Paths<'a> {
    pub routes: &'a Routes,
    swings: Near,
    stops: Near,
    ladders: Near,
    /// Middles of the arenas, on the ground. There are few of them.
    arenas: Vec<Vec3>,
}

/// The ways that a tree can reach with its branches and leaves, and the arenas.
#[derive(Clone, Debug, Default)]
pub(crate) struct Around {
    swings: Vec<Swing>,
    stops: Vec<Stop>,
    ladders: Vec<Ladder>,
    arenas: Vec<Vec3>,
}

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

/// Whoever swings does so a little beyond the edges of the platforms.
fn half(swing: &Swing) -> f32 {
    swing.half + 0.4
}

/// Distances from a place to all bodies and vines on a way, seen from above. In truth nothing is nearer than that.
fn beside_swing(swing: &Swing, at: Vec2) -> f32 {
    let offset = at - flat(swing.anchor);
    let ahead = (offset.dot(swing.along).abs() - half(swing)).max(0.0);
    vec2(ahead, offset.perp_dot(swing.along)).length()
}

fn beside_stop(stop: &Stop, at: Vec2) -> f32 {
    flat(stop.center).distance(at) - stop.radius
}

fn beside_ladder(ladder: &Ladder, at: Vec2) -> f32 {
    flat(ladder.anchor).distance(at)
}

impl<'a> Paths<'a> {
    /// Up to this distance the lists know every way.
    const FAR: f32 = 24.0;

    pub fn new(routes: &'a Routes, land: &Land) -> Self {
        let grid = land.grid;
        let swings = routes.swings.iter();
        let stops = routes.stops.iter();
        let ladders = routes.ladders.iter();
        Self {
            routes,
            swings: Near::new(grid, swings.map(|swing| (flat(swing.anchor), half(swing) + Self::FAR))),
            stops: Near::new(grid, stops.map(|stop| (flat(stop.center), stop.radius + Self::FAR))),
            ladders: Near::new(grid, ladders.map(|ladder| (flat(ladder.anchor), Self::FAR))),
            arenas: land.arenas().map(|arena| land.on(arena)).collect(),
        }
    }

    /// Everything that comes within `reach` of a place.
    pub fn around(&self, at: Vec2, reach: f32) -> Around {
        /// Rounding hides nothing that lies on the border.
        const HAIR: f32 = 0.01;
        fn nearest<T: Copy>(all: &[T], near: Option<&Near>, at: Vec2, is_near: impl Fn(&T) -> bool) -> Vec<T> {
            match near {
                Some(near) => near.at(at).map(|index| all[index]).filter(is_near).collect(),
                None => all.iter().copied().filter(is_near).collect(),
            }
        }
        // Only the great tree reaches farther than the lists.
        let is_listed = reach <= Self::FAR;
        let [swings, stops, ladders] = [&self.swings, &self.stops, &self.ladders].map(|near| is_listed.then_some(near));
        let (routes, reach) = (self.routes, reach + HAIR);
        Around {
            swings: nearest(&routes.swings, swings, at, |swing| beside_swing(swing, at) < reach),
            stops: nearest(&routes.stops, stops, at, |stop| beside_stop(stop, at) < reach),
            ladders: nearest(&routes.ladders, ladders, at, |ladder| beside_ladder(ladder, at) < reach),
            arenas: nearest(&self.arenas, None, at, |arena| {
                flat(*arena).distance(at) < Place::ARENA + reach
            }),
        }
    }
}

impl Around {
    /// Whether wood of this radius does not hang low over an arena. Whoever asks for some points of a branch has the way between two of them
    /// covered by a hand's breadth.
    pub fn is_beside_arenas(&self, point: Vec3, radius: f32) -> bool {
        const HAND: f32 = 0.2;
        let wide = radius + HAND;
        self.arenas.iter().all(|arena| {
            point.y - wide > arena.y + OVER_ARENA || flat(*arena).distance(flat(point)) > Place::ARENA + wide
        })
    }

    /// Whether there is no way at all, so that nothing has to be looked at.
    pub fn is_empty(&self) -> bool {
        self.swings.is_empty() && self.stops.is_empty() && self.ladders.is_empty()
    }

    /// Whether a point is farther than `body` from everybody on a way, and farther than `vine` from every vine that swings.
    pub fn is_clear(&self, point: Vec3, body: f32, vine: f32) -> bool {
        // What is far away seen from above needs no closer look. A hair more, because both are not rounded alike.
        let (at, most) = (flat(point), body.max(vine) + 0.01);
        let is_far = |swing: &Swing| beside_swing(swing, at) > most;
        self.swings
            .iter()
            .all(|swing| is_far(swing) || (swing.clearance(point) > body && swing.rope_clearance(point) > vine))
            && self
                .stops
                .iter()
                .all(|stop| beside_stop(stop, at) > most || stop.clearance(point) > body)
            && self
                .ladders
                .iter()
                .all(|ladder| beside_ladder(ladder, at) > most || ladder.clearance(point) > body)
    }
}
