//! `ts_arsenal` (pure, no engine dependency): the weapons and powers as data, and the geometry of their blows and shots.
//!
//! The next weapon: a value in `ts_core::WeaponId`, an entry in `assets/data/weapons.ron`, and its picture in flight or in the swing in
//! `ts_combat` if it should look new. The next power: a value in `ts_core::PowerId` and an entry in `assets/data/powers.ron`. A power that does
//! something new also needs a [`Spell`] and its case in `ts_powers`. The next rank: one more entry in the list of every power, and its text.
//! The tests here and in both engine crates run over all of them.

mod geometry;
mod power;
mod weapon;

use serde::Deserialize;

pub use geometry::{faces, flat, steer};
pub use power::{Echo, Power, Rank, Spell, energy_per_second, power, power_at, rank_at, rank_text, ranks};
pub use weapon::{Blow, Charge, Form, Look, Slash, Splash, Weapon, weapon};

/// What strikes. It decides how a hit looks and sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Matter {
    Blade,
    Blunt,
    Arrow,
    Water,
    Spark,
    Thorn,
}

/// Change of velocity in metres per second: away from where the blow comes from, and up.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Push(pub f32, pub f32);
