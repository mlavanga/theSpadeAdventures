//! Pictures of the forest without a window, with plain materials: `cargo run -p ts_world --example forest -- [name ...]`.
//!
//! One of every place, of the seeds and of what hangs in the trees. They are saved in `artifacts/forest`. The game looks different, because
//! `ts_materials` and `ts_render` dress it.

mod plain;

use std::f32::consts::TAU;

use bevy::prelude::*;
use ts_contracts::{AppState, Loading, MainCamera, Realm, Stage, Vine, Vines};
use ts_world::WorldPlugin;

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let began = std::time::Instant::now();
    let mut stage = Stage::new(|app| {
        app.add_plugins((WorldPlugin, plain::plugin));
    });
    stage.play_until("the forest", |world| world.resource::<Loading>().is_done());
    println!("loaded after {:.1} s", began.elapsed().as_secs_f32());
    // While the game runs, vines are drawn where their lower ends are.
    let start = |world: &mut World| world.resource_mut::<NextState<AppState>>().set(AppState::InGame);
    stage.play_until("the title", |world| {
        *world.resource::<State<AppState>>().get() == AppState::Title
    });
    start(stage.world());
    for vine in stage
        .world()
        .resource_mut::<Vines>()
        .0
        .iter_mut()
        .filter(|vine| !vine.is_ladder)
        .skip(1)
        .step_by(3)
    {
        let turned = Quat::from_rotation_z(0.45) * Vec3::NEG_Y * vine.length;
        vine.tip = vine.anchor + turned;
    }
    for (name, eye, at) in views(stage.world()) {
        if !wanted.is_empty() && !wanted.iter().any(|wanted| name.starts_with(wanted.as_str())) {
            continue;
        }
        // Without a picture the finest level around the new place is ready much sooner.
        for (is_active, seconds) in [(false, 2.5), (true, 0.2)] {
            let mut cameras = stage
                .world()
                .query_filtered::<(&mut Transform, &mut Camera), With<MainCamera>>();
            for (mut place, mut camera) in cameras.iter_mut(stage.world()) {
                *place = Transform::from_translation(eye).looking_at(at, Vec3::Y);
                camera.is_active = is_active;
            }
            stage.play(seconds);
        }
        stage.picture(format!("artifacts/forest/{name}.png"));
        println!("artifacts/forest/{name}.png");
    }
}

/// A place for the camera from which something can be seen well: around the target, where the least is in the way.
fn stand(realm: &Realm, target: Vec3, away: f32, height: f32) -> Vec3 {
    let free = |eye: &Vec3| -> f32 {
        let ray = |i: i32| {
            let path = Quat::from_rotation_y(0.13 * i as f32) * (target - *eye);
            let reach = realm.solids.probe(&mut default(), *eye, path * 1.3, 0.3);
            // The middle counts most.
            reach / (1.0 + 0.5 * i.abs() as f32)
        };
        (-4..=4).map(ray).sum()
    };
    let around = (0..48).map(|i| {
        let way = Quat::from_rotation_y(TAU * i as f32 / 48.0) * Vec3::Z;
        let eye = target + way * away;
        eye.with_y(realm.solids.ground(eye.x, eye.z).max(target.y - 3.0) + height)
    });
    around.max_by(|a, b| free(a).total_cmp(&free(b))).unwrap_or(target)
}

/// Name, place of the camera, and what it looks at.
fn views(world: &World) -> Vec<(String, Vec3, Vec3)> {
    let realm = world.resource::<Realm>();
    let places = &realm.places;
    let up = |height: f32| Vec3::Y * height;
    let mut views = Vec::new();
    let mut add = |name: &str, eye: Vec3, at: Vec3| views.push((name.to_string(), eye, at));
    // From behind and above a hero who looks at the great tree, like the camera of the game.
    let start = places.start;
    let ahead = Quat::from_rotation_y(places.start_yaw) * Vec3::NEG_Z;
    add("01-start", start - ahead * 5.0 + up(2.8), start + ahead * 6.0 + up(2.4));
    add(
        "02-start-up",
        start - ahead * 4.0 + up(1.8),
        start + ahead * 14.0 + up(13.0),
    );
    add("03-village", start + vec3(4.0, 2.4, 9.0), start + vec3(-9.0, 6.0, -5.0));
    let vines = &world.resource::<Vines>().0;
    let platform = realm.solids.floors()[0].center;
    let away = |vine: &&Vine| vine.anchor.xz().distance(platform.xz());
    let swings = vines.iter().filter(|vine| !vine.is_ladder);
    if let Some(vine) = swings.min_by(|a, b| away(a).total_cmp(&away(b))) {
        // As the hero sees it who stands on the edge of the platform.
        let way = (vine.anchor - platform).with_y(0.0).normalize();
        let edge = platform + way * 2.4;
        add(
            "04-platform",
            edge - way * 4.5 + way.cross(Vec3::Y) * 1.9 + up(2.9),
            vine.tip + up(0.3),
        );
        add("05-vine", stand(realm, vine.tip, 6.0, 3.5), vine.tip + up(1.0));
        add(
            "06-platform-below",
            stand(realm, platform - up(8.0), 11.0, 1.8),
            platform,
        );
    }
    if let Some(vine) = vines.iter().find(|vine| vine.tip.x != vine.anchor.x) {
        let middle = vine.anchor.lerp(vine.tip, 0.8);
        add("07-swing", stand(realm, middle, 9.0, 3.0), middle);
    }
    let named = places.landmarks.iter().filter(|mark| !mark.is_zone());
    for (index, mark) in named.enumerate() {
        let name = mark.name.trim_start_matches("luogo-");
        let at = mark.center + up(1.5);
        add(
            &format!("{}-{name}", 10 + index),
            stand(realm, at, 0.7 * mark.radius, 3.0),
            at,
        );
    }
    for (index, seed) in places.seeds.iter().enumerate() {
        add(
            &format!("4{index}-seed"),
            stand(realm, *seed, 6.0, 2.6),
            *seed + up(0.3),
        );
    }
    let heart = places.heart;
    add("50-ceiba", stand(realm, heart, 27.0, 3.0), heart + up(9.0));
    add("51-ceiba-foot", stand(realm, heart, 9.0, 2.6), heart + up(3.0));
    add("52-ceiba-up", stand(realm, heart, 11.0, 1.7), heart + up(16.0));
    // Every zone from above the crowns.
    let zones = places.landmarks.iter().filter(|mark| mark.is_zone());
    for (index, zone) in zones.enumerate() {
        let name = zone.name.trim_start_matches("luogo-");
        let eye = zone.center + vec3(0.0, 55.0, 75.0);
        add(&format!("6{index}-high-{name}"), eye, zone.center + up(4.0));
    }
    // The foot of the ridge: the terrain ends 14 m behind its crest, and its slope is 12 m wide.
    let edge = 0.5 * realm.solids.terrain().scale().x - 26.0;
    let foot = vec3(edge, realm.solids.ground(edge, 160.0), 160.0);
    add("70-ridge", stand(realm, foot, 20.0, 2.5), foot + up(4.0));
    for (index, (x, z)) in [(-30.0, 55.0), (35.0, 45.0), (150.0, -150.0), (-130.0, 160.0)]
        .into_iter()
        .enumerate()
    {
        let at = vec3(x, realm.solids.ground(x, z) + 1.6, z);
        add(&format!("8{index}-wild"), stand(realm, at, 10.0, 2.2), at);
    }
    views
}
