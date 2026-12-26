//! `ts_enemies` (engine): the enemies of the forest, their models, movements, shots and ambushes. What they decide is in `ts_ai`.
//!
//! **The next kind of enemy:** a value in `ts_core::EnemyKind`, an entry in `assets/data/enemies.ron` (body, senses, attacks) and one in
//! `encounters.ron` (where it attacks, what it guards). Until it has a body nobody sends it. A new way to attack is one more form in `ts_ai`.
//! A boss is a kind like any other.
//!
//! **Its body** is made by code, but the game only reads the file that comes out of it:
//!
//! 1. `src/kinds/<name>.rs` makes the [`rig::Model`], with `shape` for hard parts and `clay` for flesh, and has its [`rig::Motion`] below that.
//!    The model takes its angles and powers from [`maths`], and no hard edge of its paint runs exactly through a point: other computers round the
//!    last digit differently, and the file has to fit the code there too. It names this crate `ts_enemies` and not `crate`. So an example can take
//!    the file in before the crate knows it:
//!
//!    ```text
//!    #[path = "../src/kinds/jaguar.rs"]
//!    mod jaguar;
//!    // `Stage`, `Course` and a hero as in `examples/enemies.rs`, and then:
//!    let kind = EnemyKind::GiaguaroDOmbra;
//!    ts_enemies::try_on(stage.world(), kind, &jaguar::model(), || Box::new(jaguar::Jaguar::default()))?;
//!    ts_enemies::summon(stage.world(), kind, feet, look);
//!    ```
//! 2. It gets its arms in `kinds/mod.rs`, and `cargo run -p ts_enemies --example bake -- <key>` writes `assets/enemies/<key>.body`. Bake
//!    again after every change of the model: a test compares the two.
//! 3. The last step is the entry in [`kinds::BODIES`]. From then on it is loaded and sent to the player.
//!
//! Every kind wears the painted surface of its family, `kinds::grain`, and gets its colours from its points. Whoever cannot read his file stays
//! away, and the game goes on without him.

// The files in `kinds/` also compile inside an example.
extern crate self as ts_enemies;

mod ambush;
pub mod body;
mod boss;
pub mod clay;
mod foes;
mod gleam;
mod guise;
pub mod kinds;
mod looks;
pub mod maths;
pub mod noise;
pub mod rig;
pub mod shape;
mod shots;
pub mod skin;
#[cfg(test)]
mod stand_in;
#[cfg(test)]
mod trials;

use bevy::prelude::*;

pub use looks::try_on;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct EnemiesPlugin;

impl Plugin for EnemiesPlugin {
    fn build(&self, app: &mut App) {
        rules(app);
        looks::build(app);
        guise::build(app);
    }
}

/// Everything but the pictures: enough for tests without a graphics card.
fn rules(app: &mut App) {
    app.init_resource::<kinds::Ready>();
    foes::build(app);
    boss::build(app);
    ambush::build(app);
    shots::build(app);
}

/// Puts one enemy into the running game at once: for examples and for the development tools. It looks along `look` and hunts. A lord reigns there
/// from now on, and his fight begins.
pub fn summon(world: &mut World, kind: ts_core::EnemyKind, feet: Vec3, look: Vec3) -> Entity {
    let (difficulty, level) = world
        .get_resource::<ts_contracts::Game>()
        .map_or((ts_core::Difficulty::Medio, 1), |game| {
            (game.0.difficulty, game.0.level)
        });
    let role = if kind.is_boss() {
        foes::Role::Reigns(feet)
    } else {
        foes::Role::Hunts
    };
    let foe = world.resource_scope(|world, mut arena: Mut<foes::Arena>| {
        let rules = (ts_rules::trial(difficulty), level);
        foes::appear(&mut world.commands(), &mut arena, (kind, 1), rules, feet, look, role)
    });
    world.flush();
    if kind.is_boss() {
        boss::enthrone(world, foe, feet + look);
    }
    foe
}

/// The attack that an enemy announces or carries out now, by its place in `assets/data/enemies.ron`. For examples.
pub fn attack_of(world: &World, foe: Entity) -> Option<u8> {
    match world.get::<foes::Foe>(foe)?.brain.mood() {
        ts_ai::Mood::Windup(index) | ts_ai::Mood::Strike(index) => Some(index),
        _ => None,
    }
}
