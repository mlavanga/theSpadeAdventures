//! What the display shows, without a window and without a graphics card.

use bevy::asset::AssetPlugin;
use bevy::camera::NormalizedRenderTarget;
use bevy::image::ImagePlugin;
use bevy::picking::backend::HitData;
use bevy::picking::events::Pointer;
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_collision::{Ground, Shape};
use ts_contracts::{
    Act, Banner, Body, Cause, Conditions, ContractsPlugin, Deed, Does, Enemy, Energy, FrameInput, Game, GoalAt, Harm,
    Hero, Journey, Landmark, Life, MainAction, MainCamera, Options, Panel, Person, Realm, Recharge, SaveTrouble,
    Saving, Strike, Target, Travel, Vines, Way, Wound, course,
};
use ts_core::{Bound, Control, Difficulty, EnemyKind, Errand, HeroId, PersonId, Progress};
use ts_i18n::{names, text};
use ts_quests::{LESSON, What};

use super::*;

mod fingers;
mod lord;
mod review;
mod tongue;

struct Test(App);

/// In the middle of a deed that lasts for a while.
fn acting(deed: Option<Deed>) -> Act {
    let mut act = Act::default();
    if let Some(deed) = deed {
        act.begin(deed, 60.0);
    }
    act
}

impl Test {
    fn new() -> Self {
        Self::of(HeroId::Toro)
    }

    fn of(id: HeroId) -> Self {
        Self::with(Self::parts(), id, ())
    }

    /// What the display needs of the engine.
    fn parts() -> App {
        let mut app = App::new();
        app.add_plugins((
            TimePlugin,
            StatesPlugin,
            AssetPlugin::default(),
            ImagePlugin::default(),
            TransformPlugin,
        ))
        .init_asset::<Font>();
        app
    }

    /// With more or fewer parts of the engine, and whatever else the camera needs.
    fn with(app: App, id: HeroId, camera: impl Bundle) -> Self {
        let mut test = Self::loading(app, id, camera);
        // Loading ends by itself.
        test.play(0.5);
        test.go(AppState::InGame);
        test
    }

    /// Before the first picture
    fn loading(mut app: App, id: HeroId, camera: impl Bundle) -> Self {
        tongue::begin();
        app.add_plugins((ContractsPlugin, HudPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs(1) / 60,
            ));
        let (realm, vines) = course();
        let start = realm.places.start;
        app.insert_resource(realm)
            .insert_resource(vines)
            .insert_resource(Game(Progress::new(id, Difficulty::Facile, 1)));
        app.world_mut()
            .spawn((MainCamera, Transform::from_translation(start), camera));
        app.world_mut().spawn((
            Hero { id, held: 0 },
            Way::default(),
            Act::default(),
            Life {
                now: 150.0,
                full: 150.0,
            },
            Energy { now: 80.0, full: 80.0 },
            Recharge::default(),
            Body::new(Shape::HERO, start + Vec3::X * 40.0, 0.0),
        ));
        app.finish();
        app.cleanup();
        Self(app)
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

    /// Changes something about the hero and plays on for so many seconds.
    fn hero<C: Component<Mutability = bevy::ecs::component::Mutable>>(
        &mut self,
        change: impl FnOnce(&mut C),
        seconds: f32,
    ) {
        let world = self.0.world_mut();
        let mut heroes = world.query_filtered::<&mut C, With<Hero>>();
        change(&mut heroes.single_mut(world).expect("there is a hero"));
        self.play(seconds);
    }

    fn stand(&mut self, place: Vec3, seconds: f32) {
        self.hero(|body: &mut Body| body.teleport(place, 0.0), seconds);
    }

    /// Begins a deed, or ends it.
    fn act(&mut self, deed: Option<Deed>, seconds: f32) {
        self.hero(|act: &mut Act| *act = acting(deed), seconds);
    }

    /// The key or nothing, and the words of the hint that is there now.
    fn hint(&mut self) -> Option<(String, String)> {
        let plate = self.0.world().resource::<hints::Plate>();
        let (plate, letters, words) = plate.parts();
        let world = self.0.world();
        (world.get::<Visibility>(plate) != Some(&Visibility::Hidden)).then(|| {
            [letters, words]
                .map(|node| world.get::<Text>(node).expect("it has words").0.clone())
                .into()
        })
    }

    fn teaches(&mut self, key: &str, words: &str) {
        assert_eq!(self.hint(), Some((key.into(), words.into())));
    }

    /// Pixels from the middle of the compass to the golden marker.
    fn marker(&self) -> f32 {
        let marker = self.0.world().resource::<compass::Compass>().marker();
        let shift = self.0.world().get::<UiTransform>(marker).expect("it moves");
        match shift.translation.x {
            Val::Px(x) => x,
            other => panic!("{other:?}"),
        }
    }

    /// What the compass leads to, if it leads anywhere.
    fn goal_name(&self) -> Option<String> {
        let compass = self.0.world().resource::<compass::Compass>();
        let world = self.0.world();
        let is_there = world.get::<Visibility>(compass.marker()) != Some(&Visibility::Hidden);
        is_there.then(|| world.get::<Text>(compass.goal()).expect("it has a name").0.clone())
    }

    /// Another game begins, or a saved one goes on.
    fn enter_again(&mut self) {
        self.go(AppState::MainMenu);
        self.go(AppState::InGame);
    }

    fn banner(&mut self, text: &'static str) {
        self.0.world_mut().write_message(Banner { text });
    }

    /// Somebody within reach at whom the hero aims, or nobody.
    fn aim(&mut self, kind: Option<EnemyKind>) {
        self.aim_from(3.0, kind);
    }

    /// The same from so many metres away.
    fn aim_from(&mut self, distance: f32, kind: Option<EnemyKind>) {
        let world = self.0.world_mut();
        let mut heroes = world.query_filtered::<&Body, With<Hero>>();
        let place = heroes.single(world).expect("there is a hero").mover.feet + Vec3::X * distance;
        let enemy = kind.map(|kind| {
            let life = Life { now: 50.0, full: 50.0 };
            world
                .spawn((Enemy { kind }, life, Transform::from_translation(place)))
                .id()
        });
        *world.resource_mut::<Target>() = Target(enemy);
    }

    /// Pixels between the lower edge of the screen and what holds these words, if that is where it hangs.
    fn above_the_edge(&mut self, words: &str) -> Option<f32> {
        let world = self.0.world_mut();
        let mut texts = world.query::<(Entity, &Text)>();
        let found = texts.iter(world).find(|(_, text)| text.0 == words);
        let mut parent = found.map(|(entity, _)| entity);
        while let Some(entity) = parent {
            if let Some(Node {
                bottom: Val::Px(bottom),
                ..
            }) = world.get::<Node>(entity)
            {
                return Some(*bottom);
            }
            parent = world.get::<ChildOf>(entity).map(ChildOf::parent);
        }
        None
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
    test.set(Saving::Failed(Cause::Other));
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

/// After the first climb it said "Afferra la liana", and Enter led back down.
#[test]
fn at_a_ladder_it_says_where_enter_leads() {
    let mut test = Test::new();
    let Vines(vines) = course().1;
    let index = vines.iter().position(|vine| vine.is_ladder).expect("there is a ladder");
    let ladder = vines[index];
    for (place, words, other) in [
        (ladder.tip - Vec3::Y * 0.4, "Sali", "Scendi"),
        // The same vine and the same action, but at its other end.
        (ladder.anchor - Vec3::Y * 2.0, "Scendi", "Sali"),
        (ladder.tip - Vec3::Y * 0.4, "Sali", "Scendi"),
    ] {
        test.stand(place, 0.1);
        test.set(MainAction::Grab(index));
        assert!(test.shows(words), "{words} at {place}");
        assert!(
            !test.shows(other) && !test.shows("Afferra la liana"),
            "{other} at {place}"
        );
    }
    test.set(MainAction::Grab(0));
    assert!(test.shows("Afferra la liana") && !test.shows("Sali"), "this one swings");
}

/// One click, and he goes there by himself.
#[test]
fn a_click_on_the_compass_sends_the_hero_to_the_golden_marker() {
    fn click(test: &mut Test, button: PointerButton) -> Vec<Vec3> {
        let press = test.0.world().resource::<compass::Compass>().press();
        let pointer = Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None { width: 1, height: 1 },
                position: Vec2::ONE,
            },
        );
        let world = test.0.world_mut();
        world.trigger(PointerClick {
            entity: press,
            pointer,
            button,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
            duration: std::time::Duration::ZERO,
            count: 1,
        });
        world.flush();
        let mut travels = world.resource_mut::<Messages<Travel>>();
        travels.drain().map(|Travel(place)| place).collect()
    }
    let mut test = Test::new();
    let goal = test.0.world().resource::<GoalAt>().0.expect("the first seed");
    assert_eq!(
        click(&mut test, PointerButton::Secondary),
        [],
        "that one turns the view"
    );
    assert_eq!(click(&mut test, PointerButton::Primary), [goal]);
    test.go(Phase::Paused);
    assert_eq!(click(&mut test, PointerButton::Primary), [], "the game rests");
    test.go(Phase::Running);

    let looks = "Cerco la strada…";
    let journey = |is_looking| Journey {
        to: Some(goal),
        metres: 243.0,
        is_looking,
        ..default()
    };
    assert!(!test.shows(looks));
    test.set(journey(true));
    assert!(test.shows(looks));
    test.set(journey(false));
    assert!(test.shows("In viaggio · 245\u{a0}m") && !test.shows(looks));
    test.aim(Some(EnemyKind::DroneSegatore));
    test.play(0.1);
    assert!(!test.shows("In viaggio · 245\u{a0}m"), "the enemy stands there");
    test.aim(None);
    test.set(Journey::default());
    assert!(!test.shows("In viaggio · 245\u{a0}m"));
}

/// The judges saw it jump by a quarter of a turn, there and back again, before the first platform.
#[test]
fn the_marker_stays_with_its_seed_on_the_first_steps() {
    // The measures of the real forest: at the start the first two seeds are 102 and 106 metres away, to the left and to the right of north.
    let start = Vec3::new(0.0, -1.2, 90.0);
    let seeds = [
        Vec3::new(-71.5, 1.1, 17.3),
        Vec3::new(70.2, 10.7, 10.8),
        Vec3::new(-2.3, -0.8, -83.3),
    ];
    let mut test = Test::new();
    let mut realm = test.0.world_mut().resource_mut::<Realm>();
    (realm.places.start, realm.places.seeds) = (start, seeds);
    let mut cameras = test.0.world_mut().query_filtered::<&mut Transform, With<MainCamera>>();
    for mut camera in cameras.iter_mut(test.0.world_mut()) {
        camera.translation = start;
    }
    test.stand(start, 0.1);
    test.enter_again();
    let mut before = test.marker();
    assert!(
        before < -60.0,
        "the first seed is that of the trolls, to the left: {before}"
    );
    let circle = (0..=72).map(|step| {
        let angle = step as f32 * std::f32::consts::TAU / 72.0;
        start + 10.0 * Vec3::new(angle.sin(), 0.0, angle.cos())
    });
    // To the ladder, up, and once around the first platform.
    let climb = (0..=12).map(|metre| Vec3::new(0.0, metre as f32 - 1.2, 79.6));
    let platform = (0..=36).map(|step| {
        let angle = step as f32 * std::f32::consts::TAU / 36.0;
        Vec3::new(3.0 * angle.sin(), 10.9, 76.6 + 3.0 * angle.cos())
    });
    for place in circle.chain(climb).chain(platform) {
        test.stand(place, 1.0 / 60.0);
        let now = test.marker();
        assert!(
            (now - before).abs() < 30.0,
            "it jumps from {before} to {now} at {place}"
        );
        before = now;
    }
    // Whoever stands beside another one is not sent away from it.
    test.stand(Vec3::new(41.8, 10.4, 33.4), 0.1);
    assert!(
        test.marker() > 60.0,
        "36 metres from the second seed: {}",
        test.marker()
    );
    // It stays with that one as well.
    test.stand(start, 0.1);
    assert!(test.marker() > 60.0, "{}", test.marker());
    // A game that begins again begins with the first one.
    test.enter_again();
    test.stand(start, 0.1);
    assert!(test.marker() < -60.0, "{}", test.marker());
    // It has been taken.
    test.0.world_mut().resource_mut::<Game>().0.seeds_found = 0b001;
    test.play(0.1);
    assert!(test.marker() > 60.0, "{}", test.marker());
}

/// Nothing said that the second seed lies on a platform.
#[test]
fn it_says_how_much_higher_or_lower_the_goal_is() {
    let mut test = Test::new();
    // On the last platform, 10 metres above the ground.
    let seed = course().0.places.seeds[0];
    test.stand(seed + Vec3::new(0.0, -10.0, 8.0), 0.1);
    assert!(test.shows("13\u{a0}m") && test.shows("10\u{a0}m"), "it lies above");
    test.stand(seed + Vec3::new(0.0, 5.0, 8.0), 0.1);
    assert!(test.shows("9\u{a0}m") && test.shows("5\u{a0}m"), "it lies below");
    for rise in [-2.4, 0.0, 2.4] {
        test.stand(seed + Vec3::new(0.0, rise, 8.0), 0.1);
        assert!(test.shows("8\u{a0}m"), "{rise}");
        assert!(
            !test.shows("10\u{a0}m") && !test.shows("5\u{a0}m") && !test.shows("2\u{a0}m"),
            "{rise}"
        );
    }
}

/// The name of the place stood over the head of the troll, and so did the new level.
#[test]
fn in_a_fight_the_story_waits_and_a_new_level_is_told_below() {
    let mut test = Test::new();
    let story = "Ritrova i tre Semi Antichi e riportali alla Grande Ceiba.";
    let level = "Livello 2: la tua forza cresce!";
    let village = "Il Villaggio Sospeso";
    test.0.world_mut().resource_mut::<Game>().0.level = 2;
    test.aim(Some(EnemyKind::TrollDiFango));
    test.banner("storia-compito");
    test.banner("avviso-livello");
    test.play(1.0);
    assert!(test.shows(level) && !test.shows(story));
    let bottom = test.above_the_edge(level);
    assert!(
        bottom.is_some_and(|bottom| bottom < 190.0),
        "in the lower third: {bottom:?}"
    );
    // He has fallen. A moment later the next one is there, or the hero, who ran away from him, turns round: the fight goes on.
    test.play(1.0);
    test.aim(None);
    test.play(0.6);
    assert!(!test.shows(story));
    test.aim(Some(EnemyKind::TrollDiFango));
    test.play(0.4);
    assert!(!test.shows(story));
    // Now nobody is left, and it has not waited for 6 seconds yet.
    test.aim(None);
    test.play(2.0);
    assert!(test.shows(story));
    test.play(8.0);
    assert!(!test.shows(story) && !test.shows(level));
    // A long fight does not keep it for ever.
    test.aim(Some(EnemyKind::DroneSegatore));
    let mut game = test.0.world_mut().resource_mut::<Game>();
    game.0.places_found.push("luogo-villaggio".into());
    test.play(14.5);
    assert!(!test.shows(village));
    test.play(1.0);
    assert!(test.shows(village));
    // Whoever is attacked wants to know it now.
    test.play(6.0);
    test.banner("avviso-imboscata");
    test.play(0.5);
    assert!(test.shows("Imboscata!"));
}

/// Whoever shoots aims at the troll from 25 metres. The name of his place waited until he stood before the hero.
#[test]
fn a_place_is_named_on_the_way_to_a_fight() {
    let mut test = Test::of(HeroId::Ambra);
    let place = "La Fangaia";
    test.aim_from(20.0, Some(EnemyKind::TrollDiFango));
    let mut game = test.0.world_mut().resource_mut::<Game>();
    game.0.places_found.push("luogo-fangaia".into());
    test.play(0.5);
    assert!(test.shows(place), "she is still running");
}

/// The arrow over his head had the gold of the goal, the seeds, the ring and the flowers.
#[test]
fn the_arrow_over_an_enemy_is_large_and_as_red_as_his_life() {
    let mut test = Test::new();
    let arrow = test.0.world().resource::<compass::Compass>().pointer();
    let world = test.0.world_mut();
    let mut pictures = world.query::<(Entity, &ImageNode, &Node, Option<&ChildOf>)>();
    let of_it: Vec<_> = pictures
        .iter(world)
        .filter(|(entity, _, _, parent)| *entity == arrow || parent.is_some_and(|parent| parent.parent() == arrow))
        .map(|(_, picture, node, _)| (picture.color, node.width, node.height))
        .collect();
    assert_eq!(of_it, [(look::LIFE, px(36), px(36))]);
}

/// Cut off at the end of the strip, an O was read as a C.
#[test]
fn every_letter_of_the_compass_is_whole_or_away() {
    let mut test = Test::new();
    for step in 0..90 {
        let world = test.0.world_mut();
        let mut cameras = world.query_filtered::<&mut Transform, With<MainCamera>>();
        for mut camera in cameras.iter_mut(world) {
            camera.rotation = Quat::from_rotation_y(step as f32 * std::f32::consts::TAU / 90.0);
        }
        test.play(0.05);
        let world = test.0.world();
        let compass = world.resource::<compass::Compass>();
        let strip = world.get::<UiTransform>(compass.strip()).expect("it moves");
        let Val::Px(turned) = strip.translation.x else {
            panic!("in pixels")
        };
        let mut shown = 0;
        for (letter, place) in compass.letters() {
            let is_shown = world.get::<Visibility>(letter) != Some(&Visibility::Hidden);
            let from_the_end = 230.0 - (place + turned).abs();
            assert!(!is_shown || from_the_end > 10.0, "step {step}: {from_the_end}");
            assert!(is_shown || from_the_end < 12.0, "step {step}: {from_the_end}");
            shown += u32::from(is_shown);
        }
        assert!(shown >= 2, "step {step}: {shown} letters");
    }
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
    assert_ne!(is_first, test.shows("Il Villaggio Sospeso"), "one after the other");
    test.play(5.0);
    assert_ne!(is_first, test.shows(story));
    test.play(8.0);
    assert!(!test.shows(story) && !test.shows("Il Villaggio Sospeso"));
    // Whoever goes on with this game knows the place.
    test.go(AppState::MainMenu);
    test.go(AppState::InGame);
    test.play(0.5);
    assert!(!test.shows("Il Villaggio Sospeso"));
    // Another game names it again.
    test.go(AppState::MainMenu);
    test.0.world_mut().resource_mut::<Game>().0.places_found.clear();
    test.go(AppState::InGame);
    find(&mut test);
    assert!(test.shows("Il Villaggio Sospeso"));
}

/// The rim stayed as dark as ever, and while a line came or went one saw nothing but dark letters.
#[test]
fn a_line_comes_and_goes_together_with_its_rim() {
    let mut test = Test::new();
    let story = "Ritrova i tre Semi Antichi e riportali alla Grande Ceiba.";
    test.0.world_mut().write_message(Banner { text: "storia-compito" });
    let mut seen = Vec::new();
    for _ in 0..240 {
        test.play(1.0 / 20.0);
        let mut texts = test.0.world_mut().query::<(&Text, &TextColor, &TextShadow)>();
        let line = texts.iter(test.0.world()).find(|(text, ..)| text.0 == story);
        if let Some((_, letters, rim)) = line {
            let (letters, rim) = (letters.0.alpha(), rim.color.alpha());
            assert!((rim - 0.75 * letters).abs() < 0.01, "letters {letters}, rim {rim}");
            seen.push(letters);
        }
    }
    assert!(
        seen.contains(&1.0) && seen.iter().any(|share| (0.1..0.9).contains(share)),
        "{seen:?}"
    );
}

/// "Hai tutti e tre i Semi Antichi. Riportali alla Grande Ceiba!" came back when they had been there for a while.
#[test]
fn after_the_end_nothing_comes_that_has_waited_before() {
    let mut test = Test::new();
    let (task, end) = (
        "Hai tutti e tre i Semi Antichi. Riportali alla Grande Ceiba!",
        "Il Cuore della Foresta arde di nuovo!",
    );
    test.banner("storia-terzo-seme");
    test.play(0.5);
    test.0
        .world_mut()
        .resource_mut::<Game>()
        .0
        .places_found
        .push("luogo-ceiba".into());
    test.play(0.5);
    assert!(test.shows(task));
    test.banner("storia-cuore");
    test.play(1.2);
    assert!(test.shows(end) && !test.shows(task));
    for _ in 0..40 {
        test.play(0.25);
        assert!(!test.shows(task) && !test.shows("La Grande Ceiba"));
    }
    // Whoever stays in the forest finds other places.
    let game = &mut test.0.world_mut().resource_mut::<Game>().0;
    game.places_found.push("luogo-guado".into());
    test.play(1.0);
    assert!(test.shows("Il Guado"));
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
    let altar = "L'Altare cura le tue ferite, riempie le fiale di Linfa e salva la partita.";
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

/// A newer version of the game has written what is there, so this one saves nothing.
#[test]
fn an_altar_promises_only_what_it_can_do() {
    for (trouble, hint, note) in [
        (
            SaveTrouble::None,
            ALTAR,
            "L'Altare cura le tue ferite, riempie le fiale di Linfa e salva la partita.",
        ),
        (
            SaveTrouble::TooNew,
            "La luce verde segnala un Altare:\nti cura e riempie le fiale di Linfa.",
            "L'Altare cura le tue ferite e riempie le fiale di Linfa.",
        ),
    ] {
        let mut test = Test::new();
        test.set(trouble);
        test.0.world_mut().resource_mut::<Options>().0.learnt = vec!["impara-corri".into()];
        test.stand(course().0.places.altars[0] + Vec3::X * 13.0, 1.5);
        test.teaches("", hint);
        test.0.world_mut().write_message(Banner { text: "avviso-altare" });
        test.play(1.0);
        assert!(test.shows(note), "{trouble:?}");
    }
}

const RUN: &str = "sul terreno per correre fin lì";
const GOAL: &str = "Clic sul segno dorato in alto:\nl'eroe va da solo alla prossima meta.";
const DODGE: &str = "per schivare,\nquando sul nemico brilla una stella gialla";
const LET_GO: &str = "per lasciarti andare,\nquando la liana ti porta in avanti";
const CLIMB: &str = "su una scala di liane per salire";
const ALTAR: &str = "La luce verde segnala un Altare: ti cura,\nriempie le fiale di Linfa e salva la partita.";

#[test]
fn it_says_first_how_to_run_and_never_again() {
    let mut test = Test::new();
    test.play(1.5);
    test.teaches("Clic", RUN);
    test.play(30.0);
    test.teaches("Clic", RUN);
    for _ in 0..40 {
        test.hero(|body: &mut Body| body.mover.feet.x += 0.1, 1.0 / 60.0);
    }
    test.play(0.5);
    assert_eq!(test.hint(), None);
    // The same player begins another game.
    test.go(AppState::MainMenu);
    test.set(Game(Progress::new(HeroId::Toro, Difficulty::Facile, 2)));
    test.go(AppState::InGame);
    test.play(3.0);
    assert_eq!(test.hint(), None);
}

/// The row "Mostra di nuovo" of the options empties the list, and the game that is running goes on.
#[test]
fn whoever_wants_to_hear_the_hints_again_does_so_in_the_running_game() {
    let mut test = Test::new();
    test.play(1.5);
    test.teaches("Clic", RUN);
    for _ in 0..40 {
        test.hero(|body: &mut Body| body.mover.feet.x += 0.1, 1.0 / 60.0);
    }
    test.play(0.5);
    assert_eq!(test.hint(), None);
    let learnt = |test: &Test| test.0.world().resource::<Options>().0.learnt.clone();
    assert_eq!(learnt(&test), ["impara-corri"]);
    test.go(Phase::Paused);
    test.0.world_mut().resource_mut::<Options>().0.learnt.clear();
    test.go(Phase::Running);
    test.play(1.5);
    assert!(learnt(&test).is_empty(), "written back at once: {:?}", learnt(&test));
    test.teaches("Clic", RUN);
}

/// The same in the main menu right after the start. The saved game tells that he has run, and it must not count.
#[test]
fn whoever_wants_to_hear_the_hints_again_before_he_goes_on_does_so() {
    let mut test = Test::new();
    let learnt = |test: &Test| test.0.world().resource::<Options>().0.learnt.clone();
    test.0.world_mut().resource_mut::<Game>().0.place = Some([40.0, 0.0, 25.0]);
    test.go(AppState::MainMenu);
    // Nobody has been in the forest since the program was started.
    test.set(hints::Hints::default());
    test.0.world_mut().resource_mut::<Options>().0.learnt = vec!["impara-corri".into()];
    test.0.update();
    test.0.world_mut().resource_mut::<Options>().0.learnt.clear();
    test.0.update();
    test.go(AppState::InGame);
    test.play(1.5);
    assert!(learnt(&test).is_empty(), "written back at once: {:?}", learnt(&test));
    test.teaches("Clic", RUN);
}

/// He has asked for all hints again, runs a few steps, leaves the forest and goes on: nobody has told him again how to strike, and that the saved
/// game knows of old fights must not count now either.
#[test]
fn hints_that_were_asked_for_again_still_come_when_he_goes_on_a_second_time() {
    let mut test = Test::new();
    let learnt = |test: &Test| test.0.world().resource::<Options>().0.learnt.clone();
    let game = &mut test.0.world_mut().resource_mut::<Game>().0;
    (game.place, game.enemies_defeated) = (Some([40.0, 0.0, 25.0]), 12);
    test.go(AppState::MainMenu);
    test.set(hints::Hints::default());
    test.0.world_mut().resource_mut::<Options>().0.learnt = vec!["impara-corri".into(), "impara-attacca".into()];
    test.0.update();
    test.0.world_mut().resource_mut::<Options>().0.learnt.clear();
    test.0.update();
    test.go(AppState::InGame);
    test.play(1.5);
    test.teaches("Clic", RUN);
    for _ in 0..40 {
        test.hero(|body: &mut Body| body.mover.feet.x += 0.1, 1.0 / 60.0);
    }
    test.play(0.5);
    assert_eq!(learnt(&test), ["impara-corri"]);
    test.enter_again();
    test.play(0.5);
    assert_eq!(learnt(&test), ["impara-corri"], "after the second entry");
}

/// The same if he closes the program right after he has asked for them.
#[test]
fn hints_that_were_asked_for_again_still_come_after_a_new_start_of_the_program() {
    let mut test = Test::new();
    let learnt = |test: &Test| test.0.world().resource::<Options>().0.learnt.clone();
    test.0.world_mut().resource_mut::<Game>().0.place = Some([40.0, 0.0, 25.0]);
    test.go(AppState::MainMenu);
    test.set(hints::Hints::default());
    // What the store has kept: the emptied list.
    test.0.world_mut().resource_mut::<Options>().0.learnt.clear();
    test.0.update();
    test.go(AppState::InGame);
    test.play(1.5);
    assert!(learnt(&test).is_empty(), "written back at once: {:?}", learnt(&test));
    test.teaches("Clic", RUN);
}

#[test]
fn every_hint_of_the_way_comes_when_it_is_needed_and_goes_when_it_is_done() {
    let mut test = Test::new();
    let (realm, Vines(vines)) = course();
    let ladder = vines.iter().find(|vine| vine.is_ladder).expect("there is a ladder").tip;
    let wood = Vec3::new(50.0, 0.0, 25.0);
    // Whoever is put somewhere else has not run there.
    test.stand(ladder - Vec3::X * 10.0, 1.5);
    test.teaches("Clic", RUN);
    for _ in 0..40 {
        test.hero(|body: &mut Body| body.mover.feet.x += 0.1, 1.0 / 60.0);
    }
    test.play(1.5);
    test.teaches("Clic", "su una scala di liane per salire");
    test.hero(|way: &mut Way| *way = Way::Climb(4, 4.0), 0.5);
    assert_eq!(test.hint(), None);
    test.hero(|way: &mut Way| *way = Way::Free, 0.0);
    test.stand(vines[2].tip - Vec3::Y, 1.5);
    test.teaches("Clic", "su una liana fiorita per afferrarla");
    test.hero(|way: &mut Way| *way = Way::Vine(2), 1.2);
    test.teaches("Invio", LET_GO);
    test.hero(|way: &mut Way| *way = Way::Free, 0.5);
    assert_eq!(test.hint(), None);
    // He lands. On the next vine he learns what else Enter does, and he can still read it in flight.
    let floor = Ground {
        normal: Vec3::Y,
        capsule: None,
    };
    let catch = "in volo per afferrare un'altra liana";
    // Whoever takes the next vine from the ground has not done it yet.
    for vine in [3, 2] {
        test.hero(|body: &mut Body| body.mover.ground = Some(floor), 0.5);
        test.hero(|body: &mut Body| body.mover.ground = None, 0.0);
        test.hero(|way: &mut Way| *way = Way::Vine(vine), 1.2);
        test.teaches("Invio", catch);
        test.hero(|way: &mut Way| *way = Way::Free, 1.0);
        test.teaches("Invio", catch);
    }
    test.hero(|way: &mut Way| *way = Way::Vine(3), 0.5);
    assert_eq!(test.hint(), None);
    test.hero(|way: &mut Way| *way = Way::Free, 0.0);
    // By now the story has named the task.
    test.stand(wood, 5.0);
    test.teaches("", GOAL);
    test.play(8.0);
    assert_eq!(test.hint(), None, "it has been read");
    let altar = realm.places.altars[0];
    test.stand(altar + Vec3::X * 10.0, 1.5);
    test.teaches("", ALTAR);
    test.stand(altar + Vec3::X, 0.5);
    assert_eq!(test.hint(), None);
    // Everything once more: nobody hears anything twice.
    for place in [ladder - Vec3::X * 6.0, vines[2].tip, wood, altar + Vec3::X * 10.0] {
        test.stand(place, 3.0);
        assert_eq!(test.hint(), None, "{place}");
    }
}

/// Somebody with a third of his life read about ladders, the seed and the view first: 43 seconds later his life was full again.
#[test]
fn a_wounded_hero_hears_of_the_altar_first() {
    let mut test = Test::new();
    // The altar is 4 metres away, and so is a ladder.
    test.stand(course().0.places.start, 1.5);
    test.teaches("Clic", RUN);
    test.hero(|life: &mut Life| life.now = 45.0, 1.8);
    test.teaches("", ALTAR);
    // Whoever is well reads the others first.
    let mut test = Test::new();
    test.0.world_mut().resource_mut::<Options>().0.learnt = vec!["impara-corri".into()];
    test.stand(course().0.places.start, 1.5);
    test.teaches("Clic", CLIMB);
}

/// One seed lies 11 metres up, and nobody gets there without climbing.
#[test]
fn a_ladder_is_explained_again_until_he_has_climbed_one() {
    let mut test = Test::new();
    let others = [
        "impara-corri",
        "impara-liana",
        "impara-meta",
        "impara-visuale",
        "impara-altare",
    ];
    test.0.world_mut().resource_mut::<Options>().0.learnt = others.map(Into::into).into();
    let Vines(vines) = course().1;
    let index = vines.iter().position(|vine| vine.is_ladder).expect("there is a ladder");
    test.stand(vines[index].tip - Vec3::X * 6.0, 1.5);
    let climb = Some(("Clic".into(), CLIMB.into()));
    assert_eq!(test.hint(), climb);
    test.play(15.0);
    assert_eq!(test.hint(), None, "it has been read");
    let learnt = |test: &Test| test.0.world().resource::<Options>().0.learnt.clone();
    assert_eq!(learnt(&test), others, "read is not done");
    for _ in 0..23 {
        test.play(5.0);
        assert_eq!(test.hint(), None, "once in two minutes is enough");
    }
    test.play(10.0);
    assert_eq!(test.hint(), climb);
    test.hero(|way: &mut Way| *way = Way::Climb(index, 4.0), 0.5);
    test.hero(|way: &mut Way| *way = Way::Free, 0.5);
    assert_eq!(learnt(&test).last().map(String::as_str), Some("impara-scala"));
    for _ in 0..14 {
        test.play(10.0);
        assert_eq!(test.hint(), None, "he knows it");
    }
}

#[test]
fn whoever_cannot_see_the_goal_learns_to_turn_the_view() {
    let mut test = Test::new();
    // The camera looks to the north, and every seed lies to the south.
    let north = course()
        .0
        .places
        .seeds
        .map(|seed| seed.z)
        .into_iter()
        .fold(0.0, f32::min);
    test.stand(Vec3::new(50.0, 0.0, north - 40.0), 1.5);
    test.teaches("Clic", RUN);
    for _ in 0..40 {
        test.hero(|body: &mut Body| body.mover.feet.x += 0.1, 1.0 / 60.0);
    }
    test.play(10.0);
    test.teaches("", GOAL);
    test.play(8.0);
    test.teaches(
        "Clic destro e trascina",
        "per girare la visuale,\noppure Alt e trascina",
    );
    test.set(FrameInput {
        orbit: Vec2::new(0.1, 0.0),
        ..default()
    });
    test.set(FrameInput::default());
    test.play(0.4);
    assert_eq!(test.hint(), None);
    test.play(5.0);
    assert_eq!(test.hint(), None);
}

#[test]
fn a_fight_teaches_every_hero_to_strike_to_dodge_and_to_use_both_powers() {
    for id in HeroId::ALL {
        let mut test = Test::of(*id);
        test.play(1.5);
        test.teaches("Clic", RUN);
        let place = Vec3::new(50.0, 0.0, 25.0);
        test.stand(place, 0.0);
        test.hero(|life: &mut Life| life.now = 0.5 * life.full, 0.0);
        let enemy = Enemy {
            kind: EnemyKind::DroneSegatore,
        };
        let enemy = (enemy, Life { now: 5.0, full: 50.0 }, Act::default());
        let enemy = test
            .0
            .world_mut()
            .spawn((enemy, Transform::from_translation(place + Vec3::X * 6.0)));
        let enemy = enemy.id();
        test.set(Target(Some(enemy)));
        // It does not wait until something calmer has been read.
        test.play(0.7);
        test.teaches("Invio", "per attaccare il nemico");
        test.act(Some(Deed::Attack(0)), 0.3);
        test.act(None, 1.0);
        for (slot, key) in [(0, "Tab"), (1, "Maiusc")] {
            let power = text(names::power(id.powers()[usize::from(slot)]));
            test.teaches(key, &format!("per il superpotere {power}"));
            // Somebody strikes first, and this is more urgent.
            if slot == 1 {
                *test.0.world_mut().get_mut::<Act>(enemy).expect("it acts") = acting(Some(Deed::Windup));
                test.play(0.7);
                test.teaches("Spazio", DODGE);
                // The blow has passed, but the words can still be read.
                *test.0.world_mut().get_mut::<Act>(enemy).expect("it acts") = acting(None);
                test.play(2.0);
                test.teaches("Spazio", DODGE);
                test.act(Some(Deed::Dodge), 0.3);
                test.act(None, 1.0);
                test.teaches(key, &format!("per il superpotere {power}"));
            }
            test.act(Some(Deed::Cast(slot)), 0.3);
            test.act(None, 1.0);
        }
        assert_eq!(test.hint(), None, "{id:?} knows everything");
    }
}

/// The yellow star and the azure one mean the opposite: the second one comes when a blow has missed, and whoever rolls away then gives the
/// best moment of the fight away.
#[test]
fn an_enemy_who_stands_open_teaches_to_strike_until_it_has_been_read() {
    const OPEN: &str = "per colpire con forza doppia,\nquando sul nemico brilla una stella azzurra";
    let mut test = Test::of(HeroId::Toro);
    let place = Vec3::new(50.0, 0.0, 25.0);
    test.stand(place, 0.1);
    let enemy = Enemy {
        kind: EnemyKind::GiaguaroDOmbra,
    };
    let life = Life { now: 50.0, full: 50.0 };
    let place = Transform::from_translation(place + Vec3::X * 4.0);
    let state = (acting(Some(Deed::Windup)), Conditions::default());
    let enemy = test.0.world_mut().spawn((enemy, life, state, place)).id();
    let is_open = |test: &mut Test, seconds: f32| {
        let mut enemy = test.0.world_mut().entity_mut(enemy);
        enemy.get_mut::<Conditions>().expect("it has them").exposed = seconds;
        *enemy.get_mut::<Act>().expect("it acts") = acting(None);
    };
    test.play(0.7);
    test.teaches("Spazio", DODGE);
    // It has missed. Whoever strikes just then may do so by chance, so the words stay until they can have been read.
    is_open(&mut test, 1.0);
    test.play(0.9);
    test.teaches("Invio", OPEN);
    test.act(Some(Deed::Attack(0)), 0.3);
    is_open(&mut test, 0.0);
    test.act(None, 2.5);
    test.teaches("Invio", OPEN);
    test.play(3.0);
    assert_ne!(
        test.hint().map(|(_, words)| words).as_deref(),
        Some(OPEN),
        "it stays for ever"
    );
    // Once more, and then never again.
    is_open(&mut test, 1.0);
    test.play(0.9);
    test.teaches("Invio", OPEN);
    test.play(12.0);
    is_open(&mut test, 0.0);
    test.play(1.0);
    is_open(&mut test, 1.0);
    test.play(1.5);
    assert_ne!(
        test.hint().map(|(_, words)| words).as_deref(),
        Some(OPEN),
        "he has read it twice"
    );
}

/// A drone gets ready with its saw 13 metres away.
#[test]
fn a_blow_from_afar_teaches_to_dodge_as_well() {
    let mut test = Test::of(HeroId::Ambra);
    let place = Vec3::new(50.0, 0.0, 25.0);
    test.stand(place, 0.1);
    test.act(Some(Deed::Attack(0)), 0.1);
    test.act(None, 0.0);
    let enemy = Enemy {
        kind: EnemyKind::DroneSegatore,
    };
    let life = Life { now: 50.0, full: 50.0 };
    let place = Transform::from_translation(place + Vec3::X * 13.0);
    test.0
        .world_mut()
        .spawn((enemy, life, acting(Some(Deed::Windup)), place));
    test.play(0.7);
    test.teaches("Spazio", DODGE);
}

#[test]
fn a_power_is_explained_when_it_can_be_used() {
    let mut test = Test::of(HeroId::Iara);
    let place = Vec3::new(50.0, 0.0, 25.0);
    test.stand(place, 0.1);
    test.act(Some(Deed::Attack(0)), 0.1);
    test.act(None, 0.0);
    let enemy = Enemy {
        kind: EnemyKind::TrollDiFango,
    };
    let life = Life { now: 5.0, full: 50.0 };
    test.0
        .world_mut()
        .spawn((enemy, life, Transform::from_translation(place + Vec3::X * 6.0)));
    test.hero(|energy: &mut Energy| energy.now = 5.0, 1.5);
    assert_eq!(test.hint(), None, "there is no energy");
    test.hero(|energy: &mut Energy| energy.now = 100.0, 1.5);
    test.teaches("Maiusc", "per il superpotere Spirito dell'Anaconda");
    test.act(Some(Deed::Cast(1)), 0.5);
    test.act(None, 1.5);
    assert_eq!(test.hint(), None, "nobody has to be healed");
    test.hero(|life: &mut Life| life.now = 40.0, 1.0);
    test.teaches("Tab", "per il superpotere Marea Curativa");
}

/// The options are kept for the next day, and with them what the player does not need to read any more. A new game tells nothing about it.
#[test]
fn what_the_player_has_learnt_he_still_knows_another_day() {
    let wood = Vec3::new(50.0, 0.0, 25.0);
    let mut test = Test::new();
    test.play(1.5);
    test.teaches("Clic", RUN);
    assert!(
        test.0.world().resource::<Options>().0.learnt.is_empty(),
        "nothing has been done yet"
    );
    for _ in 0..40 {
        test.hero(|body: &mut Body| body.mover.feet.x += 0.1, 1.0 / 60.0);
    }
    // The second power, but not the first one.
    test.act(Some(Deed::Cast(1)), 0.1);
    test.act(None, 0.0);
    test.stand(wood, 9.0);
    test.teaches("", GOAL);
    // Whoever has only read it does not need it either.
    test.play(9.0);
    let kept = test.0.world().resource::<Options>().clone();
    assert_eq!(kept.0.learnt, ["impara-corri", "impara-potere-due", "impara-meta"]);

    let mut test = Test::new();
    test.set(kept.clone());
    test.stand(wood, 12.0);
    assert_eq!(test.hint(), None);
    let enemy = Enemy {
        kind: EnemyKind::DroneSegatore,
    };
    let life = Life { now: 5.0, full: 50.0 };
    let place = Transform::from_translation(wood + Vec3::X * 6.0);
    let enemy = test.0.world_mut().spawn((enemy, life, place)).id();
    test.set(Target(Some(enemy)));
    test.play(0.7);
    test.teaches("Invio", "per attaccare il nemico");
    test.act(Some(Deed::Attack(0)), 0.3);
    test.act(None, 1.0);
    test.teaches("Tab", "per il superpotere Scossa Tellurica");
    test.act(Some(Deed::Cast(0)), 0.3);
    test.act(None, 1.0);
    assert_eq!(test.hint(), None, "he knows the second one");
    // Each of them once.
    let learnt = &test.0.world().resource::<Options>().0.learnt;
    assert_eq!(learnt[..3], kept.0.learnt[..]);
    assert_eq!(learnt[3..], ["impara-attacca", "impara-potere-uno"]);
}

#[test]
fn places_that_a_saved_game_knows_are_not_announced() {
    let mut test = Test::new();
    test.go(AppState::MainMenu);
    let mut game = Progress::new(HeroId::Toro, Difficulty::Facile, 1);
    game.places_found = vec!["luogo-villaggio".into(), "luogo-fangaia".into()];
    test.set(Game(game));
    test.go(AppState::InGame);
    for _ in 0..12 {
        test.play(0.5);
        assert!(!test.shows("Hai scoperto"));
    }
    let mut game = test.0.world_mut().resource_mut::<Game>();
    game.0.places_found.push("luogo-tana".into());
    test.play(0.5);
    assert!(test.shows("Hai scoperto") && test.shows("La Tana Profonda"));
}

#[test]
fn the_red_of_a_wound_is_gone_within_half_a_second() {
    let mut test = Test::new();
    let world = test.0.world_mut();
    let hero = world
        .query_filtered::<Entity, With<Hero>>()
        .single(world)
        .expect("there is a hero");
    let is_red = |test: &mut Test| {
        let world = test.0.world_mut();
        let mut edges = world.query_filtered::<&Visibility, With<vitals::Edge>>();
        *edges.single(world).expect("there is an edge") != Visibility::Hidden
    };
    test.play(0.1);
    assert!(!is_red(&mut test));
    // More than anybody survives
    for lost in [4.0, 400.0] {
        let strike = Strike {
            to: hero,
            by: None,
            damage: lost,
            harm: Harm::Mud,
            at: Vec3::ZERO,
            push: Vec3::ZERO,
            stun: 0.0,
        };
        test.0.world_mut().write_message(Wound {
            strike,
            lost,
            is_critical: false,
        });
        test.play(0.1);
        assert!(is_red(&mut test), "{lost}");
        test.play(0.4);
        assert!(!is_red(&mut test), "{lost}");
    }
}

/// The engine paints a pixel on a stop between two others twice: a dark line in the plate.
#[test]
fn every_ground_is_painted_in_one_piece() {
    let mut test = Test::new();
    let world = test.0.world_mut();
    let mut count = 0;
    for BackgroundGradient(layers) in world.query::<&BackgroundGradient>().iter(world) {
        for layer in layers {
            let stops = match layer {
                Gradient::Linear(gradient) => gradient.stops.len(),
                Gradient::Radial(gradient) => gradient.stops.len(),
                // The clock of a power has sharp edges, and nobody sees them twice.
                Gradient::Conic(_) => continue,
            };
            assert_eq!(stops, 2, "{layer:?}");
            count += 1;
        }
    }
    assert_eq!(count, 1, "the red rim. Dark grounds are pictures: look::dark");
}

// People, quests, the first lesson and Linfa.

/// A quest at one of its tasks.
fn errand(name: &str, step: u8, count: u32) -> Errand {
    Errand {
        name: name.into(),
        step,
        count,
    }
}

fn finished(name: &str) -> Errand {
    errand(name, Errand::DONE, 0)
}

impl Test {
    /// Something has happened in the game.
    fn game(&mut self, change: impl FnOnce(&mut Progress)) {
        change(&mut self.0.world_mut().resource_mut::<Game>().0);
        self.play(0.1);
    }

    /// The compass shows this quest at this task.
    fn asks(&mut self, name: &str, step: u8, count: u32) {
        self.game(|game| {
            game.errands = vec![errand(name, step, count)];
            game.follows = Some(name.into());
        });
    }

    fn goal(&self) -> Option<Vec3> {
        self.0.world().resource::<GoalAt>().0
    }

    fn person(&mut self, id: PersonId, place: Vec3) {
        let person = Person {
            id,
            does: Does::default(),
        };
        self.0.world_mut().spawn((person, Transform::from_translation(place)));
        self.play(0.1);
    }

    /// Nobody has to be told how to run, where the goal is, and so on.
    fn knows(&mut self, hints: &[&str]) {
        let hints = hints.iter().map(|hint| format!("impara-{hint}")).collect();
        self.0.world_mut().resource_mut::<Options>().0.learnt = hints;
        self.play(0.1);
    }

    /// What the line of the task says, if it is there.
    fn task(&mut self) -> Option<String> {
        let (plate, words) = self.0.world().resource::<task::Line>().parts();
        let world = self.0.world();
        let is_there = world.get::<Visibility>(plate) != Some(&Visibility::Hidden);
        is_there.then(|| world.get::<Text>(words).expect("it has words").0.clone())
    }

    /// How many flasks are left, as the display says it, if it says anything.
    fn flasks(&mut self) -> Option<String> {
        let (slot, number) = self.0.world().resource::<hands::Hands>().flask();
        let world = self.0.world();
        let is_there = world.get::<Visibility>(slot) != Some(&Visibility::Hidden);
        is_there.then(|| world.get::<Text>(number).expect("it has a number").0.clone())
    }

    /// Which of these words come up within so many seconds, one after the other.
    fn comes(&mut self, seconds: f32, words: &[&'static str]) -> Vec<&'static str> {
        let mut seen = Vec::new();
        for _ in 0..(seconds * 5.0) as u32 {
            self.play(0.2);
            for word in words {
                if !seen.contains(word) && self.shows(word) {
                    seen.push(*word);
                }
            }
        }
        seen
    }

    fn choose_key(&mut self, control: Control, code: &str) {
        let key = Bound {
            code: code.into(),
            label: String::new(),
        };
        self.0.world_mut().resource_mut::<Options>().0.bind(control, key);
        self.play(0.1);
    }
}

/// Whatever the quests ask for, also those that somebody will write later.
#[test]
fn every_task_leads_to_a_point_with_a_name() {
    let mut test = Test::new();
    for (index, id) in PersonId::ALL.iter().enumerate() {
        test.person(*id, Vec3::new(10.0 + 3.0 * index as f32, 0.0, 14.0));
    }
    let mut tasks = 0;
    for quest in ts_quests::quests() {
        for (step, task) in quest.tasks.iter().enumerate() {
            test.game(|game| {
                // Nobody gives a quest to himself.
                let is_toro = quest.giver.hero() == Some(HeroId::Toro);
                game.hero = if is_toro { HeroId::Ambra } else { HeroId::Toro };
                game.errands = vec![errand(quest.name, step as u8, 0)];
                game.follows = Some(quest.name.into());
            });
            // A forest with all the places that the quests speak of
            let goal = ts_quests::goal(&test.0.world().resource::<Game>().0);
            let names: &[&'static str] = match &goal {
                ts_quests::Goal::Place(name) => std::slice::from_ref(name),
                ts_quests::Goal::Places(names, _) => names,
                _ => &[],
            };
            let mut realm = test.0.world_mut().resource_mut::<Realm>();
            for name in names.iter().copied() {
                let marks = &mut realm.places.landmarks;
                let center = Vec3::new(-60.0, 0.0, 12.0 * marks.len() as f32);
                if marks.iter().all(|mark| mark.name != name) {
                    marks.push(Landmark {
                        name,
                        center,
                        radius: 20.0,
                    });
                }
            }
            test.play(0.1);
            let what = task.what;
            let (goal, name) = (test.goal(), test.goal_name());
            if let What::Cast(_) = what {
                // That can be done anywhere.
                assert_eq!((goal, name), (None, None), "{what:?}");
            } else {
                assert!(goal.is_some(), "{} leads nowhere: {what:?}", quest.name);
                assert!(name.is_some_and(|name| !name.is_empty()), "{what:?} has no name");
            }
            tasks += 1;
        }
    }
    assert!(tasks >= 16, "{tasks}");
    // The main story, step by step
    let places = course().0.places;
    test.game(|game| *game = Progress::new(HeroId::Toro, Difficulty::Facile, 1));
    assert_eq!(test.goal(), Some(places.seeds[0]));
    test.game(|game| game.seeds_found = 0b111);
    assert_eq!(test.goal(), Some(places.heart));
    test.game(|game| game.is_won = true);
    assert_eq!((test.goal(), test.goal_name()), (None, None));
}

/// The map and the sheet lie over a game that rests, and the player chooses there what the compass shows.
#[test]
fn the_goal_follows_what_the_player_chooses_during_a_pause() {
    let mut test = Test::new();
    let mirta = Vec3::new(4.0, 0.0, 9.0);
    test.person(PersonId::Mirta, mirta);
    test.go(Phase::Paused);
    assert_eq!(test.goal(), Some(course().0.places.seeds[0]));
    test.asks(LESSON, 0, 0);
    assert_eq!(test.goal(), Some(mirta));
    test.go(Phase::Running);
    assert!(test.shows("Mirta"));
    // Whoever begins another game starts without a goal of the last one.
    test.go(AppState::MainMenu);
    test.game(|game| *game = Progress::new(HeroId::Toro, Difficulty::Facile, 1));
    test.go(AppState::InGame);
    assert_eq!(test.goal(), Some(course().0.places.seeds[0]));
}

/// The quest counts a vine one step after he has left it, and until then it is the nearest one.
#[test]
fn a_chain_of_vines_leads_on_and_not_back() {
    let mut test = Test::new();
    let Vines(vines) = course().1;
    let end = |index: usize| Some(vines[index].anchor - Vec3::Y * vines[index].length);
    let floor = Ground {
        normal: Vec3::Y,
        capsule: None,
    };
    test.asks("rami", 1, 0);
    test.stand(vines[0].tip + Vec3::new(0.0, -1.0, 4.0), 0.1);
    assert_eq!(test.goal(), end(0));
    for (index, vine) in vines.iter().enumerate().take(2) {
        let next = end(index + 1);
        test.hero(|body: &mut Body| body.mover.ground = None, 0.0);
        test.stand(vine.tip - Vec3::Y, 0.0);
        test.hero(|way: &mut Way| *way = Way::Vine(index), 0.1);
        assert_eq!(test.goal(), next, "there he has to fly next");
        test.hero(|way: &mut Way| *way = Way::Free, 0.1);
        assert_eq!(test.goal(), next, "he has just left vine {index}");
        test.asks("rami", 1, index as u32 + 1);
        test.hero(|body: &mut Body| body.mover.ground = Some(floor), 0.1);
        assert_eq!(test.goal(), next, "he has landed on a platform");
    }
}

#[test]
fn it_says_to_whom_enter_talks() {
    let mut test = Test::new();
    for (person, words) in [
        (PersonId::Mirta, "Parla con Mirta"),
        // The same thing to do, but somebody else
        (PersonId::Ambra, "Parla con Ambra"),
        (PersonId::Zeno, "Parla con Zeno"),
    ] {
        test.set(MainAction::Talk(person));
        assert!(test.shows(words), "{words}");
    }
    test.set(MainAction::Attack);
    assert!(test.shows("Attacca") && !test.shows("Parla con Zeno"));
}

#[test]
fn a_quest_is_told_when_it_begins_and_when_it_ends_and_never_again() {
    const NEW: &str = "Nuovo incarico";
    const DONE: &str = "Incarico concluso";
    const GIFT: &str = "Hai ricevuto un dono";
    let mut test = Test::new();
    // A saved game goes on: the lesson and one quest are finished, another one is open.
    test.go(AppState::MainMenu);
    let mut game = Progress::new(HeroId::Toro, Difficulty::Facile, 1);
    game.errands = vec![finished(LESSON), finished("rami"), errand("acque", 0, 0b1)];
    test.set(Game(game));
    test.go(AppState::InGame);
    let nothing: [&str; 0] = [];
    assert_eq!(test.comes(8.0, &[NEW, DONE, GIFT]), nothing, "that is old");
    test.game(|game| game.errands.push(errand("ferri", 0, 0)));
    assert_eq!(
        test.comes(8.0, &[NEW, DONE, GIFT, "Cuori di rame"]),
        [NEW, "Cuori di rame"]
    );
    // One more altar is no news, and neither is the next task.
    test.game(|game| game.errands[2].count = 0b11);
    test.game(|game| game.errands[2].step = 1);
    assert_eq!(test.comes(8.0, &[NEW, DONE, GIFT]), nothing);
    test.game(|game| game.errands[2].step = Errand::DONE);
    let words = [NEW, DONE, "L'acqua ricorda", GIFT, "Conchiglia del Fiume"];
    assert_eq!(test.comes(12.0, &words), words[1..]);
    // Something that a newer version of the game knows
    test.game(|game| game.errands.push(errand("futuro", 3, 9)));
    assert_eq!(test.comes(4.0, &[NEW, DONE, GIFT]), nothing);
    test.enter_again();
    assert_eq!(test.comes(8.0, &[NEW, DONE, GIFT]), nothing);
}

/// It begins with the game itself, and Mirta has not said a word yet.
#[test]
fn the_first_lesson_is_no_new_quest_but_it_is_finished_one_day() {
    let mut test = Test::new();
    let title = "Primi passi";
    test.asks(LESSON, 0, 0);
    assert!(test.comes(6.0, &["Nuovo incarico", title]).is_empty());
    test.game(|game| game.errands = vec![finished(LESSON)]);
    assert_eq!(
        test.comes(8.0, &["Hai ricevuto un dono", "Incarico concluso", title]),
        ["Incarico concluso", title]
    );
}

#[test]
fn the_flask_says_how_many_are_left_and_is_gone_when_there_are_none() {
    let mut test = Test::new();
    assert_eq!(test.flasks(), None, "a new hero has not been to the village yet");
    for (sap, number) in [
        (3, Some("3")),
        (2, Some("2")),
        (5, Some("5")),
        (0, None),
        (1, Some("1")),
    ] {
        test.game(|game| game.sap = sap);
        assert_eq!(test.flasks().as_deref(), number);
        // Its key comes and goes with it.
        assert_eq!(test.shows("H"), number.is_some(), "{sap}");
    }
}

#[test]
fn the_task_is_there_as_long_as_there_is_one() {
    let mut test = Test::new();
    let mut says = |name: &str, step: u8, count: u32| {
        test.asks(name, step, count);
        test.task().expect("there is something to do")
    };
    assert_eq!(says(LESSON, 0, 0), "Parla con Mirta");
    assert_eq!(says(LESSON, 1, 0), "Sali sulla piattaforma");
    assert_eq!(says(LESSON, 3, 0), "Usa il primo superpotere: Tab");
    assert_eq!(says("rami", 0, 2), "Scaccia i Mostri: 2 su 3");
    assert_eq!(says("acque", 0, 0b1001), "Fermati ad Altari diversi: 2 su 3");
    // The main story, whenever the compass shows nothing else
    test.game(|game| game.follows = None);
    assert_eq!(test.task().as_deref(), Some("Trova i Semi Antichi: 0 su 3"));
    test.game(|game| game.seeds_found = 0b101);
    assert_eq!(test.task().as_deref(), Some("Trova i Semi Antichi: 2 su 3"));
    test.game(|game| game.seeds_found = 0b111);
    assert_eq!(
        test.task().as_deref(),
        Some("Pianta i Semi tra le radici della Grande Ceiba")
    );
    // After the ending it is whatever is left.
    test.game(|game| game.is_won = true);
    assert_eq!(test.task().as_deref(), Some("Fermati ad Altari diversi: 2 su 3"));
    test.game(|game| game.errands = vec![finished("acque")]);
    assert_eq!(test.task(), None);
}

/// A player with one hand on the arrows has changed them.
#[test]
fn every_key_on_the_display_is_the_one_that_the_player_has_chosen() {
    let mut test = Test::new();
    test.game(|game| game.sap = 3);
    test.asks(LESSON, 3, 0);
    let is_there = |test: &mut Test, labels: &[&str]| labels.iter().all(|label| test.shows(label));
    assert!(is_there(&mut test, &["Tab", "Maiusc", "1", "2", "H", "Invio"]));
    for (control, code) in [
        (Control::PotereUno, "KeyU"),
        (Control::PotereDue, "KeyI"),
        (Control::ArmaUno, "Digit7"),
        (Control::ArmaDue, "Digit8"),
        (Control::Cura, "KeyB"),
        (Control::Azione, "KeyR"),
    ] {
        test.choose_key(control, code);
    }
    assert!(is_there(&mut test, &["U", "I", "7", "8", "B", "R"]));
    for old in ["Tab", "Maiusc", "2", "H", "Invio"] {
        assert!(!test.shows(old), "{old}");
    }
    assert_eq!(test.task().as_deref(), Some("Usa il primo superpotere: U"));
    // The hint that is there speaks of it as well.
    test.play(1.5);
    test.teaches("U", "per il superpotere Scossa Tellurica");
    test.choose_key(Control::PotereUno, "KeyZ");
    test.teaches("Z", "per il superpotere Scossa Tellurica");
}

/// Right after loading the display showed the key of before for a moment.
#[test]
fn the_keys_of_the_player_are_there_from_the_first_picture_on() {
    let mut test = Test::loading(Test::parts(), HeroId::Toro, ());
    let key = Bound {
        code: "KeyU".into(),
        label: String::new(),
    };
    let mut options = test.0.world_mut().resource_mut::<Options>();
    options.0.bind(Control::PotereUno, key);
    test.play(1.0 / 60.0);
    assert_eq!(*test.0.world().resource::<State<AppState>>().get(), AppState::Loading);
    assert!(test.shows("U") && test.shows("Maiusc"), "behind the loading screen");
    assert!(!test.shows("Tab"));
}

const EVERYTHING: [&str; 16] = [
    "corri",
    "scala",
    "liana",
    "lascia",
    "ancora",
    "attacca",
    "schiva",
    "potere-uno",
    "potere-due",
    "linfa",
    "parla",
    "mappa",
    "scheda",
    "meta",
    "visuale",
    "altare",
];

/// Another hero begins, and Mirta asks him to do what the player knows by heart. He only wants to know which key it was.
#[test]
fn the_first_lesson_is_explained_to_everybody_for_as_long_as_it_takes() {
    let mut test = Test::new();
    test.knows(&EVERYTHING);
    let Vines(vines) = course().1;
    let index = vines.iter().position(|vine| vine.is_ladder).expect("there is a ladder");
    test.asks(LESSON, 0, 0);
    test.play(3.0);
    assert_eq!(test.hint(), None, "that is said by the prompt in front of her");

    // Up. He is not even near a ladder: the compass leads there.
    test.asks(LESSON, 1, 0);
    test.play(1.0);
    test.teaches("Clic", CLIMB);
    test.play(40.0);
    test.teaches("Clic", CLIMB);
    test.hero(|way: &mut Way| *way = Way::Climb(index, 4.0), 0.5);
    assert_eq!(test.hint(), None, "he does it");
    // He has fallen down again.
    test.hero(|way: &mut Way| *way = Way::Free, 1.5);
    test.teaches("Clic", CLIMB);

    // Over to the next platform, but from the ground nobody reaches a vine.
    test.asks(LESSON, 2, 0);
    test.play(1.5);
    test.teaches("Clic", CLIMB);
    test.stand(vines[0].tip - Vec3::Y, 2.5);
    test.teaches("Clic", "su una liana fiorita per afferrarla");
    test.hero(|way: &mut Way| *way = Way::Vine(0), 2.0);
    test.teaches("Invio", LET_GO);
    test.play(30.0);
    test.teaches("Invio", LET_GO);
    test.hero(|way: &mut Way| *way = Way::Free, 0.0);

    // Both powers, and nobody is there who could be hit.
    for (step, slot, key, power) in [
        (3, 0, "Tab", "Scossa Tellurica"),
        (4, 1, "Maiusc", "Corteccia di Ferro"),
    ] {
        test.asks(LESSON, step, 0);
        test.play(1.5);
        test.teaches(key, &format!("per il superpotere {power}"));
        test.act(Some(Deed::Cast(slot)), 0.1);
        test.act(None, 0.0);
    }
    // Back to her: nothing of this is new to him.
    test.asks(LESSON, 5, 0);
    test.play(3.0);
    assert_eq!(test.hint(), None);
}

#[test]
fn whoever_stands_before_somebody_learns_to_talk() {
    let mut test = Test::new();
    test.asks(LESSON, 0, 0);
    test.set(MainAction::Talk(PersonId::Mirta));
    test.play(1.0);
    test.teaches("Invio", "per parlare con chi ti sta davanti");
    assert!(test.shows("Parla con Mirta"));
    test.go(Phase::Talking);
    test.go(Phase::Running);
    test.play(2.0);
    assert_ne!(
        test.hint().map(|(_, words)| words).as_deref(),
        Some("per parlare con chi ti sta davanti")
    );
    let learnt = &test.0.world().resource::<Options>().0.learnt;
    assert_eq!(learnt[..], ["impara-parla"]);
}

#[test]
fn whoever_is_hurt_learns_to_drink() {
    const DRINK: &str = "per bere la Linfa e curarti";
    let mut test = Test::new();
    test.knows(&["corri", "altare", "meta", "visuale"]);
    test.stand(Vec3::new(50.0, 0.0, 25.0), 0.1);
    let hurt = |test: &mut Test| test.hero(|life: &mut Life| life.now = 0.4 * life.full, 1.5);
    hurt(&mut test);
    assert_eq!(test.hint(), None, "he has nothing to drink");
    test.game(|game| game.sap = 2);
    test.play(1.0);
    test.teaches("H", DRINK);
    // Another power heals him meanwhile.
    test.hero(|conditions: &mut Conditions| conditions.healing = 9.0, 3.0);
    assert_eq!(test.hint(), None);
    test.hero(|conditions: &mut Conditions| conditions.healing = 0.0, 1.0);
    test.teaches("H", DRINK);
    test.game(|game| game.sap = 1);
    test.play(1.5);
    assert_eq!(test.hint(), None);
    assert!(
        test.0
            .world()
            .resource::<Options>()
            .0
            .learnt
            .contains(&"impara-linfa".into())
    );
}

#[test]
fn whoever_is_on_his_way_learns_of_the_sheet_and_of_the_map() {
    let knows = ["corri", "scala", "liana", "meta", "visuale", "altare", "parla"];
    let opens = |test: &mut Test, panel| {
        test.set(FrameInput {
            panel: Some(panel),
            ..default()
        });
        test.set(FrameInput::default());
        test.play(1.5);
    };
    let mut test = Test::new();
    test.knows(&knows);
    let far = Vec3::new(50.0, 0.0, 25.0);
    test.stand(far, 3.0);
    assert_eq!(test.hint(), None, "he has only begun");
    test.asks("acque", 0, 0);
    test.play(1.5);
    test.teaches("C", "per vedere il tuo eroe e gli incarichi");
    opens(&mut test, Panel::Sheet);
    assert_eq!(test.hint(), None);
    // 50 metres on foot, and the first seed lies far away.
    test.game(|game| game.errands.clear());
    for _ in 0..500 {
        test.hero(|body: &mut Body| body.mover.feet.x += 0.1, 1.0 / 60.0);
    }
    test.play(1.5);
    test.teaches("M", "per aprire la mappa");
    opens(&mut test, Panel::Map);
    assert_eq!(test.hint(), None);
    let learnt = &test.0.world().resource::<Options>().0.learnt;
    assert_eq!(learnt[knows.len()..], ["impara-scheda", "impara-mappa"]);
}

/// It told a hero to strike who had nobody before him, only somebody behind a tree.
#[test]
fn nobody_is_told_to_strike_at_nothing() {
    let mut test = Test::new();
    test.knows(&["corri"]);
    let place = Vec3::new(50.0, 0.0, 25.0);
    test.stand(place, 0.1);
    test.aim_from(9.0, Some(EnemyKind::TrollDiFango));
    let enemy = std::mem::take(&mut *test.0.world_mut().resource_mut::<Target>());
    test.play(1.5);
    assert_eq!(test.hint(), None);
    test.set(enemy);
    test.play(1.0);
    test.teaches("Invio", "per attaccare il nemico");
}
