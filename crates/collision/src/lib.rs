//! `ts_collision` (pure, no engine dependency): the solid world and the bodies that move through it.
//!
//! `solids` holds the terrain, capsules for trunks, branches and roots, and floors in the trees, `sweep` finds the first contact of a moving
//! capsule, and `mover` is the kinematic controller of heroes and enemies. There is no physics engine (ADR-005).
//!
//! Everything here is made of + − × ÷ and square roots, so native and browser builds reach the same states bit for bit. Keep
//! `sin`, `cos`, `powf` and their relatives out of it, or take them from `libm`.

mod mover;
mod solids;
mod sweep;

pub use mover::{Ground, Mover, STEP_SECONDS, Shape};
pub use parry3d::shape::Capsule;
pub use solids::{Floor, Solids};
pub use sweep::{Hit, Nearby, TOUCH, graze, swept};
