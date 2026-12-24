//! The people of the village, as the hero meets them. They have no [`Body`] of their own: for him they are as wide and as tall as he is.

use bevy::prelude::*;
use ts_collision::{Mover, STEP_SECONDS, Shape};
use ts_contracts::{Body, Hero, Person, Talk, pick};
use ts_traversal::tuning;

use crate::motion::Motion;

pub type People<'w, 's> = Query<'w, 's, (Entity, &'static Person, &'static Transform), Without<Hero>>;

/// Who is where, for the pointer.
pub fn places(people: &People) -> impl Iterator<Item = (Entity, Vec3)> {
    people.iter().map(|(person, _, place)| (person, place.translation))
}

/// Somebody whose feet are there, as a body that stands in the way.
pub fn body(feet: Vec3) -> Mover {
    Mover::at(Shape::HERO, feet)
}

/// The person whom a ray shows, and how far away: the same rule as for every other body, whatever stands in between.
pub fn shown(ray: Ray3d, people: impl IntoIterator<Item = (Entity, Vec3)>) -> Option<(Entity, f32)> {
    let met = people
        .into_iter()
        .filter_map(|(person, feet)| pick(ray, [(person, &Body::new(Shape::HERO, feet, 0.0))]));
    met.min_by(|one, other| one.1.total_cmp(&other.1))
}

/// While somebody talks everything else waits, but the hero turns to the one who speaks.
pub fn listen(talk: Res<Talk>, people: People, mut heroes: Query<(&mut Body, &mut Motion), With<Hero>>) {
    let Ok((mut hero, mut motion)) = heroes.single_mut() else {
        return;
    };
    motion.has_listened = true;
    let who = talk.0.as_ref().map(|speech| speech.who);
    if let Some((.., place)) = people.iter().find(|(_, person, _)| Some(person.id) == who) {
        let way = place.translation - hero.mover.feet;
        hero.turn_to(way, tuning().run.turn * STEP_SECONDS);
    }
}
