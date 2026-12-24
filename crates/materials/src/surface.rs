//! The material of everything that grows, stands and lies in the forest.

use super::coat::{Coat, coats};
use super::light::{Light, embed};
use super::pictures::{CUT_OFF, Picture, Texture};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use ts_contracts::Surface;

/// One shader for all surfaces, so that the graphics card changes its programs rarely.
#[derive(Asset, AsBindGroup, Clone, Debug, TypePath)]
#[bind_group_data(Kind)]
pub struct ForestMaterial {
    #[uniform(0)]
    light: Light,
    #[texture(1)]
    #[sampler(2)]
    base: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pattern: Handle<Image>,
    /// Shares the sampler of `base`. Leaves have none.
    #[texture(5)]
    slopes: Option<Handle<Image>>,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Solid,
    /// Cards with holes, moved by the wind.
    Foliage,
    /// Has light of its own.
    Glowing,
    /// Standing water that mirrors the forest.
    Pool,
}

impl From<&ForestMaterial> for Kind {
    fn from(material: &ForestMaterial) -> Self {
        material.kind
    }
}

impl Material for ForestMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://ts_materials/surface.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://ts_materials/surface.wesl".into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://ts_materials/surface_shadow.wesl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://ts_materials/surface_shadow.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        if self.kind == Kind::Foliage {
            AlphaMode::Mask(CUT_OFF)
        } else {
            AlphaMode::Opaque
        }
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let name = match key.bind_group_data {
            Kind::Solid => return Ok(()),
            Kind::Foliage => {
                descriptor.primitive.cull_mode = None;
                "FOLIAGE"
            }
            Kind::Glowing => "GLOW",
            Kind::Pool => "POOL",
        };
        descriptor.vertex.shader_defs.push(name.into());
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push(name.into());
        }
        Ok(())
    }
}

/// What a surface is made of: its picture, its coat, and what its shader does.
fn cloth(surface: Surface) -> (Texture, Coat, Kind) {
    let coats = coats();
    match surface {
        Surface::Bark | Surface::Vine => (Texture::Bark, coats.bark, Kind::Solid),
        Surface::Ground => (Texture::Ground, coats.ground, Kind::Solid),
        Surface::GrabVine => (Texture::Vine, coats.grab_vine, Kind::Glowing),
        Surface::Leaves | Surface::Plants => (Texture::Plants, coats.leaves, Kind::Foliage),
        Surface::Planks => (Texture::Planks, coats.planks, Kind::Solid),
        Surface::Stone => (Texture::Stone, coats.stone, Kind::Solid),
        Surface::Mud | Surface::Water => (Texture::Mud, coats.mud, Kind::Pool),
        Surface::Metal => (Texture::Metal, coats.metal, Kind::Solid),
    }
}

/// The materials of all surfaces.
#[derive(Resource)]
pub struct Wardrobe {
    materials: Vec<(Surface, Handle<ForestMaterial>)>,
    /// The pictures, which are made later.
    pub pictures: Vec<Picture>,
}

impl Wardrobe {
    fn new(images: &Assets<Image>, files: &AssetServer, materials: &mut Assets<ForestMaterial>) -> Self {
        let pictures: Vec<_> = Texture::ALL.map(|texture| Picture::new(texture, images, files)).into();
        let mut wardrobe = Self {
            materials: Vec::new(),
            pictures,
        };
        // Surfaces that share a picture are one after the other and share the material.
        let mut last: Option<(Texture, Handle<ForestMaterial>)> = None;
        // Drawn in this order: trunks hide much of what comes later, and what is hidden costs nothing.
        for surface in [
            Surface::Bark,
            Surface::Vine,
            Surface::Ground,
            Surface::GrabVine,
            Surface::Leaves,
            Surface::Plants,
            Surface::Planks,
            Surface::Stone,
            Surface::Mud,
            Surface::Water,
            Surface::Metal,
        ] {
            let (texture, coat, kind) = cloth(surface);
            let material = match last {
                Some((other, material)) if other == texture => material,
                _ => materials.add(ForestMaterial {
                    light: Light::new(coat),
                    base: wardrobe.picture(texture).colors.clone(),
                    pattern: wardrobe.picture(Texture::Patterns).colors.clone(),
                    slopes: (kind != Kind::Foliage).then(|| wardrobe.picture(texture).slopes.clone()),
                    kind,
                }),
            };
            wardrobe.materials.push((surface, material.clone()));
            last = Some((texture, material));
        }
        wardrobe
    }

    pub fn picture(&self, texture: Texture) -> &Picture {
        // `Texture::ALL` lists them in the order of the enumeration.
        &self.pictures[texture as usize]
    }

    fn material(&self, surface: Surface) -> Handle<ForestMaterial> {
        let find = |surface| self.materials.iter().find(|(other, _)| *other == surface);
        let found = find(surface).or_else(|| {
            error!("the list in Wardrobe::new does not name {surface:?}: it gets the material of bark");
            self.materials.first()
        });
        found.map(|(_, material)| material.clone()).unwrap_or_default()
    }

    pub fn surfaces(&self) -> impl Iterator<Item = Surface> {
        self.materials.iter().map(|(surface, _)| *surface)
    }
}

pub fn plugin(app: &mut App) {
    embed(app, "surface.wesl", include_str!("surface.wesl"));
    embed(app, "surface_shadow.wesl", include_str!("surface_shadow.wesl"));
    app.add_plugins(MaterialPlugin::<ForestMaterial>::default())
        .add_systems(PreStartup, prepare)
        .add_systems(PostUpdate, dress);
}

pub fn prepare(
    mut commands: Commands,
    images: Res<Assets<Image>>,
    files: Res<AssetServer>,
    mut materials: ResMut<Assets<ForestMaterial>>,
) {
    commands.insert_resource(Wardrobe::new(&images, &files, &mut materials));
}

/// The materials with this picture learn how bright it is.
pub fn balance(materials: &mut Assets<ForestMaterial>, picture: &Handle<Image>, mean: f32) {
    for (_, material) in materials.iter_mut() {
        if material.base == *picture {
            material.light.balance(mean);
        }
    }
}

fn dress(
    mut commands: Commands,
    wardrobe: Res<Wardrobe>,
    bare: Query<(Entity, &Surface), Without<MeshMaterial3d<ForestMaterial>>>,
) {
    for (entity, surface) in &bare {
        commands
            .entity(entity)
            .insert(MeshMaterial3d(wardrobe.material(*surface)));
    }
}

#[cfg(test)]
mod tests {
    /// `surface.wesl`: what runs for every vertex, and what runs for every pixel.
    fn stages() -> (&'static str, &'static str) {
        let vertices_and_pixels = include_str!("surface.wesl").split_once("@vertex").unwrap().1;
        vertices_and_pixels.split_once("\n}\n").unwrap()
    }

    /// A stem thinner than a pixel grows to a pixel and stays solid. When the light of the haze was mixed in to make it look thin, it was a row
    /// of bright dashes in front of every dark trunk.
    #[test]
    fn a_thin_stem_is_as_solid_as_a_thick_one() {
        let (vertices, pixels) = stages();
        assert!(vertices.contains("light.own.z"));
        assert!(!pixels.contains("own.z"));
    }

    /// The forest covers the picture several times over. All of this can be had from the vertices, or cheaper.
    #[test]
    fn a_pixel_does_no_work_that_a_vertex_can_do() {
        let (_, pixels) = stages();
        for dear in [
            "textureDimensions",
            "pow(",
            "exp(",
            "view.",
            "sway(",
            "footprint(",
            "glade(",
        ] {
            assert!(!pixels.contains(dear), "{dear}");
        }
    }
}
