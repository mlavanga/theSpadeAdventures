//! Spike S9: what collision costs with parry3d and no physics engine (evidence for ADR-005).
//!
//! `world` holds the static solids of one 64 m tile, `sweep` finds the first contact of a moving capsule, `contacts` knows
//! which ways are open where solids touch it, `mover` is the kinematic controller, `scene` steers the movers through the cases
//! of the brief, `library` asks parry3d's ready-made casts the same questions, and `bench` times all of it.

pub mod bench;
pub mod contacts;
pub mod library;
pub mod mover;
pub mod rng;
pub mod scene;
pub mod sweep;
pub mod world;
