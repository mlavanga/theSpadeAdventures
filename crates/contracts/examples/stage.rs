//! The practice course with somebody who runs through it, to see that course and stage work:
//! `cargo run -p ts_contracts --example stage`.

use bevy::prelude::*;
use ts_collision::{Nearby, Shape};
use ts_contracts::{AppState, Body, Course, Realm, SimSet, Stage};
use ts_core::HeroId;

fn main() {
    let mut stage = Stage::new(|app| {
        app.add_plugins(Course(HeroId::Ambra))
            .add_systems(OnEnter(AppState::InGame), runner)
            .add_systems(FixedUpdate, run.in_set(SimSet::Movement));
    });
    stage.play(2.0);
    stage.picture("artifacts/stage.png");
}

fn runner(
    mut commands: Commands,
    realm: Res<Realm>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let eye = Transform::from_xyz(16.0, 15.0, 18.0).looking_at(Vec3::new(0.0, 7.0, -16.0), Vec3::Y);
    commands.spawn((Camera3d::default(), eye));
    commands.spawn(Text::new("Percorso di prova"));
    let figure = (
        Mesh3d(meshes.add(Capsule3d::new(0.35, 1.1))),
        MeshMaterial3d(materials.add(Color::srgb(0.8, 0.3, 0.1))),
        Transform::from_xyz(0.0, 0.9, 0.0),
    );
    commands.spawn((
        Body::new(Shape::HERO, realm.places.start, realm.places.start_yaw),
        children![figure],
    ));
}

fn run(realm: Res<Realm>, mut nearby: Local<Nearby>, mut bodies: Query<&mut Body>) {
    for mut body in &mut bodies {
        let ahead = body.forward() * 2.0;
        body.mover.walk(&realm.solids, &mut nearby, ahead);
    }
}
