//! What the forest itself says about the lords of the zones: to whoever comes near the arena of one of them for the first time, and after his
//! fall. And the feast in the village when all of them have fallen and Mirta knows it.
//!
//! The words, and from where on they are said, are in `assets/data/quests.ron` (`ts_quests::Lords`). The next lord needs nothing here.

#[cfg(test)]
mod tests;

use std::collections::VecDeque;

use bevy::prelude::*;
use ts_contracts::{Banner, Body, BossFight, Game, Hero, Hunted, Places, Realm};
use ts_core::Progress;
use ts_quests::{LORDS, lords};

use crate::tale::TALE;

#[derive(Resource, Debug, Default)]
pub struct Rumours {
    /// So many lines of the warning have been said, for every lord.
    warned: Vec<usize>,
    /// What is said wherever the hero is meanwhile.
    waiting: VecDeque<&'static str>,
    /// Seconds until the next line
    wait: f32,
    /// What was the case in the last step: who has fallen, whether a seed was found, and whether Mirta has said thanks for all of them.
    fallen: u8,
    has_seed: bool,
    is_over: bool,
    /// The village celebrates that they are gone, as long as the hero is there.
    pub is_feast: bool,
}

impl Rumours {
    /// A game starts. Of the lords who have fallen in it before nobody speaks any more. But whoever has a seed already may not know yet that
    /// Mirta has something to ask: it is said again until she has asked.
    pub fn begin(&mut self, game: &Progress) {
        *self = Self {
            warned: vec![0; lords().each.len()],
            fallen: game.bosses_defeated,
            is_over: game.has_finished(LORDS),
            ..default()
        };
    }

    fn later(&mut self, lines: &[&'static str]) {
        if self.waiting.is_empty() {
            self.wait = lords().pause;
        }
        self.waiting.extend(lines);
    }

    /// Sends the hero to Mirta, who wants to speak of the lords.
    pub fn send_to_mirta(&mut self) {
        let asks = lords().mirta_asks;
        if !self.waiting.contains(&asks) {
            self.later(&[asks]);
        }
    }

    /// What has happened since the last step.
    fn notice(&mut self, game: &Progress) {
        let new = game.bosses_defeated & !self.fallen;
        if new != 0 {
            self.fallen = game.bosses_defeated;
            let each = &lords().each;
            for (_, lord) in each.iter().enumerate().filter(|(bit, _)| new & (1 << bit) != 0) {
                self.later(&lord.after);
            }
            if self.fallen.count_ones() as usize == each.len() {
                self.later(&[lords().none_left]);
            }
        }
        if !self.has_seed && game.seeds_found != 0 {
            self.has_seed = true;
            self.send_to_mirta();
        }
        if !self.is_over && game.has_finished(LORDS) {
            (self.is_over, self.is_feast) = (true, true);
        }
    }

    /// The next line that has been waiting, unless it is not true any more.
    fn waited(&mut self, game: &Progress) -> Option<&'static str> {
        let line = self.waiting.pop_front()?;
        (line != lords().mirta_asks || ts_quests::is_wanted_by_mirta(game)).then_some(line)
    }

    /// The next line for whoever comes near an arena for the first time.
    fn warning(&mut self, game: &Progress, places: &Places, feet: Vec3) -> Option<&'static str> {
        let told = lords();
        places.landmarks.iter().find_map(|place| {
            // This is asked in every step, and only a few places are as far away as that.
            let edge = (feet - place.center).with_y(0.0).length() - place.radius;
            if !(told.silent..told.near).contains(&edge) {
                return None;
            }
            let bit = told.each.iter().position(|lord| lord.arena == place.name)?;
            let line = told.each[bit].before.get(self.warned[bit])?;
            let has_been_there = || game.places_found.iter().any(|found| found == place.name);
            if self.fallen & (1 << bit) != 0 || has_been_there() {
                return None;
            }
            self.warned[bit] += 1;
            Some(*line)
        })
    }
}

/// Says one line after the other. In a fight with a lord nobody reads, and with somebody else at his heels nobody listens to warnings.
pub fn whisper(
    time: Res<Time>,
    realm: Option<Res<Realm>>,
    game: Option<Res<Game>>,
    (fight, hunted): (Res<BossFight>, Res<Hunted>),
    heroes: Query<&Body, With<Hero>>,
    mut rumours: ResMut<Rumours>,
    mut banners: MessageWriter<Banner>,
) {
    let (Some(realm), Some(game), Some(hero)) = (realm, game, heroes.iter().next()) else {
        return;
    };
    let (game, places, feet) = (&game.0, &realm.places, hero.mover.feet);
    rumours.notice(game);
    rumours.is_feast &= (feet - places.start).with_y(0.0).length_squared() < TALE.village.leaves.powi(2);
    rumours.wait = (rumours.wait - time.delta_secs()).max(0.0);
    if rumours.wait > 0.0 || fight.0.is_some() {
        return;
    }
    let line = match rumours.waiting.is_empty() {
        true if hunted.0.is_some() => None,
        true => rumours.warning(game, places, feet),
        false => rumours.waited(game),
    };
    if let Some(text) = line {
        rumours.wait = lords().apart;
        banners.write(Banner { text });
    }
}
