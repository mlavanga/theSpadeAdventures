//! Whole fights on the practice course, without a window.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::state::state::FreelyMutableState;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_ai::encounters;
use ts_collision::{Nearby, Solids};
use ts_contracts::{
    Act, AppState, Banner, Body, Conditions, ContractsPlugin, Deed, Defeat, Effect, Enemy, Game, Harm, Life, Realm,
    Respawn, Strike, course,
};
use ts_contracts::{Burst, Phase};
use ts_core::{Difficulty, EnemyKind, HeroId, Progress, Rng};

use crate::foes::Foe;
use crate::shots::Missile;
use crate::stand_in::{self, Errand};

/// Everything that was said during a test.
#[derive(Resource, Default)]
struct Heard {
    banners: Vec<&'static str>,
    vanished: usize,
    defeated: usize,
}

fn game(difficulty: Difficulty) -> App {
    let mut app = App::new();
    app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin))
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .init_resource::<Heard>()
        .add_systems(
            Update,
            |mut heard: ResMut<Heard>,
             mut banners: MessageReader<Banner>,
             mut bursts: MessageReader<Burst>,
             mut defeats: MessageReader<Defeat>| {
                heard.banners.extend(banners.read().map(|banner| banner.text));
                heard.vanished += bursts.read().filter(|burst| burst.effect == Effect::Vanish).count();
                heard.defeated += defeats.read().count();
            },
        );
    crate::rules(&mut app);
    stand_in::build(&mut app);
    let (mut realm, vines) = course();
    // Out of the way: seeds and altars have tests of their own.
    realm.places.seeds = [Vec3::splat(1e4); 3];
    realm.places.altars.clear();
    app.insert_resource(realm)
        .insert_resource(vines)
        .insert_resource(Game(Progress::new(HeroId::Ambra, difficulty, 1)));
    app.finish();
    app.cleanup();
    app.update();
    switch(&mut app, AppState::InGame);
    app
}

fn switch<S: FreelyMutableState>(app: &mut App, state: S) {
    app.world_mut().resource_mut::<NextState<S>>().set(state);
    app.update();
}

fn seconds(app: &mut App, seconds: f32) {
    (0..(seconds * 60.0) as u32).for_each(|_| app.update());
}

fn hero(app: &mut App, at: Vec3, life: f32) -> Entity {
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
    for kind in EnemyKind::ALL {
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
    for kind in EnemyKind::ALL {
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
    let mut rng = Rng::new(5, "ambushes");
    for round in 0..40 {
        let mut app = game(Difficulty::Medio);
        let (at, look) = hidden_pair(&app.world().resource::<Realm>().solids, &mut rng, 25.0);
        let prey = hero(&mut app, at, 1e5);
        if let Some(mut body) = app.world_mut().get_mut::<Body>(prey) {
            body.turn_to(look - at, std::f32::consts::PI);
        }
        app.update();
        crate::ambush::call(app.world_mut(), EnemyKind::ALL.to_vec());
        let mut known = Vec::new();
        for _ in 0..5 * 60 {
            app.update();
            assert_eq!(seen(&mut app, prey, &mut known), [], "round {round}");
            if !known.is_empty() {
                break;
            }
        }
        assert_eq!(known.len(), EnemyKind::ALL.len(), "round {round}");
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
    assert!((2..=3).contains(&guards), "{guards} guards");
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
    for (seed, kind) in [
        (0, EnemyKind::TrollDiFango),
        (1, EnemyKind::DroneSegatore),
        (2, EnemyKind::RagnoTessitore),
    ] {
        let mut app = game(Difficulty::Facile);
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
        assert!((2..=3).contains(&guards.len()), "{guards:?}");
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

        let mut app = game(Difficulty::Facile);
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
            let mut rest = Rest::new(seed, Difficulty::ALL[round % 3]);
            for is_defeated in [false, true] {
                let what = format!("seed {seed}, round {round}, after a defeat: {is_defeated}");
                rest.begin(is_defeated, 2 * round as u64 + u64::from(is_defeated));
                assert!(!rest.is_hurt_within(20), "{what}: hurt while he stands at the altar");
                for side in [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z] {
                    rest.run(rest.altar + 4.0 * side);
                }
                assert!(!rest.is_hurt(), "{what}: hurt while he runs around the altar");
                let guards = rest.guards();
                assert!((2..=3).contains(&guards.len()), "{what}: {guards:?}");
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

fn blow(app: &mut App, foe: Entity, damage: f32) {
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
    for kind in EnemyKind::ALL {
        let mut app = game(Difficulty::Medio);
        let (at, from) = (ground(&app, 0.0, 14.0), ground(&app, 3.0, 26.0));
        hero(&mut app, at, 1e5);
        let foe = crate::summon(app.world_mut(), *kind, from, at - from);
        seconds(&mut app, 0.2);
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

#[test]
fn everything_is_prepared_while_loading_and_dressed_in_the_game() {
    use bevy::asset::AssetPlugin;
    use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
    use ts_contracts::{Loading, MainCamera};

    let mut app = App::new();
    app.add_plugins((TimePlugin, StatesPlugin, AssetPlugin::default(), ContractsPlugin))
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
    let count = |app: &mut App| {
        let world = app.world_mut();
        (
            world.query::<&Mesh3d>().iter(world).count(),
            world.query::<&SkinnedMesh>().iter(world).count(),
        )
    };
    let mut frames = 0;
    while !app.world().resource::<Loading>().is_done() {
        app.update();
        frames += 1;
        assert!(frames < 100, "loading never ends");
    }
    // One specimen as it lives and one as it dissolves, and what they throw.
    let kinds = EnemyKind::ALL.len();
    assert_eq!(count(&mut app).1, 2 * kinds);
    app.update();
    app.update();
    assert_eq!(count(&mut app), (0, 0), "specimens are left");

    switch(&mut app, AppState::InGame);
    let at = ground(&app, 0.0, 14.0);
    hero(&mut app, at, 1e9);
    for (i, kind) in EnemyKind::ALL.iter().enumerate() {
        let from = ground(&app, 4.0 * i as f32 - 4.0, 24.0);
        crate::summon(app.world_mut(), *kind, from, at - from);
    }
    seconds(&mut app, 8.0);
    assert_eq!(count(&mut app).1, kinds);
    let all: Vec<Entity> = {
        let world = app.world_mut();
        world.query_filtered::<Entity, With<Foe>>().iter(world).collect()
    };
    for foe in all {
        blow(&mut app, foe, 1e4);
    }
    seconds(&mut app, 4.0);
    assert_eq!(count(&mut app).1, 0, "the fallen are still drawn");
    seconds(&mut app, crate::shots::Trace::LASTS + 3.0);
    assert_eq!(count(&mut app), (0, 0), "mud and webs stay for ever");
}

/// The simple player of plan 5.6: goes to the nearest enemy, strikes as fast as twin blades do, and dodges some of the attacks. It
/// has neither powers nor levels.
#[derive(Resource)]
struct Script {
    rng: Rng,
    /// How many of the attacks it dodges, from 0 to 1.
    skill: f32,
    /// Seconds until the next blow, and that are left of a dodge.
    blow: f32,
    dodge: f32,
    aside: Vec3,
    life: f32,
    /// Those whose warning has been seen.
    seen: Vec<Entity>,
}

fn play(
    mut script: ResMut<Script>,
    mut errand: ResMut<Errand>,
    mut heroes: Query<(&Body, &Life, &mut Conditions), With<ts_contracts::Hero>>,
    enemies: Query<(Entity, &Body, &Act), With<Enemy>>,
    mut strikes: MessageWriter<Strike>,
) {
    let Ok((body, life, mut conditions)) = heroes.single_mut() else {
        return;
    };
    let script = &mut *script;
    if script.life - life.now >= 0.15 * life.full {
        script.blow = script.blow.max(0.5);
    }
    script.life = life.now;
    script.blow -= ts_collision::STEP_SECONDS;
    script.dodge -= ts_collision::STEP_SECONDS;
    let feet = body.mover.feet;
    for (enemy, other, act) in &enemies {
        let is_coming = act.deed == Some(Deed::Windup) && act.share() > 0.8;
        if !is_coming {
            script
                .seen
                .retain(|seen| *seen != enemy || act.deed == Some(Deed::Windup));
        } else if !script.seen.contains(&enemy) && other.mover.feet.distance(feet) < 9.0 {
            script.seen.push(enemy);
            if script.rng.chance(script.skill) && script.dodge <= 0.0 {
                script.dodge = 0.4;
                let side = if script.rng.chance(0.5) { 1.0 } else { -1.0 };
                script.aside = (feet - other.mover.feet)
                    .with_y(0.0)
                    .normalize_or(Vec3::X)
                    .cross(Vec3::Y)
                    * side;
                conditions.untouchable = 0.3;
            }
        }
    }
    if script.dodge > 0.0 {
        errand.go = script.aside * 9.0;
        return;
    }
    let apart = |other: &Body| other.mover.feet.distance(feet);
    let Some((enemy, other, _)) = enemies.iter().min_by(|a, b| apart(a.1).total_cmp(&apart(b.1))) else {
        errand.go = Vec3::ZERO;
        return;
    };
    let way = (other.mover.feet - feet).with_y(0.0);
    let is_near = way.length() < 1.5 + other.mover.shape.radius;
    errand.go = if is_near {
        Vec3::ZERO
    } else {
        way.normalize_or_zero() * 5.5 * conditions.pace()
    };
    if is_near && script.blow <= 0.0 && conditions.stunned <= 0.0 {
        script.blow = 0.37;
        strikes.write(Strike {
            to: enemy,
            by: None,
            damage: 7.2,
            harm: Harm::Blade,
            at: other.mover.center(),
            push: way.normalize_or_zero() * 1.5,
            stun: 0.0,
        });
    }
}

/// How often the simple player survives an ambush. Plan 5.6: at least 95 % on Facile, 70 to 90 % on Medio, 40 to 70 % on Difficile.
/// Takes a while: `cargo test -p ts_enemies -- --ignored --nocapture balance`.
#[test]
#[ignore = "prints numbers for whoever changes the data"]
fn balance_of_an_ambush() {
    let fights = |difficulty: Difficulty, skill: f32| {
        let trial = ts_rules::trial(difficulty);
        let mut rng = Rng::new(21, "balance");
        const FIGHTS: usize = 60;
        let (mut won, mut left, mut lasted) = (0, 0.0, 0.0);
        for fight in 0..FIGHTS {
            let mut app = game(difficulty);
            app.insert_resource(TimeUpdateStrategy::FixedTimesteps(4))
                .insert_resource(Script {
                    rng: Rng::new(fight as u64, "script"),
                    skill,
                    blow: 0.0,
                    dodge: 0.0,
                    aside: Vec3::X,
                    life: 0.0,
                    seen: Vec::new(),
                })
                .add_systems(FixedUpdate, play.in_set(ts_contracts::SimSet::Intent));
            let at = ground(&app, 0.0, 14.0);
            // The difficulty makes blows harder, which is the same as less life.
            let life = 100.0 / trial.enemy_damage;
            let prey = hero(&mut app, at, life);
            let count = trial.group.0 + rng.below((trial.group.1 - trial.group.0 + 1) as usize) as u32;
            for _ in 0..count {
                let kind = EnemyKind::ALL[rng.below(EnemyKind::ALL.len())];
                let from = at + rng.heading() * rng.range(12.0, 18.0);
                let from = ground(&app, from.x, from.z);
                crate::summon(app.world_mut(), kind, from, at - from);
            }
            let mut time = 0.0;
            let now = loop {
                app.update();
                time += 4.0 / 60.0;
                let now = app.world().get::<Life>(prey).map_or(0.0, |life| life.now);
                let world = app.world_mut();
                if now <= 0.0 || time > 120.0 || world.query::<&Enemy>().iter(world).next().is_none() {
                    break now;
                }
            };
            won += usize::from(now > 0.0);
            left += now / life;
            lasted += time;
        }
        let each = |sum: f32| sum / FIGHTS as f32;
        println!(
            "{difficulty:?}, dodges {:.0} %: wins {:.0} %, {:.0} % of the life is left, {:.0} s",
            100.0 * skill,
            100.0 * each(won as f32),
            100.0 * each(left),
            each(lasted)
        );
    };
    std::thread::scope(|scope| {
        for difficulty in Difficulty::ALL {
            scope.spawn(|| [0.5, 0.75].map(|skill| fights(*difficulty, skill)));
        }
    });
}

/// How long a step takes with this many enemies around the hero. Only for looking at: `cargo test -- --ignored --nocapture cost`.
#[test]
#[ignore = "prints a time, proves nothing"]
fn cost_of_a_step() {
    for (count, kind) in [
        (0, None),
        (6, Some(EnemyKind::RagnoTessitore)),
        (6, Some(EnemyKind::DroneSegatore)),
        (6, Some(EnemyKind::TrollDiFango)),
    ] {
        let mut app = game(Difficulty::Medio);
        let at = ground(&app, 0.0, 14.0);
        hero(&mut app, at, 1e9);
        for i in 0..count {
            let from = ground(&app, 5.0 * i as f32 - 12.0, 27.0);
            crate::summon(
                app.world_mut(),
                kind.unwrap_or(EnemyKind::TrollDiFango),
                from,
                at - from,
            );
        }
        seconds(&mut app, 2.0);
        let start = std::time::Instant::now();
        let mut longest = 0.0_f32;
        for _ in 0..1200 {
            let one = std::time::Instant::now();
            app.update();
            longest = longest.max(one.elapsed().as_secs_f32());
        }
        println!(
            "{count} of {kind:?}: {:.3} ms, longest {:.2} ms",
            start.elapsed().as_secs_f32() / 1.2,
            1e3 * longest
        );
    }
}
