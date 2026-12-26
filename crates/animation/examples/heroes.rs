//! Pictures of the heroes: `cargo run -p ts_animation --example heroes -- [--to <folder>] [what...]`, in `artifacts/heroes/`
//! without a folder.
//!
//! `lineup` shows all four from the front and from behind, `slope` on steep ground, `close` each of them from near by, `clips` the
//! recorded movements (to choose the numbers in `assets/data/looks.ron`), `moves` one hero after the other running, leaping,
//! swinging, fighting and falling, and `worn` what they wear from behind: with either weapon in hand, and with both on the body on
//! a vine and on a ladder. `people` shows the village: everybody standing, talking and dancing, and how each of them turns to a hero
//! who comes from behind. `films` shows as rows of pictures how heavy the bodies are: `corsa` starts, runs and stops, `giro` turns on
//! the spot, `scala` climbs a ladder, `colpi` strikes with either weapon, and `schivata` rolls out of a blow. `moves:iara` shows one of
//! them only.

use std::f32::consts::PI;
use std::sync::OnceLock;
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use ts_animation::{AnimationPlugin, Clip, Still};
use ts_collision::{Ground, Nearby, Shape};
use ts_contracts::{
    Act, Body, Course, Deed, Does, Energy, Figure, Harm, Hero, Loading, MainCamera, Person, Realm, Rungs, SimSet,
    Stage, Strike, Vine, Vines, Way, Wound,
};
use ts_core::{HeroId, PersonId};

/// Where the pictures go.
static FOLDER: OnceLock<String> = OnceLock::new();

fn file(name: &str) -> String {
    format!("{}/{name}.png", FOLDER.get().map_or("artifacts/heroes", String::as_str))
}

fn main() {
    let mut wishes: Vec<String> = std::env::args().skip(1).collect();
    if wishes.first().is_some_and(|wish| wish == "--to") && wishes.len() > 1 {
        let _ = FOLDER.set(wishes.remove(1));
        wishes.remove(0);
    }
    if wishes.is_empty() {
        wishes = ["lineup", "moves"].map(str::to_owned).to_vec();
    }
    for wish in &wishes {
        match wish.split_once(':').unwrap_or((wish, "")) {
            ("lineup", _) => lineup(),
            ("clips", only) => clips(only),
            ("close", only) => close(only),
            ("slope", _) => slope(),
            ("moves", only) => {
                for hero in HeroId::ALL.iter().filter(|hero| only.is_empty() || hero.key() == only) {
                    moves(*hero);
                }
            }
            ("films", only) => {
                for hero in HeroId::ALL.iter().filter(|hero| only.is_empty() || hero.key() == only) {
                    films(*hero);
                }
            }
            ("worn", only) => {
                for hero in HeroId::ALL.iter().filter(|hero| only.is_empty() || hero.key() == only) {
                    worn(*hero);
                }
            }
            ("people", only) => {
                village();
                for id in PersonId::ALL.iter().filter(|id| only.is_empty() || id.key() == only) {
                    turn(*id);
                }
            }
            _ => eprintln!("unknown: {wish}"),
        }
    }
}

/// The ground of the studio.
#[derive(Component)]
struct Ground3d;

fn studio(app: &mut App) {
    app.add_plugins(AnimationPlugin).add_systems(Startup, light_studio);
}

fn light_studio(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 0.5, ..default() }),
        Transform::default(),
    ));
    commands.spawn((
        Ground3d,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(40.0, 40.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.3, 0.35, 0.25))),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 8000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(2.0, 5.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        brightness: 400.0,
        ..default()
    });
    commands.insert_resource(ClearColor(Color::srgb(0.45, 0.5, 0.5)));
}

fn look(stage: &mut Stage, eye: Vec3, at: Vec3) {
    let mut cameras = stage.world().query_filtered::<&mut Transform, With<MainCamera>>();
    for mut camera in cameras.iter_mut(stage.world()) {
        *camera = Transform::from_translation(eye).looking_at(at, Vec3::Y);
    }
}

/// Waits until every figure and every person has a model.
fn wait(stage: &mut Stage) {
    stage.play_until("the heroes", |world| {
        let mut figures = world.query_filtered::<(), Or<(With<Figure>, With<Person>)>>();
        let count = figures.iter(world).count();
        let mut visible = world.query::<(&WorldAssetRoot, &Visibility)>();
        let is_loaded = world.resource::<Loading>().is_done();
        is_loaded
            && count > 0
            && visible
                .iter(world)
                .filter(|(_, visible)| **visible != Visibility::Hidden)
                .count()
                == count
    });
    stage.play(0.4);
}

fn lineup() {
    let mut stage = Stage::new(studio);
    for (i, hero) in HeroId::ALL.iter().enumerate() {
        let place = Transform::from_xyz(1.15 * (i as f32 - 1.5), 0.0, 0.0);
        stage.world().spawn((Figure { hero: *hero, held: 0 }, place));
    }
    wait(&mut stage);
    look(&mut stage, Vec3::new(0.0, 1.3, 5.6), Vec3::Y * 0.93);
    for (held, which) in [(0, ""), (1, "_second")] {
        for (side, turn) in [("front", PI), ("back", 0.0)] {
            let mut figures = stage.world().query::<(&mut Figure, &mut Transform)>();
            for (mut figure, mut at) in figures.iter_mut(stage.world()) {
                figure.held = held;
                at.rotation = Quat::from_rotation_y(turn);
            }
            stage.play(0.4);
            stage.picture(file(&format!("lineup_{side}{which}")));
        }
    }
}

/// Everybody of the village in a row, with the hero where the camera is.
fn village() {
    let mut stage = Stage::new(studio);
    let mut people = Vec::new();
    for (i, id) in PersonId::ALL.iter().enumerate() {
        let person = Person {
            id: *id,
            does: Does::Stands,
        };
        let place = Transform::from_xyz(1.25 * (i as f32 - 2.0), 0.0, 0.0);
        people.push(stage.world().spawn((person, place.looking_to(Vec3::Z, Vec3::Y))).id());
    }
    let hero = Hero {
        id: HeroId::Ambra,
        held: 0,
    };
    stage.world().spawn((hero, Transform::from_xyz(0.0, 0.0, 4.6)));
    wait(&mut stage);
    stage.play(1.2);
    for (name, does) in [("stand", Does::Stands), ("talk", Does::Talks), ("dance", Does::Dances)] {
        for person in &people {
            let mut person = stage.world().entity_mut(*person);
            person.get_mut::<Person>().expect("a person").does = does;
        }
        stage.play(0.9);
        look(&mut stage, Vec3::new(0.0, 1.35, 6.4), Vec3::Y * 0.9);
        for i in 0..if does == Does::Dances { 18 } else { 3 } {
            stage.play(0.34);
            stage.picture(file(&format!("people/{name}_{i:02}")));
        }
        for (i, id) in PersonId::ALL.iter().enumerate() {
            let at = Vec3::new(1.25 * (i as f32 - 2.0), 0.95, 0.0);
            for (side, from) in [
                ("front", Vec3::new(0.9, 0.35, 3.2)),
                ("back", Vec3::new(0.7, 0.5, -3.2)),
            ] {
                look(&mut stage, at + from, at);
                stage.play(0.02);
                stage.picture(file(&format!("people/{}_{name}_{side}", id.key())));
            }
        }
    }
}

/// Somebody turns to a hero who appears behind him, and begins to talk.
fn turn(id: PersonId) {
    let mut stage = Stage::new(studio);
    let person = Person { id, does: Does::Stands };
    let person = stage
        .world()
        .spawn((person, Transform::default().looking_to(Vec3::NEG_Z, Vec3::Y)))
        .id();
    wait(&mut stage);
    look(&mut stage, Vec3::new(1.6, 1.5, 4.0), Vec3::Y * 0.85);
    let hero = Hero {
        id: HeroId::Ambra,
        held: 0,
    };
    stage.world().spawn((hero, Transform::from_xyz(1.6, 0.0, 4.0)));
    for i in 0..12 {
        stage.play(0.1);
        stage.picture(file(&format!("people/turn/{}_{i:02}", id.key())));
        if i == 8 {
            let mut person = stage.world().entity_mut(person);
            person.get_mut::<Person>().expect("a person").does = Does::Talks;
        }
    }
}

/// Every hero from near by: head, chest, legs, and all from behind.
fn close(only: &str) {
    let mut stage = Stage::new(studio);
    let heroes: Vec<HeroId> = HeroId::ALL
        .iter()
        .copied()
        .filter(|hero| only.is_empty() || hero.key() == only)
        .collect();
    for (i, hero) in heroes.iter().enumerate() {
        for (side, turn) in [(0.0, PI - 0.35), (3.0, 0.35)] {
            let place = Transform::from_xyz(8.0 * i as f32 + side, 0.0, 0.0).with_rotation(Quat::from_rotation_y(turn));
            stage.world().spawn((Figure { hero: *hero, held: 0 }, place));
        }
    }
    wait(&mut stage);
    stage.play(0.5);
    for (i, hero) in heroes.iter().enumerate() {
        for (name, side, height, far) in [
            ("head", 0.0, 1.55, 1.5),
            ("chest", 0.0, 1.15, 2.1),
            ("legs", 0.0, 0.42, 2.0),
            ("behind", 3.0, 1.2, 2.6),
        ] {
            let at = Vec3::new(8.0 * i as f32 + side, height, 0.0);
            look(&mut stage, at + Vec3::new(0.0, 0.12, far), at);
            stage.play(0.05);
            stage.picture(file(&format!("close/{}_{name}", hero.key())));
        }
    }
}

/// Standing and running across, up and down a steep slope.
fn slope() {
    let normal = Vec3::new(0.0, 1.0, 0.5).normalize();
    let mut stage = Stage::new(studio);
    let mut figures = Vec::new();
    for (i, hero) in HeroId::ALL.iter().enumerate() {
        let feet = Vec3::X * 1.3 * (i as f32 - 1.5);
        let mut body = Body::new(Shape::HERO, feet, [PI / 2.0, 0.0, PI, 2.2][i]);
        body.mover.ground = Some(Ground { normal, capsule: None });
        let figure = Figure { hero: *hero, held: 1 };
        figures.push(stage.world().spawn((figure, Way::Free, body)).id());
    }
    wait(&mut stage);
    // The ground of the studio is there from the first frame on, not before.
    let mut grounds = stage.world().query_filtered::<&mut Transform, With<Ground3d>>();
    for mut ground in grounds.iter_mut(stage.world()) {
        ground.rotation = Quat::from_rotation_arc(Vec3::Y, normal);
    }
    look(&mut stage, Vec3::new(3.4, 1.6, 5.4), Vec3::new(0.0, 0.8, 0.0));
    stage.play(0.6);
    stage.picture(file("slope_stand"));
    for entity in figures {
        let mut entity = stage.world().entity_mut(entity);
        let mut body = entity.get_mut::<Body>().expect("everybody has a body");
        let ahead = Quat::from_rotation_y(body.yaw) * Vec3::NEG_Z;
        body.mover.velocity = (ahead - normal * ahead.dot(normal)).normalize() * 5.0;
    }
    stage.play(0.7);
    for i in 0..3 {
        stage.play(0.1);
        stage.picture(file(&format!("slope_run_{i}")));
    }
}

fn clips(only: &str) {
    const COUNT: usize = 10;
    let mut stage = Stage::new(studio);
    let figures: Vec<Entity> = (0..COUNT)
        .map(|i| {
            let place =
                Transform::from_xyz(1.0 * (i as f32 - 4.5), 0.0, 0.0).with_rotation(Quat::from_rotation_y(PI + 0.9));
            stage
                .world()
                .spawn((
                    Figure {
                        hero: HeroId::Zeno,
                        held: 0,
                    },
                    place,
                    Still(Clip::Idle, 0.0),
                ))
                .id()
        })
        .collect();
    wait(&mut stage);
    look(&mut stage, Vec3::new(0.0, 1.6, 11.0), Vec3::Y * 0.9);
    for clip in Clip::ALL {
        if !only.is_empty() && !only.split(',').any(|name| name == clip.name()) {
            continue;
        }
        for (i, figure) in figures.iter().enumerate() {
            stage.world().entity_mut(*figure).insert(Still(*clip, 0.1 * i as f32));
        }
        stage.play(0.05);
        stage.picture(file(&format!("clips/{}", clip.name())));
    }
}

/// What the hero does in the film.
#[derive(Resource, Default)]
struct Script {
    wish: Vec3,
    leap: Option<Vec3>,
    /// Vine, and the widest angle.
    swing: Option<(usize, f32)>,
    climb: Option<(usize, f32)>,
    /// Angle by which he still has to turn on the spot.
    turn: f32,
    /// Whether he needs the time that the game gives him to start and to stop, and how fast he is.
    is_heavy: bool,
    speed: Vec3,
    seconds: f32,
}

fn play_script(
    mut script: ResMut<Script>,
    realm: Res<Realm>,
    mut vines: ResMut<Vines>,
    mut heroes: Query<(&mut Body, &mut Way), With<Hero>>,
    mut nearby: Local<Nearby>,
) {
    const STEP: f32 = 1.0 / 60.0;
    script.seconds += STEP;
    let Ok((mut body, mut way)) = heroes.single_mut() else {
        return;
    };
    if let Some((index, widest)) = script.swing {
        let vine = &mut vines.0[index];
        let angle = widest * (script.seconds * (9.81 / vine.length).sqrt() * 1.2).sin();
        let before = vine.tip;
        vine.tip = vine.anchor + Vec3::new(0.0, -angle.cos(), -angle.sin()) * vine.length;
        body.mover.launch((vine.tip - before) / STEP);
        body.mover.feet = vine.tip - Vec3::Y * 2.05;
        *way = Way::Vine(index);
    } else if let Some((index, speed)) = script.climb {
        body.mover.feet += Vec3::Y * speed * STEP;
        *way = Way::Climb(index, speed);
    } else {
        if let Some(velocity) = script.leap.take() {
            body.mover.launch(velocity);
        }
        // The numbers of hero.ron.
        let change = if script.wish == Vec3::ZERO { 52.0 } else { 41.0 };
        let change = if script.is_heavy { change * STEP } else { f32::MAX };
        script.speed = script.speed + (script.wish - script.speed).clamp_length_max(change);
        body.mover.walk(&realm.solids, &mut nearby, script.speed);
        body.turn_to(script.wish, 14.0 * STEP);
        let turn = script.turn.clamp(-14.0 * STEP, 14.0 * STEP);
        script.turn -= turn;
        body.yaw += turn;
        *way = Way::Free;
    }
}

struct Film {
    stage: Stage,
    name: &'static str,
    /// Where its pictures go.
    folder: &'static str,
    entity: Entity,
}

impl Film {
    fn new(hero: HeroId) -> Self {
        let mut stage = Stage::new(|app| {
            app.add_plugins((AnimationPlugin, Course(hero)))
                .init_resource::<Script>()
                .add_systems(FixedUpdate, play_script.in_set(SimSet::Movement));
        });
        let start = stage.world().resource::<Realm>().places.start;
        let camera = (
            MainCamera,
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection { fov: 0.6, ..default() }),
        );
        stage.world().spawn(camera);
        let figure = Figure { hero, held: 0 };
        let energy = Energy { now: 1.0, full: 1.0 };
        let body = Body::new(Shape::HERO, start + Vec3::Y * 0.02, 0.0);
        let entity = stage
            .world()
            .spawn((Hero { id: hero, held: 0 }, figure, energy, Way::Free, body))
            .id();
        wait(&mut stage);
        Self {
            stage,
            name: hero.key(),
            folder: "moves",
            entity,
        }
    }

    fn script(&mut self, change: impl FnOnce(&mut Script)) {
        let mut script = self.stage.world().resource_mut::<Script>();
        script.seconds = 0.0;
        change(&mut script);
    }

    fn put(&mut self, feet: Vec3, yaw: f32) {
        self.script(|script| *script = Script::default());
        self.teleport(feet, yaw);
        self.stage.play(0.6);
    }

    /// Hangs him on a ladder, where he rests.
    fn hang(&mut self, ladder: usize, feet: Vec3) {
        self.script(|script| {
            *script = Script {
                climb: Some((ladder, 0.0)),
                ..default()
            }
        });
        self.teleport(feet, 0.0);
        self.stage.play(0.5);
    }

    fn teleport(&mut self, feet: Vec3, yaw: f32) {
        let mut entity = self.stage.world().entity_mut(self.entity);
        entity
            .get_mut::<Body>()
            .expect("the hero has a body")
            .teleport(feet, yaw);
        *entity.get_mut::<Act>().expect("the hero acts") = Act::default();
    }

    fn hold(&mut self, slot: u8) {
        let mut entity = self.stage.world().entity_mut(self.entity);
        entity.get_mut::<Figure>().expect("the hero is dressed").held = slot;
        entity.get_mut::<Hero>().expect("this is the hero").held = slot;
        self.stage.play(0.4);
    }

    fn act(&mut self, deed: Deed, lasts: f32) {
        self.stage
            .world()
            .entity_mut(self.entity)
            .get_mut::<Act>()
            .expect("the hero acts")
            .begin(deed, lasts);
    }

    /// Takes a picture. `from` is the place of the camera seen from the hero: right, up, ahead.
    fn shoot(&mut self, what: &str, from: Vec3) {
        self.shoot_at(what, from, 1.05);
    }

    /// The same with the middle of the picture at some height above the feet.
    fn shoot_at(&mut self, what: &str, from: Vec3, height: f32) {
        let hero = self.stage.world().entity(self.entity);
        let place = *hero.get::<Transform>().expect("the hero is somewhere");
        let middle = place.translation + Vec3::Y * height;
        self.picture(what, middle, place.rotation * Vec3::new(from.x, from.y, -from.z));
    }

    /// The same with places in the world: the middle of the picture, and the camera seen from there.
    fn picture(&mut self, what: &str, middle: Vec3, eye: Vec3) {
        look(&mut self.stage, middle + eye, middle);
        // The sun of the course stands behind the camera, to the left.
        let light = Quat::from_rotation_y(-0.7) * eye.with_y(0.0).normalize() * 5.0 + Vec3::Y * 5.0;
        let mut suns = self
            .stage
            .world()
            .query_filtered::<&mut Transform, With<DirectionalLight>>();
        for mut sun in suns.iter_mut(self.stage.world()) {
            *sun = Transform::from_translation(light).looking_at(Vec3::ZERO, Vec3::Y);
        }
        // The time stands still while the picture is taken.
        self.stage
            .world()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        self.stage.play(1.0 / 60.0);
        self.stage
            .picture(file(&format!("{}/{}_{what}", self.folder, self.name)));
        self.stage
            .world()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / 60));
    }
}

fn moves(hero: HeroId) {
    let mut film = Film::new(hero);
    // Beside the row of trunks, with a free way ahead.
    let start = film.stage.world().resource::<Realm>().places.start + Vec3::new(5.0, 0.6, 0.0);
    let side = Vec3::new(4.2, 0.4, 1.6);
    let front = Vec3::new(1.6, 0.5, 4.0);
    film.shoot("stand", front);
    for (name, speed) in [("walk", 1.2), ("run", 6.0)] {
        film.put(start, 0.0);
        film.script(|script| script.wish = Vec3::NEG_Z * speed);
        film.stage.play(0.9);
        for i in 0..4 {
            film.stage.play(0.11);
            film.shoot(&format!("{name}_{i}"), side);
        }
    }
    film.script(|script| {
        script.leap = Some(Vec3::new(0.0, 6.0, -7.0));
    });
    for i in 0..5 {
        film.stage.play([0.1, 0.18, 0.2, 0.2, 0.17][i]);
        film.shoot(&format!("leap_{i}"), side);
    }
    film.put(start, 0.0);
    film.script(|script| script.swing = Some((1, 0.75)));
    film.stage.play(1.0);
    for i in 0..6 {
        film.stage.play(0.33);
        film.shoot(&format!("swing_{i}"), if i % 2 == 0 { side } else { front });
    }
    film.shoot_at("swing_hands", Vec3::new(0.5, 0.2, 0.9), 2.05);
    film.put(start, 0.0);
    let ladder = film.stage.world().resource::<Vines>().0.len() - 1;
    let vine = film.stage.world().resource::<Vines>().0[ladder];
    film.put(vine.tip.with_y(2.0) + Vec3::Z * 0.42, 0.0);
    film.script(|script| script.climb = Some((ladder, 2.0)));
    for i in 0..4 {
        film.stage.play(0.12);
        film.shoot(
            &format!("climb_{i}"),
            Vec3::new(3.0, 0.3, if i % 2 == 0 { 0.4 } else { -3.0 }),
        );
        film.shoot_at(&format!("climb_hands_{i}"), Vec3::new(1.2, 0.1, -0.8), 1.6);
    }
    film.put(start, 0.0);
    film.act(Deed::Dodge, 0.42);
    film.script(|script| script.wish = Vec3::NEG_Z * 9.0);
    for i in 0..4 {
        film.stage.play(0.075);
        film.shoot(&format!("roll_{i}"), side);
    }
    for slot in 0..2u8 {
        film.put(start, 0.0);
        film.hold(slot);
        film.shoot(&format!("weapon{slot}"), front);
        for (number, lasts) in [(0u8, 0.7), (1, 0.7)] {
            film.act(Deed::Attack(number), lasts);
            for i in 0..5 {
                film.stage.play([0.12, 0.09, 0.05, 0.14, 0.15][i]);
                film.shoot(&format!("blow{slot}{number}_{i}"), if slot == 0 { side } else { front });
            }
            film.stage.play(0.5);
        }
    }
    for number in 0..2u8 {
        film.put(start, 0.0);
        film.act(Deed::Cast(number), 0.7);
        for i in 0..4 {
            film.stage.play(0.11);
            film.shoot(&format!("cast{number}_{i}"), front);
        }
    }
    film.put(start, 0.0);
    film.act(Deed::Stagger, 0.4);
    film.stage.play(0.12);
    film.shoot("hit", side);
    // A small wound while it stands: the body gives way and comes back.
    film.put(start, 0.0);
    film.stage.play(0.6);
    let strike = Strike {
        to: film.entity,
        by: None,
        damage: 5.0,
        harm: Harm::Blunt,
        at: start + Vec3::Y,
        push: Vec3::Z * 2.0,
        stun: 0.0,
    };
    let wound = Wound {
        strike,
        lost: 5.0,
        is_critical: false,
    };
    film.stage.world().write_message(wound);
    for i in 0..4 {
        film.stage.play(0.07);
        film.shoot(&format!("flinch_{i}"), side);
    }
    film.put(start, 0.0);
    film.act(Deed::Down, 2.0);
    for i in 0..4 {
        film.stage.play(0.5);
        film.shoot(&format!("down_{i}"), side);
    }
}

/// Whether the hero has weight: rows of pictures of whatever carries him, twenty in a second.
fn films(hero: HeroId) {
    const EVERY: f32 = 0.05;
    let mut film = Film::new(hero);
    let start = film.stage.world().resource::<Realm>().places.start + Vec3::new(5.0, 0.6, 0.0);
    film.folder = "corsa";
    film.put(start, 0.0);
    for (what, wish) in [("0start", Vec3::NEG_Z * 6.0), ("1stop", Vec3::ZERO)] {
        film.script(|script| (script.wish, script.is_heavy) = (wish, true));
        for i in 0..10 {
            film.shoot_at(&format!("{what}_{i}"), Vec3::new(4.2, 0.3, 0.6), 0.9);
            film.stage.play(EVERY);
        }
        film.stage.play(0.4);
    }
    film.folder = "giro";
    film.put(start, 0.0);
    let middle = film
        .stage
        .world()
        .entity(film.entity)
        .get::<Transform>()
        .expect("he is there")
        .translation;
    film.script(|script| script.turn = 2.0 * PI);
    for i in 0..14 {
        film.picture(&format!("{i:02}"), middle + Vec3::Y * 0.85, Vec3::new(1.2, 1.3, -3.6));
        film.stage.play(EVERY);
    }
    film.folder = "scala";
    film.put(start, 0.0);
    let ladder = film.stage.world().resource::<Vines>().0.len() - 1;
    let vine = with_rungs(&mut film, ladder);
    // The upper end is two metres above the platform.
    let top = vine.anchor.y - 2.0;
    for (what, speed, high) in [("0up", 4.0, -3.2), ("1top", 4.0, -0.9), ("2down", -4.0, -1.0)] {
        film.hang(ladder, vine.tip.with_y(top + high) + Vec3::Z * 0.42);
        film.script(|script| script.climb = Some((ladder, speed)));
        for i in 0..8 {
            let from = match what {
                "0up" => Vec3::new(3.0, 0.4, -2.0),
                "1top" => Vec3::new(1.9, 1.5, -2.6),
                _ => Vec3::new(0.9, 0.5, -3.4),
            };
            film.shoot_at(&format!("{what}_{i}"), from, 1.0);
            film.stage.play(EVERY);
            let is_up = film
                .stage
                .world()
                .entity(film.entity)
                .get::<Body>()
                .expect("a body")
                .mover
                .feet
                .y
                >= top;
            if is_up {
                film.script(|script| *script = Script::default());
            }
        }
    }
    for (i, from) in [Vec3::new(0.7, 0.3, -1.6), Vec3::new(1.5, 0.1, -0.5)]
        .into_iter()
        .enumerate()
    {
        film.hang(ladder, vine.tip.with_y(top - 3.0) + Vec3::Z * 0.42);
        film.script(|script| script.climb = Some((ladder, 4.0)));
        film.stage.play(0.3);
        film.shoot_at(&format!("3hands_{i}"), from, 1.5);
        film.shoot_at(&format!("3feet_{i}"), from, 0.35);
    }
    // The first blow of both weapons, and a roll that breaks it off while he goes the other way.
    for (slot, lasts) in [(0, 1.0), (1, 0.7)] {
        film.folder = "colpi";
        film.put(start, 0.0);
        film.hold(slot);
        film.stage.play(0.4);
        film.act(Deed::Attack(0), lasts);
        for i in 0..14 {
            film.shoot_at(&format!("{slot}_{i:02}"), Vec3::new(2.2, 0.6, -3.0), 1.1);
            film.stage.play(lasts / 14.0);
        }
        film.folder = "schivata";
        film.put(start, 0.0);
        film.script(|script| script.wish = Vec3::NEG_Z * 2.0);
        film.stage.play(0.4);
        film.act(Deed::Attack(0), lasts);
        film.stage.play(0.2);
        film.act(Deed::Dodge, 0.42);
        film.script(|script| script.wish = Vec3::X * 9.0);
        for i in 0..14 {
            film.shoot_at(&format!("{slot}_{i:02}"), Vec3::new(2.2, 0.6, -3.0), 0.8);
            film.stage.play(0.03);
        }
    }
}

/// Gives a ladder of the course the rungs that it has in the forest, and draws them.
fn with_rungs(film: &mut Film, ladder: usize) -> Vine {
    let rungs = Rungs {
        aside: Vec3::X,
        step: 0.42,
        half: 0.21,
    };
    let world = film.stage.world();
    let vine = world.resource::<Vines>().0[ladder].with_rungs(rungs);
    world.resource_mut::<Vines>().0[ladder] = vine;
    let rung = world
        .resource_mut::<Assets<Mesh>>()
        .add(Cylinder::new(0.033, 2.0 * rungs.half));
    let rope = world
        .resource_mut::<Assets<Mesh>>()
        .add(Cylinder::new(0.03, vine.length));
    let wood = StandardMaterial {
        base_color: Color::srgb(0.62, 0.46, 0.26),
        perceptual_roughness: 0.9,
        ..default()
    };
    let wood = world.resource_mut::<Assets<StandardMaterial>>().add(wood);
    let count = ((vine.length + 0.1) / rungs.step) as usize;
    for number in 1..count {
        let place = vine.anchor - Vec3::Y * number as f32 * rungs.step;
        let lies = Transform::from_translation(place).with_rotation(Quat::from_rotation_z(0.5 * PI));
        world.spawn((Mesh3d(rung.clone()), MeshMaterial3d(wood.clone()), lies));
    }
    for side in [-rungs.half, rungs.half] {
        let place = vine.anchor.midpoint(vine.tip) + rungs.aside * side;
        world.spawn((
            Mesh3d(rope.clone()),
            MeshMaterial3d(wood.clone()),
            Transform::from_translation(place),
        ));
    }
    vine
}

/// Everything that the hero wears, from behind.
fn worn(hero: HeroId) {
    let mut film = Film::new(hero);
    let start = film.stage.world().resource::<Realm>().places.start + Vec3::new(5.0, 0.6, 0.0);
    let back = Vec3::new(0.6, 0.7, -3.2);
    let near = Vec3::new(-0.9, 0.5, -1.9);
    for slot in 0..2u8 {
        film.put(start, 0.0);
        film.hold(slot);
        film.shoot(&format!("worn_stand_{slot}"), back);
        for (name, speed) in [("walk", 2.0), ("run", 6.0)] {
            film.script(|script| script.wish = Vec3::NEG_Z * speed);
            film.stage.play(0.7);
            for i in 0..2 {
                film.stage.play(0.17);
                film.shoot(&format!("worn_{name}_{slot}{i}"), if i == 0 { back } else { near });
            }
        }
        for number in 0..2u8 {
            film.put(start, 0.0);
            film.act(Deed::Cast(number), 0.7);
            film.stage.play(0.3);
            film.shoot(&format!("worn_cast_{slot}{number}"), back);
        }
    }
    film.put(start, 0.0);
    film.script(|script| script.swing = Some((1, 0.6)));
    film.stage.play(1.2);
    film.shoot("worn_vine_0", back);
    film.stage.play(0.5);
    film.shoot("worn_vine_1", near);
    let ladder = film.stage.world().resource::<Vines>().0.len() - 1;
    let vine = film.stage.world().resource::<Vines>().0[ladder];
    film.put(vine.tip.with_y(2.0) + Vec3::Z * 0.42, 0.0);
    film.script(|script| script.climb = Some((ladder, 2.0)));
    film.stage.play(0.2);
    film.shoot("worn_ladder_0", back);
    film.stage.play(0.3);
    film.shoot("worn_ladder_1", near);
}
