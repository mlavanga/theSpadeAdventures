//! Whole fights on the practice course, without a window.
//!
//! The next kind does not have to go through all of them: the long ones are fought by [`TRIED`]. What a body needs is asked of all [`BODIES`],
//! and what is special about a new way to fight has a test of its own, with a kind that fights so. The rules need no body for that.

use std::path::Path;
use std::time::Duration;

use bevy::asset::AssetPlugin;
use bevy::asset::io::memory::{Dir, MemoryAssetReader};
use bevy::asset::io::{
    AssetReader, AssetReaderError, AssetSourceBuilder, AssetSourceId, PathStream, Reader, VecReader,
};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::state::state::FreelyMutableState;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_ai::{Mood, encounters};
use ts_collision::{Capsule, Nearby, STEP_SECONDS, Solids};
use ts_contracts::{
    Act, AppState, Banner, Body, Conditions, ContractsPlugin, Deed, Defeat, Effect, Enemy, Game, Harm, Hunted, Keep,
    Life, Loading, MainCamera, Realm, Respawn, SimSet, Strike, course,
};
use ts_contracts::{Burst, Phase, PlaySound, Sound};
use ts_core::{Difficulty, EnemyKind, HeroId, Progress, Rng};

use crate::foes::{ABOVE, Foe};
use crate::kinds::{self, BODIES, Ready};
use crate::rig::{Model, Motion, Now, Signs};
use crate::shape::{Hold, Look, Shape};
use crate::shots::Missile;
use crate::stand_in::{self, Errand};

/// The eldest of each family. They come at every level and guard the seeds.
const ELDERS: [EnemyKind; 3] = [
    EnemyKind::RagnoTessitore,
    EnemyKind::DroneSegatore,
    EnemyKind::TrollDiFango,
];

/// Who goes through the long fights: they walk or fly, and each of them moves in another way. Whoever cannot walk would not get through them.
const TRIED: [EnemyKind; 6] = [
    ELDERS[0],
    ELDERS[1],
    ELDERS[2],
    EnemyKind::GiaguaroDOmbra,
    EnemyKind::SentinellaTrivella,
    EnemyKind::TrollDelleRadici,
];

/// Seconds until somebody who comes out of the ground stands on it.
fn emerges(kind: EnemyKind) -> f32 {
    match ts_ai::species(kind).comes {
        ts_ai::Comes::Rises { lasts, .. } => lasts,
        ts_ai::Comes::Runs => 0.0,
    }
}

/// Everything that was said during a test.
#[derive(Resource, Default)]
pub struct Heard {
    pub banners: Vec<&'static str>,
    pub vanished: usize,
    pub defeated: usize,
    /// How often the game was to be saved.
    pub kept: usize,
    /// What was to be seen: splashes, rings and drops.
    pub bursts: Vec<Burst>,
    /// The hardest blow of an enemy.
    hardest: f32,
}

pub fn game(difficulty: Difficulty) -> App {
    let mut app = App::new();
    app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin))
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .init_resource::<Heard>()
        .add_systems(
            Update,
            |mut heard: ResMut<Heard>,
             mut banners: MessageReader<Banner>,
             mut bursts: MessageReader<Burst>,
             mut keeps: MessageReader<Keep>,
             mut strikes: MessageReader<Strike>,
             mut defeats: MessageReader<Defeat>| {
                heard.banners.extend(banners.read().map(|banner| banner.text));
                heard.kept += keeps.read().count();
                for burst in bursts.read() {
                    match burst.effect {
                        Effect::Vanish => heard.vanished += 1,
                        _ => heard.bursts.push(*burst),
                    }
                }
                heard.defeated += defeats.read().count();
                let blows = strikes.read().filter(|strike| strike.by.is_some());
                heard.hardest = blows.map(|strike| strike.damage).fold(heard.hardest, f32::max);
            },
        );
    crate::rules(&mut app);
    stand_in::build(&mut app);
    let (mut realm, vines) = course();
    // Out of the way: seeds, altars and the village have tests of their own.
    realm.places.seeds = [Vec3::splat(1e4); 3];
    realm.places.altars.clear();
    realm.places.landmarks.clear();
    app.insert_resource(realm)
        .insert_resource(vines)
        .insert_resource(Ready(ELDERS.to_vec()))
        .insert_resource(Game(Progress::new(HeroId::Ambra, difficulty, 1)));
    app.finish();
    app.cleanup();
    app.update();
    switch(&mut app, AppState::InGame);
    app
}

pub fn switch<S: FreelyMutableState>(app: &mut App, state: S) {
    app.world_mut().resource_mut::<NextState<S>>().set(state);
    app.update();
}

pub fn seconds(app: &mut App, seconds: f32) {
    (0..(seconds * 60.0) as u32).for_each(|_| app.update());
}

pub fn hero(app: &mut App, at: Vec3, life: f32) -> Entity {
    app.world_mut().spawn(stand_in::hero(at, life)).id()
}

fn ground(app: &App, x: f32, z: f32) -> Vec3 {
    Vec3::new(x, app.world().resource::<Realm>().solids.ground(x, z) + 0.05, z)
}

fn foes(app: &mut App) -> Vec<(EnemyKind, Vec3, bool)> {
    let world = app.world_mut();
    let mut foes = world.query::<(&Foe, &Body)>();
    foes.iter(world)
        .map(|(foe, body)| (foe.kind, body.mover.feet, foe.is_down()))
        .collect()
}

/// Two places on the ground, this far apart, with trunks between them.
fn hidden_pair(solids: &Solids, rng: &mut Rng, apart: f32) -> (Vec3, Vec3) {
    let mut field = ts_ai::Field::default();
    let mut nearby = Nearby::default();
    loop {
        let from = Vec3::new(rng.range(-45.0, 45.0), 0.0, rng.range(-60.0, 30.0));
        let to = from + rng.heading() * apart;
        let [from, to] = [from, to].map(|at| at.with_y(solids.ground(at.x, at.z) + 0.05));
        if field.is_free(solids, from, 0.8)
            && field.is_free(solids, to, 0.8)
            && solids.cast(&mut nearby, from + Vec3::Y * 1.5, to - from, 0.1).is_some()
        {
            return (from, to);
        }
    }
}

#[test]
fn a_hero_behind_trunks_is_found_warned_and_hurt_within_twenty_seconds() {
    let mut rng = Rng::new(3, "pairs");
    for kind in &TRIED {
        for round in 0..6 {
            let mut app = game(Difficulty::ALL[round % 3]);
            let (from, to) = hidden_pair(&app.world().resource::<Realm>().solids, &mut rng, 25.0);
            let prey = hero(&mut app, to, 100.0);
            crate::summon(app.world_mut(), *kind, from, to - from);
            let mut warned = false;
            let mut steps = 0;
            loop {
                app.update();
                steps += 1;
                let world = app.world_mut();
                warned |= world
                    .query::<&Act>()
                    .iter(world)
                    .any(|act| act.deed == Some(Deed::Windup));
                if world.get::<Life>(prey).is_some_and(|life| life.now < 100.0) {
                    break;
                }
                assert!(
                    steps < 20 * 60,
                    "{kind:?} needs too long from {from} to {to}: {:?}",
                    foes(&mut app)
                );
            }
            assert!(warned, "{kind:?} strikes without a warning");
        }
    }
}

#[test]
fn nobody_is_stuck_while_chasing_a_running_hero_for_ten_minutes() {
    for kind in &TRIED {
        let mut app = game(Difficulty::Medio);
        let start = ground(&app, 0.0, 8.0);
        let prey = hero(&mut app, start, 1e9);
        let from = ground(&app, 20.0, 12.0);
        let foe = crate::summon(app.world_mut(), *kind, from, Vec3::X);
        let mut rng = Rng::new(7, "route");
        let (mut goal, mut left) = (start, 0);
        // Where it was at the beginning of the time in which it wanted to move and did not get anywhere.
        let (mut mark, mut stuck, mut longest, mut way) = (from, 0, 0, 0.0);
        let mut last = from;
        for step in 0..10 * 60 * 60 {
            let feet = app.world().get::<Body>(prey).map_or(start, |body| body.mover.feet);
            left -= 1;
            if left < 0 || (goal - feet).with_y(0.0).length() < 1.0 {
                (goal, left) = (Vec3::new(rng.range(-30.0, 30.0), 0.0, rng.range(-55.0, 28.0)), 60 * 9);
            }
            app.world_mut().resource_mut::<Errand>().go = (goal - feet).with_y(0.0).normalize_or_zero() * 5.0;
            app.update();
            let world = app.world_mut();
            let Ok((mut hunter, body)) = world.query::<(&mut Foe, &Body)>().get_mut(world, foe) else {
                panic!("{kind:?} is gone after {step} steps");
            };
            // It never forgets him in this test.
            if !hunter.brain.is_alert() {
                hunter.brain.alarm(feet);
            }
            let at = body.mover.feet;
            way += at.distance(last);
            last = at;
            let wants = hunter.plan.wish.length() > 0.8;
            if !wants || at.distance(mark) > 0.5 {
                (mark, stuck) = (at, 0);
            } else {
                stuck += 1;
                longest = longest.max(stuck);
            }
            assert!(
                stuck < 2 * 60,
                "{kind:?} is stuck at {at} in step {step}, the hero is at {feet}"
            );
            // The hero was hit and thrown about, so he may stand in the air for a moment. He never leaves the course.
            assert!(at.is_finite() && at.with_y(0.0).length() < 110.0);
        }
        println!("{kind:?}: {way:.0} m, stuck for {:.1} s at most", longest as f32 / 60.0);
        assert!(way > 600.0, "{kind:?} covers only {way} m");
    }
}

#[test]
fn it_is_known_how_near_the_nearest_hunter_is() {
    let mut app = game(Difficulty::Facile);
    let start = ground(&app, 0.0, 8.0);
    hero(&mut app, start, 1e5);
    app.update();
    let hunted = |app: &App| app.world().resource::<Hunted>().0;
    assert_eq!(hunted(&app), None);
    let from = ground(&app, 14.0, 10.0);
    let foe = crate::summon(app.world_mut(), EnemyKind::TrollDiFango, from, Vec3::NEG_X);
    let mut hunter = app.world_mut().get_mut::<Foe>(foe).expect("it is there");
    hunter.brain.alarm(start);
    app.update();
    let metres = hunted(&app).expect("it knows where he is");
    assert!((metres - start.distance(from)).abs() < 0.5, "{metres}");
    app.world_mut().despawn(foe);
    app.update();
    assert_eq!(hunted(&app), None);
}

#[test]
fn nobody_far_below_holds_a_hero_who_is_up_in_the_trees() {
    let mut app = game(Difficulty::Facile);
    let top = app.world().resource::<Realm>().solids.floors()[1].center;
    let prey = hero(&mut app, top + Vec3::new(1.9, 0.05, 0.0), 1e5);
    let from = ground(&app, top.x + 9.0, top.z);
    assert!(
        top.y - from.y > ABOVE + 1.0,
        "the platform is only {} m high",
        top.y - from.y
    );
    let foe = crate::summon(app.world_mut(), EnemyKind::RagnoTessitore, from, Vec3::NEG_X);
    let mut hunted = |hero: Vec3, enemy: Vec3| {
        app.world_mut()
            .get_mut::<Body>(prey)
            .expect("he is there")
            .teleport(hero, 0.0);
        app.world_mut()
            .get_mut::<Body>(foe)
            .expect("it is there")
            .teleport(enemy, 0.0);
        let mut hunter = app.world_mut().get_mut::<Foe>(foe).expect("it is there");
        hunter.brain.alarm(hero);
        app.update();
        app.world().resource::<Hunted>().0.is_some()
    };
    let up_here = top + Vec3::new(1.9, 0.05, 0.0);
    assert!(
        !hunted(up_here, from),
        "held by a spider that only shoots at him from the ground"
    );
    assert!(hunted(from + Vec3::X * 6.0, from), "both of them on the ground");
    assert!(
        hunted(up_here, up_here + Vec3::new(3.0, 1.5, 0.0)),
        "somebody who flies has come up to him"
    );
}

#[test]
fn a_hero_on_a_platform_is_reached_by_drone_and_mud() {
    for kind in [EnemyKind::DroneSegatore, EnemyKind::TrollDiFango] {
        let mut app = game(Difficulty::Facile);
        let top = app.world().resource::<Realm>().solids.floors()[1].center;
        let prey = hero(&mut app, top + Vec3::new(1.9, 0.05, 0.0), 1e5);
        let from = ground(&app, 18.0, -26.0);
        crate::summon(app.world_mut(), kind, from, Vec3::NEG_X);
        seconds(&mut app, 30.0);
        let life = app.world().get::<Life>(prey).map(|life| life.now);
        assert!(life.is_some_and(|life| life < 1e5), "{kind:?} does not reach {top}");
    }
}

#[test]
fn the_roaming_hero_is_ambushed_out_of_sight_by_as_many_as_the_difficulty_says() {
    for difficulty in Difficulty::ALL {
        let trial = ts_rules::trial(*difficulty);
        let mut app = game(*difficulty);
        let start = ground(&app, 0.0, 8.0);
        let prey = hero(&mut app, start, 1e5);
        seconds(&mut app, 44.5);
        assert!(
            foes(&mut app).is_empty(),
            "{difficulty:?}: attacked in the first 45 seconds"
        );
        let mut waited = 44.5;
        while foes(&mut app).is_empty() {
            app.update();
            waited += 1.0 / 60.0;
            assert!(waited < 1.6 * trial.calm + 5.0, "{difficulty:?}: nobody comes");
        }
        assert!(waited >= 0.5 * trial.calm, "{difficulty:?}: already after {waited} s");
        app.update();
        let group = foes(&mut app);
        assert!(
            (trial.group.0..=trial.group.1).contains(&(group.len() as u32)),
            "{difficulty:?}: {group:?}"
        );
        assert_eq!(app.world().resource::<Heard>().banners, ["avviso-imboscata"]);
        let at = app.world().get::<Body>(prey).map_or(start, |body| body.mover.feet);
        for (kind, feet, _) in &group {
            assert!(feet.distance(at) > 13.0, "{kind:?} appears right beside the hero");
        }
        // They come for him, and no second ambush comes while they fight.
        seconds(&mut app, 90.0);
        assert_eq!(foes(&mut app).len(), group.len());
        assert!(
            app.world().get::<Life>(prey).is_some_and(|life| life.now < 1e5),
            "{difficulty:?}: harmless"
        );
    }
}

#[test]
fn after_the_ending_the_forest_is_at_peace() {
    let mut app = game(Difficulty::Difficile);
    let start = ground(&app, 0.0, 8.0);
    hero(&mut app, start, 1e5);
    // One is just looking for a hiding place when the heart of the forest burns again.
    crate::ambush::call(app.world_mut(), vec![EnemyKind::RagnoTessitore]);
    app.world_mut().resource_mut::<Game>().0.is_won = true;
    seconds(&mut app, 1.6 * ts_rules::trial(Difficulty::Difficile).calm + 45.0);
    assert!(foes(&mut app).is_empty());
    assert!(app.world().resource::<Heard>().banners.is_empty());
}

/// Those who are there now and whom the player sees, as far as they were not there before.
fn seen(app: &mut App, prey: Entity, known: &mut Vec<Entity>) -> Vec<(EnemyKind, Vec3)> {
    let world = app.world_mut();
    let mut nearby = Nearby::default();
    let Some(body) = world.get::<Body>(prey) else {
        return Vec::new();
    };
    let hiding = ts_ai::Hiding {
        hero: body.mover.feet,
        eye: body.mover.head() - body.forward() * 5.0,
        view: body.forward(),
    };
    let mut foes = world.query::<(Entity, &Foe, &Body)>();
    let realm = world.resource::<Realm>();
    let mut seen = Vec::new();
    for (entity, foe, body) in foes.iter(world) {
        if known.contains(&entity) {
            continue;
        }
        known.push(entity);
        let size = (body.mover.shape.radius, body.mover.shape.height);
        if hiding.sees(&realm.solids, &mut nearby, body.mover.feet, size) {
            seen.push((foe.kind, body.mover.feet));
        }
    }
    seen
}

#[test]
fn a_whole_ambush_comes_from_out_of_sight() {
    // Whoever comes out of the ground does so in front of the hero.
    let party: Vec<EnemyKind> = TRIED.into_iter().filter(|kind| emerges(*kind) == 0.0).collect();
    let mut rng = Rng::new(5, "ambushes");
    for round in 0..40 {
        let mut app = game(Difficulty::Medio);
        let (at, look) = hidden_pair(&app.world().resource::<Realm>().solids, &mut rng, 25.0);
        let prey = hero(&mut app, at, 1e5);
        if let Some(mut body) = app.world_mut().get_mut::<Body>(prey) {
            body.turn_to(look - at, std::f32::consts::PI);
        }
        app.world_mut().resource_mut::<Ready>().0.clone_from(&party);
        app.update();
        crate::ambush::call(app.world_mut(), party.clone());
        let mut known = Vec::new();
        for _ in 0..5 * 60 {
            app.update();
            assert_eq!(seen(&mut app, prey, &mut known), [], "round {round}");
            if !known.is_empty() {
                break;
            }
        }
        assert_eq!(known.len(), party.len(), "round {round}");
    }
}

#[test]
fn an_ambush_that_is_announced_also_attacks_a_hero_in_the_middle_of_a_platform() {
    for (round, kinds) in [
        vec![EnemyKind::RagnoTessitore],
        vec![EnemyKind::RagnoTessitore; 3],
        vec![EnemyKind::RagnoTessitore, EnemyKind::TrollDiFango],
    ]
    .into_iter()
    .enumerate()
    {
        let mut app = game(Difficulty::Facile);
        let top = app.world().resource::<Realm>().solids.floors()[1].center;
        let prey = hero(&mut app, top + Vec3::new(1.5, 0.05, 0.0), 1e5);
        app.update();
        let count = kinds.len();
        crate::ambush::call(app.world_mut(), kinds);
        seconds(&mut app, 35.0);
        assert_eq!(app.world().resource::<Heard>().banners, ["avviso-imboscata"]);
        let group = foes(&mut app);
        let flying = group.iter().filter(|(kind, ..)| ts_ai::species(*kind).flies());
        assert!(group.len() == count && flying.count() == 1, "round {round}: {group:?}");
        let life = app.world().get::<Life>(prey).map(|life| life.now);
        assert!(life.is_some_and(|life| life < 1e5), "round {round}: nobody hurts him");
    }
}

#[test]
fn an_ambush_for_which_there_is_no_room_any_more_is_not_announced() {
    let mut app = game(Difficulty::Medio);
    let at = ground(&app, 0.0, -10.0);
    hero(&mut app, at, 1e5);
    for index in 0..encounters().most {
        let from = ground(&app, 10.0 * index as f32 - 25.0, 36.0);
        crate::summon(app.world_mut(), EnemyKind::TrollDiFango, from, at - from);
    }
    crate::ambush::call(app.world_mut(), vec![EnemyKind::RagnoTessitore]);
    seconds(&mut app, 0.5);
    assert_eq!(foes(&mut app).len(), encounters().most);
    assert!(app.world().resource::<Heard>().banners.is_empty());
}

/// Whether the data say that so many guard this ancient seed.
fn belongs(seed: usize, difficulty: Difficulty, guards: usize) -> bool {
    let (fewest, most) = encounters().guards[seed].count(difficulty);
    encounters().guards[seed].seed == seed && (fewest..=most).contains(&(guards as u32))
}

#[test]
fn guards_for_whom_there_was_no_room_come_later_and_unseen() {
    let mut app = game(Difficulty::Facile);
    let seed = ground(&app, 0.0, -40.0);
    app.world_mut().resource_mut::<Realm>().places.seeds[2] = seed;
    let at = ground(&app, 0.0, -24.0);
    let mut known: Vec<Entity> = (0..encounters().most)
        .map(|index| {
            let from = ground(&app, 10.0 * index as f32 - 25.0, 24.0);
            crate::summon(app.world_mut(), EnemyKind::TrollDiFango, from, Vec3::Z)
        })
        .collect();
    let others = known.clone();
    let prey = hero(&mut app, at, 1e5);
    seconds(&mut app, 0.5);
    assert_eq!(foes(&mut app).len(), others.len(), "more than six");
    for other in &others {
        app.world_mut().despawn(*other);
    }
    for _ in 0..150 {
        app.update();
        assert_eq!(seen(&mut app, prey, &mut known), []);
    }
    let guards = known.len() - others.len();
    assert!(belongs(2, Difficulty::Facile, guards), "{guards} guards");
}

#[test]
fn there_are_never_more_than_six_and_none_come_near_an_altar() {
    let mut app = game(Difficulty::Difficile);
    let start = ground(&app, 0.0, 8.0);
    app.world_mut().resource_mut::<Realm>().places.altars = vec![start + Vec3::X * 15.0];
    let prey = hero(&mut app, start, 1e5);
    seconds(&mut app, 200.0);
    assert!(foes(&mut app).is_empty(), "attacked beside an altar");
    // Far from the altar, with two seeds around: guards and ambushes together.
    let place = ground(&app, 0.0, -45.0);
    let seeds = [ground(&app, 30.0, -45.0), ground(&app, -30.0, -45.0), Vec3::splat(1e4)];
    app.world_mut().resource_mut::<Realm>().places.seeds = seeds;
    if let Some(mut body) = app.world_mut().get_mut::<Body>(prey) {
        body.teleport(place, 0.0);
    }
    let mut most = 0;
    for _ in 0..180 {
        seconds(&mut app, 1.0);
        most = most.max(foes(&mut app).len());
    }
    assert!((4..=encounters().most).contains(&most), "{most} at once");
}

#[test]
fn every_seed_has_its_guards_until_they_have_fallen_or_it_is_taken() {
    let kinds = [
        (0, EnemyKind::TrollDiFango),
        (1, EnemyKind::DroneSegatore),
        (2, EnemyKind::RagnoTessitore),
    ];
    for ((seed, kind), difficulty) in kinds
        .into_iter()
        .flat_map(|own| [Difficulty::Facile, Difficulty::Medio].map(|difficulty| (own, difficulty)))
    {
        let mut app = game(difficulty);
        let place = ground(&app, 0.0, -40.0);
        app.world_mut().resource_mut::<Realm>().places.seeds[seed] = place;
        let far = ground(&app, 0.0, 60.0);
        let near = ground(&app, 0.0, -5.0);
        let prey = hero(&mut app, far, 1e5);
        let stand = |app: &mut App, at: Vec3| {
            if let Some(mut body) = app.world_mut().get_mut::<Body>(prey) {
                body.teleport(at, 0.0);
            }
            seconds(app, 0.5);
        };
        assert!(foes(&mut app).is_empty());
        stand(&mut app, near);
        let guards = foes(&mut app);
        assert!(belongs(seed, difficulty, guards.len()), "{difficulty:?}: {guards:?}");
        for (own, at, _) in &guards {
            assert!(
                *own == kind && (at.with_y(0.0) - place.with_y(0.0)).length() < 15.0,
                "{own:?} at {at}"
            );
        }
        // They go when he leaves, and come back with him.
        stand(&mut app, far);
        assert!(foes(&mut app).is_empty(), "guards follow for ever");
        stand(&mut app, near);
        assert_eq!(foes(&mut app).len(), guards.len());
        let all: Vec<Entity> = {
            let world = app.world_mut();
            world.query_filtered::<Entity, With<Foe>>().iter(world).collect()
        };
        for foe in &all {
            blow(&mut app, *foe, 1e4);
        }
        seconds(&mut app, 4.0);
        stand(&mut app, far);
        stand(&mut app, near);
        assert!(foes(&mut app).is_empty(), "the fallen guards are back");

        let mut app = game(difficulty);
        app.world_mut().resource_mut::<Realm>().places.seeds[seed] = place;
        app.world_mut().resource_mut::<Game>().0.seeds_found |= 1 << seed;
        hero(&mut app, near, 1e5);
        seconds(&mut app, 1.0);
        assert!(foes(&mut app).is_empty(), "a seed that was taken needs no guards");
    }
}

/// The altar beside every ancient seed of the real forest, seen from the seed. There trunks hide the hero from some of the guards;
/// here nothing does.
const ALTARS: [Vec3; 3] = [
    Vec3::new(16.4, 0.0, -1.5),
    Vec3::new(-2.5, -10.3, 12.2),
    Vec3::new(13.1, 0.2, 9.9),
];

/// A hero at one of these altars.
struct Rest {
    app: App,
    prey: Entity,
    altar: Vec3,
    seed: Vec3,
}

impl Rest {
    const FULL: f32 = 1e5;
    /// In a second. Enough to look at what lasts longer.
    const FRAMES: u32 = 10;

    fn new(index: usize, difficulty: Difficulty) -> Self {
        let mut app = game(difficulty);
        app.insert_resource(TimeUpdateStrategy::FixedTimesteps(60 / Self::FRAMES));
        let way = ALTARS[index];
        let altar = ground(&app, way.x, 58.0 + way.z);
        let seed = altar - way;
        let prey = hero(&mut app, altar, Self::FULL);
        let mut realm = app.world_mut().resource_mut::<Realm>();
        realm.places.seeds[index] = seed;
        realm.places.altars = vec![altar];
        Self { app, prey, altar, seed }
    }

    /// He gets up after a defeat, or a saved game goes on. `number` says which guards are there, and where.
    fn begin(&mut self, is_defeated: bool, number: u64) {
        self.app.world_mut().resource_mut::<Game>().0.seed = number;
        if is_defeated {
            self.app.world_mut().write_message(Respawn);
            self.app.update();
        } else {
            switch(&mut self.app, AppState::MainMenu);
            switch(&mut self.app, AppState::InGame);
        }
        // As near to the guards as he can be when the altar keeps the game.
        let at = self.altar + 2.9 * (self.seed - self.altar).with_y(0.0).normalize();
        if let Ok(mut hero) = self.app.world_mut().get_entity_mut(self.prey) {
            hero.insert(stand_in::hero(at, Self::FULL));
        }
    }

    fn is_hurt(&self) -> bool {
        let life = self.app.world().get::<Life>(self.prey);
        life.is_some_and(|life| life.now < Self::FULL)
    }

    /// Goes on until he is hurt, but not for longer than this.
    fn is_hurt_within(&mut self, seconds: u32) -> bool {
        (0..seconds * Self::FRAMES).any(|_| {
            self.app.update();
            self.is_hurt()
        })
    }

    /// Lets him run to a place and stand there.
    fn run(&mut self, to: Vec3) {
        for _ in 0..4 * Self::FRAMES {
            let feet = self
                .app
                .world()
                .get::<Body>(self.prey)
                .map_or(to, |body| body.mover.feet);
            let way = (to - feet).with_y(0.0) * Self::FRAMES as f32;
            self.app.world_mut().resource_mut::<Errand>().go = way.clamp_length_max(5.0);
            self.app.update();
        }
    }

    fn guards(&mut self) -> Vec<(Entity, Vec3, bool)> {
        let world = self.app.world_mut();
        let mut guards = world.query::<(Entity, &Foe, &Body)>();
        guards
            .iter(world)
            .map(|(entity, foe, body)| (entity, body.mover.feet, foe.brain.is_alert()))
            .collect()
    }
}

#[test]
fn whoever_gets_up_or_continues_at_an_altar_has_peace_until_he_strikes_or_leaves_it() {
    for seed in 0..ALTARS.len() {
        for round in 0..9 {
            let difficulty = Difficulty::ALL[round % 3];
            let mut rest = Rest::new(seed, difficulty);
            for is_defeated in [false, true] {
                let what = format!("seed {seed}, round {round}, after a defeat: {is_defeated}");
                rest.begin(is_defeated, 2 * round as u64 + u64::from(is_defeated));
                assert!(!rest.is_hurt_within(20), "{what}: hurt while he stands at the altar");
                for side in [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z] {
                    rest.run(rest.altar + 4.0 * side);
                }
                assert!(!rest.is_hurt(), "{what}: hurt while he runs around the altar");
                let guards = rest.guards();
                assert!(belongs(seed, difficulty, guards.len()), "{what}: {guards:?}");
                for (_, at, is_alert) in &guards {
                    let apart = (at - rest.altar).with_y(0.0).length();
                    assert!(!is_alert, "{what}: the guard at {at} knows of him");
                    assert!(apart > encounters().altar_peace - 0.5, "{what}: a guard {apart} m away");
                }
                // The guards of the next game know nothing of this fight.
                if is_defeated {
                    rest.run(rest.seed);
                } else {
                    blow(&mut rest.app, guards[0].0, 1.0);
                }
                assert!(rest.is_hurt_within(20), "{what}: they put up with everything");
            }
        }
    }
}

pub fn blow(app: &mut App, foe: Entity, damage: f32) {
    let at = app
        .world()
        .get::<Body>(foe)
        .map_or(Vec3::ZERO, |body| body.mover.center());
    app.world_mut().write_message(Strike {
        to: foe,
        by: None,
        damage,
        harm: Harm::Blade,
        at,
        push: Vec3::new(5.0, 1.0, 0.0),
        stun: 0.0,
    });
}

#[test]
fn blows_push_and_stagger_and_the_defeated_dissolve_after_two_seconds() {
    for kind in &TRIED {
        let mut app = game(Difficulty::Medio);
        let (at, from) = (ground(&app, 0.0, 14.0), ground(&app, 3.0, 26.0));
        hero(&mut app, at, 1e5);
        let foe = crate::summon(app.world_mut(), *kind, from, at - from);
        seconds(&mut app, 0.2 + emerges(*kind));
        let full = app.world().get::<Life>(foe).map_or(0.0, |life| life.full);
        let before = app.world().get::<Body>(foe).map_or(Vec3::ZERO, |body| body.mover.feet);
        blow(&mut app, foe, 0.3 * full);
        app.update();
        app.update();
        assert_eq!(
            app.world().get::<Act>(foe).and_then(|act| act.deed),
            Some(Deed::Stagger),
            "{kind:?}"
        );
        seconds(&mut app, 0.3);
        let after = app.world().get::<Body>(foe).map_or(Vec3::ZERO, |body| body.mover.feet);
        assert!(after.x > before.x + 0.1, "{kind:?} was not pushed: {before} {after}");
        blow(&mut app, foe, full);
        app.update();
        app.update();
        assert_eq!(
            app.world().get::<Act>(foe).and_then(|act| act.deed),
            Some(Deed::Down),
            "{kind:?}"
        );
        assert!(
            app.world().get::<Enemy>(foe).is_none(),
            "nobody has to aim at the defeated"
        );
        seconds(&mut app, 1.9);
        assert_eq!(app.world().resource::<Heard>().vanished, 0);
        assert!(app.world().get_entity(foe).is_ok());
        seconds(&mut app, 1.2);
        let heard = app.world().resource::<Heard>();
        assert_eq!((heard.defeated, heard.vanished), (1, 1));
        assert!(app.world().get_entity(foe).is_err(), "{kind:?} is still there");
    }
}

#[test]
fn only_what_costs_life_hurts() {
    for kind in &TRIED {
        let mut app = game(Difficulty::Medio);
        let (at, from) = (ground(&app, 0.0, 14.0), ground(&app, 3.0, 26.0));
        hero(&mut app, at, 1e5);
        let foe = crate::summon(app.world_mut(), *kind, from, at - from);
        seconds(&mut app, 0.2);
        // It stands still while it is stunned, so only the blow moves it.
        if let Some(mut conditions) = app.world_mut().get_mut::<Conditions>(foe) {
            conditions.stunned = 3.0;
        }
        let hurt = |app: &App| app.world().get::<Foe>(foe).map_or(0.0, |foe| foe.hurt);
        let place = |app: &App| app.world().get::<Body>(foe).map_or(Vec3::ZERO, |body| body.mover.feet);
        // The hook of the crossbow pulls, the anaconda pushes: that alone shows no pain.
        let before = place(&app);
        blow(&mut app, foe, 0.0);
        for _ in 0..12 {
            app.update();
            assert_eq!(hurt(&app), 0.0, "{kind:?} flashes although it loses nothing");
        }
        assert!(place(&app).x > before.x + 0.1, "{kind:?} was not pushed");
        blow(&mut app, foe, 1.0);
        app.update();
        app.update();
        assert!(hurt(&app) > 0.5, "{kind:?} feels nothing");
    }
}

#[test]
fn enemies_grow_with_the_hero() {
    for kind in &TRIED {
        let [young, old] = [1, 9].map(|level| {
            let mut app = game(Difficulty::Medio);
            app.world_mut().resource_mut::<Game>().0.level = level;
            let (at, from) = (ground(&app, 0.0, 14.0), ground(&app, 0.0, 21.0));
            hero(&mut app, at, 1e9);
            let foe = crate::summon(app.world_mut(), *kind, from, at - from);
            let life = app.world().get::<Life>(foe).map_or(0.0, |life| life.full);
            seconds(&mut app, 20.0);
            (life, app.world().resource::<Heard>().hardest)
        });
        let strength = ts_rules::trial(Difficulty::Medio).strength(9);
        assert!(strength > 1.3 && young.1 > 5.0, "{kind:?}: {young:?}");
        assert!((old.0 / young.0 - strength).abs() < 0.01, "{kind:?}: {young:?} {old:?}");
        assert!((old.1 / young.1 - strength).abs() < 0.01, "{kind:?}: {young:?} {old:?}");
    }
}

#[test]
fn enemies_see_what_has_changed_in_the_forest() {
    let mut app = game(Difficulty::Medio);
    let start = ground(&app, 0.0, 14.0);
    hero(&mut app, start, 1e9);
    let from = ground(&app, 12.0, 14.0);
    crate::summon(app.world_mut(), EnemyKind::RagnoTessitore, from, Vec3::NEG_X);
    let is_free = |app: &mut App, at: Vec3| {
        app.world_mut()
            .resource_scope(|world, mut arena: Mut<crate::foes::Arena>| {
                arena.field.is_free(&world.resource::<Realm>().solids, at, 0.5)
            })
    };
    let place = ground(&app, 6.0, 14.0);
    seconds(&mut app, 0.5);
    assert!(
        is_free(&mut app, place),
        "the course has changed, this test needs another place"
    );
    // Another game begins in another forest, where a trunk stands in this place.
    let (mut realm, _) = course();
    let trunk = Capsule::new(place - Vec3::Y * 2.0, place + Vec3::Y * 30.0, 1.0);
    let solids = &realm.solids;
    let capsules = solids.capsules().iter().copied().chain([trunk]).collect();
    let (terrain, floors) = (solids.terrain().scale(), solids.floors().to_vec());
    realm.solids = Solids::new(terrain.x, 161, |x, z| solids.ground(x, z), capsules, floors);
    app.insert_resource(realm);
    app.update();
    app.update();
    assert!(!is_free(&mut app, place), "the field still knows the old forest");
}

#[test]
fn webs_slow_the_hero_and_stunned_enemies_hold_still() {
    let mut app = game(Difficulty::Medio);
    let (at, from) = (ground(&app, 0.0, 14.0), ground(&app, 9.0, 20.0));
    let prey = hero(&mut app, at, 1e5);
    let foe = crate::summon(app.world_mut(), EnemyKind::RagnoTessitore, from, at - from);
    let mut slowed = false;
    for _ in 0..60 * 60 {
        app.update();
        slowed |= app
            .world()
            .get::<Conditions>(prey)
            .is_some_and(|conditions| conditions.slowed > 2.5);
    }
    assert!(slowed, "no web in a minute");
    if let Some(mut conditions) = app.world_mut().get_mut::<Conditions>(foe) {
        conditions.stunned = 3.0;
    }
    seconds(&mut app, 1.0);
    let before = app.world().get::<Body>(foe).map(|body| body.mover.feet);
    seconds(&mut app, 1.0);
    assert_eq!(app.world().get::<Body>(foe).map(|body| body.mover.feet), before);
}

/// The glove of Zeno shocks two or three times a second. An enemy stops for that moment, in the warning as in the strike, and then the
/// blow comes. What others see of it says the same all the time.
#[test]
fn a_short_stun_holds_up_a_blow_and_a_long_one_prevents_it() {
    const ROUNDS: u32 = 3;
    for kind in &TRIED {
        for (in_strike, stun) in [(false, 0.15), (true, 0.06), (true, 0.18), (false, 0.5), (true, 0.5)] {
            let mut landed = 0;
            for round in 0..ROUNDS {
                let mut app = game(Difficulty::Medio);
                let (at, from) = (ground(&app, 0.0, 14.0), ground(&app, 4.0 + 0.5 * round as f32, 19.0));
                let prey = hero(&mut app, at, 1e5);
                let foe = crate::summon(app.world_mut(), *kind, from, at - from);
                let mut steps = 0;
                loop {
                    app.update();
                    steps += 1;
                    assert!(steps < 60 * 30, "{kind:?} does not strike");
                    match app.world().get::<Foe>(foe).map(|foe| foe.brain.mood()) {
                        Some(Mood::Windup(_)) if !in_strike => break,
                        Some(Mood::Strike(_)) if in_strike => break,
                        _ => {}
                    }
                }
                app.update();
                if let Some(mut conditions) = app.world_mut().get_mut::<Conditions>(foe) {
                    conditions.stunned = stun;
                }
                loop {
                    app.update();
                    let world = app.world();
                    let (Some(foe), Some(act), Some(conditions)) = (
                        world.get::<Foe>(foe),
                        world.get::<Act>(foe),
                        world.get::<Conditions>(foe),
                    ) else {
                        panic!("{kind:?} is gone");
                    };
                    let told = match foe.brain.mood() {
                        Mood::Windup(_) => Some(Deed::Windup),
                        Mood::Strike(index) => Some(Deed::Attack(index)),
                        _ => None,
                    };
                    assert_eq!(act.deed, told, "{kind:?} after a stun of {stun} s");
                    assert!(
                        told.is_none() || (act.share() - foe.brain.share()).abs() < 1e-3,
                        "{kind:?}: out of step"
                    );
                    // It droops only when it has lost its blow.
                    assert_eq!(foe.is_dazed(conditions), told.is_none() && conditions.stunned > 0.0);
                    if told.is_none() {
                        break;
                    }
                }
                let world = app.world_mut();
                let is_thrown = world.query::<&Missile>().iter(world).next().is_some();
                let is_hurt = world.get::<Life>(prey).is_some_and(|life| life.now < 1e5);
                landed += u32::from(is_thrown || is_hurt);
            }
            let moment = if in_strike { "in the strike" } else { "in the warning" };
            if stun < 0.3 {
                assert!(
                    landed + 1 >= ROUNDS,
                    "{kind:?}: {landed} of {ROUNDS} blows after {stun} s {moment}"
                );
            } else {
                assert_eq!(landed, 0, "{kind:?} strikes in spite of {stun} s {moment}");
            }
        }
    }
}

#[test]
fn nothing_is_left_after_a_new_try_or_on_the_way_to_the_menu() {
    let mut app = game(Difficulty::Medio);
    let at = ground(&app, 0.0, 14.0);
    hero(&mut app, at, 1e5);
    let things = |app: &mut App| {
        let world = app.world_mut();
        world
            .query_filtered::<(), Or<(With<Foe>, With<Missile>)>>()
            .iter(world)
            .count()
    };
    let fight = |app: &mut App| {
        let from = ground(app, 12.0, 14.0);
        crate::summon(app.world_mut(), EnemyKind::TrollDiFango, from, at - from);
        // Until something flies through the air.
        for _ in 0..60 * 60 {
            app.update();
            if things(app) > 1 {
                return;
            }
        }
        panic!("the troll throws nothing");
    };
    fight(&mut app);
    app.world_mut().write_message(Respawn);
    app.update();
    assert_eq!(things(&mut app), 0);
    seconds(&mut app, 44.0);
    assert_eq!(things(&mut app), 0, "a new try begins in peace");
    fight(&mut app);
    switch(&mut app, AppState::MainMenu);
    app.update();
    assert_eq!(things(&mut app), 0);
}

#[test]
fn enemies_stand_still_while_the_game_is_paused() {
    let mut app = game(Difficulty::Medio);
    let at = ground(&app, 0.0, 14.0);
    hero(&mut app, at, 1e5);
    let from = ground(&app, 12.0, 24.0);
    crate::summon(app.world_mut(), EnemyKind::RagnoTessitore, from, at - from);
    seconds(&mut app, 0.5);
    switch(&mut app, Phase::Paused);
    let before = foes(&mut app);
    seconds(&mut app, 2.0);
    assert_eq!(foes(&mut app), before);
}

#[test]
fn the_rules_and_the_animation_agree_when_a_blow_lands() {
    assert_eq!(ts_ai::LANDS, Act::LANDS);
}

/// The loading screen, with a camera but without a window. `files` is the folder with everything that the game loads.
fn loading(files: AssetSourceBuilder) -> App {
    let mut app = App::new();
    app.register_asset_source(AssetSourceId::Default, files)
        .add_plugins((
            TaskPoolPlugin::default(),
            TimePlugin,
            StatesPlugin,
            AssetPlugin::default(),
            ContractsPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .init_asset::<StandardMaterial>()
        .init_asset::<SkinnedMeshInverseBindposes>()
        .add_plugins(crate::EnemiesPlugin);
    stand_in::build(&mut app);
    let (realm, vines) = course();
    app.insert_resource(realm)
        .insert_resource(vines)
        .insert_resource(Game(Progress::new(HeroId::Ambra, Difficulty::Medio, 1)));
    app.finish();
    app.cleanup();
    app.world_mut().spawn((MainCamera, Transform::from_xyz(0.0, 3.0, 0.0)));
    app
}

/// Goes on until the loading screen has nothing to wait for. Returns after how many frames.
fn load(app: &mut App) -> u32 {
    let mut frames = 0;
    while !app.world().resource::<Loading>().is_done() {
        app.update();
        // The files are read beside the game.
        std::thread::sleep(Duration::from_micros(500));
        frames += 1;
        assert!(frames < 10_000, "loading never ends");
    }
    frames
}

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

/// How many things are drawn, and how many of them are bodies.
fn drawn(app: &mut App) -> (usize, usize) {
    let world = app.world_mut();
    (
        world.query::<&Mesh3d>().iter(world).count(),
        world.query::<&SkinnedMesh>().iter(world).count(),
    )
}

#[test]
fn everything_is_prepared_while_loading_and_dressed_in_the_game() {
    let mut app = loading(AssetSourceBuilder::platform_default(ASSETS, None));
    assert!(app.world().resource::<Ready>().0.is_empty(), "nobody has a body yet");
    load(&mut app);
    // One specimen as it lives and one as it dissolves, and what they throw.
    let kinds = BODIES.len();
    assert_eq!(drawn(&mut app).1, 2 * kinds);
    let ready = &app.world().resource::<Ready>().0;
    let lords = EnemyKind::ALL.iter().filter(|kind| kind.is_boss());
    assert!(BODIES.iter().chain(lords).all(|kind| ready.contains(kind)), "{ready:?}");
    assert_eq!(ready.len(), kinds + 3);
    app.update();
    app.update();
    assert_eq!(drawn(&mut app), (0, 0), "specimens are left");

    switch(&mut app, AppState::InGame);
    let at = ground(&app, 0.0, 14.0);
    hero(&mut app, at, 1e9);
    for (i, kind) in BODIES.iter().enumerate() {
        let from = ground(&app, 4.0 * i as f32 - 4.0, 24.0);
        crate::summon(app.world_mut(), *kind, from, at - from);
    }
    seconds(&mut app, 8.0);
    assert_eq!(drawn(&mut app).1, kinds);
    let all: Vec<Entity> = {
        let world = app.world_mut();
        world.query_filtered::<Entity, With<Foe>>().iter(world).collect()
    };
    for foe in all {
        blow(&mut app, foe, 1e4);
    }
    seconds(&mut app, 4.0);
    assert_eq!(drawn(&mut app).1, 0, "the fallen are still drawn");
    seconds(&mut app, crate::shots::Trace::LASTS + 3.0);
    assert_eq!(drawn(&mut app), (0, 0), "mud and webs stay for ever");
}

/// The folder of the game with these files instead of the real ones. `None`: the file is missing.
fn folder(other: Vec<(EnemyKind, Option<Vec<u8>>)>) -> AssetSourceBuilder {
    let root = Dir::default();
    for kind in &BODIES {
        let file = kinds::file(*kind);
        let real = || std::fs::read(format!("{ASSETS}/{file}")).ok();
        let bytes = other.iter().find(|(whose, _)| whose == kind);
        if let Some(bytes) = bytes.map_or_else(real, |(_, bytes)| bytes.clone()) {
            root.insert_asset(Path::new(&file), bytes);
        }
    }
    let reader = MemoryAssetReader { root };
    AssetSourceBuilder::new(move || Box::new(reader.clone()))
}

#[test]
fn whose_file_is_damaged_or_missing_stays_away() {
    let real = |kind| std::fs::read(format!("{ASSETS}/{}", kinds::file(kind))).expect("bake it first");
    let mut damaged = real(EnemyKind::DroneSegatore);
    let middle = damaged.len() / 2;
    damaged[middle] ^= 4;
    for (what, kind, bytes) in [
        ("damaged", EnemyKind::DroneSegatore, Some(damaged)),
        ("missing", EnemyKind::TrollDiFango, None),
        // A sound file, but of somebody who moves other bones.
        (
            "exchanged",
            EnemyKind::RagnoTessitore,
            Some(real(EnemyKind::TrollDiFango)),
        ),
    ] {
        let mut app = loading(folder(vec![(kind, bytes)]));
        let frames = load(&mut app);
        assert!(
            frames < 3_600,
            "{what}: the player waits for something that never comes"
        );
        let ready = &app.world().resource::<Ready>().0;
        assert!(!ready.contains(&kind), "{what}: {ready:?}");
        let (lords, others): (Vec<EnemyKind>, Vec<EnemyKind>) = ready.iter().partition(|kind| kind.is_boss());
        assert_eq!(others.len(), BODIES.len() - 1, "{what}: {others:?}");
        // Two lords borrow the body of the mud troll.
        assert_eq!(
            lords.len(),
            if kind == EnemyKind::TrollDiFango { 1 } else { 3 },
            "{what}: {lords:?}"
        );
        assert_eq!(drawn(&mut app).1, 2 * (BODIES.len() - 1), "{what}");
        // The game goes on, even with one of them in it.
        switch(&mut app, AppState::InGame);
        let at = ground(&app, 0.0, 14.0);
        let from = ground(&app, 0.0, 24.0);
        crate::summon(app.world_mut(), kind, from, at - from);
        seconds(&mut app, 0.5);
        assert_eq!(drawn(&mut app).1, 0, "{what}");
    }
}

/// A server that takes every question and answers none.
struct Silent;

impl AssetReader for Silent {
    async fn read<'a>(&'a self, _: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        std::future::pending::<Result<VecReader, AssetReaderError>>().await
    }

    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        Err::<VecReader, _>(AssetReaderError::NotFound(path.to_owned()))
    }

    async fn read_directory<'a>(&'a self, path: &'a Path) -> Result<Box<PathStream>, AssetReaderError> {
        Err(AssetReaderError::NotFound(path.to_owned()))
    }

    async fn is_directory<'a>(&'a self, _: &'a Path) -> Result<bool, AssetReaderError> {
        Ok(false)
    }
}

#[test]
fn nobody_waits_for_ever_for_a_silent_server() {
    let mut app = loading(AssetSourceBuilder::new(|| Box::new(Silent)));
    let seconds = load(&mut app) as f32 / 60.0;
    assert!((55.0..75.0).contains(&seconds), "the title comes after {seconds} s");
    assert!(app.world().resource::<Ready>().0.is_empty());
}

#[test]
fn whoever_gets_his_body_in_the_middle_of_the_game_is_dressed_then() {
    let kind = EnemyKind::TrollDiFango;
    let mut app = loading(AssetSourceBuilder::platform_default(ASSETS, None));
    // Straight into the game, before anything can have been read.
    switch(&mut app, AppState::InGame);
    let at = ground(&app, 0.0, 14.0);
    hero(&mut app, at, 1e9);
    let from = ground(&app, 0.0, 24.0);
    crate::summon(app.world_mut(), kind, from, at - from);
    for _ in 0..10_000 {
        app.update();
        std::thread::sleep(Duration::from_micros(500));
        if app.world().resource::<Ready>().0.len() == BODIES.len() {
            break;
        }
    }
    app.update();
    assert_eq!(drawn(&mut app).1, 1);
}

/// Movements of a body of two bones that never moves.
struct Still;

impl Motion for Still {
    fn bones(&self) -> usize {
        2
    }

    fn pose(&mut self, _: &Now, _: &mut [Transform]) -> Signs {
        Signs::default()
    }
}

fn ball() -> Model {
    let mut shape = Shape::default();
    shape.ball(Vec3::Y, 0.5, 6, Hold::between(0, 1, 0.5), |_| {
        Look::new([40; 3], 0.8, 0.0)
    });
    Model {
        shape,
        grain: 1.0,
        bind: vec![Transform::IDENTITY; 2],
        missile: None,
        splash: None,
    }
}

/// As the maker of the next body sees it in his own example.
#[test]
fn a_body_that_the_crate_does_not_know_yet_can_be_tried_on() {
    let kind = EnemyKind::Mapinguari;
    assert!(!BODIES.contains(&kind), "it is known by now: take another one");
    let mut model = ball();
    let mut app = loading(folder(Vec::new()));
    switch(&mut app, AppState::InGame);
    let at = ground(&app, 0.0, 14.0);
    let from = ground(&app, 0.0, 24.0);
    crate::try_on(app.world_mut(), kind, &model, || Box::new(Still)).expect("a body");
    crate::summon(app.world_mut(), kind, from, at - from);
    app.update();
    let world = app.world_mut();
    let bones: Vec<usize> = world
        .query::<&SkinnedMesh>()
        .iter(world)
        .map(|skin| skin.joints.len())
        .collect();
    assert_eq!(bones, [2]);
    model.bind.pop();
    let refused = crate::try_on(app.world_mut(), kind, &model, || Box::new(Still));
    assert!(refused.is_err(), "a point hangs on a bone that is not there");
}

/// Nobody sees an enemy without a body, so it must not hurt anybody either.
#[test]
fn whoever_has_no_body_is_not_sent() {
    let ready = EnemyKind::RagnoTessitore;
    let start = || {
        let mut app = game(Difficulty::Medio);
        app.world_mut().resource_mut::<Ready>().0 = vec![ready];
        app
    };
    // Neither to an ancient seed, until the body is there,
    for duty in &encounters().guards {
        let mut app = start();
        let place = ground(&app, 0.0, -40.0);
        app.world_mut().resource_mut::<Realm>().places.seeds[duty.seed] = place;
        let near = ground(&app, 0.0, -5.0);
        hero(&mut app, near, 1e5);
        seconds(&mut app, 5.0);
        let guards = foes(&mut app);
        assert_eq!(guards.is_empty(), duty.kind != ready, "{:?}: {guards:?}", duty.kind);
        app.world_mut().resource_mut::<Ready>().0.push(duty.kind);
        seconds(&mut app, 5.0);
        assert!(!foes(&mut app).is_empty(), "{:?} never comes", duty.kind);
    }
    // nor in an ambush. On a platform at least one would have to fly, and nobody who flies is there.
    for (group, wait) in [(vec![ready], 0.5), (vec![EnemyKind::DroneSegatore, ready], 35.0)] {
        let is_alone = group.len() == 1;
        let mut app = start();
        let top = app.world().resource::<Realm>().solids.floors()[1].center;
        hero(&mut app, top + Vec3::new(1.5, 0.05, 0.0), 1e5);
        app.update();
        crate::ambush::call(app.world_mut(), group);
        seconds(&mut app, wait);
        let group = foes(&mut app);
        assert!(group.iter().all(|(kind, ..)| *kind == ready), "{group:?}");
        assert_eq!(group.is_empty(), is_alone);
        // An ambush of nobody is not announced.
        assert_eq!(app.world().resource::<Heard>().banners.is_empty(), is_alone);
    }
}

/// What `ts_combat` does and the stand-in does not: a blow counts double against whoever stands open and little against armour, which also keeps
/// out a stun. Both run out, and so does healing.
fn weigh(mut strikes: MessageMutator<Strike>, mut all: Query<(&mut Conditions, &mut Life), With<Foe>>) {
    for (mut conditions, mut life) in &mut all {
        if conditions.healing > 0.0 && life.now > 0.0 {
            life.now = (life.now + conditions.healing_rate * life.full * STEP_SECONDS).min(life.full);
        }
        conditions.healing = (conditions.healing - STEP_SECONDS).max(0.0);
        conditions.exposed = (conditions.exposed - STEP_SECONDS).max(0.0);
        conditions.guarded = (conditions.guarded - STEP_SECONDS).max(0.0);
    }
    for strike in strikes.read() {
        let Ok((conditions, _)) = all.get(strike.to) else {
            continue;
        };
        let is_guarded = conditions.guarded > 0.0;
        let blow = ts_rules::Blow {
            origin: ts_rules::Origin::Hero { level: 1 },
            damage: strike.damage,
            is_critical: false,
            is_exposed: conditions.exposed > 0.0,
            is_guarded,
        };
        strike.damage = ts_rules::lost_life(&blow, Difficulty::Medio);
        if is_guarded {
            strike.stun = 0.0;
        }
    }
}

/// The practice course with everything that makes openings and armour count.
pub fn fair_game() -> App {
    let mut app = game(Difficulty::Medio);
    app.add_systems(FixedUpdate, weigh.after(SimSet::Attack).before(SimSet::Damage));
    app
}

/// One enemy that hunts a hero, `apart` metres away from him on open ground.
fn duel(app: &mut App, kind: EnemyKind, apart: f32) -> (Entity, Entity) {
    let (at, from) = (ground(app, 0.0, 14.0), ground(app, 0.0, 14.0 + apart));
    let prey = hero(app, at, 1e6);
    (prey, crate::summon(app.world_mut(), kind, from, at - from))
}

pub fn mood(app: &App, foe: Entity) -> Mood {
    app.world().get::<Foe>(foe).expect("it is there").brain.mood()
}

/// The attack that has met nobody. Movements learn it, to lie on the chest or to be stuck in a trunk.
pub fn missed(app: &App, foe: Entity) -> Option<u8> {
    app.world().get::<Foe>(foe).expect("it is there").missed
}

pub fn conditions(app: &mut App, who: Entity) -> Mut<'_, Conditions> {
    app.world_mut().get_mut::<Conditions>(who).expect("it is there")
}

/// What a blow of ten costs whoever takes it now.
fn cost(app: &mut App, foe: Entity) -> f32 {
    let life = |app: &App| app.world().get::<Life>(foe).map_or(0.0, |life| life.now);
    let before = life(app);
    blow(app, foe, 10.0);
    app.update();
    before - life(app)
}

/// Everybody who stands open after a miss, and how far from the hero his attack begins.
const OPENS: [(EnemyKind, f32); 6] = [
    (EnemyKind::GiaguaroDOmbra, 7.0),
    (EnemyKind::SentinellaTrivella, 7.0),
    (EnemyKind::TrollDelleRadici, 8.0),
    (EnemyKind::PiantaCarnivora, 2.2),
    (EnemyKind::TorrettaLaser, 12.0),
    (EnemyKind::TrollDiPietra, 3.0),
];

#[test]
fn whoever_misses_stands_open_and_a_blow_costs_double_until_that_is_over() {
    for (kind, apart) in OPENS {
        let usual = if ts_ai::species(kind).armour { 4.0 } else { 10.0 };
        let mut app = fair_game();
        let (prey, foe) = duel(&mut app, kind, apart);
        // He rolls through every blow.
        conditions(&mut app, prey).untouchable = 1e6;
        seconds(&mut app, 0.1);
        assert_eq!(cost(&mut app, foe), usual, "{kind:?} before it has struck");
        let mut struck = None;
        let mut steps = 0;
        while conditions(&mut app, foe).exposed <= 0.0 {
            app.update();
            if let Mood::Strike(index) = mood(&app, foe) {
                struck = Some(index);
            }
            steps += 1;
            assert!(steps < 60 * 60, "{kind:?} never stands open");
        }
        let attack = &ts_ai::species(kind).attacks[usize::from(struck.expect("a strike"))];
        assert!(attack.exposes > 0.0, "{kind:?} stands open after {attack:?}");
        assert_eq!(missed(&app, foe), struck, "{kind:?}");
        let mut lasts = 1;
        assert_eq!(cost(&mut app, foe), 20.0, "{kind:?} stands open");
        while conditions(&mut app, foe).exposed > 0.0 {
            app.update();
            lasts += 1;
        }
        let lasts = lasts as f32 * STEP_SECONDS;
        // Longer only for whoever has run into a trunk.
        assert!(lasts > attack.exposes - 0.05, "{kind:?} is open for {lasts} s");
        assert!(
            lasts < attack.exposes + 0.05 || matches!(attack.form, ts_ai::Form::Charge { .. }),
            "{kind:?} is open for {lasts} s"
        );
        assert_eq!(cost(&mut app, foe), usual, "{kind:?} has got up again");
    }
}

#[test]
fn whoever_hits_does_not_stand_open() {
    // The others run into trunks, or strike with something else in between.
    for (kind, apart) in [(EnemyKind::TrollDelleRadici, 8.0), (EnemyKind::TorrettaLaser, 12.0)] {
        let mut app = fair_game();
        let (prey, foe) = duel(&mut app, kind, apart);
        for _ in 0..60 * 15 {
            app.update();
            assert_eq!(
                conditions(&mut app, foe).exposed,
                0.0,
                "{kind:?} stands open after a hit"
            );
            assert_eq!(missed(&app, foe), None, "{kind:?} has hit");
        }
        let life = app.world().get::<Life>(prey).map(|life| life.now);
        assert!(life.is_some_and(|life| life < 1e6), "{kind:?} does not hit him");
    }
}

#[test]
fn armour_keeps_out_a_stun_until_it_stands_open() {
    let mut app = fair_game();
    let (prey, foe) = duel(&mut app, EnemyKind::TrollDiPietra, 3.0);
    conditions(&mut app, prey).untouchable = 1e6;
    seconds(&mut app, 0.1);
    let stun = |app: &mut App| {
        app.world_mut().write_message(Strike {
            to: foe,
            by: None,
            damage: 1.0,
            harm: Harm::Blunt,
            at: Vec3::ZERO,
            push: Vec3::ZERO,
            stun: 0.5,
        });
        app.update();
        let conditions = conditions(app, foe);
        (conditions.stunned > 0.0, conditions.exposed > 0.0)
    };
    // It is stunned from the first moment in which it stands open, and not a step before.
    for step in 0..60 * 60 {
        let (is_stunned, is_open) = stun(&mut app);
        assert_eq!(is_stunned, is_open, "in step {step}");
        if is_open {
            return;
        }
    }
    panic!("it never stands open");
}

#[test]
fn nobody_staggers_who_comes_out_of_the_ground() {
    let mut app = game(Difficulty::Medio);
    let (_, foe) = duel(&mut app, EnemyKind::TrollDelleRadici, 8.0);
    seconds(&mut app, 0.3);
    let hit = |app: &mut App| {
        blow(app, foe, 60.0);
        app.update();
        app.update();
        app.world().get::<Act>(foe).and_then(|act| act.deed)
    };
    assert_eq!((mood(&app, foe), hit(&mut app)), (Mood::Rise, None));
    assert_eq!(mood(&app, foe), Mood::Rise, "a blow has interrupted it");
    seconds(&mut app, 1.1);
    assert_eq!(hit(&mut app), Some(Deed::Stagger));
}

/// Lets an ambush of these come. Returns where everybody is as soon as they are there, with the distance to the hero.
fn ambushed(app: &mut App, group: Vec<EnemyKind>) -> Vec<(EnemyKind, f32, Mood)> {
    app.world_mut().resource_mut::<Ready>().0 = EnemyKind::ALL.to_vec();
    let at = ground(app, 0.0, 14.0);
    hero(app, at, 1e6);
    app.update();
    crate::ambush::call(app.world_mut(), group);
    let mut steps = 0;
    while foes(app).is_empty() {
        app.update();
        steps += 1;
        assert!(steps < 60 * 10, "nobody comes");
    }
    let world = app.world_mut();
    let mut foes = world.query::<(&Foe, &Body)>();
    foes.iter(world)
        .map(|(foe, body)| (foe.kind, body.mover.feet.distance(at), foe.brain.mood()))
        .collect()
}

#[test]
fn whoever_comes_out_of_the_ground_does_so_around_the_hero() {
    for (kind, ring) in [
        (EnemyKind::TrollDelleRadici, 6.0..=10.0),
        (EnemyKind::PiantaCarnivora, 5.0..=8.0),
        (EnemyKind::TorrettaLaser, 12.0..=20.0),
    ] {
        for seed in 0..12 {
            let mut app = game(Difficulty::Medio);
            app.world_mut().resource_mut::<Game>().0.seed = seed;
            switch(&mut app, AppState::MainMenu);
            switch(&mut app, AppState::InGame);
            let group = ambushed(&mut app, vec![kind, EnemyKind::RagnoTessitore]);
            assert_eq!(app.world().resource::<Heard>().banners, ["avviso-imboscata"]);
            let [(riser, near, Mood::Rise), (spider, far, _)] = group[..] else {
                panic!("{group:?}");
            };
            assert_eq!((riser, spider), (kind, EnemyKind::RagnoTessitore));
            // A little farther if a trunk is in the way.
            assert!(
                (ring.start() - 0.3..ring.end() + 3.0).contains(&near),
                "{kind:?} {near} m away"
            );
            assert!(far > 13.0, "the spider comes out of hiding, {far} m away");
        }
    }
    // Nobody has to look for a hiding place if all of them come from below.
    let mut app = game(Difficulty::Medio);
    assert_eq!(ambushed(&mut app, vec![EnemyKind::TrollDelleRadici]).len(), 1);
}

/// With everything as the player has it: the files, the director, his level.
#[test]
fn the_jaguar_comes_from_level_three_on() {
    let jaguar = EnemyKind::GiaguaroDOmbra;
    let mut app = shown_game();
    assert!(app.world().resource::<Ready>().0.contains(&jaguar), "it has no body");
    let start = ground(&app, 0.0, 14.0);
    hero(&mut app, start, 1e9);
    // In how many of the first ambushes, until that is enough.
    let mut comes = |(level, most, enough): (u32, u64, usize)| {
        (0..most)
            .filter(|round| {
                let mut game = app.world_mut().resource_mut::<Game>();
                // Here ambushes come soonest, and most of them at once.
                game.0.difficulty = Difficulty::Difficile;
                game.0.level = level;
                game.0.seed = round + 100 * u64::from(level);
                switch(&mut app, AppState::MainMenu);
                switch(&mut app, AppState::InGame);
                let mut steps = 0;
                while foes(&mut app).is_empty() {
                    app.update();
                    steps += 1;
                    assert!(steps < 60 * 200, "nobody comes at level {level}");
                }
                foes(&mut app).iter().any(|(kind, ..)| *kind == jaguar)
            })
            .take(enough)
            .count()
    };
    assert_eq!([(1, 5, 1), (2, 5, 1)].map(&mut comes), [0, 0]);
    assert_eq!([(3, 12, 2), (5, 12, 2)].map(&mut comes), [2, 2]);
}

#[test]
fn nobody_is_ambushed_in_the_village() {
    let mut app = game(Difficulty::Difficile);
    let start = ground(&app, 0.0, 8.0);
    let refuge = ts_contracts::Landmark {
        name: "luogo-villaggio",
        center: start,
        radius: 15.0,
    };
    app.world_mut().resource_mut::<Realm>().places.landmarks = vec![refuge];
    let prey = hero(&mut app, start, 1e6);
    let wait = 1.6 * ts_rules::trial(Difficulty::Difficile).calm + 45.0;
    seconds(&mut app, wait);
    assert!(foes(&mut app).is_empty(), "attacked in the village");
    let outside = ground(&app, 0.0, -20.0);
    if let Some(mut body) = app.world_mut().get_mut::<Body>(prey) {
        body.teleport(outside, 0.0);
    }
    seconds(&mut app, wait);
    assert!(!foes(&mut app).is_empty(), "nobody comes outside either");
}

#[test]
fn one_guard_is_a_leader_except_on_facile() {
    // Not before his kind also attacks in the forest.
    for (seed, leader) in [(1, EnemyKind::SentinellaTrivella), (2, EnemyKind::GiaguaroDOmbra)] {
        for (difficulty, level) in Difficulty::ALL.iter().flat_map(|one| [(*one, 2), (*one, 3)]) {
            let mut app = game(difficulty);
            app.world_mut().resource_mut::<Ready>().0.push(leader);
            app.world_mut().resource_mut::<Game>().0.level = level;
            let place = ground(&app, 0.0, -40.0);
            app.world_mut().resource_mut::<Realm>().places.seeds[seed] = place;
            let near = ground(&app, 0.0, -5.0);
            hero(&mut app, near, 1e6);
            seconds(&mut app, 0.5);
            let guards = foes(&mut app);
            assert!(belongs(seed, difficulty, guards.len()), "{difficulty:?}: {guards:?}");
            let leaders = guards.iter().filter(|(kind, ..)| *kind == leader).count();
            let leads = difficulty != Difficulty::Facile && level == 3;
            assert_eq!(leaders, usize::from(leads), "{difficulty:?}, level {level}: {guards:?}");
        }
    }
}

/// The practice course with pictures, after loading.
fn shown_game() -> App {
    let mut app = loading(AssetSourceBuilder::platform_default(ASSETS, None));
    app.add_systems(FixedUpdate, weigh.after(SimSet::Attack).before(SimSet::Damage));
    load(&mut app);
    let places = &mut app.world_mut().resource_mut::<Realm>().places;
    places.seeds = [Vec3::splat(1e4); 3];
    places.altars.clear();
    places.landmarks.clear();
    switch(&mut app, AppState::InGame);
    app
}

fn sight(app: &App, foe: Entity) -> crate::looks::Seen {
    crate::looks::seen(app.world(), foe).expect("it is dressed")
}

#[test]
fn the_azure_star_is_seen_exactly_as_long_as_a_blow_counts_double() {
    for (kind, apart) in [(EnemyKind::TrollDelleRadici, 8.0), (EnemyKind::GiaguaroDOmbra, 7.0)] {
        let mut app = shown_game();
        let (prey, foe) = duel(&mut app, kind, apart);
        conditions(&mut app, prey).untouchable = 1e6;
        let (mut shone, mut warned) = (0, 0);
        let mut costs: Vec<((u32, u32), bool, f32)> = Vec::new();
        for step in 0..60 * 25 {
            app.update();
            let (star, left) = (sight(&app, foe), conditions(&mut app, foe).exposed);
            assert_eq!(star.opening, left > 0.0, "{kind:?} in step {step}, for {left} s more");
            assert_eq!(
                star.warning,
                matches!(mood(&app, foe), Mood::Windup(_)),
                "{kind:?} in step {step}"
            );
            shone += u32::from(star.opening);
            warned += u32::from(star.warning);
            // Two blows with the star and two without it.
            let is_time = (shone == 20 || shone == 50 || warned == 20 || warned == 50) && costs.len() < 4;
            if is_time && costs.last().is_none_or(|(last, ..)| *last != (shone, warned)) {
                let cost = cost(&mut app, foe);
                costs.push(((shone, warned), star.opening, cost));
            }
        }
        let costs: Vec<(bool, f32)> = costs.into_iter().map(|(_, star, cost)| (star, cost)).collect();
        let wanted = [(false, 10.0), (false, 10.0), (true, 20.0), (true, 20.0)];
        assert_eq!(costs, wanted, "{kind:?}");
    }
}

/// How a jaguar looks in the middle of its recoveries: the lowest and the highest place of its chest in metres, how far the balls of its feet are
/// above the ground below them, and how bright its eyes are, from the dimmest to the brightest.
#[derive(Debug)]
struct Recovers {
    chest: (f32, f32),
    feet: (f32, f32),
    eyes: (f32, f32),
}

/// The same when the screen shows so many pictures a second. The leaps go into the air, or they meet the hero.
fn recovers(rate: u32, misses: bool) -> Recovers {
    /// Bones of the jaguar.
    const CHEST: usize = 2;
    const FEET: [usize; 4] = [18, 23, 27, 31];
    let mut app = shown_game();
    let (prey, foe) = duel(&mut app, EnemyKind::GiaguaroDOmbra, 7.0);
    if misses {
        conditions(&mut app, prey).untouchable = 1e6;
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / f64::from(rate),
    )));
    let none = (f32::MAX, f32::MIN);
    let mut seen = Recovers {
        chest: none,
        feet: none,
        eyes: none,
    };
    let mut leaps = false;
    for _ in 0..rate * 25 {
        app.update();
        let brain = &app.world().get::<Foe>(foe).expect("it is there").brain;
        if let Mood::Strike(index) = brain.mood() {
            leaps = index == 0;
        }
        let is_time = leaps && brain.mood() == Mood::Recover && (0.4..0.79).contains(&brain.share());
        if !is_time || (conditions(&mut app, foe).exposed > 0.0) != misses {
            continue;
        }
        let glow = sight(&app, foe).glow;
        let world = app.world_mut();
        let skin = world
            .query::<&SkinnedMesh>()
            .single(world)
            .expect("there is one of them");
        let [chest, feet @ ..] = [CHEST, FEET[0], FEET[1], FEET[2], FEET[3]].map(|bone| skin.joints[bone]);
        let place = *world.get::<Transform>(foe).expect("it is there");
        let at = |bone: Entity| world.get::<Transform>(bone).expect("a bone").translation;
        let chest = at(chest).y;
        let feet = feet.map(|foot| place * at(foot));
        let solids = &world.resource::<Realm>().solids;
        let feet = feet.map(|foot| foot.y - solids.ground(foot.x, foot.z));
        let note = |(low, high): &mut (f32, f32), now: f32| (*low, *high) = (low.min(now), high.max(now));
        note(&mut seen.chest, chest);
        note(&mut seen.eyes, glow);
        for foot in feet {
            note(&mut seen.feet, foot);
        }
    }
    assert!(seen.chest != none, "no such leap at {rate} pictures a second");
    seen
}

/// The rules go on in steps of a sixtieth of a second, however many pictures a screen shows: fewer on a slow device, 90, 120 or 144 on many
/// phones and screens.
const SCREENS: [u32; 9] = [30, 40, 45, 58, 60, 75, 90, 120, 144];

/// The chest on the ground and the dim eyes are how a player sees that the leap has missed.
#[test]
fn a_missed_leap_ends_on_the_chest_on_every_screen() {
    let usual = recovers(60, true).chest.1;
    let seen = SCREENS.map(|rate| (rate, recovers(rate, true)));
    println!("up to {usual:.3} m at 60 pictures a second, {seen:.3?}");
    let is_wrong = |seen: &Recovers| seen.chest.1 > usual + 0.02 || seen.eyes.1 > 0.6 || seen.feet.0 < 0.02;
    let wrong: Vec<_> = seen.iter().filter(|(_, seen)| is_wrong(seen)).collect();
    assert!(
        usual < 0.45 && wrong.is_empty(),
        "the chest is at {usual:.2} m at most at 60 pictures a second. What is wrong (lowest, highest): {wrong:.2?}"
    );
}

#[test]
fn after_a_leap_that_has_hit_the_jaguar_stays_on_its_feet_on_every_screen() {
    let seen = SCREENS.map(|rate| (rate, recovers(rate, false)));
    println!("{seen:.3?}");
    let is_wrong = |seen: &Recovers| seen.chest.0 < 0.6 || seen.eyes.0 < 0.7 || seen.feet.0 < 0.02;
    let wrong: Vec<_> = seen.iter().filter(|(_, seen)| is_wrong(seen)).collect();
    assert!(wrong.is_empty(), "pictures a second, and what they show: {wrong:.2?}");
}

/// How often a heavy sound was heard.
#[derive(Resource, Default)]
struct Thuds(usize);

#[test]
fn whoever_falls_shakes_the_ground_once_on_every_screen() {
    let mut app = shown_game();
    app.init_resource::<Thuds>().add_systems(
        Last,
        |mut thuds: ResMut<Thuds>, mut sounds: MessageReader<PlaySound>| {
            thuds.0 += sounds.read().filter(|sound| sound.sound == Sound::Land).count();
        },
    );
    let at = ground(&app, 0.0, 14.0);
    hero(&mut app, at, 1e9);
    let mut wrong = Vec::new();
    for kind in BODIES {
        for rate in SCREENS {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / f64::from(rate),
            )));
            let from = ground(&app, 0.0, 26.0);
            let foe = crate::summon(app.world_mut(), kind, from, at - from);
            let play = |app: &mut App, seconds: f32| (0..(seconds * rate as f32) as u32).for_each(|_| app.update());
            play(&mut app, 0.3 + emerges(kind));
            blow(&mut app, foe, 1e6);
            app.world_mut().resource_mut::<Thuds>().0 = 0;
            play(&mut app, 1.8);
            assert!(app.world().get::<Foe>(foe).is_some_and(Foe::is_down), "{kind:?} stands");
            let thuds = app.world().resource::<Thuds>().0;
            if thuds != 1 {
                wrong.push((kind, rate, thuds));
            }
            app.world_mut().despawn(foe);
        }
    }
    assert!(wrong.is_empty(), "who, pictures a second, how often: {wrong:?}");
}

/// Every lit corner of rings and rays, in the world.
fn dangers(app: &mut App) -> Vec<Vec3> {
    let world = app.world_mut();
    let mut drawn = world.query_filtered::<(&Mesh3d, &Transform), With<crate::looks::Dangers>>();
    let Some((mesh, place)) = drawn.iter(world).next() else {
        return Vec::new();
    };
    let mesh = world.resource::<Assets<Mesh>>().get(mesh).expect("a mesh");
    let of = |what| match mesh.attribute(what) {
        Some(bevy::mesh::VertexAttributeValues::Float32x3(all)) => all.clone(),
        _ => panic!("no places"),
    };
    let Some(bevy::mesh::VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else {
        panic!("no colours");
    };
    let places = of(Mesh::ATTRIBUTE_POSITION).into_iter().zip(colors);
    places
        .filter(|(_, light)| light[0] > 0.0)
        .map(|(at, _)| place.translation + Vec3::from_array(at))
        .collect()
}

#[test]
fn ring_and_ray_lie_where_the_brain_has_its_mark() {
    for (kind, apart) in [(EnemyKind::TrollDelleRadici, 9.0), (EnemyKind::TorrettaLaser, 12.0)] {
        let mut app = shown_game();
        let (_, foe) = duel(&mut app, kind, apart);
        // He walks, so the mark follows him.
        app.world_mut().resource_mut::<Errand>().go = Vec3::X * 1.5;
        let (mut marks, mut fixed) = (Vec::new(), None);
        for step in 0..60 * 9 {
            app.update();
            let lit = dangers(&mut app);
            let brain = &app.world().get::<Foe>(foe).expect("it is there").brain;
            let (mark, mood, share) = (brain.mark(), brain.mood(), brain.share());
            let form = match mood {
                Mood::Windup(index) | Mood::Strike(index) => brain.species().attacks[usize::from(index)].form,
                _ => {
                    assert!(lit.is_empty(), "{kind:?} in step {step}: something is left in {mood:?}");
                    fixed = None;
                    continue;
                }
            };
            let mark = mark.expect("a warning has a mark");
            match form {
                ts_ai::Form::Erupt { radius, .. } => {
                    let far = lit
                        .iter()
                        .map(|at| (at - mark).with_y(0.0).length())
                        .fold(0.0, f32::max);
                    assert!((far - radius).abs() < 0.25, "{far} m from the mark in step {step}");
                    let middle = lit.iter().sum::<Vec3>() / lit.len() as f32;
                    assert!(
                        (middle - mark).with_y(0.0).length() < 0.1,
                        "around {middle}, not {mark}"
                    );
                    let solids = &app.world().resource::<Realm>().solids;
                    let low = lit
                        .iter()
                        .map(|at| at.y - solids.ground(at.x, at.z))
                        .fold(f32::MAX, f32::min);
                    assert!((-0.02..0.2).contains(&low), "{low} m over the ground");
                }
                ts_ai::Form::Beam { .. } => {
                    let feet = app.world().get::<Transform>(foe).expect("it is there").translation;
                    let near = |place: Vec3| lit.iter().map(|at| at.distance(place)).fold(f32::MAX, f32::min);
                    assert!(
                        near(mark) < 0.01,
                        "it ends {} m from the mark in step {step}",
                        near(mark)
                    );
                    assert!(near(feet) < 2.0, "it begins {} m from the enemy", near(feet));
                }
                _ => {
                    assert!(lit.is_empty(), "{kind:?} draws a ring for {form:?}");
                    continue;
                }
            }
            // From 80 % of the warning on it stands still.
            if matches!(mood, Mood::Strike(_)) || share > 0.82 {
                assert_eq!(*fixed.get_or_insert(mark), mark, "it still follows him in step {step}");
            }
            marks.push(mark);
        }
        assert!(marks.len() > 60, "{kind:?} did not warn");
        assert!(
            marks.iter().any(|mark| mark.distance(marks[0]) > 0.5),
            "it never followed him"
        );
    }
}

#[test]
fn the_jaguar_prowls_in_a_veil_that_is_gone_before_it_strikes() {
    let mut app = shown_game();
    let (_, foe) = duel(&mut app, EnemyKind::GiaguaroDOmbra, 14.0);
    let (mut same, mut last, mut prowled, mut struck) = (0, false, 0, 0);
    for step in 0..60 * 20 {
        app.update();
        let foe_now = app.world().get::<Foe>(foe).expect("it is there");
        let (fades, mood) = (foe_now.plan.fades, foe_now.brain.mood());
        same = if fades == last { same + 1 } else { 0 };
        last = fades;
        let holes = sight(&app, foe).holes;
        if same > 18 {
            let wanted = if fades { 0.45 } else { 0.0 };
            assert!((holes - wanted).abs() < 0.001, "{holes} in {mood:?} in step {step}");
            prowled += u32::from(fades);
        }
        if let Mood::Strike(_) = mood {
            assert_eq!(holes, 0.0, "it strikes out of the veil in step {step}");
            struck += 1;
        }
    }
    assert!(
        prowled > 60 && struck > 10,
        "{prowled} steps in the veil, {struck} strikes"
    );
}

#[test]
fn whoever_comes_out_of_the_ground_is_not_seen_at_first_and_stands_on_it_in_the_end() {
    let mut app = shown_game();
    let (_, foe) = duel(&mut app, EnemyKind::TrollDelleRadici, 8.0);
    app.update();
    let mut last = sight(&app, foe).bones.1;
    assert!(last < -0.3, "its topmost bone is {last} m over the ground");
    let mut steps = 0;
    while mood(&app, foe) == Mood::Rise {
        app.update();
        let high = sight(&app, foe).bones.1;
        assert!(high > last - 0.05, "it sinks back in step {steps}");
        last = high;
        steps += 1;
    }
    assert!((60..80).contains(&steps), "it comes for {steps} steps");
    let bones = sight(&app, foe).bones;
    assert!(bones.0 > -0.1 && bones.1 > 1.2, "it stands in the ground: {bones:?}");
}

#[test]
fn roots_break_out_where_the_ring_was_and_sink_back() {
    let mut app = shown_game();
    let (_, foe) = duel(&mut app, EnemyKind::TrollDelleRadici, 8.0);
    let mut most = 0;
    let mut steps = 0;
    // Until the first strike is over.
    while !matches!(mood(&app, foe), Mood::Strike(_)) {
        app.update();
        steps += 1;
        assert!(steps < 60 * 30, "it never strikes");
    }
    let before = drawn(&mut app).0;
    while matches!(mood(&app, foe), Mood::Strike(_)) {
        app.update();
        most = most.max(drawn(&mut app).0);
    }
    assert_eq!(most, before + 1, "one mesh of roots");
    app.world_mut().despawn(foe);
    seconds(&mut app, 1.5);
    assert_eq!(drawn(&mut app), (0, 0), "something is left");
}

/// How long a step takes with six enemies around the hero, alone and with their poses and signs. Only for looking at:
/// `cargo test -- --ignored --nocapture cost`.
#[test]
#[ignore = "prints a time, proves nothing"]
fn cost_of_a_step() {
    for kind in std::iter::once(None).chain(TRIED.map(Some)) {
        for is_shown in [false, true] {
            let mut app = if is_shown {
                shown_game()
            } else {
                game(Difficulty::Medio)
            };
            let at = ground(&app, 0.0, 14.0);
            hero(&mut app, at, 1e9);
            for (kind, i) in kind.iter().flat_map(|kind| (0..6).map(move |i| (*kind, i))) {
                let from = ground(&app, 5.0 * i as f32 - 12.0, 27.0);
                crate::summon(app.world_mut(), kind, from, at - from);
            }
            seconds(&mut app, 2.0);
            let mut times: Vec<f32> = (0..1200)
                .map(|_| {
                    let start = std::time::Instant::now();
                    app.update();
                    1e3 * start.elapsed().as_secs_f32()
                })
                .collect();
            times.sort_by(f32::total_cmp);
            let who = kind.map_or("nobody".to_owned(), |kind| format!("six of {kind:?}"));
            println!(
                "{who}, with pictures: {is_shown}: {:.3} ms, one in a hundred over {:.3} ms",
                times[600], times[1188]
            );
        }
    }
}
