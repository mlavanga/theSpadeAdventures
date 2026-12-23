//! The two looks under test. Both get the same meshes, vertex colours and textures, so only the shading differs.

use crate::{
    config::{Config, Look},
    forest::SUN_DIRECTION,
    scene::Layer,
    textures::{self, CUT_OFF},
};
use bevy::{
    asset::embedded_asset,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{DistanceFog, FogFalloff, MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

/// Fog far away, before tone mapping.
pub const FOG: LinearRgba = LinearRgba::rgb(0.50, 0.62, 0.60);
/// Distance fog per metre: 85 % at the view distance.
pub const FOG_DENSITY: f32 = 0.016;

/// See `lean.wesl` for the meaning of the alpha channels.
#[derive(Clone, Copy, Debug, ShaderType)]
struct LeanLight {
    sun_direction: Vec4,
    sun: Vec4,
    sky: Vec4,
    bounce: Vec4,
    fog: Vec4,
}

const LEAN_LIGHT: LeanLight = LeanLight {
    sun_direction: Vec4::new(SUN_DIRECTION.x, SUN_DIRECTION.y, SUN_DIRECTION.z, 0.06),
    sun: Vec4::new(3.6, 3.1, 2.3, CUT_OFF),
    sky: Vec4::new(0.95, 1.18, 1.15, FOG_DENSITY * 0.8),
    bounce: Vec4::new(0.34, 0.32, 0.20, FOG_DENSITY * 0.8),
    fog: Vec4::new(FOG.red, FOG.green, FOG.blue, 9.0),
};

#[derive(Asset, AsBindGroup, Clone, Debug, TypePath)]
#[bind_group_data(LeanKey)]
pub struct LeanMaterial {
    #[uniform(0)]
    light: LeanLight,
    #[texture(1)]
    #[sampler(2)]
    base: Handle<Image>,
    key: LeanKey,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct LeanKey {
    is_foliage: bool,
    has_shadow: bool,
}

impl From<&LeanMaterial> for LeanKey {
    fn from(material: &LeanMaterial) -> Self {
        material.key
    }
}

impl Material for LeanMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://spike_s2_forest/lean.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://spike_s2_forest/lean.wesl".into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        "embedded://spike_s2_forest/lean_shadow.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        if self.key.is_foliage {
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
        let LeanKey { is_foliage, has_shadow } = key.bind_group_data;
        let mut define = |name: &'static str| {
            descriptor.vertex.shader_defs.push(name.into());
            if let Some(fragment) = &mut descriptor.fragment {
                fragment.shader_defs.push(name.into());
            }
        };
        if is_foliage {
            define("FOLIAGE");
        }
        if has_shadow {
            define("SHADOW");
        }
        if is_foliage {
            descriptor.primitive.cull_mode = None;
        }
        Ok(())
    }
}

pub struct LooksPlugin;

impl Plugin for LooksPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "lean.wesl");
        embedded_asset!(app, "lean_shadow.wesl");
        app.add_plugins(MaterialPlugin::<LeanMaterial>::default());
    }
}

/// The materials of one look, one per layer.
pub enum Wardrobe {
    Stock([Handle<StandardMaterial>; 5]),
    Lean([Handle<LeanMaterial>; 5]),
}

impl Wardrobe {
    pub fn new(
        config: &Config,
        images: &mut Assets<Image>,
        stock: &mut Assets<StandardMaterial>,
        lean: &mut Assets<LeanMaterial>,
    ) -> Self {
        let mut add = |texture: textures::Texture| images.add(texture.into_image());
        let bark = add(textures::bark());
        let bases = [
            add(textures::litter()),
            bark.clone(),
            bark,
            add(textures::leaves()),
            add(textures::fern()),
        ];
        let layers = || Layer::ALL.into_iter().zip(&bases);
        match config.look {
            Look::Stock => Self::Stock(collect(layers().map(|(layer, base)| {
                stock.add(StandardMaterial {
                    base_color_texture: Some(base.clone()),
                    perceptual_roughness: 0.9,
                    reflectance: 0.3,
                    alpha_mode: if layer.is_foliage() {
                        AlphaMode::Mask(CUT_OFF)
                    } else {
                        AlphaMode::Opaque
                    },
                    cull_mode: (!layer.is_foliage()).then_some(bevy::render::render_resource::Face::Back),
                    ..default()
                })
            }))),
            Look::Lean => Self::Lean(collect(layers().map(|(layer, base)| {
                lean.add(LeanMaterial {
                    light: LEAN_LIGHT,
                    base: base.clone(),
                    key: LeanKey {
                        is_foliage: layer.is_foliage(),
                        has_shadow: config.shadow,
                    },
                })
            }))),
        }
    }

    pub fn dress(&self, entity: &mut EntityCommands, layer: Layer) {
        match self {
            Self::Stock(materials) => entity.insert(MeshMaterial3d(materials[layer as usize].clone())),
            Self::Lean(materials) => entity.insert(MeshMaterial3d(materials[layer as usize].clone())),
        };
    }
}

fn collect<A: Asset>(handles: impl Iterator<Item = Handle<A>>) -> [Handle<A>; 5] {
    let mut handles = handles;
    std::array::from_fn(|_| handles.next().unwrap_or_default())
}

/// The sky light of the stock look, in candela per square metre. The lean look has its own in `LEAN_LIGHT`.
pub fn ambient_light() -> GlobalAmbientLight {
    GlobalAmbientLight {
        color: Color::linear_rgb(0.80, 1.0, 0.97),
        brightness: 900.0,
        ..default()
    }
}

pub fn stock_fog() -> DistanceFog {
    DistanceFog {
        color: Color::from(FOG),
        falloff: FogFalloff::Exponential { density: FOG_DENSITY },
        ..default()
    }
}

/// The colour behind everything, matched to the fog of the look.
pub fn background(is_hdr: bool) -> Color {
    let tone = |value: f32| if is_hdr { value } else { value / (1.0 + value) };
    Color::linear_rgb(tone(FOG.red), tone(FOG.green), tone(FOG.blue))
}
