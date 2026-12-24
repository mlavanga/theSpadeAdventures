//! What the examples of this crate share: a forest without a window, ready to be drawn, and the pictures of it.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::ShadowFilteringMethod;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues, VertexFormat};
use bevy::pbr::DistanceFog;
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use ts_contracts::{AppState, Loading, MainCamera, SHADE_LAYER, Stage};
use ts_materials::MaterialsPlugin;
use ts_quality::graphics;

/// What stands before the camera.
#[derive(Component)]
pub struct Piece;

#[derive(Resource, Default)]
struct Taken(Option<Image>);

/// How many shader programs the renderer knows. It writes this, the example reads it.
#[derive(Resource, Clone, Default)]
pub struct Programs(Arc<AtomicUsize>);

impl Programs {
    pub fn count(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

/// The sun, the camera and all shaders of the game. Nothing moves, and nothing floats before the camera.
pub fn stage() -> (Stage, Programs) {
    let (mut stage, programs) = stage_with(|app| {
        app.insert_resource(ClearColor(Color::BLACK))
            .add_systems(PreStartup, light_up);
    });
    let world = stage.world();
    world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    for (name, mut visibility) in world.query::<(&Name, &mut Visibility)>().iter_mut(world) {
        if name.as_str() == "Air" {
            *visibility = Visibility::Hidden;
        }
    }
    // The first picture needs a program of its own.
    take(&mut stage);
    (stage, programs)
}

/// All shaders of the game, and a sun and a camera that `add` brings along.
pub fn stage_with(add: impl FnOnce(&mut App)) -> (Stage, Programs) {
    let programs = Programs::default();
    let mut stage = Stage::new(|app| {
        app.add_plugins(MaterialsPlugin).init_resource::<Taken>();
        add(app);
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            let count = |cache: Res<PipelineCache>, programs: Res<Programs>| {
                programs.0.store(cache.pipelines().count(), Ordering::Relaxed);
            };
            render
                .insert_resource(programs.clone())
                .add_systems(Render, count.in_set(RenderSystems::Cleanup));
        }
    });
    stage.play_until("the shaders", |world| {
        let is_title = *world.resource::<State<AppState>>().get() == AppState::Title;
        world.resource::<Loading>().is_done() && is_title
    });
    (stage, programs)
}

/// The sun and the camera of the game, as `ts_render` has them.
fn light_up(mut commands: Commands) {
    let lens = PerspectiveProjection {
        fov: 60f32.to_radians(),
        ..default()
    };
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::Perspective(lens),
        Msaa::Off,
        Tonemapping::AcesFitted,
        DebandDither::Disabled,
        ShadowFilteringMethod::Hardware2x2,
        DistanceFog::default(),
    ));
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.05,
            ..default()
        },
        RenderLayers::from_layers(&[0, SHADE_LAYER]),
        Transform::default().looking_to(-Vec3::from(graphics().light.to_sun), Vec3::Y),
    ));
}

pub fn clear(world: &mut World) {
    let old: Vec<Entity> = world.query_filtered::<Entity, With<Piece>>().iter(world).collect();
    for piece in old {
        world.despawn(piece);
    }
}

/// A point of the ground where the roof of leaves is open.
pub fn glade() -> Vec3 {
    spots().max_by(|a, b| open(a).total_cmp(&open(b))).unwrap_or_default()
}

/// A point of the ground where it is closed.
pub fn thicket() -> Vec3 {
    spots().min_by(|a, b| open(a).total_cmp(&open(b))).unwrap_or_default()
}

fn spots() -> impl Iterator<Item = Vec3> {
    (0..400).map(|i| vec3((i % 20) as f32 * 6.0, 0.0, (i / 20) as f32 * 6.0))
}

fn open(spot: &Vec3) -> f32 {
    graphics().light.open_above(spot.to_array())
}

/// One corner of a mesh: where it is, where it looks, its place in the picture and its colour.
pub type Corner = (Vec3, Vec3, Vec2, [u8; 4]);

/// A mesh with the same kinds of vertices as those of the forest.
pub fn mesh(corners: &[Corner], triangles: Vec<u16>) -> Mesh {
    let mut color = Mesh::ATTRIBUTE_COLOR;
    color.format = VertexFormat::Unorm8x4;
    let colors = corners.iter().map(|corner| corner.3).collect();
    let part = |of: fn(&Corner) -> [f32; 3]| corners.iter().map(of).collect::<Vec<_>>();
    let uvs: Vec<[f32; 2]> = corners.iter().map(|corner| corner.2.to_array()).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, part(|corner| corner.0.to_array()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, part(|corner| corner.1.to_array()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(color, VertexAttributeValues::Unorm8x4(colors))
        .with_inserted_indices(Indices::U16(triangles))
}

/// What the camera sees, as red, green and blue of every pixel.
pub fn take(stage: &mut Stage) -> Vec<[f32; 3]> {
    // The new things have to reach the renderer first.
    for _ in 0..5 {
        stage.play_until("the next picture", |_| true);
    }
    let world = stage.world();
    let mut cameras = world.query_filtered::<&RenderTarget, With<MainCamera>>();
    let target = cameras.iter(world).next().cloned();
    let shot = Screenshot(target.unwrap_or_default());
    world
        .spawn(shot)
        .observe(|shot: On<ScreenshotCaptured>, mut taken: ResMut<Taken>| {
            taken.0 = Some(shot.image.clone());
        });
    stage.play_until("the picture", |world| world.resource::<Taken>().0.is_some());
    let image = stage.world().resource_mut::<Taken>().0.take().unwrap_or_default();
    let bytes = image.data.unwrap_or_default();
    let pixels = bytes.as_chunks::<4>().0.iter();
    pixels
        .map(|[red, green, blue, _]| [*red, *green, *blue].map(f32::from))
        .collect()
}

/// How bright every pixel is, from 0 to 1 in linear light.
pub fn light(picture: &[[f32; 3]]) -> Vec<f32> {
    let linear = |tone: f32| Color::srgb_u8(tone as u8, 0, 0).to_linear().red;
    let tones: Vec<f32> = (0..=255_u8).map(|tone| linear(f32::from(tone))).collect();
    let bright = |[red, green, blue]: &[f32; 3]| {
        let [red, green, blue] = [red, green, blue].map(|tone| tones[*tone as usize]);
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    };
    picture.iter().map(bright).collect()
}

/// By how many percent of their brightness two pictures of the same thing differ, pixel by pixel.
pub fn marks(one: &[[f32; 3]], other: &[[f32; 3]]) -> f32 {
    let pairs = || one.as_flattened().iter().zip(other.as_flattened());
    100.0 * pairs().map(|(a, b)| (a - b).abs()).sum::<f32>() / pairs().map(|(a, _)| a).sum::<f32>()
}
