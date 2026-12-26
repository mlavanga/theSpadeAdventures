//! The hero comes into the world, is kept in the saved game, and comes back after a defeat.

use bevy::prelude::*;
use ts_collision::Shape;
use ts_contracts::{
    AppState, Body, Energy, Figure, Game, Hero, Keep, Life, Places, Realm, Recharge, Respawn, SaveNow, Way,
};
use ts_core::{MAP, Progress};
use ts_rules::{energy_of, life_of};
use ts_traversal::tuning;

use crate::motion::{Motion, Paths};

pub fn shape() -> Shape {
    Shape {
        gravity: tuning().gravity,
        ..Shape::HERO
    }
}

/// Whether the hero was kept because he rested there.
fn is_at_altar(place: Vec3, places: &Places) -> bool {
    /// A little more than the circle around an altar in which `ts_story` lets him rest.
    const AROUND: f32 = 4.5;
    places.altars.iter().any(|altar| altar.distance(place) < AROUND)
}

fn create(commands: &mut Commands, progress: &Progress, place: Option<Vec3>, places: &Places) {
    let feet = place.unwrap_or(places.start);
    // A new game begins where the forest says, a continued one looks towards the heart of the forest.
    let yaw = match place {
        None => places.start_yaw,
        Some(_) => {
            let mut body = Body::new(shape(), feet, places.start_yaw);
            body.turn_to(places.heart - feet, std::f32::consts::PI);
            body.yaw
        }
    };
    let (life, energy) = (life_of(progress), energy_of(progress));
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

pub fn enter(mut commands: Commands, game: Option<ResMut<Game>>, realm: Option<Res<Realm>>, paths: Option<Res<Paths>>) {
    let (Some(mut game), Some(realm)) = (game, realm) else {
        error!("the game began without a game or a forest");
        return;
    };
    if game.0.map != MAP {
        wake_at_an_altar(&mut game.0, &realm, paths.as_deref());
    }
    let place = game.0.place.map(Vec3::from_array);
    create(&mut commands, &game.0, place, &realm.places);
}

/// The game was kept on another map, and its places mean nothing here: a tree may stand there now. The hero has rested at an altar of
/// this one. Everything that he has done and found stays.
fn wake_at_an_altar(progress: &mut Progress, realm: &Realm, paths: Option<&Paths>) {
    let heart = realm.places.heart;
    // Beside whatever stands in its middle, and never inside of that.
    let free = |altar: Vec3| {
        paths.map_or(altar, |Paths { ways, .. }| {
            ways.beyond(&realm.solids, altar, heart - altar)
        })
    };
    let altar = altar_found_last(&progress.places_found, &realm.places).map(free);
    progress.place = altar.map(|altar| altar.to_array());
    progress.altar = progress.place;
    (progress.life, progress.energy) = (1.0, 1.0);
    progress.map = MAP;
}

/// The altar in the heart of the part of the forest that was found last. Nothing if this forest has none of those parts: then the hero
/// begins in the village, like everybody.
fn altar_found_last(found: &[String], places: &Places) -> Option<Vec3> {
    let known = |name: &String| places.landmarks.iter().find(|mark| mark.name == name);
    let middle = found.iter().rev().find_map(known)?.center;
    let apart = |altar: &Vec3| altar.distance_squared(middle);
    let altars = places.altars.iter().copied();
    altars.min_by(|one, other| apart(one).total_cmp(&apart(other)))
}

/// The time of play in [`Game`] grows every second. The rest of one waits until the next one is full. Where and how the hero is goes there
/// twice as often: whoever closes the window without saving goes on where he was less than a second ago.
pub fn count_time(game: Option<ResMut<Game>>, mut heroes: Query<(&Life, &Energy, &mut Motion), With<Hero>>) {
    /// Seconds between two notes.
    const NOTES: f32 = 0.5;
    let (Some(mut game), Ok((life, energy, mut motion))) = (game, heroes.single_mut()) else {
        return;
    };
    // Nobody goes on where he has fallen.
    if motion.unnoted >= NOTES && life.now > 0.0 {
        motion.unnoted = 0.0;
        note(&mut game.0, life, energy, &motion);
    }
    if motion.seconds >= 1.0 {
        let full = motion.seconds.floor();
        motion.seconds -= full;
        game.0.seconds_played += full;
    }
}

fn note(progress: &mut Progress, life: &Life, energy: &Energy, motion: &Motion) {
    progress.life = life.share();
    progress.energy = (energy.now / energy.full).clamp(0.0, 1.0);
    progress.place = Some(motion.firm.to_array());
}

/// Brings [`Game`] up to date. This also counts during a pause.
pub fn keep(
    mut asked: MessageReader<Keep>,
    mut save: MessageWriter<SaveNow>,
    game: Option<ResMut<Game>>,
    realm: Option<Res<Realm>>,
    mut heroes: Query<(&Life, &Energy, &mut Motion), With<Hero>>,
) {
    if asked.is_empty() {
        return;
    }
    asked.clear();
    let (Some(mut game), Some(realm), Ok((life, energy, mut motion))) = (game, realm, heroes.single_mut()) else {
        return;
    };
    let progress = &mut game.0;
    note(progress, life, energy, &motion);
    if is_at_altar(motion.firm, &realm.places) {
        progress.altar = progress.place;
    }
    progress.seconds_played += std::mem::take(&mut motion.seconds);
    save.write(SaveNow);
}

/// The hero stands at the last altar, with full life and energy, wherever the game was kept since then.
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
    let altar = game.0.altar.map(Vec3::from_array);
    create(&mut commands, &game.0, altar, &realm.places);
}
