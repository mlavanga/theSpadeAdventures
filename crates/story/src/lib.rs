//! `ts_story` (engine): ancient seeds, experience and levels, altars, the lines of the story and the ending.
//!
//! - The next line of the story: a text in `assets/i18n/it/story.ftl` and its place in `assets/data/story.ron`.
//! - The next seed or altar: a place in `ts_contracts::Places`, for a seed also `ts_core::SEEDS` and its line. They glow, save and
//!   count by themselves.
//! - The next deed that is worth experience: a value in `ts_rules` and a call of [`Reward::learn`].

mod glow;
mod tale;

#[cfg(test)]
mod tests;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use ts_contracts::{
    AppState, Banner, Body, Burst, Conditions, Defeat, Effect, Game, Hero, Intent, Keep, MainAction, Phase, PlaySound,
    Realm, Respawn, SeedFound, Shake, SimSet, Sound,
};
use ts_core::SEEDS;
use ts_rules::{learn, seed_worth, worth};

use tale::TALE;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct StoryPlugin;

/// How far the story of the running game is.
#[derive(Resource, Debug, Default)]
struct Course {
    /// Lines of the beginning that have been said, and the seconds since the start. A game that goes on has heard them all.
    said: usize,
    seconds: f32,
    /// The altar where the hero rests. It helps again when the hero has left it.
    altar: Option<usize>,
    /// The hero has appeared somewhere: an altar that is there already has done its work.
    is_new_here: bool,
    /// Seconds since the seeds were planted
    ending: Option<f32>,
}

impl Plugin for StoryPlugin {
    fn build(&self, app: &mut App) {
        glow::build(app);
        app.init_resource::<Course>()
            .add_systems(OnEnter(AppState::InGame), begin)
            .add_systems(
                FixedUpdate,
                (
                    begin_again,
                    tell,
                    discover,
                    take_seed,
                    reward_fights,
                    rest_at_altars,
                    rekindle,
                )
                    .chain()
                    .in_set(SimSet::Outcome),
            );
    }
}

fn begin(game: Option<Res<Game>>, mut course: ResMut<Course>) {
    let is_new = game.is_some_and(|game| game.0.place.is_none() && game.0.seconds_played < 1.0);
    *course = Course {
        said: if is_new { 0 } else { TALE.opening.len() },
        is_new_here: true,
        ..default()
    };
}

/// After a defeat the hero stands at its altar.
fn begin_again(mut respawns: MessageReader<Respawn>, mut course: ResMut<Course>) {
    if respawns.read().next().is_some() {
        course.is_new_here = true;
        course.altar = None;
    }
}

fn tell(time: Res<Time>, mut course: ResMut<Course>, mut banners: MessageWriter<Banner>) {
    if let Some((seconds, line)) = TALE.opening.get(course.said) {
        course.seconds += time.delta_secs();
        if course.seconds >= *seconds {
            course.said += 1;
            banners.write(Banner { text: line.name() });
        }
    }
}

/// Remembers every place where the hero has been. `ts_hud` names the new ones.
fn discover(realm: Option<Res<Realm>>, heroes: Query<&Body, With<Hero>>, game: Option<ResMut<Game>>) {
    let (Some(realm), Some(hero), Some(mut game)) = (realm, heroes.iter().next(), game) else {
        return;
    };
    let feet = hero.mover.feet;
    let is_new = |name: &str| !game.0.places_found.iter().any(|found| found == name);
    let here =
        realm.places.landmarks.iter().find(|place| {
            (feet - place.center).with_y(0.0).length_squared() < place.radius.powi(2) && is_new(place.name)
        });
    if let Some(place) = here {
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
}

fn reward_fights(mut defeats: MessageReader<Defeat>, mut reward: Reward) {
    for enemy in defeats.read().filter_map(|defeat| defeat.enemy) {
        reward.learn(worth(enemy));
    }
}

/// An altar heals and saves once whenever the hero comes to it.
fn rest_at_altars(
    realm: Option<Res<Realm>>,
    mut course: ResMut<Course>,
    mut keep: MessageWriter<Keep>,
    mut reward: Reward,
) {
    let altar = &TALE.altar;
    let (Some(realm), Some((hero, mut conditions))) = (realm, reward.heroes.iter_mut().next()) else {
        return;
    };
    let hero = hero.mover.feet;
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
    let Some(index) = course.altar.filter(|_| !is_new_here) else {
        return;
    };
    conditions.healing = conditions.healing.max(altar.seconds);
    conditions.healing_rate = conditions.healing_rate.max(altar.share_per_second);
    keep.write(Keep);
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
    mut next: ResMut<NextState<Phase>>,
    mut keep: MessageWriter<Keep>,
    mut shakes: MessageWriter<Shake>,
    mut reward: Reward,
) {
    let Some(realm) = realm else { return };
    let heart = realm.places.heart;
    if let Some(seconds) = &mut course.ending {
        let before = *seconds;
        *seconds += time.delta_secs();
        // The seeds are planted: nobody offers that again.
        action.set_if_neq(MainAction::Attack);
        // Light rises around the trunk, faster and faster.
        let beats = |seconds: f32| (seconds * seconds) as u32;
        if beats(before) != beats(*seconds) {
            let angle = beats(*seconds) as f32 * 2.4;
            let at = heart + Vec3::new(angle.cos(), 0.4, angle.sin()) * 2.5;
            reward.bursts.write(Burst {
                effect: Effect::LevelUp,
                at,
                toward: Vec3::Y,
            });
            shakes.write(Shake(0.15));
        }
        if *seconds >= TALE.ending.seconds {
            course.ending = None;
            // Not earlier: whoever leaves before plants the seeds again and does not miss the end.
            reward.game.0.is_won = true;
            keep.write(Keep);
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
        reward.celebrate(Effect::Seed, Sound::Victory, heart + Vec3::Y);
    }
}
