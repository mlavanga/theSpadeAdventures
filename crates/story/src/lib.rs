//! `ts_story` (engine): the people of the village and their quests, ancient seeds, experience and levels, altars, Linfa, the lines of the
//! story and the ending.
//!
//! - The next line of the story: a text in `assets/i18n/it/story.ftl` and its place in `assets/data/story.ron`.
//! - The next seed or altar: a place in `ts_contracts::Places`, for a seed also `ts_core::SEEDS` and its line. They glow, save and
//!   count by themselves.
//! - The next deed that is worth experience: a value in `ts_rules` and a call of [`Reward::learn`].
//! - The next quest, person or thing to say: only data, see `crates/quests`. A new kind of [`Event`] is reported in `deeds.rs`.
//! - The next lord of a zone: only data as well, `lords.rs` says it.

mod deeds;
mod glow;
mod linfa;
mod lords;
mod tale;
mod village;

#[cfg(test)]
mod tests;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use ts_contracts::{
    AppState, Banner, Body, Burst, Conditions, Defeat, Effect, Finale, Game, Hero, Intent, Keep, Landmark, MainAction,
    Phase, PlaySound, Realm, Respawn, SeedFound, SimSet, Sound,
};
use ts_core::{Progress, SEEDS};
use ts_quests::{Event, News};
use ts_rules::{boon, learn, seed_worth, worth};

use deeds::Deeds;
use lords::Rumours;
use tale::{Line, TALE};

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct StoryPlugin;

/// How far the story of the running game is.
#[derive(Resource, Debug, Default)]
struct Course {
    /// What is told by and by: the beginning, or the thanks at the end. How many of the lines have been said, and the seconds since then.
    lines: &'static [(f32, Line)],
    said: usize,
    seconds: f32,
    /// The altar where the hero rests. It helps again when the hero has left it.
    altar: Option<usize>,
    /// The hero has appeared somewhere: an altar that is there already has done its work.
    is_new_here: bool,
    /// He has left the village behind him.
    is_away: bool,
    /// The player has been told that the flasks are empty, and has not drunk since then.
    is_told: bool,
    /// Seconds since the seeds were planted
    ending: Option<f32>,
}

impl Plugin for StoryPlugin {
    fn build(&self, app: &mut App) {
        glow::build(app);
        village::build(app);
        app.init_resource::<Course>()
            .init_resource::<Deeds>()
            .init_resource::<Rumours>()
            .add_systems(OnEnter(AppState::InGame), (begin, village::gather).chain())
            .add_systems(
                OnTransition {
                    exited: Phase::Won,
                    entered: Phase::Running,
                },
                stay,
            )
            .add_systems(
                FixedUpdate,
                (
                    begin_again,
                    tell,
                    discover,
                    take_seed,
                    reward_fights,
                    rest_at_altars,
                    linfa::drink,
                    deeds::report,
                    lords::whisper,
                    village::greet,
                    village::ring,
                    rekindle,
                )
                    .chain()
                    .in_set(SimSet::Outcome),
            );
    }
}

fn begin(
    mut game: Option<ResMut<Game>>,
    mut course: ResMut<Course>,
    mut deeds: ResMut<Deeds>,
    mut rumours: ResMut<Rumours>,
) {
    if let Some(game) = &mut game {
        ts_quests::begin(&mut game.0);
        rumours.begin(&game.0);
    }
    deeds.forget();
    let lines: &[_] = match game.as_ref().map(|game| &game.0) {
        Some(game) if game.is_won => &TALE.ending.thanks,
        Some(game) if game.place.is_none() && game.seconds_played < 1.0 => &TALE.opening,
        // A game that goes on has heard the beginning.
        _ => &[],
    };
    *course = Course {
        lines,
        is_new_here: true,
        ..default()
    };
}

/// The player stays in the forest after the end.
fn stay(mut course: ResMut<Course>, mut rumours: ResMut<Rumours>) {
    course.lines = &TALE.ending.thanks;
    (course.said, course.seconds) = (0, 0.0);
    // There is something left to do.
    rumours.send_to_mirta();
}

/// After a defeat the hero stands at its altar.
fn begin_again(mut respawns: MessageReader<Respawn>, mut course: ResMut<Course>, mut deeds: ResMut<Deeds>) {
    if respawns.read().next().is_some() {
        course.is_new_here = true;
        course.altar = None;
        deeds.forget();
    }
}

fn tell(time: Res<Time>, mut course: ResMut<Course>, mut banners: MessageWriter<Banner>) {
    if let Some((seconds, line)) = course.lines.get(course.said) {
        course.seconds += time.delta_secs();
        if course.seconds >= *seconds {
            course.said += 1;
            banners.write(Banner { text: line.name() });
        }
    }
}

fn is_at(feet: Vec3, place: &Landmark) -> bool {
    (feet - place.center).with_y(0.0).length_squared() < place.radius.powi(2)
}

/// Remembers every place where the hero has been. `ts_hud` names the new ones.
fn discover(realm: Option<Res<Realm>>, heroes: Query<&Body, With<Hero>>, game: Option<ResMut<Game>>) {
    let (Some(realm), Some(hero), Some(mut game)) = (realm, heroes.iter().next(), game) else {
        return;
    };
    let feet = hero.mover.feet;
    let is_new = |name: &str| !game.0.places_found.iter().any(|found| found == name);
    let mut places = realm.places.landmarks.iter();
    if let Some(place) = places.find(|place| is_at(feet, place) && is_new(place.name)) {
        game.0.places_found.push(place.name.into());
    }
}

/// Everything that a deed brings.
#[derive(SystemParam)]
struct Reward<'w, 's> {
    game: ResMut<'w, Game>,
    heroes: Query<'w, 's, (&'static Body, &'static mut Conditions), With<Hero>>,
    banners: MessageWriter<'w, Banner>,
    bursts: MessageWriter<'w, Burst>,
    sounds: MessageWriter<'w, PlaySound>,
    keep: MessageWriter<'w, Keep>,
}

impl Reward<'_, '_> {
    /// Adds experience and celebrates a new level.
    fn learn(&mut self, experience: u32) {
        if learn(&mut self.game.0, experience) > 0 {
            self.banners.write(Banner {
                text: TALE.level_up.name(),
            });
            let at = self.place();
            self.celebrate(Effect::LevelUp, Sound::LevelUp, at);
        }
    }

    fn celebrate(&mut self, effect: Effect, sound: Sound, at: Vec3) {
        self.bursts.write(Burst {
            effect,
            at,
            toward: Vec3::Y,
        });
        self.sounds.write(PlaySound { sound, at: Some(at) });
    }

    /// Where the hero stands.
    fn place(&self) -> Vec3 {
        self.heroes
            .iter()
            .next()
            .map_or(Vec3::ZERO, |(body, _)| body.mover.feet)
    }

    /// Tells the quests what the hero has done. Many of them may hear it in every step, so the game only counts as changed if it means
    /// something to one of them.
    fn happen(&mut self, event: Event) {
        let progress = &mut self.game.bypass_change_detection().0;
        let before = tally(progress);
        let news = ts_quests::happen(progress, event);
        if tally(progress) != before {
            self.game.set_changed();
        }
        self.bring(&news);
    }

    /// What has become of the quests brings experience and Linfa, and is saved. `ts_hud` says it to the player.
    fn bring(&mut self, news: &[News]) {
        for news in news {
            self.keep.write(Keep);
            let at = self.place();
            match news {
                News::Begun(_) => {
                    self.sounds.write(PlaySound {
                        sound: Sound::ErrandNew,
                        at: None,
                    });
                }
                // After the end of the story every deed counts as done, and nobody has to hear of it.
                News::Further(_) if self.game.0.is_won => {}
                News::Further(quest) => {
                    let mut lines = TALE.village.further.iter();
                    if let Some((_, line)) = lines.find(|(name, _)| name == quest.name) {
                        self.banners.write(Banner { text: line.name() });
                    }
                }
                News::Finished(quest) => {
                    self.fill_flasks();
                    self.celebrate(Effect::Seed, Sound::ErrandDone, at);
                    self.learn(quest.worth);
                }
            }
        }
    }

    fn fill_flasks(&mut self) {
        let flasks = boon(&self.game.0).flasks;
        if self.game.0.sap != flasks {
            self.game.0.sap = flasks;
        }
    }
}

/// A number that is another one as soon as a quest goes on or counts something.
fn tally(progress: &Progress) -> u64 {
    let errands = progress.errands.iter();
    let numbers = errands.flat_map(|errand| [errand.step.into(), errand.count]);
    numbers.fold(0, |sum: u64, number| {
        sum.wrapping_mul(1_000_003).wrapping_add(u64::from(number))
    })
}

fn take_seed(
    intent: Res<Intent>,
    action: Res<MainAction>,
    realm: Option<Res<Realm>>,
    mut found: MessageWriter<SeedFound>,
    mut reward: Reward,
) {
    let (true, MainAction::TakeSeed(seed), Some(realm)) = (intent.main, *action, realm) else {
        return;
    };
    let Some(place) = realm.places.seeds.get(usize::from(seed)) else {
        return;
    };
    if reward.game.0.has_seed(seed) {
        return;
    }
    reward.game.0.seeds_found |= 1 << seed;
    found.write(SeedFound(seed));
    if let Some(line) = TALE.seeds.get(usize::from(reward.game.0.seed_count() - 1)) {
        reward.banners.write(Banner { text: line.name() });
    }
    reward.celebrate(Effect::Seed, Sound::Seed, *place + Vec3::Y * glow::HEIGHT);
    reward.learn(seed_worth());
    // The next altar may be far away, and whoever closes the page before it would have to fight for the seed again.
    reward.keep.write(Keep);
}

fn reward_fights(mut defeats: MessageReader<Defeat>, mut reward: Reward) {
    for enemy in defeats.read().filter_map(|defeat| defeat.enemy) {
        reward.learn(worth(enemy));
        reward.happen(Event::Defeated(enemy.family()));
    }
}

/// An altar heals, fills the flasks and saves once whenever the hero comes to it.
fn rest_at_altars(realm: Option<Res<Realm>>, mut course: ResMut<Course>, mut reward: Reward) {
    let altar = &TALE.altar;
    let Some(realm) = realm.filter(|_| !reward.heroes.is_empty()) else {
        return;
    };
    let hero = reward.place();
    let is_within = |index: usize, radius: f32| {
        let place = realm.places.altars.get(index);
        place.is_some_and(|place| place.distance_squared(hero) < radius * radius)
    };
    if course.altar.is_some_and(|index| !is_within(index, altar.left_at)) {
        course.altar = None;
    }
    let is_new_here = std::mem::take(&mut course.is_new_here);
    if course.altar.is_some() {
        return;
    }
    course.altar = (0..realm.places.altars.len()).find(|index| is_within(*index, altar.radius));
    let Some(index) = course.altar else { return };
    reward.fill_flasks();
    if is_new_here {
        return;
    }
    for (_, mut conditions) in &mut reward.heroes {
        conditions.healing = conditions.healing.max(altar.seconds);
        conditions.healing_rate = conditions.healing_rate.max(altar.share_per_second);
    }
    reward.keep.write(Keep);
    reward.banners.write(Banner {
        text: altar.text.name(),
    });
    reward.celebrate(Effect::Healing, Sound::Altar, realm.places.altars[index]);
}

/// Plants the seeds, lets the heart of the forest burn for a while and then ends the story.
fn rekindle(
    time: Res<Time>,
    intent: Res<Intent>,
    mut action: ResMut<MainAction>,
    realm: Option<Res<Realm>>,
    mut course: ResMut<Course>,
    mut finale: ResMut<Finale>,
    mut next: ResMut<NextState<Phase>>,
    mut reward: Reward,
) {
    let Some(realm) = realm else { return };
    finale.set_if_neq(Finale(course.ending.is_some()));
    if let Some(seconds) = &mut course.ending {
        *seconds += time.delta_secs();
        // The seeds are planted: nobody offers that again.
        action.set_if_neq(MainAction::Attack);
        if *seconds >= TALE.ending.seconds {
            course.ending = None;
            // Not earlier: whoever leaves before plants the seeds again and does not miss the end.
            reward.game.0.is_won = true;
            reward.keep.write(Keep);
            next.set(Phase::Won);
        }
    } else if intent.main
        && *action == MainAction::Rekindle
        && reward.game.0.seed_count() == SEEDS
        && !reward.game.0.is_won
    {
        course.ending = Some(0.0);
        // Nobody disturbs the end.
        for (_, mut conditions) in &mut reward.heroes {
            conditions.untouchable = conditions.untouchable.max(TALE.ending.seconds + 1.0);
        }
        reward.banners.write(Banner {
            text: TALE.ending.text.name(),
        });
        reward.celebrate(Effect::Awakening, Sound::Victory, realm.places.heart);
    }
}
