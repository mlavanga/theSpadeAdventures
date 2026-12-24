//! The hero that turns in front of the camera while the player chooses.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use ts_contracts::{AppState, Figure, MainCamera, Realm};

use crate::flow::Candidate;

/// Metres in front of the camera.
const AHEAD: f32 = 3.5;
/// Height of the camera, if there is no ground to ask.
const EYES: f32 = 1.4;
/// Radians per second.
const TURNS: f32 = 0.6;
/// The lamp: metres from the soles of the figure to the right of the camera, up, and towards the camera.
const LAMP: Vec3 = Vec3::new(1.9, 2.7, 2.3);
/// How bright it is on the figure, as a share of the sunlight.
const LAMP_LIGHT: f32 = 0.45;

/// How far it has turned since it appeared, in radians. It begins with its face to the player.
#[derive(Component, Default)]
pub struct Model(f32);

/// A row about the weapon with this number. It lights up while the figure holds that weapon.
#[derive(Component)]
pub struct Shown(pub u8);

/// Colour behind the weapon in hand.
pub const HELD: Color = Color::srgba(0.96, 0.78, 0.40, 0.09);

/// Lights the figure from the front, because the forest is dark.
#[derive(Component)]
pub struct Lamp;

/// Its light is a share of the sunlight, so that it fits however bright the forest is.
fn lamp(sun: f32, at: Vec3) -> impl Bundle {
    let distance = LAMP.distance(Vec3::Y * 1.2);
    let light = PointLight {
        color: Color::srgb(1.0, 0.93, 0.82),
        intensity: LAMP_LIGHT * sun * 4.0 * PI * distance * distance,
        range: 12.0,
        ..default()
    };
    (
        Lamp,
        light,
        Transform::from_translation(at),
        DespawnOnExit(AppState::CharacterSelect),
    )
}

pub fn present(
    mut commands: Commands,
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    candidate: Res<Candidate>,
    realm: Option<Res<Realm>>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    suns: Query<&DirectionalLight>,
    mut lamps: Query<&mut Transform, (With<Lamp>, Without<Figure>)>,
    mut figures: Query<(Entity, &mut Figure, &mut Transform, &mut Model)>,
    mut rows: Query<(&Shown, &mut BackgroundColor)>,
) {
    if *state.get() != AppState::CharacterSelect {
        return;
    }
    let Some(camera) = cameras.iter().next() else {
        return;
    };
    let ahead = camera.forward().with_y(0.0).normalize_or(Vec3::NEG_Z);
    let mut place = camera.translation() + ahead * AHEAD;
    place.y = realm.map_or(place.y - EYES, |realm| realm.solids.ground(place.x, place.z));
    // Looks back at the camera.
    let faces = f32::atan2(ahead.x, ahead.z);
    let mut is_there = false;
    for (entity, mut figure, mut transform, mut model) in &mut figures {
        if figure.hero != candidate.0 {
            commands.entity(entity).despawn();
            continue;
        }
        is_there = true;
        model.0 += TURNS * time.delta_secs();
        // It changes the weapon while it shows its back.
        let held = ((model.0 + PI) / TAU) as u32 as u8 & 1;
        if figure.held != held {
            figure.held = held;
        }
        *transform = Transform::from_translation(place).with_rotation(Quat::from_rotation_y(faces + model.0));
        for (row, mut ground) in &mut rows {
            ground.set_if_neq(BackgroundColor(if row.0 == held { HELD } else { Color::NONE }));
        }
    }
    let at = place + camera.right() * LAMP.x + Vec3::Y * LAMP.y - ahead * LAMP.z;
    if let Some(mut lamp) = lamps.iter_mut().next() {
        lamp.set_if_neq(Transform::from_translation(at));
    } else {
        let sun = suns.iter().map(|sun| sun.illuminance).fold(0.0, f32::max);
        commands.spawn(lamp(sun, at));
    }
    if !is_there {
        commands.spawn((
            Model::default(),
            Figure {
                hero: candidate.0,
                held: 0,
            },
            Transform::from_translation(place).with_rotation(Quat::from_rotation_y(faces)),
            DespawnOnExit(AppState::CharacterSelect),
        ));
    }
}
