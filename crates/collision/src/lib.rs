//! `ts_collision` (pure, no engine dependency): the solid world and the bodies that move through it.
//!
//! `solids` holds the terrain, capsules for trunks, branches and roots, and floors in the trees, `sweep` finds the first
//! contact of a moving capsule, `contacts` knows which ways are open where solids touch it, and `mover` is the kinematic
//! controller of heroes and enemies. There is no physics engine (ADR-001).
//!
//! - The next body is a [`Shape`], for example `Shape { radius: 0.7, height: 2.6, ..Shape::HERO }`. It calls [`Mover::walk`] or
//!   [`Mover::fly`] once per step.
//! - The next kind of solid gets a list in `Solids`, found through the same tree, and says in `Nearby::sweep` when it stops a
//!   body and in `Nearby::touching` when it touches one. As long as it is convex, the controller needs no change.
//!
//! Everything here is made of + − × ÷ and square roots, so native and browser builds reach the same states bit for bit. Keep
//! `sin`, `cos`, `powf` and their relatives out of it, or take them from `libm`.

mod contacts;
mod mover;
mod solids;
mod sweep;

pub use contacts::Ground;
pub use mover::{Mover, STEP_SECONDS, Shape};
pub use parry3d::shape::Capsule;
pub use solids::{Floor, Solids};
pub use sweep::{Hit, Nearby, TOUCH, graze, swept};
