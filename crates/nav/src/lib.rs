//! `ts_nav` (pure, no engine dependency): how somebody gets to a place on foot, around trunks and without stepping off a platform.
//!
//! [`Ways`] answers from the solids themselves; nothing has to be prepared or stored for a new area. A new kind of ground (a
//! bridge, a ramp) becomes walkable as soon as `ts_collision::Solids` has it and [`Ground`](ground::Ground) knows its height.

mod ground;
mod search;
mod walk;

pub use search::{Arrival, Ways};
pub use walk::Walk;

use glam::{Vec3, vec3};

pub(crate) fn flat(way: Vec3) -> Vec3 {
    vec3(way.x, 0.0, way.z)
}
