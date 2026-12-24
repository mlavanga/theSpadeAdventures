//! What the hero does, as the quests of the village want to know it: `ts_quests::Event`.

use bevy::prelude::*;
use ts_contracts::{Act, Body, Deed, Hero, Realm, Way};
use ts_quests::Event;

use crate::tale::TALE;
use crate::{Course, Reward};

/// What he did in the last step.
#[derive(Resource, Debug, Default)]
pub struct Deeds {
    way: Way,
    act: Act,
    /// The vines that he has left since he last stood on the ground of the forest.
    vines: Vec<usize>,
}

impl Deeds {
    /// He is somewhere else all at once.
    pub fn forget(&mut self) {
        (self.way, self.act) = default();
        self.vines.clear();
    }

    /// Whether he has just left a vine on which he was swinging.
    fn swung(&mut self, way: Way) -> bool {
        let before = std::mem::replace(&mut self.way, way);
        let Way::Vine(vine) = before else { return false };
        if way == before {
            return false;
        }
        if !self.vines.contains(&vine) {
            self.vines.push(vine);
        }
        true
    }

    /// The superpower that he has begun to cast in this step: 0 or 1.
    pub fn cast(&mut self, act: &Act) -> Option<u8> {
        let before = std::mem::replace(&mut self.act, *act);
        let is_new = act.deed != before.deed || act.seconds < before.seconds;
        match act.deed {
            Some(Deed::Cast(slot)) if is_new => Some(slot),
            _ => None,
        }
    }
}

/// Reports everything except defeats, which `reward_fights` reports.
pub fn report(
    realm: Option<Res<Realm>>,
    course: Res<Course>,
    heroes: Query<(&Body, &Act, Option<&Way>), With<Hero>>,
    mut deeds: ResMut<Deeds>,
    mut reward: Reward,
) {
    let (Some(realm), Some((body, act, way))) = (realm, heroes.iter().next()) else {
        return;
    };
    let (feet, places) = (body.mover.feet, &realm.places);
    if deeds.swung(way.copied().unwrap_or_default()) {
        reward.happen(Event::Swung);
    }
    if body.mover.ground.is_some() {
        if feet.y - realm.solids.ground(feet.x, feet.z) > TALE.village.high {
            reward.happen(Event::Climbed);
        } else {
            deeds.vines.clear();
        }
    }
    reward.happen(Event::Chained(deeds.vines.len() as u32));
    if let Some(slot) = deeds.cast(act) {
        reward.happen(Event::Cast(slot));
    }
    if let Some(altar) = course.altar {
        reward.happen(Event::Rested(altar));
    }
    for place in places.landmarks.iter().filter(|place| crate::is_at(feet, place)) {
        reward.happen(Event::At(place.name));
    }
    let away = (feet - places.start).with_y(0.0).length_squared();
    if reward.game.0.seeds_found != 0 || away > TALE.village.leaves.powi(2) {
        reward.happen(Event::Left);
    }
}
