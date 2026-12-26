//! `ts_nav` (pure, no engine dependency): how somebody gets to a place on foot, around trunks and without stepping off a platform.
//!
//! [`Ways`] answers from the solids themselves; nothing has to be prepared or stored for a new area. A new kind of ground (a
//! bridge, a ramp) becomes walkable as soon as `ts_collision::Solids` has it and [`Ground`](ground::Ground) knows its height.
//!
//! It looks 40 m far. To a goal that is farther away, or up in the trees, leads the far map ([`Atlas`]): it answers with a few legs, each of
//! which [`Ways`] finds.

mod far;
mod ground;
mod search;
mod walk;

pub use far::{Answer, Atlas, Circle, Leg, Link, Rates};
pub use ground::RIM;
pub use search::{Arrival, Ways};
pub use walk::Walk;

use glam::{Vec3, vec3};

pub(crate) fn flat(way: Vec3) -> Vec3 {
    vec3(way.x, 0.0, way.z)
}
