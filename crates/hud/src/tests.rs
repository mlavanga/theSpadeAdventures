//! What the display shows, without a window and without a graphics card.

use bevy::asset::AssetPlugin;
use bevy::image::ImagePlugin;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_contracts::{
    Banner, ContractsPlugin, Enemy, Energy, Game, Hero, Life, MainAction, MainCamera, Realm, Recharge, Saving, Target,
    course,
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
    test.0.world_mut().write_message(Banner { text: "storia-compito" });
    let start = test.0.world().resource::<Realm>().places.start;
    let world = test.0.world_mut();
    let mut heroes = world.query_filtered::<&mut Transform, With<Hero>>();
    heroes.single_mut(world).unwrap().translation = start;
    test.play(0.5);
    let story = "Ritrova i tre Semi Antichi e riportali alla Grande Ceiba.";
    let is_first = test.shows(story);
    assert_ne!(is_first, test.shows("Villaggio Sospeso"), "one after the other");
    test.play(5.0);
    assert_ne!(is_first, test.shows(story));
    test.play(8.0);
    assert!(!test.shows(story) && !test.shows("Villaggio Sospeso"));
    // Another game names the places again.
    test.go(AppState::MainMenu);
    test.go(AppState::InGame);
    assert!(test.shows("Villaggio Sospeso"));
}
