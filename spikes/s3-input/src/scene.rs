//! A hero between a few trunks, so that camera and actions can be felt and not only read as numbers.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::prelude::*;

use crate::input::{Action, FrameInput, StepInput};
use crate::page::playing;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(FixedUpdate, act.run_if(playing))
            .add_systems(Update, turn_camera);
    }
}

#[derive(Component)]
struct Hero {
    /// Seconds since the last action
    since: f32,
}

#[derive(Component)]
struct OrbitCamera {
    yaw: f32,
    pitch: f32,
    distance: f32,
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.spawn((
        Mesh3d(meshes.add(Circle::new(14.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.16, 0.3, 0.14))),
        Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
    let trunk = meshes.add(Cylinder::new(0.6, 7.0));
    let bark = materials.add(Color::srgb(0.36, 0.24, 0.15));
    for index in 0..7 {
        let angle = TAU * index as f32 / 7.0;
        commands.spawn((
            Mesh3d(trunk.clone()),
            MeshMaterial3d(bark.clone()),
            Transform::from_xyz(8.0 * angle.cos(), 3.5, 8.0 * angle.sin()),
        ));
    }
    commands.spawn((
        Hero { since: f32::MAX },
        Mesh3d(meshes.add(Capsule3d::new(0.4, 1.0))),
        MeshMaterial3d(materials.add(Color::WHITE)),
        Transform::from_xyz(0.0, 0.9, 0.0),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(3.0, 8.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        OrbitCamera {
            yaw: 0.4,
            pitch: 0.45,
            distance: 12.0,
        },
        Transform::default(),
    ));
}

/// Every press makes the hero hop in the colour of the action.
fn act(
    step: Res<StepInput>,
    time: Res<Time>,
    hero: Single<(&mut Hero, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (mut hero, mut transform, material) = hero.into_inner();
    hero.since += time.delta_secs();
    for action in step.pressed.iter() {
        hero.since = 0.0;
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.base_color = match action {
                Action::Main => Color::srgb(0.95, 0.45, 0.15),
                Action::Power1 => Color::srgb(0.2, 0.75, 0.95),
                Action::Power2 => Color::srgb(0.7, 0.35, 0.95),
                Action::Dodge => Color::srgb(0.55, 0.95, 0.35),
            };
        }
    }
    let hop = (1.0 - (hero.since / 0.15 - 1.0).powi(2)).max(0.0);
    transform.translation.y = 0.9 + 0.8 * hop;
}

fn turn_camera(frame: Res<FrameInput>, camera: Single<(&mut OrbitCamera, &mut Transform)>) {
    let (mut camera, mut transform) = camera.into_inner();
    camera.yaw -= frame.orbit.x;
    camera.pitch = (camera.pitch + frame.orbit.y).clamp(0.05, 1.5);
    camera.distance = (camera.distance * (-frame.zoom).exp()).clamp(3.0, 40.0);
    let hero = Vec3::Y;
    let rotation = Quat::from_euler(EulerRot::YXZ, camera.yaw, -camera.pitch, 0.0);
    *transform = Transform::from_translation(hero + rotation * Vec3::Z * camera.distance).with_rotation(rotation);
}
