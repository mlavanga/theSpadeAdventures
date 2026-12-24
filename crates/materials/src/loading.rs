//! Makes the pictures while the game loads, one per frame, and draws every combination of material and mesh once, so that the
//! browser never has to prepare a shader in the middle of the game.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues, VertexFormat};
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp, RenderSystems};
use ts_contracts::{Loading, MainCamera};

use super::surface::{ForestMaterial, Wardrobe, balance};

/// Name of this part for the loading screen.
const PART: &str = "materials";
/// Frames for which the specimens are shown once nothing is being prepared any more, and the longest wait for that.
const SHOWN: u32 = 5;
const PATIENCE: u32 = 900;

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    /// So many pictures are made.
    Make(usize),
    /// The specimens are there for so many frames, and for so many of them nothing was missing.
    Show { frames: u32, ready: u32 },
    #[default]
    Done,
}

/// A piece of a surface that is shown while loading.
#[derive(Component)]
struct Specimen;

/// How many shader programs the renderer is still preparing. It writes this, the game reads it.
#[derive(Resource, Clone, Default)]
struct Waiting(Arc<AtomicUsize>);

pub fn plugin(app: &mut App) {
    let waiting = Waiting::default();
    app.insert_resource(Stage::Make(0))
        .insert_resource(waiting.clone())
        .init_resource::<Loading>()
        .add_systems(Update, load.run_if(not(resource_equals(Stage::Done))));
    app.world_mut().resource_mut::<Loading>().report(PART, 0.0);
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .insert_resource(waiting)
            .add_systems(Render, count.in_set(RenderSystems::Cleanup));
    }
}

fn count(cache: Res<PipelineCache>, waiting: Res<Waiting>) {
    waiting.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}

fn load(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut loading: ResMut<Loading>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ForestMaterial>>,
    mut wardrobe: ResMut<Wardrobe>,
    files: Res<AssetServer>,
    waiting: Res<Waiting>,
    camera: Query<&Transform, With<MainCamera>>,
    specimens: Query<Entity, With<Specimen>>,
) {
    match *stage {
        Stage::Make(count) => {
            let all = wardrobe.pictures.len();
            if let Some(picture) = wardrobe.pictures.get_mut(count) {
                let Some(made) = picture.make(&mut images, &files) else {
                    return;
                };
                let slopes = made.slopes.map(|slopes| (&picture.slopes, slopes));
                for (handle, image) in slopes.into_iter().chain([(&picture.colors, made.colors)]) {
                    if let Err(error) = images.insert(handle, image) {
                        error!("the picture {:?} is lost: {error}", picture.texture);
                    }
                }
                balance(&mut materials, &picture.colors, made.mean);
                loading.report(PART, 0.9 * (count + 1) as f32 / all as f32);
                *stage = Stage::Make(count + 1);
            } else {
                let eye = camera.single().copied().unwrap_or_default();
                show(&mut commands, &mut meshes, &wardrobe, &eye);
                *stage = Stage::Show { frames: 0, ready: 0 };
            }
        }
        Stage::Show { frames, ready } => {
            // The first frames only bring the new things to the renderer.
            let is_ready = frames > 2 && waiting.0.load(Ordering::Relaxed) == 0;
            let ready = if is_ready { ready + 1 } else { 0 };
            *stage = Stage::Show {
                frames: frames + 1,
                ready,
            };
            if ready > SHOWN || frames > PATIENCE {
                if frames > PATIENCE {
                    warn!("the shaders are still not ready");
                }
                specimens.iter().for_each(|entity| commands.entity(entity).despawn());
                loading.report(PART, 1.0);
                *stage = Stage::Done;
            }
        }
        Stage::Done => {}
    }
}

/// One small card of every surface before the camera, with the same kinds of vertices as the meshes of the forest. It throws a shadow,
/// so the shadow pass is prepared as well.
fn show(commands: &mut Commands, meshes: &mut Assets<Mesh>, wardrobe: &Wardrobe, eye: &Transform) {
    let (right, up) = (*eye.right() * 0.1, *eye.up() * 0.1);
    for (index, surface) in wardrobe.surfaces().enumerate() {
        let corners = [-right - up, right - up, right + up, up - right];
        let mut color = Mesh::ATTRIBUTE_COLOR;
        color.format = VertexFormat::Unorm8x4;
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_POSITION,
                corners.map(|corner| corner.to_array()).to_vec(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![eye.back().to_array(); 4])
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_UV_0,
                vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            )
            .with_inserted_attribute(color, VertexAttributeValues::Unorm8x4(vec![[255; 4]; 4]))
            .with_inserted_indices(Indices::U16(vec![0, 1, 2, 0, 2, 3]));
        let place = eye.translation + *eye.forward() * 3.0 + right * (2.4 * (index as f32 - 4.5));
        commands.spawn((
            Specimen,
            surface,
            Mesh3d(meshes.add(mesh)),
            Transform::from_translation(place),
        ));
    }
}
