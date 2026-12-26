//! The pictures on the surfaces. Most come from photographs (`photos.rs`), the others are painted while the game loads (`paint.rs`).
//!
//! All of them repeat without a seam and bring their smaller versions along: the engine makes those with a compute shader, which
//! WebGL2 does not have.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::coat::{Coat, coats};
use super::{paint, photos};

/// Alpha below this is cut out.
pub const CUT_OFF: f32 = 0.5;

/// What there is a picture of, in the order in which they are made. The first ones are seen first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Texture {
    /// Not a surface: light through the leaves, patches, and moss, for all shaders.
    Patterns,
    Vine,
    /// Not a surface either: the small waves of floods and streams.
    Ripples,
    Ground,
    Bark,
    /// Sixteen pictures of twigs and plants, in the order of `ts_flora::Leaf`.
    Plants,
    Planks,
    Stone,
    Mud,
    Metal,
}

impl Texture {
    pub const ALL: [Self; 10] = [
        Self::Patterns,
        Self::Vine,
        Self::Ripples,
        Self::Ground,
        Self::Bark,
        Self::Plants,
        Self::Planks,
        Self::Stone,
        Self::Mud,
        Self::Metal,
    ];

    /// The coat of the surfaces that show it.
    pub fn coat(self) -> Coat {
        let coats = coats();
        match self {
            Self::Patterns | Self::Ripples => Coat::default(),
            Self::Vine => coats.grab_vine,
            Self::Ground => coats.ground,
            Self::Bark => coats.bark,
            Self::Plants => coats.leaves,
            Self::Planks => coats.planks,
            Self::Stone => coats.stone,
            Self::Mud => coats.mud,
            Self::Metal => coats.metal,
        }
    }

    /// The photograph, below `assets`. The others are painted.
    fn file(self) -> Option<&'static str> {
        match self {
            Self::Vine | Self::Ripples => None,
            Self::Patterns => Some("textures/moss.jpg"),
            Self::Ground => Some("textures/ground.jpg"),
            Self::Bark => Some("textures/bark.jpg"),
            Self::Plants => Some("textures/plants.jpg"),
            Self::Planks => Some("textures/planks.jpg"),
            Self::Stone => Some("textures/stone.jpg"),
            Self::Mud => Some("textures/mud.jpg"),
            Self::Metal => Some("textures/metal.jpg"),
        }
    }
}

/// A picture on its way. The materials know its handles from the start.
pub struct Picture {
    pub texture: Texture,
    /// Colour, and as alpha the height of the relief or the coverage of leaves.
    pub colors: Handle<Image>,
    /// How steep the relief is, see [`photos::STEEPEST`].
    pub slopes: Handle<Image>,
    photo: Option<Handle<Image>>,
}

/// A finished picture.
pub struct Made {
    pub colors: Image,
    pub slopes: Option<Image>,
    /// How bright it is on average, in linear light.
    pub mean: f32,
}

impl Picture {
    pub fn new(texture: Texture, images: &Assets<Image>, files: &AssetServer) -> Self {
        // Only the game reads the photograph itself, never the renderer.
        let settings = |settings: &mut ImageLoaderSettings| settings.asset_usage = RenderAssetUsages::MAIN_WORLD;
        let load = |file| files.load_builder().with_settings(settings).load(file);
        Self {
            texture,
            colors: images.reserve_handle(),
            slopes: images.reserve_handle(),
            photo: texture.file().map(load),
        }
    }

    /// `None` as long as the photograph is on its way. Without it the surface gets a plain colour, so that the game can be played.
    pub fn make(&mut self, images: &mut Assets<Image>, files: &AssetServer) -> Option<Made> {
        let Some(photo) = &self.photo else {
            if self.texture == Texture::Ripples {
                return Some(Made {
                    colors: paint::ripples(self.texture.coat().anisotropy),
                    slopes: None,
                    mean: 0.5,
                });
            }
            let colors = paint::vine();
            return Some(Made {
                slopes: photos::slopes(&colors, self.texture.coat().anisotropy),
                colors,
                mean: 0.35,
            });
        };
        if images.get(photo).is_none() && !files.load_state(photo).is_failed() {
            return None;
        }
        let photo = images.remove(photo);
        self.photo = None;
        let made = photo.and_then(|photo| match self.texture {
            Texture::Patterns => paint::patterns(&photo).map(|colors| Made {
                colors,
                slopes: None,
                mean: 0.5,
            }),
            Texture::Plants => photos::plants(&photo, self.texture.coat().anisotropy),
            _ => photos::surface(&photo, self.texture.coat().anisotropy),
        });
        if made.is_none() {
            error!("the photograph of {:?} is missing or damaged", self.texture);
        }
        Some(made.unwrap_or_else(plain))
    }
}

fn plain() -> Made {
    Made {
        colors: image(1, 1, TextureFormat::Rgba8UnormSrgb, vec![110, 115, 90, 255], 1),
        slopes: Some(image(1, 1, TextureFormat::Rg8Unorm, vec![128, 128], 1)),
        mean: 0.17,
    }
}

/// A square picture with all its smaller versions in `data`. `anisotropy`: how many samples are taken of it at a flat angle.
pub fn image(side: usize, levels: usize, format: TextureFormat, data: Vec<u8>, anisotropy: u16) -> Image {
    let size = Extent3d {
        width: side as u32,
        height: side as u32,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = levels as u32;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: anisotropy,
        ..ImageSamplerDescriptor::linear()
    });
    image
}
