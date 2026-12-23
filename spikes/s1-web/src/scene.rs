//! A still scene of plain shapes in which every effect has something to show: thin poles for anti-aliasing, a lamp for bloom,
//! a row of trunks for fog and cascades, slabs with gaps for light shafts, small boxes for contact shadows and occlusion.
//! Nothing moves, so two pictures differ only by the effect that was switched.

use std::f32::consts::FRAC_PI_8;

use bevy::anti_alias::{fxaa::Fxaa, smaa::Smaa, taa::TemporalAntiAliasing};
use bevy::camera::Hdr;
use bevy::light::atmosphere::ScatteringMedium;
use bevy::light::{Atmosphere, CascadeShadowConfigBuilder, FogVolume, VolumetricFog, VolumetricLight};
use bevy::pbr::{AtmosphereSettings, ContactShadows, ScreenSpaceAmbientOcclusion};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;

use crate::effects::{Effect, Effects};
use crate::state::{EffectState, SHARED};

const EYE: Vec3 = Vec3::new(0.0, 1.9, 8.0);
const LOOK_AT: Vec3 = Vec3::new(0.0, 1.6, 0.0);
/// The sun stands behind the scene, so shadows and light shafts come towards the camera.
const SUN: Vec3 = Vec3::new(-5.0, 9.0, -7.0);
const SKY: Color = Color::srgb(0.62, 0.74, 0.80);
/// Shadows and fog reach the end of the row of trunks.
const VIEW_DISTANCE: f32 = 120.0;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(SKY))
            .insert_resource(GlobalAmbientLight {
                brightness: 700.0,
                ..default()
            })
            .add_systems(Startup, build_shapes)
            .add_systems(
                Update,
                (
                    take_commands,
                    build_rig.run_if(resource_changed::<Effects>),
                    record_window,
                )
                    .chain(),
            );
    }
}

/// Camera, sun and air. They are built anew for each list of effects, because an effect leaves required components behind
/// when it is only removed.
#[derive(Component)]
struct Rig;

fn take_commands(mut effects: ResMut<Effects>) {
    if let Some(requested) = SHARED.take_request() {
        *effects = requested;
    }
}

fn record_window(windows: Query<&Window, Changed<Window>>) {
    if let Ok(window) = windows.single() {
        SHARED.edit(|state| {
            state.engine_size.width = window.physical_width();
            state.engine_size.height = window.physical_height();
            // The browser replaces these with what the page says.
            state.canvas = state.engine_size;
            state.css.width = window.width().into();
            state.css.height = window.height().into();
            state.dpr = window.scale_factor().into();
        });
    }
}

fn build_rig(
    mut commands: Commands,
    effects: Res<Effects>,
    old: Query<Entity, With<Rig>>,
    mut media: ResMut<Assets<ScatteringMedium>>,
) {
    SHARED.edit(|state| {
        state.fx = effects.to_string();
        state.cascades.requested = if effects.has(Effect::Shadows) {
            effects.cascades
        } else {
            0
        };
        state.effects = Effect::ALL
            .into_iter()
            .map(|effect| {
                let requested = effects.has(effect);
                (effect.name(), EffectState { requested, ..default() })
            })
            .collect();
    });
    for entity in &old {
        commands.entity(entity).despawn();
    }

    let mut sun = commands.spawn((
        Rig,
        DirectionalLight {
            shadow_maps_enabled: effects.has(Effect::Shadows),
            contact_shadows_enabled: effects.has(Effect::ContactShadows),
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: effects.cascades,
            maximum_distance: VIEW_DISTANCE,
            first_cascade_far_bound: 10.0,
            ..default()
        }
        .build(),
        Transform::from_translation(SUN).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    if effects.has(Effect::VolumetricFog) {
        sun.insert(VolumetricLight);
        commands.spawn((Rig, FogVolume::default(), Transform::from_scale(Vec3::splat(36.0))));
    }
    if effects.has(Effect::Atmosphere) {
        commands.spawn((Rig, Atmosphere::earth(media.add(ScatteringMedium::earth(256, 256)))));
    }

    // Multisampling is off everywhere: temporal anti-aliasing and ambient occlusion do not work with it.
    let mut camera = commands.spawn((
        Rig,
        Camera3d::default(),
        Msaa::Off,
        Transform::from_translation(EYE).looking_at(LOOK_AT, Vec3::Y),
    ));
    for effect in effects.iter() {
        match effect {
            Effect::Shadows => &mut camera,
            Effect::Hdr => camera.insert(Hdr),
            Effect::Fxaa => camera.insert(Fxaa::default()),
            Effect::Smaa => camera.insert(Smaa::default()),
            Effect::Taa => camera.insert(TemporalAntiAliasing::default()),
            Effect::Bloom => camera.insert(Bloom::NATURAL),
            Effect::Fog => camera.insert(DistanceFog {
                color: SKY,
                falloff: FogFalloff::from_visibility_squared(VIEW_DISTANCE),
                ..default()
            }),
            Effect::VolumetricFog => camera.insert(VolumetricFog {
                ambient_intensity: 0.0,
                ..default()
            }),
            Effect::Ssao => camera.insert(ScreenSpaceAmbientOcclusion::default()),
            Effect::ContactShadows => camera.insert(ContactShadows::default()),
            Effect::Atmosphere => camera.insert(AtmosphereSettings::default()),
        };
    }
}

fn build_shapes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |red: f32, green: f32, blue: f32| {
        materials.add(StandardMaterial {
            base_color: Color::srgb(red, green, blue),
            perceptual_roughness: 0.9,
            ..default()
        })
    };
    let (moss, bark, stone, clay) = (
        paint(0.30, 0.42, 0.22),
        paint(0.42, 0.30, 0.20),
        paint(0.72, 0.70, 0.66),
        paint(0.75, 0.36, 0.24),
    );
    let lamp = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(9_000.0, 5_500.0, 1_800.0),
        ..default()
    });
    let mut put = |mesh: Mesh, material: &Handle<StandardMaterial>, transform: Transform| {
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), transform));
    };

    put(Plane3d::default().mesh().size(400.0, 400.0).build(), &moss, default());
    for row in 0..13_u8 {
        let step = f32::from(row);
        for (side, shift) in [(-1.0, 0), (1.0, 2)] {
            let x = side * (3.2 + 0.9 * f32::from((row * 3 + shift) % 4));
            let trunk = Cylinder::new(0.35 + 0.05 * step.min(4.0), 14.0);
            put(trunk.into(), &bark, Transform::from_xyz(x, 7.0, -1.0 - 8.5 * step));
        }
    }
    for column in 0..5_u8 {
        let x = -5.0 + 2.6 * f32::from(column);
        put(
            Cuboid::new(1.5, 0.15, 7.0).into(),
            &moss,
            Transform::from_xyz(x, 6.2, -5.0),
        );
    }
    put(
        Cuboid::new(1.2, 1.2, 1.2).into(),
        &stone,
        Transform::from_xyz(-1.7, 0.6, 2.2),
    );
    put(
        Cuboid::new(0.7, 0.7, 0.7).into(),
        &clay,
        Transform::from_xyz(-1.55, 1.55, 2.3),
    );
    put(Sphere::new(0.65).into(), &stone, Transform::from_xyz(0.35, 0.65, 2.6));
    put(Sphere::new(0.22).into(), &lamp, Transform::from_xyz(1.9, 1.5, 2.4));
    // Small boxes in the sun: the shadow map is too coarse for them, contact shadows are made for them.
    for step in 0..6_u8 {
        let x = -3.7 + 0.29 * f32::from(step);
        put(
            Cuboid::new(0.14, 0.10, 0.14).into(),
            &clay,
            Transform::from_xyz(x, 0.05, 3.3),
        );
    }
    for step in 0..5_u8 {
        let step = f32::from(step);
        let lean = Transform::from_xyz(1.5 + 0.28 * step, 1.3, 1.4)
            .with_rotation(Quat::from_rotation_z(FRAC_PI_8 - 0.13 * step));
        put(Cylinder::new(0.012, 2.8).into(), &stone, lean);
    }
}
