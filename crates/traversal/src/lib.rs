//! `ts_traversal` (pure, no engine dependency): how a hero gets from tree to tree. Ropes that swing, leaps that end where they
//! should, which vine is in reach, and help for whoever lets go. The numbers are in `assets/data/hero.ron`.
//!
//! The next way to get around (a slide down a branch, a rope that carries upwards) gets a module with its rules and tests here,
//! a section in `hero.ron`, and a variant of `Mode` in `ts_player`.

mod crowd;
mod flight;
mod moment;
mod reach;
mod release;
mod rope;
mod settle;
mod tuning;

pub use crowd::around;
pub use flight::{Flight, bend, is_free, leap, place_after, velocity_to};
pub use moment::Moment;
pub use reach::{distance_to_grip, from_the_air, from_the_ground};
pub use release::{Mark, Release, ledge, release};
pub use rope::{Rope, push_off, push_towards};
pub use settle::{Settling, Soles};
pub use tuning::{Glide, Help, Tuning, tuning};

use glam::{Vec3, vec3};

/// The part of a way or a direction that lies in the plane of the ground.
pub fn flat(way: Vec3) -> Vec3 {
    vec3(way.x, 0.0, way.z)
}
