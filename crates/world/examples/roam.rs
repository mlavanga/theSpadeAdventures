//! A flight through the forest at 15 m/s with plain materials, in a window or in a browser. It says how long loading took.
//!
//! `cargo run -p ts_world --example roam`

mod plain;

use bevy::audio::AudioPlugin;
use bevy::prelude::*;
use ts_contracts::{AppState, CANVAS, ContractsPlugin, MainCamera, Realm, ShowSet};
use ts_world::WorldPlugin;

/// Metres per second: as fast as a hero ever gets.
const SPEED: f32 = 15.0;

fn main() -> AppExit {
    let window = Window {
        canvas: Some(CANVAS.into()),
        fit_canvas_to_parent: true,
        ..default()
    };
    let window = WindowPlugin {
        primary_window: Some(window),
        ..default()
    };
    App::new()
        .add_plugins(DefaultPlugins.set(window).disable::<AudioPlugin>())
        .add_plugins((ContractsPlugin, WorldPlugin, plain::plugin))
        .add_systems(OnEnter(AppState::Title), say_ready)
        .add_systems(Update, fly.in_set(ShowSet::Camera).run_if(in_state(AppState::Title)))
        .run()
}

fn say_ready(time: Res<Time<Real>>) {
    info!("the forest is ready after {:.2} s", time.elapsed_secs());
}

/// From place to place in the order of the map, close to the ground.
fn fly(time: Res<Time>, realm: Res<Realm>, mut way: Local<f32>, mut camera: Query<&mut Transform, With<MainCamera>>) {
    let marks = &realm.places.landmarks;
    *way += SPEED * time.delta_secs();
    let mut left = *way;
    let legs = (0..marks.len())
        .cycle()
        .map(|i| (marks[i].center, marks[(i + 1) % marks.len()].center));
    for (from, to) in legs.take(10 * marks.len()) {
        let length = from.distance(to);
        if left > length {
            left -= length;
            continue;
        }
        let mut place = from.lerp(to, left / length);
        place.y = realm.solids.ground(place.x, place.z) + 3.0;
        for mut camera in &mut camera {
            let ahead = Transform::from_translation(place).looking_to((to - from).with_y(0.0), Vec3::Y);
            let turned = camera
                .rotation
                .slerp(ahead.rotation, (3.0 * time.delta_secs()).min(1.0));
            *camera = ahead.with_rotation(turned);
        }
        return;
    }
}
