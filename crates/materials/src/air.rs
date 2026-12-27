//! What is in the air: the sky between the leaves, shafts of light, pollen, falling leaves, and the fireflies of the hollow that is named after
//! them. The dark places under the feet are drawn with it, because they cost no draw call there.
//!
//! All of it is one mesh that never changes. The vertex shader places every piece in a box around the camera and lets it come in again
//! on the other side, so it costs one draw call and nothing on the main thread.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use ts_contracts::{Detail, Realm};
use ts_core::Rng;
use ts_quality::graphics;

use super::beams::Beams;
use super::feet::{self, Feet};
use super::light::{Light, embed};
use super::pictures::Texture;
use super::surface::{Wardrobe, prepare};

#[derive(Asset, AsBindGroup, Clone, Debug, TypePath)]
pub struct AirMaterial {
    #[uniform(0)]
    pub numbers: Numbers,
    #[texture(1)]
    #[sampler(2)]
    pattern: Handle<Image>,
    /// The map that belongs to `Numbers::beams`.
    #[texture(3)]
    map: Option<Handle<Image>>,
}

/// Everything `air.wesl` counts with, in one buffer. Browsers promise only 12 of them for a shader, and the engine has 9.
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct Numbers {
    light: Light,
    beams: Beams,
    pub feet: Feet,
    /// Where the fireflies are: the middle of their hollow on the ground, and how far from it they fly. 0 without a forest.
    hollow: Vec4,
}

/// The place with the fireflies, and how far from its middle they fly, as a share of its radius.
const HOLLOW: &str = "luogo-lucciole";
const CLOSE: f32 = 0.65;

impl Material for AirMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://ts_materials/air.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://ts_materials/air.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// Before everything else that is transparent: the sky must not cover an effect.
    fn depth_bias(&self) -> f32 {
        -1.0e6
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The kinds of `air.wesl`.
#[derive(Clone, Copy)]
enum Piece {
    Sky,
    Shaft,
    Pollen,
    Foot,
    Leaf,
    Firefly,
}

#[derive(Default)]
struct Shapes {
    /// The sky: a direction. Others: a place in the box, each part from 0 to 1.
    places: Vec<[f32; 3]>,
    /// Rank from 0 to 1, a random number, and the kind. Weak machines draw only the first ranks. Feet have their number instead of a rank.
    traits: Vec<[f32; 3]>,
    corners: Vec<[f32; 2]>,
    indices: Vec<u16>,
}

impl Shapes {
    fn vertex(&mut self, place: Vec3, rank: f32, chance: f32, piece: Piece, corner: Vec2) -> u16 {
        let index = self.places.len() as u16;
        self.places.push(place.to_array());
        self.traits.push([rank, chance, f32::from(piece as u8)]);
        self.corners.push(corner.to_array());
        index
    }

    fn sky(&mut self) {
        const ROUND: u16 = 24;
        const RINGS: u16 = 12;
        for ring in 0..=RINGS {
            for step in 0..=ROUND {
                let (up, around) = (
                    PI * f32::from(ring) / f32::from(RINGS),
                    TAU * f32::from(step) / f32::from(ROUND),
                );
                let direction = vec3(up.sin() * around.cos(), up.cos(), up.sin() * around.sin());
                self.vertex(direction, 0.0, 0.0, Piece::Sky, Vec2::ZERO);
            }
        }
        for ring in 0..RINGS {
            for step in 0..ROUND {
                let a = ring * (ROUND + 1) + step;
                let b = a + ROUND + 1;
                self.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }

    fn cards(&mut self, piece: Piece, count: usize, rng: &mut Rng) {
        for i in 0..count {
            let place = vec3(rng.unit(), rng.unit(), rng.unit());
            // Never 0, so that a share of 0 hides all.
            let (rank, chance) = ((i + 1) as f32 / count as f32, rng.unit());
            self.card(place, rank, chance, piece);
        }
    }

    fn card(&mut self, place: Vec3, rank: f32, chance: f32, piece: Piece) {
        let corners = [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)];
        let [a, b, c, d] = corners.map(|corner| self.vertex(place, rank, chance, piece, corner));
        self.indices.extend([a, b, c, a, c, d]);
    }

    fn into_mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.places)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.traits)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.corners)
            .with_inserted_indices(Indices::U16(self.indices))
    }
}

pub fn plugin(app: &mut App) {
    embed(app, "air.wesl", include_str!("air.wesl"));
    app.add_plugins(MaterialPlugin::<AirMaterial>::default())
        .init_resource::<Detail>()
        .add_systems(PreStartup, fill.after(prepare))
        .add_systems(
            PostUpdate,
            (
                follow.run_if(resource_changed::<Detail>),
                chart.run_if(resource_exists_and_changed::<Realm>),
            ),
        );
}

fn fill(
    mut commands: Commands,
    wardrobe: Res<Wardrobe>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<AirMaterial>>,
) {
    let mut shapes = Shapes::default();
    let mut rng = Rng::new(3, "air");
    let counts = graphics().in_the_air;
    shapes.sky();
    for number in 0..feet::MOST {
        shapes.card(Vec3::ZERO, number as f32, 0.0, Piece::Foot);
    }
    shapes.cards(Piece::Shaft, counts.shafts, &mut rng);
    shapes.cards(Piece::Pollen, counts.pollen, &mut rng);
    shapes.cards(Piece::Leaf, counts.leaves, &mut rng);
    shapes.cards(Piece::Firefly, counts.fireflies, &mut rng);
    commands.spawn((
        Name::new("Air"),
        Mesh3d(meshes.add(shapes.into_mesh())),
        MeshMaterial3d(materials.add(AirMaterial {
            numbers: Numbers {
                light: Light::new(default()),
                beams: Beams::new(),
                feet: Feet::default(),
                hollow: Vec4::ZERO,
            },
            pattern: wardrobe.picture(Texture::Patterns).colors.clone(),
            map: None,
        })),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

fn follow(detail: Res<Detail>, mut materials: ResMut<Assets<AirMaterial>>) {
    for (_, material) in materials.iter_mut() {
        material.numbers.light.follow(detail.reach);
    }
}

/// The shafts of light learn where the ground and the trunks are, and the fireflies where their hollow is.
fn chart(realm: Res<Realm>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<AirMaterial>>) {
    let hollow = realm.places.landmarks.iter().find(|place| place.name == HOLLOW);
    for (_, material) in materials.iter_mut() {
        material.numbers.hollow = hollow.map_or(Vec4::ZERO, |place| place.center.extend(CLOSE * place.radius));
        let map = material.numbers.beams.chart(&realm);
        material.map = Some(images.add(map));
    }
}

#[cfg(test)]
mod tests {
    use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
    use bevy::shader::Shader;

    use super::super::figure::{self, FigureMaterial};
    use super::super::{light, surface};
    use super::*;

    /// A number that `air.wesl` counts with.
    fn number(name: &str) -> f32 {
        let line = include_str!("air.wesl").lines().find_map(|line| {
            let line = line.strip_prefix("const ")?.strip_prefix(name)?;
            line.strip_prefix(": f32 = ")?.strip_suffix(';')
        });
        line.unwrap_or_else(|| panic!("no {name}")).parse().unwrap()
    }

    /// The hollow has its name from them. They are cards of the one mesh that is there anyway, so they cost no draw call, and a machine that shows
    /// nothing else in the air shows them as well.
    #[test]
    fn fireflies_fly_in_their_hollow_and_cost_no_draw_call() {
        let kinds = [Piece::Shaft, Piece::Pollen, Piece::Foot, Piece::Firefly].map(|piece| f32::from(piece as u8));
        assert_eq!(kinds, ["SHAFT", "POLLEN", "FOOT", "FIREFLY"].map(number));
        let map = include_str!("../../../assets/data/world.ron");
        assert!(map.contains(&format!("name: \"{HOLLOW}\"")), "nobody knows {HOLLOW}");

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<Shader>()
            .init_asset::<SkinnedMeshInverseBindposes>()
            .add_plugins((light::plugin, surface::plugin, plugin));
        app.update();
        let mut air = app.world_mut().query::<(&Mesh3d, &MeshMaterial3d<AirMaterial>)>();
        assert_eq!(air.iter(app.world()).count(), 1, "one mesh for all that is in the air");
        let fireflies = graphics().in_the_air.fireflies;
        assert!((20..=40).contains(&fireflies));
        let mut shapes = Shapes::default();
        shapes.cards(Piece::Firefly, fireflies, &mut Rng::new(1, "test"));
        assert_eq!(shapes.indices.len(), 6 * fireflies);
    }

    /// How often materials of this kind have changed since the last time.
    fn changes<M: Material>(app: &mut App) -> usize {
        let mut messages = app.world_mut().resource_mut::<Messages<AssetEvent<M>>>();
        let is_change = |event: &AssetEvent<M>| matches!(event, AssetEvent::Modified { .. });
        messages.drain().filter(is_change).count()
    }

    /// The engine prepares every mesh again whose material has changed. If the forest had to change with the reach, the pictures in
    /// which its view shrinks or grows would take three times as long as the others. Heroes take the haze from the camera like the forest.
    #[test]
    fn a_new_reach_changes_the_air_but_no_material_of_the_forest() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<Shader>()
            .init_asset::<SkinnedMeshInverseBindposes>()
            .add_plugins((light::plugin, surface::plugin, figure::plugin, plugin));
        app.update();
        let corners = [Vec3::ZERO; 4];
        let normal = Vec3::Y;
        figure::Card { corners, normal }.apply(app.world_mut().spawn_empty());
        for _ in 0..3 {
            app.update();
        }
        let _ = (
            changes::<AirMaterial>(&mut app),
            changes::<surface::ForestMaterial>(&mut app),
            changes::<FigureMaterial>(&mut app),
        );
        let (mut air, mut forest) = (0, 0);
        for step in 1..10 {
            app.insert_resource(Detail {
                reach: 1.0 - 0.05 * step as f32,
            });
            app.update();
            air += changes::<AirMaterial>(&mut app);
            forest += changes::<surface::ForestMaterial>(&mut app) + changes::<FigureMaterial>(&mut app);
        }
        assert!(air >= 8, "the air has followed only {air} times");
        assert_eq!(forest, 0, "materials of the forest that have changed");
    }
}
