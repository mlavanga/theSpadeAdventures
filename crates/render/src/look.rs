//! The camera, and the light for heroes and enemies, which use the engine's standard material. The forest has its own shader
//! (`ts_materials`) but the same light from `assets/data/graphics.ron`.

use std::f32::consts::PI;

use bevy::camera::Exposure;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, ShadowFilteringMethod};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use ts_contracts::{Detail, MainCamera};
use ts_quality::graphics;

use crate::finish::MainPassSize;

/// The only light that throws shadows: WebGL2 allows one, with one cascade.
#[derive(Component)]
pub struct Sun;

/// A camera that does not draw for so many more frames. The light from all sides reaches the renderer one frame later than the camera,
/// and every shader that is asked for before that would be made twice: two seconds of waiting in a browser.
#[derive(Component)]
struct Asleep(u8);

pub fn plugin(app: &mut App) {
    app.init_resource::<Detail>()
        .add_systems(PreStartup, shine)
        // In the frame in which the camera appears.
        .add_systems(PostStartup, dress)
        .add_systems(First, wake)
        .add_systems(PostUpdate, (dress, thicken.run_if(resource_changed::<Detail>)).chain());
}

/// Candela per square metre that the camera shows as 1.
fn white() -> f32 {
    1.0 / Exposure::default().exposure()
}

fn color([red, green, blue]: [f32; 3]) -> Color {
    Color::linear_rgb(red, green, blue)
}

pub fn cascade(reach: f32) -> CascadeShadowConfig {
    CascadeShadowConfigBuilder {
        num_cascades: 1,
        maximum_distance: reach,
        ..default()
    }
    .build()
}

fn shine(mut commands: Commands) {
    let light = &graphics().light;
    let brightest = light.sun.into_iter().fold(0.0, f32::max);
    let sun = DirectionalLight {
        color: color(light.sun.map(|part| part / brightest)),
        illuminance: brightest * PI * white() * light.under_leaves,
        shadow_maps_enabled: true,
        shadow_depth_bias: 0.05,
        ..default()
    };
    let reach = graphics().steps[graphics().step_of(1.0)].shadow_reach;
    let place = Transform::default().looking_to(-Vec3::from(light.to_sun), Vec3::Y);
    commands.spawn((Sun, sun, cascade(reach), place));
    // The other light comes with the camera.
    commands.insert_resource(GlobalAmbientLight::NONE);
    commands.insert_resource(ClearColor(color(light.haze)));
}

fn dress(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut cameras: Query<(Entity, &mut Camera), Added<MainCamera>>,
) {
    let light = &graphics().light;
    for (entity, mut camera) in &mut cameras {
        camera.is_active = false;
        let [top, middle, bottom] = [light.sky, light.haze, light.bounce].map(color);
        let around = EnvironmentMapLight::hemispherical_gradient(&mut images, top, middle, bottom);
        commands.entity(entity).insert((
            Asleep(1),
            MainPassSize::default(),
            Msaa::Off,
            Tonemapping::AcesFitted,
            DebandDither::Disabled,
            Exposure::default(),
            ShadowFilteringMethod::Hardware2x2,
            around.with_intensity(light.around * white()),
            fog(1.0),
        ));
    }
}

fn wake(mut commands: Commands, mut cameras: Query<(Entity, &mut Camera, &mut Asleep)>) {
    for (entity, mut camera, mut asleep) in &mut cameras {
        if asleep.0 == 0 {
            camera.is_active = true;
            commands.entity(entity).remove::<Asleep>();
        } else {
            asleep.0 -= 1;
        }
    }
}

/// The haze as heroes and enemies have it. The forest takes from here how thick it is.
fn fog(reach: f32) -> DistanceFog {
    let light = &graphics().light;
    let toward: [f32; 3] = std::array::from_fn(|i| light.glare[i] / (light.sun[i] * PI * light.under_leaves));
    DistanceFog {
        color: color(light.haze),
        directional_light_color: color(toward),
        directional_light_exponent: light.glare_focus,
        falloff: FogFalloff::ExponentialSquared {
            density: 1.0 / light.clear_at(reach),
        },
    }
}

fn thicken(detail: Res<Detail>, mut cameras: Query<&mut DistanceFog, With<MainCamera>>) {
    for mut haze in &mut cameras {
        *haze = fog(detail.reach);
    }
}
