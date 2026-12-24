//! The hero comes into the world, is kept in the saved game, and comes back after a defeat.

use bevy::prelude::*;
use ts_collision::Shape;
use ts_contracts::{
    AppState, Body, Energy, Figure, Game, Hero, Keep, Life, Places, Realm, Recharge, Respawn, SaveNow, Way,
};
use ts_core::Progress;
use ts_rules::{full_energy, full_life};
use ts_traversal::{flat, tuning};

use crate::motion::Motion;

pub fn shape() -> Shape {
    Shape {
        gravity: tuning().gravity,
        ..Shape::HERO
    }
}

/// Where the hero gets up after a defeat. The kept game has one place only, the one where he goes on after loading.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub enum Altar {
    /// The game was kept at an altar last, or never: the place in the game is the right one.
    #[default]
    Kept,
    /// It was kept somewhere on the way since then. This is the altar before, or nothing for the start of the forest.
    Before(Option<Vec3>),
}

impl Altar {
    /// The game is kept with the hero at `place`. `last` is where the game was kept before.
    fn keep(&mut self, place: Vec3, last: Option<Vec3>, places: &Places) {
        if is_at_altar(place, places) {
            *self = Self::Kept;
        } else if *self == Self::Kept {
            *self = Self::Before(last);
        }
    }

    /// For a game that is continued: whether it was kept at an altar, and if not, the nearest altar that the hero knows.
    fn of(progress: &Progress, places: &Places) -> Self {
        let Some(place) = progress.place.map(Vec3::from_array) else {
            return Self::Kept;
        };
        if is_at_altar(place, places) {
            return Self::Kept;
        }
        let is_known = |altar: &&Vec3| {
            let mut around = places.landmarks.iter();
            let place = around.find(|landmark| flat(landmark.center - **altar).length() < landmark.radius);
            place.is_none_or(|landmark| progress.places_found.iter().any(|name| name == landmark.name))
        };
        let far = |altar: &Vec3| altar.distance_squared(place);
        let known = places.altars.iter().filter(is_known);
        let nearest = known.min_by(|one, other| far(one).total_cmp(&far(other))).copied();
        Self::Before(nearest.filter(|altar| far(altar) < far(&places.start)))
    }

    fn place(self, progress: &Progress) -> Option<Vec3> {
        match self {
            Self::Kept => progress.place.map(Vec3::from_array),
            Self::Before(altar) => altar,
        }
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

pub fn enter(mut commands: Commands, mut altar: ResMut<Altar>, game: Option<Res<Game>>, realm: Option<Res<Realm>>) {
    match (game, realm) {
        (Some(game), Some(realm)) => {
            *altar = Altar::of(&game.0, &realm.places);
            let place = game.0.place.map(Vec3::from_array);
            create(&mut commands, &game.0, place, &realm.places);
        }
        _ => error!("the game began without a game or a forest"),
    }
}

/// The time of play in [`Game`] grows every second. The rest of a second waits until the next one is full.
pub fn count_time(game: Option<ResMut<Game>>, mut heroes: Query<&mut Motion, With<Hero>>) {
    let (Some(mut game), Ok(mut motion)) = (game, heroes.single_mut()) else {
        return;
    };
    if motion.seconds >= 1.0 {
        let full = motion.seconds.floor();
        motion.seconds -= full;
        game.0.seconds_played += full;
    }
}

/// Brings [`Game`] up to date. This also counts during a pause.
pub fn keep(
    mut asked: MessageReader<Keep>,
    mut save: MessageWriter<SaveNow>,
    mut altar: ResMut<Altar>,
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
    altar.keep(motion.firm, game.0.place.map(Vec3::from_array), &realm.places);
    let progress = &mut game.0;
    progress.life = life.share();
    progress.energy = (energy.now / energy.full).clamp(0.0, 1.0);
    progress.place = Some(motion.firm.to_array());
    progress.seconds_played += std::mem::take(&mut motion.seconds);
    save.write(SaveNow);
}

/// The hero stands at the last altar, with full life and energy, wherever the game was kept since then.
pub fn respawn(
    mut commands: Commands,
    mut asked: MessageReader<Respawn>,
    altar: Res<Altar>,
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
    create(&mut commands, &game.0, altar.place(&game.0), &realm.places);
}
