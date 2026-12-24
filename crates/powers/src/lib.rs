//! `ts_powers` (engine): energy, recharge and the superpowers.
//!
//! The next power is an entry in `assets/data/powers.ron`, and in `ts_core` one more `PowerId` at its hero. If it does something
//! new, that is one more `ts_arsenal::Spell` with its arm in `spells.rs`, and one `ts_contracts::Effect` that `ts_combat` draws.
//!
//! Powers grow with the level of the hero. The rank counts with which a cast has begun, until everything that it does is over.

mod cast;
mod rank;
mod spells;

use bevy::prelude::*;
use ts_contracts::{AppState, Hero, SimSet};

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct PowersPlugin;

impl Plugin for PowersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<spells::Spells>()
            .init_resource::<rank::Known>()
            .register_required_components::<Hero, cast::Caster>()
            .add_systems(OnEnter(AppState::InGame), rank::remember)
            .add_systems(
                FixedUpdate,
                (
                    (rank::greet, cast::refill, cast::cast).chain().in_set(SimSet::Intent),
                    (cast::release, spells::go_on, spells::echo)
                        .chain()
                        .in_set(SimSet::Attack),
                ),
            );
    }
}
