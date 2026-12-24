//! `ts_enemies` (engine): the enemies of the forest, their models, movements, shots and ambushes. What they decide is in `ts_ai`.
//!
//! **The next kind of enemy:** a value in `ts_core::EnemyKind`, an entry in `assets/data/enemies.ron` (body, senses, attacks) and one
//! in `encounters.ron` (where it attacks, what it guards), and one file in `kinds/` with its model and its movements, named in the
//! functions of `kinds/mod.rs`. A new way to attack is one more form in `ts_ai`. A boss is a kind like any other.

mod ambush;
mod clay;
mod foes;
mod gleam;
mod kinds;
mod looks;
mod noise;
mod rig;
mod shape;
mod shots;
mod skin;
#[cfg(test)]
mod stand_in;
#[cfg(test)]
mod trials;

use bevy::prelude::*;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct EnemiesPlugin;

impl Plugin for EnemiesPlugin {
    fn build(&self, app: &mut App) {
        rules(app);
        looks::build(app);
    }
}

/// Everything but the pictures: enough for tests without a graphics card.
fn rules(app: &mut App) {
    foes::build(app);
    ambush::build(app);
    shots::build(app);
}

/// Puts one enemy into the running game at once: for examples and for the development tools. It looks along `look` and hunts.
pub fn summon(world: &mut World, kind: ts_core::EnemyKind, feet: Vec3, look: Vec3) -> Entity {
    let (difficulty, level) = world
        .get_resource::<ts_contracts::Game>()
        .map_or((ts_core::Difficulty::Medio, 1), |game| {
            (game.0.difficulty, game.0.level)
        });
    let foe = world.resource_scope(|world, mut arena: Mut<foes::Arena>| {
        let rules = (ts_rules::trial(difficulty), level);
        foes::appear(&mut world.commands(), &mut arena, (kind, 1), rules, feet, look, None)
    });
    world.flush();
    foe
}
