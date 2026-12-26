//! `ts_ai` (pure, no engine dependency): what enemies perceive, decide and want to do, and when they come.
//!
//! - `species` reads `assets/data/enemies.ron`: body, senses and attacks of every kind.
//! - `brain` decides for one enemy, step by step. It is the same for all kinds: they differ by their entry in the data. Whoever
//!   `stalks` gets behind the hero, whoever `Rises` comes out of the ground, and a boss waits at its post for an alarm and then goes
//!   through its `phases`.
//! - `attack` holds one behaviour per form of attack: swipe, leap, dive, throw, charge, eruption, ray. Whoever has missed with an attack
//!   that `exposes` it stands open for a while, and longer if a charge has ended at a trunk.
//! - `field` knows where one can stand and finds the way around trunks; `way` follows it, on foot and in the air.
//! - `turns` lets only as many attack at once as the difficulty allows.
//! - `director` reads `assets/data/encounters.ron`: when and where an ambush comes, who takes part, where it hides, who guards what.
//! - `shot` moves what was thrown.
//!
//! `tests/balance.rs` lets a scripted player fight whole ambushes and says how many he wins: run it after every change of the data.
//!
//! **The next kind of enemy** is a value in `ts_core::EnemyKind`, an entry in each of the two data files and, if none of the forms
//! suits it, one more `Form` with its function in `attack`. Its model and its movements are one file in `ts_enemies`.

mod attack;
mod brain;
mod director;
mod field;
mod shot;
mod species;
mod turns;
mod way;

pub use attack::{Blow, Throw};
pub use brain::{Brain, LANDS, Mood, Neighbour, Plan, Scene};
pub use director::{Attacker, Director, Encounters, Guard, Hiding, Lords, Moment, beside, encounters, is_at_altar};
pub use field::Field;
pub use shot::{Landing, Shot};
pub use species::{Attack, Comes, Form, Gait, Harm, Phase, Species, species};
pub use turns::Turns;

use glam::Vec3;

/// The horizontal part of a direction.
fn flat(direction: Vec3) -> Vec3 {
    direction.with_y(0.0)
}

/// Horizontal direction in which a body with this yaw looks: anticlockwise from −Z, as in `ts_contracts::Body`.
fn heading(yaw: f32) -> Vec3 {
    Vec3::new(-libm::sinf(yaw), 0.0, -libm::cosf(yaw))
}
