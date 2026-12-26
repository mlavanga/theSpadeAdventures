//! `ts_combat` (engine): whom the hero aims at, blows and shots, lost life and defeat, and everything that flies, glows and bursts.
//!
//! The next weapon is an entry in `assets/data/weapons.ron`; a new way to strike is one more `ts_arsenal::Form` with an arm in
//! `attack.rs`. The next effect is one more `ts_contracts::Effect` with an arm in `effects/looks.rs`; if it needs a shape that
//! does not exist yet, that is one entry in `effects/sprite.rs` and one function in `effects/sprites.wesl`.

mod aim;
mod attack;
mod effects;
mod harm;
mod shots;

use bevy::prelude::*;
use ts_contracts::{AppState, Hero, SimSet};

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<aim::Chosen>()
            .init_resource::<shots::Shots>()
            .init_resource::<shots::Ropes>()
            .init_resource::<harm::Luck>()
            .init_resource::<harm::Nerve>()
            .init_resource::<harm::HitStop>()
            .register_required_components::<Hero, attack::Fighter>()
            .add_systems(OnEnter(AppState::InGame), harm::begin_game)
            // Or else they would hang in the air behind the menu.
            .add_systems(
                OnExit(AppState::InGame),
                |mut shots: ResMut<shots::Shots>, mut ropes: ResMut<shots::Ropes>| {
                    shots.0.clear();
                    ropes.0.clear();
                },
            )
            .add_systems(FixedFirst, shots::rest)
            .add_systems(
                FixedUpdate,
                (
                    aim::aim.in_set(SimSet::Intent),
                    (attack::attack, attack::approach, shots::fly, shots::reel)
                        .chain()
                        .in_set(SimSet::Attack),
                    (harm::pass_time, harm::hurt).chain().in_set(SimSet::Damage),
                ),
            )
            .add_systems(Update, harm::hold_breath);
        effects::build(app);
    }
}
