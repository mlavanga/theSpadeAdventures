//! The camera, and the light for heroes and enemies, which use the engine's standard material. The forest has its own shader
//! (`ts_materials`) but the same light from `assets/data/graphics.ron`.

use bevy::camera::Exposure;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, ShadowFilteringMethod};
use bevy::pbr::DistanceFog;
use bevy::prelude::*;
use bevy::render::view::ColorGrading;
use ts_contracts::{Detail, MainCamera};
use ts_quality::graphics;

use crate::around::{Share, around, haze, illuminance};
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
        .add_systems(PostUpdate, (dress, thicken).chain());
}

/// Candela per square metre that the camera shows as 1.
pub fn white() -> f32 {
    1.0 / Exposure::default().exposure()
}

pub fn color([red, green, blue]: [f32; 3]) -> Color {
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
        illuminance: illuminance() * light.heroes.sun.1,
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
    for (entity, mut camera) in &mut cameras {
        camera.is_active = false;
        commands.entity(entity).insert((
            Asleep(1),
            MainPassSize::default(),
            Msaa::Off,
            Tonemapping::AcesFitted,
            DebandDither::Disabled,
            Exposure::default(),
            ColorGrading::default(),
            ShadowFilteringMethod::Hardware2x2,
            around(&mut images),
            haze(1.0, Share(graphics().light.heroes.sun.1)),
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

fn thicken(detail: Res<Detail>, share: Res<Share>, mut cameras: Query<&mut DistanceFog, With<MainCamera>>) {
    if detail.is_changed() || share.is_changed() {
        for mut fog in &mut cameras {
            *fog = haze(detail.reach, *share);
        }
    }
}
