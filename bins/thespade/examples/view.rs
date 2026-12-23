//! Looks at the whole game without a window: `cargo run -p thespade --example view -- [folder] [hero]`.
//!
//! Saves pictures of every screen and of important places in the forest, by default in `artifacts/view` with Ambra. It needs no screen,
//! so it can run beside everything else, and it says nothing about speed. To play, use `cargo xtask play`.

use bevy::prelude::*;
use bevy::state::state::FreelyMutableState;
use ts_contracts::{AppState, Body, Enemy, Game, Hero, Loading, Phase, Realm, Stage, Vines};
use ts_core::{Difficulty, HeroId, Progress};

#[path = "../src/parts.rs"]
mod parts;

fn main() {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().unwrap_or("artifacts/view".into());
    let name = arguments.next().unwrap_or("ambra".into());
    let hero = HeroId::ALL.iter().find(|hero| hero.key() == name);
    let hero = *hero.unwrap_or_else(|| panic!("there is no hero {name}"));

    let mut stage = Stage::new(|app| {
        app.add_plugins(parts::Parts);
    });
    let picture = |stage: &mut Stage, name: &str| {
        stage.picture(format!("{folder}/{name}.png"));
        println!("{folder}/{name}.png");
    };
    stage.play(0.1);
    picture(&mut stage, "00-loading");
    stage.play_until("the end of loading", |world| {
        let is_done = world.resource::<Loading>().is_done();
        is_done && *world.resource::<State<AppState>>().get() == AppState::Title
    });
    for (screen, name) in [
        (AppState::Title, "01-title"),
        (AppState::MainMenu, "02-menu"),
        (AppState::CharacterSelect, "03-heroes"),
    ] {
        go(&mut stage, screen);
        stage.play(1.5);
        picture(&mut stage, name);
    }

    stage
        .world()
        .insert_resource(Game(Progress::new(hero, Difficulty::Facile, 1)));
    go(&mut stage, AppState::InGame);
    stage.play(2.0);
    picture(&mut stage, "10-start");
    let vines = stage.world().resource::<Vines>().0.clone();
    let places = stage.world().resource::<Realm>().places.clone();
    if let Some(vine) = vines.iter().find(|vine| !vine.is_ladder) {
        stand(&mut stage, vine.tip + Vec3::new(1.5, -1.0, 1.5));
        stage.play(1.0);
        picture(&mut stage, "11-vine");
    }
    let sights = places.seeds.iter().map(|seed| ("seed", *seed));
    let sights = sights.chain(places.altars.iter().map(|altar| ("altar", *altar)));
    for (index, (name, at)) in sights.chain([("heart", places.heart)]).enumerate() {
        stand(&mut stage, at + Vec3::new(0.0, 0.5, 6.0));
        stage.play(1.5);
        picture(&mut stage, &format!("{}-{name}", 20 + index));
    }

    stand(&mut stage, places.start + Vec3::Y * 0.5);
    for second in 0..6 {
        stage.play(5.0);
        let mut enemies = stage.world().query_filtered::<&Body, With<Enemy>>();
        println!(
            "after {} s: {} enemies",
            second * 5 + 5,
            enemies.iter(stage.world()).count()
        );
        picture(&mut stage, &format!("{}-start", 40 + second));
    }
    go(&mut stage, Phase::Paused);
    stage.play(0.5);
    picture(&mut stage, "50-pause");
}

fn go<S: FreelyMutableState>(stage: &mut Stage, state: S) {
    stage.world().resource_mut::<NextState<S>>().set(state);
}

/// Moves the hero, looking at the great tree.
fn stand(stage: &mut Stage, at: Vec3) {
    let world = stage.world();
    let heart = world.resource::<Realm>().places.heart;
    let mut heroes = world.query_filtered::<&mut Body, With<Hero>>();
    for mut body in heroes.iter_mut(world) {
        let yaw = body.yaw;
        body.teleport(at, yaw);
        body.turn_to(heart - at, std::f32::consts::PI);
    }
}
