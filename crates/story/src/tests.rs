//! The whole story without a window: a hero that is put to the places by hand.

use bevy::asset::AssetPlugin;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_collision::{Ground, Shape};
use ts_contracts::{ContractsPlugin, Life, Loading, Vines, Way, course};
use ts_core::{Difficulty, EnemyKind, HeroId, Progress};

use super::*;
use crate::glow::Waiting;

#[derive(Resource, Default)]
pub struct Heard {
    pub banners: Vec<&'static str>,
    pub sounds: Vec<Sound>,
    seeds: Vec<u8>,
    pub bursts: Vec<Burst>,
    pub keeps: usize,
    /// Frames in which somebody has written into the running game.
    pub writes: usize,
}

fn listen(
    mut heard: ResMut<Heard>,
    mut banners: MessageReader<Banner>,
    mut sounds: MessageReader<PlaySound>,
    mut seeds: MessageReader<SeedFound>,
    mut bursts: MessageReader<Burst>,
    mut keeps: MessageReader<Keep>,
    game: Res<Game>,
) {
    heard.banners.extend(banners.read().map(|banner| banner.text));
    heard.sounds.extend(sounds.read().map(|sound| sound.sound));
    heard.seeds.extend(seeds.read().map(|seed| seed.0));
    heard.bursts.extend(bursts.read());
    heard.keeps += keeps.read().count();
    heard.writes += usize::from(game.is_changed());
}

pub struct Test(pub App);

impl Test {
    /// Plays a game that has come this far.
    pub fn new(progress: Progress) -> Self {
        Self::at(progress, |_, _| {})
    }

    /// The same in a forest that looks different.
    pub fn at(progress: Progress, change: impl FnOnce(&mut Realm, &mut Vines)) -> Self {
        let hero = progress.hero;
        let mut app = App::new();
        app.add_plugins((TimePlugin, StatesPlugin, AssetPlugin::default(), ContractsPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .add_plugins(StoryPlugin)
            .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
            .init_resource::<Heard>()
            .add_systems(Update, listen);
        let (mut realm, mut vines) = course();
        change(&mut realm, &mut vines);
        let start = realm.places.start;
        app.insert_resource(realm)
            .insert_resource(vines)
            .insert_resource(Game(progress));
        app.finish();
        app.cleanup();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        app.world_mut().spawn((
            Hero { id: hero, held: 0 },
            Life { now: 40.0, full: 100.0 },
            Body::new(Shape::HERO, start + Vec3::X * 20.0, 0.0),
            Way::default(),
        ));
        let mut test = Self(app);
        test.play(0.1);
        test
    }

    pub fn begin() -> Self {
        Self::new(Progress::new(HeroId::Ambra, Difficulty::Facile, 1))
    }

    pub fn play(&mut self, seconds: f32) {
        for _ in 0..(seconds * 60.0).ceil() as u32 {
            self.0.update();
        }
    }

    pub fn game(&self) -> &Progress {
        &self.0.world().resource::<Game>().0
    }

    pub fn heard(&self) -> &Heard {
        self.0.world().resource::<Heard>()
    }

    pub fn places(&self) -> ts_contracts::Places {
        self.0.world().resource::<Realm>().places.clone()
    }

    pub fn stand(&mut self, place: Vec3) {
        let world = self.0.world_mut();
        let mut heroes = world.query_filtered::<&mut Body, With<Hero>>();
        let mut hero = heroes.single_mut(world).unwrap();
        hero.teleport(place, 0.0);
        hero.mover.ground = Some(Ground {
            normal: Vec3::Y,
            capsule: None,
        });
        self.play(0.1);
    }

    /// Enter goes down while it does this.
    pub fn press(&mut self, action: MainAction) {
        *self.0.world_mut().resource_mut::<MainAction>() = action;
        self.0.world_mut().resource_mut::<Intent>().main = true;
        self.play(1.0 / 60.0);
        self.0.world_mut().resource_mut::<Intent>().main = false;
        self.play(0.1);
    }

    fn waiting(&mut self) -> usize {
        let world = self.0.world_mut();
        world.query::<&Waiting>().iter(world).count()
    }

    /// H goes down.
    fn drink(&mut self) {
        self.0.world_mut().resource_mut::<Intent>().heal = true;
        self.play(1.0 / 60.0);
        self.0.world_mut().resource_mut::<Intent>().heal = false;
    }

    fn life(&mut self) -> f32 {
        let world = self.0.world_mut();
        world.query_filtered::<&Life, With<Hero>>().single(world).unwrap().now
    }

    pub fn healing(&mut self) -> f32 {
        let world = self.0.world_mut();
        world.query::<&Conditions>().single(world).unwrap().healing
    }

    pub fn phase(&self) -> Phase {
        *self.0.world().resource::<State<Phase>>().get()
    }
}

#[test]
fn three_seeds_wake_the_heart_and_end_the_story() {
    let mut test = Test::begin();
    assert_eq!(test.waiting(), 3);
    let places = test.places();
    for (count, seed) in [2, 0, 1].into_iter().enumerate() {
        test.stand(places.seeds[usize::from(seed)]);
        // Without all seeds the heart does not answer, and a seed can be taken once.
        test.press(MainAction::Rekindle);
        let keeps = test.heard().keeps;
        test.press(MainAction::TakeSeed(seed));
        assert!(test.heard().keeps > keeps, "nobody has to go to an altar with it");
        test.press(MainAction::TakeSeed(seed));
        assert_eq!(usize::from(test.game().seed_count()), count + 1);
        assert_eq!(test.waiting(), 2 - count, "the seed is gone");
    }
    assert_eq!(test.heard().seeds, [2, 0, 1]);
    for line in ["storia-primo-seme", "storia-secondo-seme", "storia-terzo-seme"] {
        assert_eq!(test.heard().banners.iter().filter(|text| **text == line).count(), 1);
    }
    // Whoever finds a seed without having talked to anybody has learnt enough: Mirta counts her lesson as finished.
    let lesson = ts_quests::quests().iter().find(|quest| quest.name == ts_quests::LESSON);
    let mut expected = Progress::new(HeroId::Ambra, Difficulty::Facile, 1);
    learn(&mut expected, 3 * seed_worth() + lesson.unwrap().worth);
    assert_eq!(
        (test.game().level, test.game().experience),
        (expected.level, expected.experience)
    );

    test.stand(places.heart);
    let keeps = test.heard().keeps;
    test.press(MainAction::Rekindle);
    // Impatient players press it again.
    test.press(MainAction::Rekindle);
    assert_eq!(test.phase(), Phase::Running, "first the heart burns");
    let finale = |test: &Test| test.0.world().resource::<Finale>().0;
    assert!(finale(&test), "the display leaves the picture alone");
    assert_eq!(test.heard().keeps, keeps, "whoever leaves now has not seen the end");
    test.play(TALE.ending.seconds);
    assert_eq!(test.phase(), Phase::Won);
    assert_eq!(test.heard().keeps, keeps + 1);
    // One calm light at the heart, and nothing beside it.
    let bursts = test.heard().bursts.iter();
    let lights: Vec<_> = bursts.filter(|burst| burst.at.distance(places.heart) < 6.0).collect();
    assert!(
        lights.len() == 1 && lights[0].effect == Effect::Awakening && lights[0].at == places.heart,
        "{lights:?}"
    );
    assert_eq!(
        test.heard()
            .sounds
            .iter()
            .filter(|sound| **sound == Sound::Victory)
            .count(),
        1
    );
    // Whoever stays in the forest cannot end the story again.
    assert!(test.game().is_won);
    test.0
        .world_mut()
        .resource_mut::<NextState<Phase>>()
        .set(Phase::Running);
    test.play(0.1);
    test.press(MainAction::Rekindle);
    test.play(TALE.ending.seconds + 1.0);
    assert_eq!(test.phase(), Phase::Running);
    assert_eq!(test.heard().keeps, keeps + 1);
    // The forest thanks the player once.
    let thanks = |test: &Test| {
        let banners = test.heard().banners.iter();
        banners.filter(|text| **text == "storia-grazie").count()
    };
    test.play(20.0);
    assert_eq!(thanks(&test), 1);
    // It greets him as well when he comes back to it another day.
    let mut test = Test::new(test.game().clone());
    test.play(20.0);
    assert_eq!(test.heard().banners, ["storia-grazie", ts_quests::lords().mirta_asks]);
}

/// A shadow of the seed needs a program of its own, which the browser would make in the middle of the game.
#[test]
fn no_light_of_the_story_throws_a_shadow() {
    let mut test = Test::begin();
    let world = test.0.world_mut();
    let mut meshes = world.query_filtered::<Has<bevy::light::NotShadowCaster>, With<Mesh3d>>();
    let lights: Vec<bool> = meshes.iter(world).collect();
    assert!(
        lights.len() >= 9 && lights.iter().all(|is_light| *is_light),
        "{lights:?}"
    );
}

/// One seed lies on a platform. Whoever stands at the foot of the tree has to see that it is up there.
#[test]
fn the_light_of_a_seed_reaches_the_ground_below_it() {
    let mut test = Test::begin();
    let world = test.0.world_mut();
    let mut seeds = world.query::<(&Waiting, &Transform, &Children)>();
    let mut parts = world.query::<(&Transform, &Mesh3d)>();
    let meshes = world.resource::<Assets<Mesh>>();
    let realm = world.resource::<Realm>();
    let mut on_platforms = 0;
    for (_, seed, children) in seeds.iter(world) {
        let ground = realm.solids.ground(seed.translation.x, seed.translation.z);
        let is_high = seed.translation.y - ground > 3.0;
        on_platforms += usize::from(is_high);
        assert_eq!(children.len(), 3, "every part more is a draw call more");
        // Height above the ground of every point that shines: the upright light, and what lies on the ground.
        let mut shining = Vec::new();
        for (place, mesh) in children.iter().filter_map(|child| parts.get(world, child).ok()) {
            let mesh = meshes.get(mesh).expect("the mesh is there");
            let points = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|points| points.as_float3());
            let points = points.expect("a mesh has points").iter();
            shining.push(points.map(|point| {
                let point = (*seed * *place).transform_point((*point).into());
                point.y - realm.solids.ground(point.x, point.z)
            }));
        }
        let mut lowest: Vec<f32> = shining
            .into_iter()
            .map(|points| points.fold(f32::MAX, f32::min))
            .collect();
        lowest.sort_by(f32::total_cmp);
        assert!(
            (-0.1..0.3).contains(&lowest[0]),
            "it ends {} m above the ground",
            lowest[0]
        );
        assert!(
            (-0.1..0.3).contains(&lowest[1]),
            "nothing lies on the ground: {lowest:?}"
        );
    }
    assert_eq!(on_platforms, 1, "this course has one seed on a platform");
}

/// It lay right below the seed, and the tree hid it from everybody who came from the start and from the ladder.
#[test]
fn the_light_on_the_ground_is_seen_from_every_side_of_the_tree() {
    let mut test = Test::begin();
    let world = test.0.world_mut();
    let mut seeds = world.query::<(&Transform, &Children)>();
    let mut meshes_of = world.query::<&Mesh3d>();
    let realm = world.resource::<Realm>();
    let above = realm.places.seeds[0];
    let trees = realm.solids.capsules().iter();
    let tree = trees
        .min_by(|a, b| {
            let far = |tree: &ts_collision::Capsule| tree.segment.a.xz().distance(above.xz());
            far(a).total_cmp(&far(b))
        })
        .expect("there are trees");
    let foot = tree
        .segment
        .a
        .with_y(realm.solids.ground(tree.segment.a.x, tree.segment.a.z));
    let (seed, children) = seeds
        .iter(world)
        .find(|(seed, _)| seed.translation == above)
        .expect("the seed is there");
    // What shines more than faintly close above the ground.
    let mut shining = Vec::new();
    for mesh in children.iter().filter_map(|child| meshes_of.get(world, child).ok()) {
        let mesh = world.resource::<Assets<Mesh>>().get(mesh).expect("the mesh is there");
        let points = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|points| points.as_float3());
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else {
            continue;
        };
        let points = points.expect("a mesh has points").iter().zip(colors);
        let bright = points.filter(|(_, color)| color[3] > 0.1);
        shining.extend(bright.map(|(point, _)| seed.translation + Vec3::from(*point)));
    }
    shining.retain(|point| point.y - realm.solids.ground(point.x, point.z) < 0.5);
    for step in 0..8 {
        let angle = step as f32 * std::f32::consts::TAU / 8.0;
        let side = Vec2::from_angle(angle);
        let is_lit = shining.iter().any(|point| {
            let away = point.xz() - foot.xz();
            away.length() > tree.radius + 0.5 && away.angle_to(side).abs() < 0.4
        });
        assert!(is_lit, "dark on the side {side}");
    }
}

#[test]
fn a_place_is_remembered_once_when_the_hero_has_been_there() {
    let mut test = Test::begin();
    assert!(test.game().places_found.is_empty(), "the hero starts outside");
    let village = test.places().landmarks[0].clone();
    test.stand(village.center + Vec3::X * (village.radius + 1.0));
    assert!(test.game().places_found.is_empty());
    for _ in 0..2 {
        test.stand(village.center + Vec3::X * (village.radius - 1.0));
        assert_eq!(test.game().places_found, [village.name]);
        test.stand(village.center + Vec3::X * (village.radius + 1.0));
    }
}

#[test]
fn altars_heal_and_save_once_per_visit() {
    let mut test = Test::begin();
    let altar = test.places().altars[0];
    let visit = |test: &mut Test, away: f32| {
        test.stand(altar + Vec3::X * away);
        (test.heard().keeps, test.healing() > 0.0)
    };
    assert_eq!(visit(&mut test, 3.5), (0, false), "too far");
    assert_eq!(visit(&mut test, 2.5), (1, true));
    test.play(TALE.altar.seconds + 1.0);
    assert_eq!(visit(&mut test, 4.0).0, 1, "still there");
    assert_eq!(visit(&mut test, 1.0).0, 1, "still there");
    assert_eq!(visit(&mut test, 9.0).0, 1);
    assert_eq!(visit(&mut test, 1.0).0, 2, "the hero has come back");
    // After a defeat the hero wakes up here.
    test.stand(altar + Vec3::X * 30.0);
    test.0.world_mut().write_message(Respawn);
    test.stand(altar);
    assert_eq!(test.heard().keeps, 2);
}

/// What `ts_combat` does with somebody who is being healed.
fn heal(time: Res<Time>, mut heroes: Query<(&mut Conditions, &mut Life)>) {
    for (mut conditions, mut life) in &mut heroes {
        if conditions.healing > 0.0 {
            life.now = (life.now + conditions.healing_rate * life.full * time.delta_secs()).min(life.full);
            conditions.healing = (conditions.healing - time.delta_secs()).max(0.0);
        }
    }
}

/// A hero with 40 of 100 points of life and so many flasks.
fn thirsty(sap: u8) -> Test {
    let mut progress = Progress::new(HeroId::Ambra, Difficulty::Facile, 1);
    progress.sap = sap;
    let mut test = Test::new(progress);
    test.0.add_systems(FixedUpdate, heal.in_set(SimSet::Damage));
    test
}

#[test]
fn linfa_gives_back_two_fifths_of_the_life_and_empties_a_flask() {
    let mut test = thirsty(3);
    test.play(1.0);
    assert_eq!((test.life(), test.game().sap), (40.0, 3), "not by itself");
    test.drink();
    assert_eq!(test.game().sap, 2);
    let sips = |test: &Test| {
        let sounds = test.heard().sounds.iter();
        sounds.filter(|sound| **sound == Sound::Sip).count()
    };
    test.play(0.1);
    let hero = test.places().start + Vec3::X * 20.0;
    let light = test.heard().bursts.iter().find(|burst| burst.effect == Effect::Healing);
    assert!(
        light.is_some_and(|burst| burst.at.distance(hero) < 0.1),
        "nobody sees it"
    );
    // Impatient players press it again, and lose nothing.
    test.drink();
    test.play(3.0);
    assert!((test.life() - 80.0).abs() < 1.0, "{} points of life", test.life());
    assert_eq!((test.game().sap, sips(&test)), (2, 1));
    test.drink();
    test.play(3.0);
    assert_eq!((test.life(), test.game().sap), (100.0, 1));
    // Whoever is well does not drink.
    test.drink();
    test.play(1.0);
    assert_eq!((test.game().sap, sips(&test)), (1, 2));
    assert_eq!(test.heard().keeps, 0, "a sip is not worth a saved game");
}

#[test]
fn empty_flasks_are_mentioned_once_until_there_is_something_to_drink_again() {
    let mut test = thirsty(0);
    let altar = test.places().altars[0];
    let ask = |test: &mut Test| {
        let world = test.0.world_mut();
        world.query::<&mut Life>().single_mut(world).unwrap().now = 40.0;
        test.drink();
        test.play(TALE.altar.seconds + 0.1);
        let banners = test.heard().banners.iter();
        banners.filter(|text| **text == "avviso-linfa-finita").count()
    };
    assert_eq!([ask(&mut test), ask(&mut test)], [1, 1]);
    assert_eq!(test.life(), 40.0);
    test.stand(altar);
    assert_eq!(test.game().sap, 3);
    assert!(test.heard().banners.contains(&"avviso-altare"));
    // Far away again, and as thirsty as before.
    test.stand(altar + Vec3::X * 20.0);
    test.play(TALE.altar.seconds);
    assert_eq!([ask(&mut test), ask(&mut test), ask(&mut test)], [1; 3]);
    assert_eq!(test.game().sap, 0);
    assert_eq!([ask(&mut test), ask(&mut test)], [2, 2]);
}

/// The hero wakes up at an altar after a defeat, and goes on there with a saved game.
#[test]
fn an_altar_fills_the_flasks_of_whoever_appears_there() {
    let mut test = thirsty(1);
    let altar = test.places().altars[0];
    test.0.world_mut().write_message(Respawn);
    test.stand(altar);
    assert_eq!((test.game().sap, test.heard().keeps), (3, 0));
    assert!(test.heard().banners.is_empty(), "he has not come to it by himself");
    // The shell of Iara holds more.
    let mut progress = test.game().clone();
    progress.errands.push(ts_core::Errand {
        name: "acque".into(),
        step: ts_core::Errand::DONE,
        count: 0,
    });
    let mut test = Test::new(progress);
    test.stand(altar);
    assert_eq!(test.game().sap, 5);
}

#[test]
fn fights_bring_experience_and_levels() {
    let mut test = Test::begin();
    let needed = ts_rules::next_level(1).unwrap();
    let fights = needed.div_ceil(worth(EnemyKind::TrollDiFango));
    for _ in 0..fights {
        test.0.world_mut().write_message(Defeat {
            who: Entity::PLACEHOLDER,
            enemy: Some(EnemyKind::TrollDiFango),
            at: Vec3::ZERO,
        });
        test.play(0.05);
    }
    assert_eq!(test.game().level, 2);
    assert!(test.heard().banners.contains(&"avviso-livello"));
    assert!(test.heard().sounds.contains(&Sound::LevelUp));
}

#[test]
fn a_new_game_begins_with_the_story_and_an_old_one_does_not() {
    let mut test = Test::begin();
    test.play(12.0);
    assert_eq!(test.heard().banners, ["storia-inizio", "storia-compito"]);
    let mut old = test.game().clone();
    old.place = Some([1.0, 2.0, 3.0]);
    old.seconds_played = 300.0;
    old.seeds_found = 0b101;
    let mut test = Test::new(old);
    test.play(12.0);
    // Nobody knows whether he has heard this: `lords.rs`.
    assert_eq!(test.heard().banners, [ts_quests::lords().mirta_asks]);
    assert_eq!(test.waiting(), 1, "only the missing seed waits");
}

#[test]
fn it_is_ready_soon() {
    let mut app = App::new();
    app.add_plugins((TimePlugin, StatesPlugin, AssetPlugin::default(), ContractsPlugin))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .add_plugins(StoryPlugin);
    app.finish();
    app.cleanup();
    assert!(!app.world().resource::<Loading>().is_done());
    for _ in 0..12 {
        app.update();
    }
    assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Title);
}

#[test]
fn whoever_leaves_while_the_heart_catches_fire_sees_the_ending_later() {
    let mut progress = Progress::new(HeroId::Ambra, Difficulty::Facile, 1);
    progress.seeds_found = 0b111;
    progress.place = Some([0.0; 3]);
    progress.seconds_played = 300.0;
    let mut test = Test::new(progress);
    let heart = test.places().heart;
    test.stand(heart);
    test.press(MainAction::Rekindle);
    assert!(!test.game().is_won, "this is what gets saved");
    // To the menu before the light has reached the branches, and on with the saved game.
    for state in [AppState::MainMenu, AppState::InGame] {
        test.0.world_mut().resource_mut::<NextState<AppState>>().set(state);
        test.play(0.5);
    }
    test.press(MainAction::Rekindle);
    test.play(TALE.ending.seconds + 1.0);
    assert_eq!(test.phase(), Phase::Won, "nobody ever reads the epilogue");
}
