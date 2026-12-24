//! What the display shows, without a window and without a graphics card.

use bevy::asset::AssetPlugin;
use bevy::image::ImagePlugin;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_contracts::{
    Banner, ContractsPlugin, Enemy, Energy, Game, Hero, Life, MainAction, MainCamera, Recharge, Saving, Target, course,
};
use ts_core::{Difficulty, EnemyKind, HeroId, Progress};

use super::*;

struct Test(App);

impl Test {
    fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((
            TimePlugin,
            StatesPlugin,
            AssetPlugin::default(),
            ImagePlugin::default(),
            TransformPlugin,
            ContractsPlugin,
        ))
        .init_asset::<Font>()
        .add_plugins(HudPlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs(1) / 60,
        ));
        let (realm, vines) = course();
        let start = realm.places.start;
        app.insert_resource(realm)
            .insert_resource(vines)
            .insert_resource(Game(Progress::new(HeroId::Toro, Difficulty::Facile, 1)));
        app.world_mut().spawn((MainCamera, Transform::from_translation(start)));
        app.world_mut().spawn((
            Hero {
                id: HeroId::Toro,
                held: 0,
            },
            Life {
                now: 150.0,
                full: 150.0,
            },
            Energy { now: 80.0, full: 80.0 },
            Recharge::default(),
            Transform::from_translation(start + Vec3::X * 40.0),
        ));
        app.finish();
        app.cleanup();
        let mut test = Self(app);
        // Loading ends by itself.
        test.play(0.5);
        test.go(AppState::InGame);
        test
    }

    fn play(&mut self, seconds: f32) {
        for _ in 0..(seconds * 60.0).ceil() as u32 {
            self.0.update();
        }
    }

    fn go<S: bevy::state::state::FreelyMutableState>(&mut self, state: S) {
        self.0.world_mut().resource_mut::<NextState<S>>().set(state);
        self.play(0.1);
    }

    fn set<R: Resource<Mutability = bevy::ecs::component::Mutable>>(&mut self, value: R) {
        *self.0.world_mut().resource_mut::<R>() = value;
        self.play(0.1);
    }

    /// Whether the words are on the screen, as far as visibility decides it.
    fn shows(&mut self, words: &str) -> bool {
        let world = self.0.world_mut();
        let mut texts = world.query::<(Entity, &Text)>();
        let found: Vec<Entity> = texts
            .iter(world)
            .filter(|(_, text)| text.0 == words)
            .map(|(entity, _)| entity)
            .collect();
        found.into_iter().any(|entity| {
            let mut parent = Some(entity);
            while let Some(entity) = parent {
                if world.get::<Visibility>(entity) == Some(&Visibility::Hidden) {
                    return false;
                }
                parent = world.get::<ChildOf>(entity).map(ChildOf::parent);
            }
            true
        })
    }
}

#[test]
fn it_is_only_there_while_the_game_runs() {
    let mut test = Test::new();
    assert!(test.shows("Attacca"));
    test.go(Phase::Paused);
    assert!(!test.shows("Attacca"));
    // The player saves during the pause and wants to know how it went.
    test.set(Saving::Busy);
    assert!(test.shows("Salvataggio in corso…"));
    test.set(Saving::Idle);
    assert!(test.shows("Partita salvata"));
    test.play(3.0);
    assert!(!test.shows("Partita salvata"));
    test.go(AppState::MainMenu);
    test.set(Saving::Failed);
    assert!(test.shows("Salvataggio non riuscito"));
}

#[test]
fn it_says_what_enter_does_and_whom_the_hero_aims_at() {
    let mut test = Test::new();
    for (action, words) in [
        (MainAction::Grab(0), "Afferra la liana"),
        (MainAction::LetGo, "Lasciati andare"),
        (MainAction::TakeSeed(1), "Raccogli il Seme Antico"),
        (MainAction::Rekindle, "Riaccendi il Cuore della Foresta"),
    ] {
        test.set(action);
        assert!(test.shows(words), "{words}");
    }
    assert!(!test.shows("Drone Segatore"));
    let enemy = Enemy {
        kind: EnemyKind::DroneSegatore,
    };
    let enemy = test.0.world_mut().spawn((enemy, Life { now: 5.0, full: 50.0 })).id();
    test.set(Target(Some(enemy)));
    assert!(test.shows("Drone Segatore"));
    test.0.world_mut().despawn(enemy);
    test.play(0.1);
    assert!(!test.shows("Drone Segatore"));
}

#[test]
fn notes_wait_for_each_other_and_places_are_named_once() {
    let mut test = Test::new();
    let find = |test: &mut Test| {
        let mut game = test.0.world_mut().resource_mut::<Game>();
        game.0.places_found.push("luogo-villaggio".into());
        test.play(0.5);
    };
    test.0.world_mut().write_message(Banner { text: "storia-compito" });
    find(&mut test);
    let story = "Ritrova i tre Semi Antichi e riportali alla Grande Ceiba.";
    let is_first = test.shows(story);
    assert_ne!(is_first, test.shows("Villaggio Sospeso"), "one after the other");
    test.play(5.0);
    assert_ne!(is_first, test.shows(story));
    test.play(8.0);
    assert!(!test.shows(story) && !test.shows("Villaggio Sospeso"));
    // Whoever goes on with this game knows the place.
    test.go(AppState::MainMenu);
    test.go(AppState::InGame);
    test.play(0.5);
    assert!(!test.shows("Villaggio Sospeso"));
    // Another game names it again.
    test.go(AppState::MainMenu);
    test.0.world_mut().resource_mut::<Game>().0.places_found.clear();
    test.go(AppState::InGame);
    find(&mut test);
    assert!(test.shows("Villaggio Sospeso"));
}

#[test]
fn the_compass_leads_to_the_seeds_then_to_the_heart_and_then_nowhere() {
    let mut test = Test::new();
    for (seeds, is_won, seed, heart) in [
        (0b011, false, true, false),
        (0b111, false, false, true),
        (0b111, true, false, false),
        (0b000, false, true, false),
    ] {
        let mut game = test.0.world_mut().resource_mut::<Game>();
        (game.0.seeds_found, game.0.is_won) = (seeds, is_won);
        test.play(0.1);
        assert_eq!(
            (test.shows("Seme Antico"), test.shows("La Grande Ceiba")),
            (seed, heart),
            "{seeds:b}, {is_won}"
        );
    }
}

#[test]
fn a_note_of_the_last_game_is_gone_in_the_next_one() {
    let mut test = Test::new();
    let altar = "L'Altare ti cura e custodisce la tua partita.";
    test.0.world_mut().write_message(Banner { text: "avviso-altare" });
    test.play(1.0);
    assert!(test.shows(altar));
    // The player rests at an altar, leaves right away and goes on later.
    test.go(Phase::Paused);
    test.go(AppState::MainMenu);
    test.go(AppState::InGame);
    assert!(!test.shows(altar), "a game begins with an empty screen");
    test.play(20.0);
    assert!(!test.shows(altar), "it stays in the middle of the screen");
    test.0.world_mut().write_message(Banner { text: "avviso-altare" });
    test.play(1.0);
    assert!(test.shows(altar), "a new one appears");
}
