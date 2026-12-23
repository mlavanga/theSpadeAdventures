//! `ts_core` (pure, no engine dependency): who is who in the game, the player's progress and settings, seeded random numbers.

mod cast;
mod progress;
mod rng;

pub use cast::{EnemyKind, Family, HeroId, PowerId, WeaponId};
pub use progress::{Difficulty, Progress, Quality, SEEDS, Settings};
pub use rng::Rng;
