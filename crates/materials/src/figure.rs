//! The material of heroes and of the people of the village: skin, hair, cloth, leather and metal in the light of the forest.
//!
//! Their files bring the material of the engine, which knows neither the light between the leaves nor the haze. Whoever is below a
//! [`Figure`] or a [`Person`] loses it here, and keeps its pictures. Enemies keep the engine's material and the light of `ts_render`.
//!
//! One shader for everything that they wear, so that the graphics card does not change its program between a face and a shirt: what makes the
//! difference are numbers, which `assets/data/surfaces.ron` explains.

use std::collections::BTreeMap;
use std::f32::consts::PI;

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::Exposure;
use bevy::gltf::GltfMaterialName;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use ts_contracts::{Figure, Person};

use super::coat::{Stuff, coats};
use super::light::{Light, embed};
use super::pictures::Texture;
use super::surface::Wardrobe;

/// Where hair, beard, brows and lashes lie in the picture of `flesh`: from this corner to that one. `spikes/s7-character/tools/lib/heroes/flesh.mjs`
/// paints them there.
const HAIR: [Vec2; 2] = [vec2(0.3477, 0.5586), vec2(0.7129, 0.9238)];

#[derive(Asset, AsBindGroup, Clone, Debug, TypePath)]
pub struct FigureMaterial {
    #[uniform(0)]
    numbers: Numbers,
    #[texture(1)]
    #[sampler(2)]
    colors: Option<Handle<Image>>,
    #[texture(3)]
    #[sampler(4)]
    pattern: Handle<Image>,
    /// Red openness, green roughness, blue metal. This picture and the next two share the sampler of `colors`.
    #[texture(5)]
    gloss: Option<Handle<Image>>,
    #[texture(6)]
    relief: Option<Handle<Image>>,
    #[texture(7)]
    glow: Option<Handle<Image>>,
}

/// Everything `figure.wesl` counts with, in one buffer. Browsers promise only 12 of them for a shader, and the engine has 9.
#[derive(Clone, Copy, Debug, ShaderType)]
struct Numbers {
    light: Light,
    tint: Vec4,
    glow: Vec4,
    soft: Vec4,
    finish: Vec4,
    shade: Vec4,
    hair: Vec4,
    strands: Vec4,
    lamp: Vec4,
    lamp_light: Vec4,
}

impl FigureMaterial {
    /// `stuff`: what the mesh is made of. `plain`: the material that the engine has made for it.
    fn new(stuff: Stuff, has_hair: bool, plain: &StandardMaterial, wardrobe: &Wardrobe, lamp: Lamp) -> Self {
        let figures = &coats().figures;
        let color = |color: Color| color.to_linear().to_vec3();
        let relief = if plain.normal_map_texture.is_some() {
            stuff.relief
        } else {
            0.0
        };
        let [from, to] = if has_hair { HAIR } else { [Vec2::MAX; 2] };
        let (closed, open) = figures.shade;
        Self {
            numbers: Numbers {
                light: Light::new(default()),
                tint: color(plain.base_color).extend(relief),
                glow: Vec3::new(plain.emissive.red, plain.emissive.green, plain.emissive.blue).extend(stuff.fuzz),
                soft: Vec3::from(stuff.soft).extend(stuff.gloss),
                finish: vec4(plain.perceptual_roughness, plain.metallic, figures.edge, figures.apart),
                shade: vec4(closed, open - closed, figures.ground, 0.0),
                hair: vec4(from.x, from.y, to.x, to.y),
                strands: figures.strands.into(),
                lamp: lamp.at.extend(0.0),
                lamp_light: lamp.light.extend(0.0),
            },
            colors: plain.base_color_texture.clone(),
            pattern: wardrobe.picture(Texture::Patterns).colors.clone(),
            gloss: plain.metallic_roughness_texture.clone(),
            relief: plain.normal_map_texture.clone(),
            glow: plain.emissive_texture.clone(),
        }
    }
}

impl Material for FigureMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://ts_materials/figure.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://ts_materials/figure.wesl".into()
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Skirts, sleeves and feathers are seen from both sides.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The lamp by which the player chooses his hero. The forest has none, and there it is dark.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
struct Lamp {
    at: Vec3,
    /// One metre away from it, measured like the light of the sun in `graphics.ron`.
    light: Vec3,
}

pub fn plugin(app: &mut App) {
    embed(app, "figure.wesl", include_str!("figure.wesl"));
    app.add_plugins(MaterialPlugin::<FigureMaterial>::default())
        .init_resource::<Lamp>()
        // Before the engine sees who wears what: it would make a shader for its own material as well.
        .add_systems(PostUpdate, (find_lamp, dress).chain().before(AssetEventSystems));
}

/// Gives everybody who wears a material of the engine one that knows the light of the forest.
fn dress(
    mut commands: Commands,
    changed: Query<Entity, Changed<MeshMaterial3d<StandardMaterial>>>,
    worn: Query<(&MeshMaterial3d<StandardMaterial>, Option<&GltfMaterialName>)>,
    above: Query<&ChildOf>,
    people: Query<(), Or<(With<Figure>, With<Person>)>>,
    plains: Option<Res<Assets<StandardMaterial>>>,
    wardrobe: Res<Wardrobe>,
    lamp: Res<Lamp>,
    mut materials: ResMut<Assets<FigureMaterial>>,
    // Heroes of the same file share a material. The other list has those whose material is still on its way.
    mut known: Local<BTreeMap<AssetId<StandardMaterial>, Handle<FigureMaterial>>>,
    mut late: Local<Vec<Entity>>,
) {
    let Some(plains) = plains else {
        return;
    };
    let earlier = std::mem::take(&mut *late);
    if changed.is_empty() && earlier.is_empty() {
        return;
    }
    known.retain(|plain, _| plains.contains(*plain));
    for entity in earlier.into_iter().chain(&changed) {
        let Ok((MeshMaterial3d(plain), name)) = worn.get(entity) else {
            continue;
        };
        if !above.iter_ancestors(entity).any(|above| people.contains(above)) {
            continue;
        }
        let Some(look) = plains.get(plain) else {
            late.push(entity);
            continue;
        };
        let material = known.entry(plain.id()).or_insert_with(|| {
            let figures = &coats().figures;
            let name = name.map_or("", |name| name.0.as_str());
            let stuff = match name {
                "flesh" => figures.flesh,
                "cloth" => figures.cloth,
                _ => figures.kit,
            };
            materials.add(FigureMaterial::new(stuff, name == "flesh", look, &wardrobe, *lamp))
        });
        commands
            .entity(entity)
            .remove::<MeshMaterial3d<StandardMaterial>>()
            .insert(MeshMaterial3d(material.clone()));
    }
}

/// A change makes the engine prepare all materials again, so it happens only when the lamp comes, moves or goes.
fn find_lamp(
    lamps: Query<(&PointLight, &GlobalTransform)>,
    mut known: ResMut<Lamp>,
    mut materials: ResMut<Assets<FigureMaterial>>,
) {
    let lamp = lamps.iter().next().map_or_else(Lamp::default, |(lamp, place)| {
        let bright = lamp.intensity / (4.0 * PI) * Exposure::default().exposure() / PI;
        Lamp {
            at: place.translation(),
            light: lamp.color.to_linear().to_vec3() * bright,
        }
    });
    if known.set_if_neq(lamp) {
        for (_, material) in materials.iter_mut() {
            material.numbers.lamp = lamp.at.extend(0.0);
            material.numbers.lamp_light = lamp.light.extend(0.0);
        }
    }
}

/// Makes a small card of an entity that has a place, with the same kinds of vertices as heroes have. It is shown while the game loads, so that the
/// shader is made before anybody needs it.
pub struct Card {
    pub corners: [Vec3; 4],
    pub normal: Vec3,
}

impl EntityCommand for Card {
    type Out = ();

    fn apply(self, mut card: EntityWorldMut) {
        let along = (self.corners[1] - self.corners[0]).normalize_or_zero().extend(1.0);
        let corners = self.corners.map(|corner| corner.to_array());
        let joints = VertexAttributeValues::Uint16x4(vec![[0; 4]; 4]);
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.to_vec())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![self.normal.to_array(); 4])
            .with_inserted_attribute(
                Mesh::ATTRIBUTE_UV_0,
                vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![along.to_array(); 4])
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, joints)
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1.0, 0.0, 0.0, 0.0]; 4])
            .with_inserted_indices(Indices::U16(vec![0, 1, 2, 0, 2, 3]));
        // It hangs on one joint: itself.
        let joint = card.id();
        let parts = card.world_scope(|world| {
            let plain = StandardMaterial::default();
            let stuff = coats().figures.kit;
            let material = FigureMaterial::new(stuff, false, &plain, world.resource::<Wardrobe>(), Lamp::default());
            let skin = SkinnedMesh {
                inverse_bindposes: world
                    .resource_mut::<Assets<SkinnedMeshInverseBindposes>>()
                    .add(vec![Mat4::IDENTITY]),
                joints: vec![joint],
            };
            (
                Mesh3d(world.resource_mut::<Assets<Mesh>>().add(mesh)),
                MeshMaterial3d(world.resource_mut::<Assets<FigureMaterial>>().add(material)),
                skin,
            )
        });
        card.insert(parts);
    }
}

#[cfg(test)]
mod tests {
    use ts_contracts::Does;
    use ts_core::{HeroId, PersonId};

    use super::super::surface::tests::undressed;
    use super::*;

    /// The forest, and room for the materials of heroes.
    fn dressing_room() -> App {
        let mut app = undressed();
        app.init_asset::<StandardMaterial>()
            .init_resource::<Lamp>()
            .add_systems(PostUpdate, (find_lamp, dress).chain());
        app
    }

    /// Somebody with a mesh of this name some levels below him, as the files of the heroes have them. `color` is that of his clothes.
    fn mesh_below(app: &mut App, somebody: impl Bundle, name: &str, color: Color) -> Entity {
        let picture = |app: &mut App| Some(app.world_mut().resource_mut::<Assets<Image>>().add(Image::default()));
        let plain = StandardMaterial {
            base_color: color,
            base_color_texture: picture(app),
            metallic_roughness_texture: picture(app),
            normal_map_texture: picture(app),
            emissive_texture: picture(app),
            emissive: LinearRgba::rgb(0.5, 0.25, 0.125),
            ..default()
        };
        let world = app.world_mut();
        let plain = world.resource_mut::<Assets<StandardMaterial>>().add(plain);
        let somebody = world.spawn(somebody).id();
        let model = world.spawn((Transform::default(), ChildOf(somebody))).id();
        let node = world.spawn((Transform::default(), ChildOf(model))).id();
        let mesh = (
            Mesh3d::default(),
            MeshMaterial3d(plain),
            GltfMaterialName(name.into()),
            ChildOf(node),
        );
        world.spawn(mesh).id()
    }

    fn hero() -> Figure {
        Figure {
            hero: HeroId::Ambra,
            held: 0,
        }
    }

    fn villager() -> Person {
        Person {
            id: PersonId::Mirta,
            does: Does::default(),
        }
    }

    fn worn(app: &App, mesh: Entity) -> Option<&FigureMaterial> {
        let worn = app.world().get::<MeshMaterial3d<FigureMaterial>>(mesh)?;
        app.world().resource::<Assets<FigureMaterial>>().get(&worn.0)
    }

    fn is_plain(app: &App, mesh: Entity) -> bool {
        app.world().get::<MeshMaterial3d<StandardMaterial>>(mesh).is_some()
    }

    /// The material of the engine lets the spots of light pass heroes by.
    #[test]
    fn nobody_below_a_figure_or_a_person_keeps_the_material_of_the_engine() {
        let mut app = dressing_room();
        let green = Color::linear_rgb(0.2, 0.4, 0.1);
        let meshes = ["flesh", "cloth", "kit", "a name that nobody knows"];
        let of_hero = meshes.map(|name| mesh_below(&mut app, hero(), name, green));
        let of_villager = meshes.map(|name| mesh_below(&mut app, villager(), name, green));
        let of_enemy = meshes.map(|name| mesh_below(&mut app, Transform::default(), name, green));
        app.update();
        for mesh in of_hero.into_iter().chain(of_villager) {
            assert!(!is_plain(&app, mesh));
            let material = worn(&app, mesh).expect("everybody is dressed");
            // Its pictures and colours come along.
            assert_eq!(material.numbers.tint.truncate(), vec3(0.2, 0.4, 0.1));
            assert_eq!(material.numbers.glow.truncate(), vec3(0.5, 0.25, 0.125));
            let pictures = [&material.colors, &material.gloss, &material.relief, &material.glow];
            assert!(pictures.iter().all(|picture| picture.is_some()));
        }
        for mesh in of_enemy {
            assert!(
                is_plain(&app, mesh) && worn(&app, mesh).is_none(),
                "enemies keep theirs"
            );
        }
    }

    /// `ts_animation` dyes the clothes of a borrowed body with a new material of the engine, and a file can need a while.
    #[test]
    fn whoever_gets_another_material_later_is_dressed_again() {
        let mut app = dressing_room();
        let mesh = mesh_below(&mut app, villager(), "cloth", Color::WHITE);
        app.update();
        let red = StandardMaterial {
            base_color: Color::linear_rgb(0.7, 0.1, 0.1),
            ..default()
        };
        let handle = app.world().resource::<Assets<StandardMaterial>>().reserve_handle();
        app.world_mut().entity_mut(mesh).insert(MeshMaterial3d(handle.clone()));
        app.update();
        app.update();
        assert!(is_plain(&app, mesh), "nobody knows yet what it looks like");
        let mut plains = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
        plains.insert(&handle, red).expect("the place is reserved");
        app.update();
        let material = worn(&app, mesh).expect("it is dressed again");
        assert!(!is_plain(&app, mesh));
        assert_eq!(
            material.numbers.tint,
            vec4(0.7, 0.1, 0.1, 0.0),
            "without a relief, because it has no picture of one"
        );
    }

    #[test]
    fn heroes_of_one_file_share_their_material() {
        let mut app = dressing_room();
        let first = mesh_below(&mut app, hero(), "cloth", Color::WHITE);
        let plain = app.world().get::<MeshMaterial3d<StandardMaterial>>(first).cloned();
        let second = mesh_below(&mut app, hero(), "cloth", Color::WHITE);
        app.world_mut()
            .entity_mut(second)
            .insert(plain.expect("nobody is dressed yet"));
        app.update();
        let wears = |mesh| app.world().get::<MeshMaterial3d<FigureMaterial>>(mesh).cloned();
        assert!(wears(first).is_some());
        assert_eq!(wears(first), wears(second));
    }

    /// The hero on the page where the player chooses stands in the dark forest, and only the lamp shows his face.
    #[test]
    fn the_lamp_shines_on_everybody_and_goes_out() {
        let mut app = dressing_room();
        let before = mesh_below(&mut app, hero(), "flesh", Color::WHITE);
        app.update();
        let light = |app: &App, mesh| worn(app, mesh).map(|material| material.numbers.lamp_light.x);
        assert_eq!(light(&app, before), Some(0.0));
        let lamp = PointLight {
            intensity: 1.0e6,
            ..default()
        };
        let lamp = app
            .world_mut()
            .spawn((lamp, GlobalTransform::from_xyz(1.0, 2.0, 3.0)))
            .id();
        let after = mesh_below(&mut app, hero(), "flesh", Color::WHITE);
        app.update();
        for mesh in [before, after] {
            assert!(light(&app, mesh) > Some(0.0));
            assert_eq!(
                worn(&app, mesh).map(|material| material.numbers.lamp.truncate()),
                Some(vec3(1.0, 2.0, 3.0))
            );
        }
        app.world_mut().despawn(lamp);
        app.update();
        assert_eq!(light(&app, before), Some(0.0));
    }

    /// The shader tells hair from skin by its place in the picture. The tool that paints the picture says where that is.
    #[test]
    fn hair_is_where_the_tool_paints_it() {
        let tool = include_str!("../../../spikes/s7-character/tools/lib/heroes/flesh.mjs");
        let line = tool
            .lines()
            .find(|line| line.starts_with("export const HAIR = {"))
            .expect("the area of the hair");
        let words = line
            .split(|letter: char| !letter.is_ascii_digit())
            .filter_map(|word| word.parse().ok());
        let [left, top, size] = words.collect::<Vec<f32>>()[..] else {
            panic!("left, top and size: {line}");
        };
        // The picture is 1024 pixels wide and high.
        let [from, to] = HAIR;
        assert!((from * 1024.0).abs_diff_eq(vec2(left, top), 0.1), "{from}");
        assert!((to * 1024.0).abs_diff_eq(vec2(left, top) + size, 0.1), "{to}");
        let mut app = dressing_room();
        let [flesh, cloth] = ["flesh", "cloth"].map(|name| mesh_below(&mut app, hero(), name, Color::WHITE));
        app.update();
        assert_eq!(
            worn(&app, flesh).expect("dressed").numbers.hair,
            vec4(from.x, from.y, to.x, to.y)
        );
        assert!(
            worn(&app, cloth).expect("dressed").numbers.hair.x > 1.0,
            "cloth has no hair"
        );
    }
}
