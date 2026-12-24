//! What the display shows, without a window and without a graphics card.

use bevy::asset::AssetPlugin;
use bevy::image::ImagePlugin;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_collision::{Ground, Shape};
use ts_contracts::{
    Act, Banner, Body, Cause, ContractsPlugin, Deed, Enemy, Energy, FrameInput, Game, Harm, Hero, Life, MainAction,
    MainCamera, Options, Realm, Recharge, SaveTrouble, Saving, Strike, Target, Vines, Way, Wound, course,
};
use ts_core::{Difficulty, EnemyKind, HeroId, Progress};
use ts_i18n::{names, text};

use super::*;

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
            .insert_resource(Game(Progress::new(id, Difficulty::Facile, 1)));
        app.world_mut().spawn((MainCamera, Transform::from_translation(start)));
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
    let altar = "L'Altare cura le tue ferite e salva la partita.";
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
            "La luce verde segnala un Altare: ti cura e salva la partita.",
            "L'Altare cura le tue ferite e salva la partita.",
        ),
        (
            SaveTrouble::TooNew,
            "La luce verde segnala un Altare: ti cura.",
            "L'Altare cura le tue ferite.",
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
const GOAL: &str = "Segui il segno dorato in alto: ti porta al prossimo Seme Antico.";
const DODGE: &str = "per schivare, quando sul nemico brilla una stella";
const CLIMB: &str = "su una scala di liane per salire";
const ALTAR: &str = "La luce verde segnala un Altare: ti cura e salva la partita.";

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
    test.teaches("Invio", "per lasciarti andare, quando la liana ti porta in avanti");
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
    test.teaches("", "La luce verde segnala un Altare: ti cura e salva la partita.");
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

#[test]
fn whoever_goes_on_with_a_game_is_not_taught_again() {
    let hints_of = |change: &dyn Fn(&mut Progress)| {
        let mut test = Test::new();
        test.go(AppState::MainMenu);
        let mut game = Progress::new(HeroId::Toro, Difficulty::Facile, 1);
        game.place = Some([50.0, 0.0, 25.0]);
        change(&mut game);
        test.set(Game(game));
        test.go(AppState::InGame);
        test.stand(Vec3::new(50.0, 0.0, 25.0), 3.0);
        let first = test.hint();
        test.play(8.0);
        [first, test.hint()].map(|hint| hint.map(|(_, words)| words))
    };
    assert_eq!(hints_of(&|_| {}), [None, Some(GOAL.into())]);
    assert_eq!(hints_of(&|game| game.seeds_found = 1), [None, None]);
    // Whoever has left at once has never run.
    let start = course().0.places.start;
    assert_eq!(
        hints_of(&|game| game.place = Some(start.into()))[0].as_deref(),
        Some(RUN)
    );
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
    test.0
        .world_mut()
        .spawn((enemy, life, Transform::from_translation(wood + Vec3::X * 6.0)));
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
