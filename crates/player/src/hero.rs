//! The hero comes into the world, is kept in the saved game, and comes back after a defeat.

use bevy::prelude::*;
use ts_collision::Shape;
use ts_contracts::{
    AppState, Body, Energy, Figure, Game, Hero, Keep, Life, Places, Realm, Recharge, Respawn, SaveNow, Way,
};
use ts_core::Progress;
use ts_rules::{full_energy, full_life};
use ts_traversal::tuning;

use crate::motion::Motion;

pub fn shape() -> Shape {
    Shape {
        gravity: tuning().gravity,
        ..Shape::HERO
    }
}

fn create(commands: &mut Commands, progress: &Progress, places: &Places) {
    let feet = progress.place.map_or(places.start, Vec3::from_array);
    // A new game begins where the forest says, a continued one looks towards the heart of the forest.
    let yaw = match progress.place {
        None => places.start_yaw,
        Some(_) => {
            let mut body = Body::new(shape(), feet, places.start_yaw);
            body.turn_to(places.heart - feet, std::f32::consts::PI);
            body.yaw
        }
    };
    let (life, energy) = (
        full_life(progress.hero, progress.level),
        full_energy(progress.hero, progress.level),
    );
    // Whoever saved a game with the last drop of life gets a chance.
    let share = progress.life.clamp(0.1, 1.0);
    commands.spawn((
        Name::new("hero"),
        Hero {
            id: progress.hero,
            held: progress.weapon,
        },
        Figure {
            hero: progress.hero,
            held: progress.weapon,
        },
        // A little above the ground: a body must never begin inside of it.
        Body::new(shape(), feet + Vec3::Y * 0.03, yaw),
        Life {
            now: life * share,
            full: life,
        },
        Energy {
            now: energy * progress.energy.clamp(0.0, 1.0),
            full: energy,
        },
        Recharge::default(),
        Way::default(),
        Motion::at(feet),
        DespawnOnExit(AppState::InGame),
    ));
}

pub fn enter(mut commands: Commands, game: Option<Res<Game>>, realm: Option<Res<Realm>>) {
    match (game, realm) {
        (Some(game), Some(realm)) => create(&mut commands, &game.0, &realm.places),
        _ => error!("the game began without a game or a forest"),
    }
}

/// Brings [`Game`] up to date. This also counts during a pause.
pub fn keep(
    mut asked: MessageReader<Keep>,
    mut save: MessageWriter<SaveNow>,
    game: Option<ResMut<Game>>,
    mut heroes: Query<(&Life, &Energy, &mut Motion), With<Hero>>,
) {
    if asked.is_empty() {
        return;
    }
    asked.clear();
    let (Some(mut game), Ok((life, energy, mut motion))) = (game, heroes.single_mut()) else {
        return;
    };
    let progress = &mut game.0;
    progress.life = life.share();
    progress.energy = (energy.now / energy.full).clamp(0.0, 1.0);
    progress.place = Some(motion.firm.to_array());
    progress.seconds_played += std::mem::take(&mut motion.seconds);
    save.write(SaveNow);
}

/// The hero stands where it was kept last, with full life and energy.
pub fn respawn(
    mut commands: Commands,
    mut asked: MessageReader<Respawn>,
    game: Option<ResMut<Game>>,
    realm: Option<Res<Realm>>,
    heroes: Query<(Entity, &Motion), With<Hero>>,
) {
    if asked.is_empty() {
        return;
    }
    asked.clear();
    let (Some(mut game), Some(realm)) = (game, realm) else {
        return;
    };
    for (hero, motion) in &heroes {
        game.0.seconds_played += motion.seconds;
        commands.entity(hero).despawn();
    }
    game.0.life = 1.0;
    game.0.energy = 1.0;
    create(&mut commands, &game.0, &realm.places);
}
