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

/// Another map than the one of the game, for tests and examples: put in before the first frame.
#[derive(Resource, Clone)]
pub struct Map(pub WorldData);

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
    map: Option<Res<Map>>,
    streamer: Option<Res<Streamer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<&Transform, With<MainCamera>>,
    specimens: Query<Entity, With<Specimen>>,
) {
    match *stage {
        Stage::Wait => *stage = Stage::Grow,
        Stage::Grow => {
            let forest = Forest::grow(map.map_or_else(WorldData::of_the_game, |map| map.0.clone()));
            let (realm, vines) = realm(&forest);
            commands.insert_resource(Streamer::new(&forest, realm.places.start));
            commands.insert_resource(ropes::Ropes::new(&vines));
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
    let surfaces = Layer::ALL.map(surface_of).into_iter();
    let surfaces = surfaces.chain([Surface::Water, Surface::GrabVine]);
    for (index, surface) in surfaces.enumerate() {
        let mut geometry = Geometry::default();
        let (right, up) = (*eye.right() * 0.05, *eye.up() * 0.05);
        geometry.card(Vec3::ZERO, right, up, ts_flora::Leaf::Ficus, |_| {
            (*eye.back(), [255; 4])
        });
        let place = eye.translation + *eye.forward() * 2.0 + right * (2.4 * (index as f32 - 4.0));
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
    // Whoever looks for the first one that holds a point finds the zone, and the place in it by its smaller radius. A place without a name is
    // the heart of its zone, so nobody reads two names at once.
    let zones = data.zones.iter().map(|zone| (&zone.name, zone.center(), zone.radius));
    let places = data.places.iter().filter(|place| !place.name.is_empty());
    let places = places.map(|place| (&place.name, place.center(), place.reach()));
    let landmarks = zones.chain(places).map(|(name, center, radius)| Landmark {
        // There are few of them, and they are needed until the game ends.
        name: Box::leak(name.clone().into_boxed_str()),
        center: land.on(center),
        radius,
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
    corners_until(geometry, (vertices, indices))
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, geometry.normals[..vertices].to_vec())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, geometry.uvs[..vertices].to_vec())
        .with_inserted_attribute(
            packed_color,
            VertexAttributeValues::Unorm8x4(geometry.colors[..vertices].to_vec()),
        )
}

/// Only where the corners of its triangles are: enough to throw shade.
pub(crate) fn corners_until(geometry: &Geometry, (vertices, indices): (usize, usize)) -> Mesh {
    let corners = &geometry.indices[..indices];
    let indices = if vertices <= usize::from(u16::MAX) {
        Indices::U16(corners.iter().map(|index| *index as u16).collect())
    } else {
        Indices::U32(corners.to_vec())
    };
    // The copy in main memory stays: without it WebGL2 needs twice the time on the main thread (ADR-001).
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, geometry.positions[..vertices].to_vec())
        .with_inserted_indices(indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever looks for the first landmark that holds a point finds the zone, and in it the place by its smaller radius.
    #[test]
    fn the_large_forest_has_five_zones_and_twenty_places_with_a_name() {
        let data = WorldData::large();
        let (realm, vines) = realm(&Forest::grow(data.clone()));
        let landmarks = &realm.places.landmarks;
        let names = data.zones.iter().map(|zone| &zone.name);
        let places = data.places.iter().filter(|place| !place.name.is_empty());
        let names = names.chain(places.clone().map(|place| &place.name));
        assert!(names.eq(landmarks.iter().map(|landmark| landmark.name)));
        assert_eq!((data.zones.len(), landmarks.len()), (5, 25));
        for (place, landmark) in places.zip(&landmarks[5..]) {
            assert_eq!(landmark.radius, place.reach(), "{}", place.name);
            assert!(landmark.center.xz().distance(place.center()) < 1e-3);
        }
        assert!(vines.0.len() > 100, "{} vines", vines.0.len());
    }

    /// The map of today has no zones, and every place has its name.
    #[test]
    fn the_forest_of_the_game_has_a_landmark_for_every_named_place() {
        let data = WorldData::of_the_game();
        let (realm, _) = realm_of_the_game();
        let named = data.places.iter().filter(|place| !place.name.is_empty()).count();
        assert_eq!(realm.places.landmarks.len(), data.zones.len() + named);
        assert!(realm.places.landmarks.iter().all(|landmark| landmark.radius > 0.0));
    }
}
