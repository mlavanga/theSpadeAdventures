//! `ts_world` (engine): brings the forest into the game. It grows it once while loading (`ts_flora`), hands its solid ground, its
//! places and its vines to the rules as [`Realm`] and [`Vines`], keeps the meshes around the camera as fine as they have to be, and
//! draws the vines that can be grabbed.
//!
//! The next place, a larger area or another look are entries in `assets/data/world.ron`; nothing here knows how many places there are
//! or how large the forest is. A new kind of thing goes into `ts_flora`. A new surface is one value of `ts_flora::Layer`, and
//! [`surface_of`] says which `Surface` its material is.

mod ropes;
mod shade;
mod stream;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues, VertexFormat};
use bevy::prelude::*;
use ts_contracts::{Landmark, Loading, MainCamera, Places, Realm, Rungs, ShowSet, Surface, Vine, Vines};
use ts_core::SEEDS;
use ts_flora::{Forest, Geometry, Layer};
use ts_routes::Ladder;
use ts_worldgen::WorldData;

pub use stream::Streamer;

/// Name of this part for the loading screen.
const PART: &str = "forest";
/// Frames for which one piece of everything is shown to the camera at the end of loading.
const SHOWN: u32 = 6;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct WorldPlugin;

/// The forest as a plan, from which its meshes are drawn.
#[derive(Resource)]
pub(crate) struct Woods(pub Forest);

/// What is still to be done before the title appears.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    /// The first frame belongs to the loading screen.
    #[default]
    Wait,
    Grow,
    /// Draws the meshes around the start.
    Draw,
    /// Shows one piece of each kind for so many frames.
    Show(u32),
    Done,
}

/// A piece of a surface that is shown once while loading.
#[derive(Component)]
struct Specimen;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Loading>()
            .init_resource::<Stage>()
            .init_resource::<shade::Sunlight>();
        app.world_mut().resource_mut::<Loading>().report(PART, 0.0);
        app.add_systems(
            Update,
            (load, shade::follow, stream::stream, shade::show_twins, ropes::hang)
                .chain()
                .after(ShowSet::Camera)
                .before(ShowSet::Effects),
        );
    }
}

/// Which material a layer of the forest gets.
pub fn surface_of(layer: Layer) -> Surface {
    match layer {
        Layer::Ground => Surface::Ground,
        // Decorating vines are in the same mesh as the wood.
        Layer::Wood => Surface::Bark,
        // So are the plants of the ground with the leaves; see `ts_flora::Leaf` for telling them apart.
        Layer::Foliage => Surface::Leaves,
        Layer::Stone => Surface::Stone,
        Layer::Mud => Surface::Mud,
        Layer::Metal => Surface::Metal,
        Layer::Planks => Surface::Planks,
    }
}

fn load(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    mut loading: ResMut<Loading>,
    streamer: Option<Res<Streamer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<&Transform, With<MainCamera>>,
    specimens: Query<Entity, With<Specimen>>,
) {
    match *stage {
        Stage::Wait => *stage = Stage::Grow,
        Stage::Grow => {
            let forest = Forest::grow(WorldData::of_the_game());
            let (realm, vines) = realm(&forest);
            commands.insert_resource(Streamer::new(&forest, realm.places.start));
            ropes::spawn(&mut commands, &mut meshes, &forest, &vines);
            commands.insert_resource(realm);
            commands.insert_resource(vines);
            commands.insert_resource(Woods(forest));
            loading.report(PART, 0.05);
            *stage = Stage::Draw;
        }
        Stage::Draw => {
            if let Some(streamer) = streamer {
                let share = streamer.share();
                loading.report(PART, 0.05 + 0.9 * share);
                if share >= 1.0 {
                    if let Ok(eye) = camera.single() {
                        show_specimens(&mut commands, &mut meshes, eye);
                    }
                    *stage = Stage::Show(0);
                }
            }
        }
        Stage::Show(frames) if frames < SHOWN => *stage = Stage::Show(frames + 1),
        Stage::Show(_) => {
            specimens.iter().for_each(|entity| commands.entity(entity).despawn());
            loading.report(PART, 1.0);
            *stage = Stage::Done;
        }
        Stage::Done => {}
    }
}

/// One small card of every surface before the camera, so that the browser prepares their shaders now and not in the game.
fn show_specimens(commands: &mut Commands, meshes: &mut Assets<Mesh>, eye: &Transform) {
    let surfaces = Layer::ALL.map(surface_of).into_iter().chain([Surface::GrabVine]);
    for (index, surface) in surfaces.enumerate() {
        let mut geometry = Geometry::default();
        let (right, up) = (*eye.right() * 0.05, *eye.up() * 0.05);
        geometry.card(Vec3::ZERO, right, up, ts_flora::Leaf::Ficus, |_| {
            (*eye.back(), [255; 4])
        });
        let place = eye.translation + *eye.forward() * 2.0 + right * (2.4 * (index as f32 - 3.5));
        commands.spawn((
            Specimen,
            surface,
            Mesh3d(meshes.add(mesh_of(&geometry))),
            Transform::from_translation(place),
        ));
    }
}

/// Ground, places and vines of the game's forest without a single picture, for tests of the rules.
pub fn realm_of_the_game() -> (Realm, Vines) {
    realm(&Forest::grow(WorldData::of_the_game()))
}

/// What the rules know about the forest.
fn realm(forest: &Forest) -> (Realm, Vines) {
    let land = &forest.land;
    let data = &land.data;
    let spot = |place: usize| land.sites[place].spot.map_or(Vec3::ZERO, |spot| land.on(spot));
    let (start, heart) = (spot(data.start()), spot(data.heart()));
    let stop = land.sites[data.start()].stop;
    let ahead = Vec3::new(stop.x, 0.0, stop.y) - start.with_y(0.0);
    let mut seeds = [heart; SEEDS as usize];
    let found = (0..data.places.len()).filter_map(|place| forest.seed(place));
    seeds.iter_mut().zip(found).for_each(|(seed, place)| *seed = place);
    let landmarks = data.places.iter().map(|place| Landmark {
        // There are few of them, and they are needed until the game ends.
        name: Box::leak(place.name.clone().into_boxed_str()),
        center: land.on(place.center()),
        radius: place.radius,
    });
    let places = Places {
        start,
        start_yaw: f32::atan2(-ahead.x, -ahead.z),
        seeds,
        heart,
        altars: land
            .sites
            .iter()
            .filter_map(|site| Some(land.on(site.altar?)))
            .collect(),
        landmarks: landmarks.collect(),
    };
    let swings = forest
        .routes
        .swings
        .iter()
        .map(|swing| Vine::new(swing.anchor, swing.length));
    let ladders = forest.routes.ladders.iter().map(|ladder| {
        let aside = ladder.out.perp();
        let rungs = Rungs {
            aside: Vec3::new(aside.x, 0.0, aside.y),
            step: Ladder::STEP,
            half: Ladder::HALF,
        };
        let beam = ladder.beam(&forest.routes.stops[ladder.stop]);
        Vine::ladder(ladder.anchor, ladder.length)
            .with_rungs(rungs)
            .with_beam(beam)
    });
    let vines = Vines(swings.chain(ladders).collect());
    (
        Realm {
            solids: forest.solids(),
            places,
        },
        vines,
    )
}

/// Copies a finished geometry into a mesh of exactly its size.
pub(crate) fn mesh_of(geometry: &Geometry) -> Mesh {
    mesh_until(geometry, geometry.end())
}

/// The same with the first so many vertices and indices.
pub(crate) fn mesh_until(geometry: &Geometry, (vertices, indices): (usize, usize)) -> Mesh {
    let mut packed_color = Mesh::ATTRIBUTE_COLOR;
    packed_color.format = VertexFormat::Unorm8x4;
    let corners = &geometry.indices[..indices];
    let indices = if vertices <= usize::from(u16::MAX) {
        Indices::U16(corners.iter().map(|index| *index as u16).collect())
    } else {
        Indices::U32(corners.to_vec())
    };
    // The copy in main memory stays: without it WebGL2 needs twice the time on the main thread (ADR-001).
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, geometry.positions[..vertices].to_vec())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, geometry.normals[..vertices].to_vec())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, geometry.uvs[..vertices].to_vec())
        .with_inserted_attribute(
            packed_color,
            VertexAttributeValues::Unorm8x4(geometry.colors[..vertices].to_vec()),
        )
        .with_inserted_indices(indices)
}
