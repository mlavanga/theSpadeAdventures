//! Looks at chosen places of the whole game without a window: `cargo run -p thespade --example sight -- <folder> <hero> name=x,z>x,z ...`: where
//! the hero stands, and what he looks at. It needs no screen, and it says nothing about speed.

use bevy::prelude::*;
use ts_contracts::{AppState, Body, Enemy, Game, Hero, Loading, Realm, Stage};
use ts_core::{Difficulty, HeroId, Progress};

#[path = "../src/parts.rs"]
mod parts;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().expect("a folder");
    let name = arguments.next().expect("a hero");
    let hero = HeroId::ALL.iter().find(|hero| hero.key() == name);
    let hero = *hero.unwrap_or_else(|| panic!("there is no hero {name}"));
    let mut stage = Stage::new(|app| {
        app.add_plugins(parts::Parts);
    });
    stage.play_until("the end of loading", |world| {
        let is_done = world.resource::<Loading>().is_done();
        is_done && *world.resource::<State<AppState>>().get() == AppState::Title
    });
    let mut progress = Progress::new(hero, Difficulty::Facile, 1);
    progress.level = 1;
    stage.world().insert_resource(Game(progress));
    stage
        .world()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::InGame);
    stage.play(2.0);
    for sight in arguments {
        let (name, places) = sight.split_once('=').expect("name=x,z>x,z");
        let mut points = places.split('>').map(|place| {
            let (x, z) = place.split_once(',').expect("x,z");
            Vec2::new(x.parse().expect("a number"), z.parse().expect("a number"))
        });
        let (at, to) = (points.next().expect("a place"), points.next().expect("a goal"));
        let world = stage.world();
        let ground = world.resource::<Realm>().solids.ground(at.x, at.y);
        let mut heroes = world.query_filtered::<&mut Body, With<Hero>>();
        for mut body in heroes.iter_mut(world) {
            let yaw = body.yaw;
            body.teleport(Vec3::new(at.x, ground + 0.3, at.y), yaw);
            let ahead = to - at;
            body.turn_to(Vec3::new(ahead.x, 0.0, ahead.y), std::f32::consts::PI);
        }
        stage.play(4.0);
        // Nobody stands before what is to be seen.
        let world = stage.world();
        let mut enemies = world.query_filtered::<Entity, With<Enemy>>();
        for enemy in enemies.iter(world).collect::<Vec<_>>() {
            world.despawn(enemy);
        }
        stage.play(0.1);
        stage.picture(format!("{folder}/{name}.png"));
        println!("{folder}/{name}.png");
    }
}
