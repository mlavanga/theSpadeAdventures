//! Makes the pictures while the game loads, one per frame, and draws every combination of material and mesh once, so that the
//! browser never has to prepare a shader in the middle of the game.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues, VertexFormat};
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::{Render, RenderApp, RenderSystems};
use ts_contracts::{Coarse, Loading, MainCamera};

use super::figure::Card;
use super::surface::{ForestMaterial, Wardrobe, balance};

/// Name of this part for the loading screen.
const PART: &str = "materials";
/// Frames for which the specimens are shown once nothing is being prepared any more, and the longest wait for that.
const SHOWN: u32 = 5;
/// Frames in which only water is shown, so that its shader is made first.
const FIRST: u32 = 3;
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
            let is_ready = frames > FIRST + 2 && waiting.0.load(Ordering::Relaxed) == 0;
            let ready = if is_ready { ready + 1 } else { 0 };
            // The renderer has seen the water, so it has put its shader first. What is near may follow.
            wardrobe.has_near |= frames >= FIRST;
            // What is near has its shaders now, so those of the distance may come.
            wardrobe.has_far |= is_ready || frames > PATIENCE;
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

/// One small card of everything before the camera, with the same kinds of vertices as the meshes of the forest. It throws a shadow,
/// so the shadow pass is prepared as well.
fn show(commands: &mut Commands, meshes: &mut Assets<Mesh>, wardrobe: &Wardrobe, eye: &Transform) {
    /// So many in a row are in view in a window that is higher than wide, too.
    const ROW: usize = 6;
    let (right, up) = (*eye.right() * 0.1, *eye.up() * 0.1);
    let corners = [-right - up, right - up, right + up, up - right];
    let place = |index: usize| {
        let (column, row) = ((index % ROW) as f32 - 2.5, (index / ROW) as f32 - 1.0);
        Transform::from_translation(eye.translation + *eye.forward() * 3.0 + (right * column + up * row) * 2.4)
    };
    for (index, (surface, is_far)) in wardrobe.specimens().enumerate() {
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
        let mut specimen = commands.spawn((Specimen, surface, Mesh3d(meshes.add(mesh)), place(index)));
        if is_far {
            specimen.insert(Coarse);
        }
    }
    // Heroes and people hang on joints. Their files come later, or not at all.
    let last = place(wardrobe.specimens().count());
    let normal = *eye.back();
    commands.spawn((Specimen, last)).queue(Card { corners, normal });
}

#[cfg(test)]
mod tests {
    use bevy::mesh::skinning::SkinnedMesh;
    use ts_contracts::Surface;

    use super::super::figure::FigureMaterial;
    use super::super::surface::tests::{undressed, worn};
    use super::*;

    /// The camera and the meshes of the forest while the specimens are shown, with so many shaders that never get ready.
    fn showing(missing: usize) -> App {
        let mut app = undressed();
        let made = app.world().resource::<Wardrobe>().pictures.len();
        app.insert_resource(Waiting(Arc::new(AtomicUsize::new(missing))))
            .insert_resource(Stage::Make(made))
            .init_resource::<Loading>()
            .add_systems(Update, load.run_if(not(resource_equals(Stage::Done))));
        app.world_mut().spawn((MainCamera, Transform::default()));
        app.update();
        app
    }

    /// Whatever a mesh of the forest wears, a specimen has worn it before the camera while loading.
    #[test]
    fn every_shader_is_prepared_while_loading() {
        let mut app = showing(0);
        for _ in 0..FIRST + 8 {
            app.update();
        }
        let shown: Vec<_> = {
            let mut specimens = app
                .world_mut()
                .query_filtered::<&MeshMaterial3d<ForestMaterial>, With<Specimen>>();
            specimens.iter(app.world()).cloned().collect()
        };
        let mut all = app
            .world_mut()
            .query::<(&Surface, Has<Coarse>, Option<&MeshMaterial3d<ForestMaterial>>)>();
        for (surface, is_far, material) in all.iter(app.world()) {
            let material = material.unwrap_or_else(|| panic!("{surface:?} is bare, far: {is_far}"));
            assert!(shown.contains(material), "{surface:?}, far: {is_far}");
        }
        // Heroes and people have one shader for all of them, and a mesh that hangs on joints.
        let mut figures = app
            .world_mut()
            .query_filtered::<(&Mesh3d, &SkinnedMesh), (With<Specimen>, With<MeshMaterial3d<FigureMaterial>>)>();
        let (mesh, _) = figures.single(app.world()).expect("a card of the heroes");
        let mesh = app.world().resource::<Assets<Mesh>>().get(mesh).expect("its mesh");
        // As the engine reads them from the files of the heroes.
        let mut kinds: Vec<_> = mesh.attributes().map(|(kind, _)| kind.name).collect();
        let mut expected = [
            Mesh::ATTRIBUTE_POSITION,
            Mesh::ATTRIBUTE_NORMAL,
            Mesh::ATTRIBUTE_UV_0,
            Mesh::ATTRIBUTE_TANGENT,
            Mesh::ATTRIBUTE_JOINT_INDEX,
            Mesh::ATTRIBUTE_JOINT_WEIGHT,
        ]
        .map(|kind| kind.name);
        kinds.sort_unstable();
        expected.sort_unstable();
        assert_eq!(kinds, expected);
    }

    /// The simpler shader is made after the others, so that the engine draws the distance last. But a renderer that never gets ready does not leave the
    /// forest without a distance.
    #[test]
    fn the_distance_is_dressed_once_everything_nearby_is_ready_or_nobody_waits_any_more() {
        for (missing, expected) in [(0, FIRST + 3), (1, PATIENCE + 1)] {
            let mut app = showing(missing);
            let mut frames = 0;
            while *app.world().resource::<Stage>() != Stage::Done {
                app.update();
                frames += 1;
                let is_dressed = worn(&mut app).iter().all(|(_, _, kind)| kind.is_some());
                assert_eq!(is_dressed, frames > expected, "{missing} missing, frame {frames}");
            }
            assert!(app.world().resource::<Loading>().is_done());
        }
    }
}
