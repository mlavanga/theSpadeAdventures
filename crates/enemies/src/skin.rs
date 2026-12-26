//! Materials and textures of the enemies, all painted in code.
//!
//! Every family has one grain: a repeating picture with the fine colour, a normal map with the fine relief, and in its alpha
//! channel the pattern in which the defeated dissolve. Roughness, metal and glow come from the points of the mesh (`shape::Look`)
//! through one small shared texture.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::UvChannel;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::noise;
use crate::shape::Look;

const SIZE: usize = 512;
/// Steps of the texture that turns the second texture coordinate into roughness, metal and glow.
const STEPS: usize = 64;

/// Second texture coordinate: roughness in the left half, glow in the right half, metal from top to bottom.
pub fn finish(look: &Look) -> Vec2 {
    let across = if look.glow > 0.0 {
        0.5 + 0.5 * look.glow.min(1.0)
    } else {
        0.5 * look.rough.clamp(0.05, 0.95)
    };
    vec2(across, look.metal)
}

/// The look with this colour and this second texture coordinate: the way back from [`finish`].
pub fn look(tint: Vec3, finish: Vec2) -> Look {
    let is_glowing = finish.x > 0.5;
    Look {
        tint,
        rough: if is_glowing { 1.0 } else { 2.0 * finish.x },
        metal: finish.y,
        glow: if is_glowing { 2.0 * finish.x - 1.0 } else { 0.0 },
    }
}

/// Colour, as in a painting program from 0 to 1, and height, over places from 0 to 1.
pub type Paint = Box<dyn Fn(Vec2) -> (Vec3, f32) + Send + Sync>;

/// The fine surface of a family. The colour multiplies the tint of the points, so it is bright and nearly grey.
pub struct Grain {
    pub paint: Paint,
    /// Steepness of the relief.
    pub relief: f32,
}

/// The textures that all of them share.
#[derive(Clone)]
pub struct Finish {
    surface: Handle<Image>,
    glow: Handle<Image>,
}

impl Finish {
    pub fn new(images: &mut Assets<Image>) -> Self {
        let share = |i: usize| (i as f32 + 0.5) / STEPS as f32;
        let texels = |paint: &dyn Fn(f32, f32) -> [f32; 3]| -> Vec<[f32; 4]> {
            (0..STEPS * STEPS)
                .map(|i| {
                    let [r, g, b] = paint(share(i % STEPS), share(i / STEPS));
                    [r, g, b, 1.0]
                })
                .collect()
        };
        let surface = texels(&|x, y| [0.0, if x < 0.5 { 2.0 * x } else { 0.15 }, y]);
        let glow = texels(&|x, _| [(2.0 * x - 1.0).max(0.0); 3]);
        Self {
            surface: images.add(table(surface)),
            glow: images.add(table(glow)),
        }
    }

    /// The material of a family whose surface has been painted.
    pub fn material(&self, images: &mut Assets<Image>, painting: &Painting) -> StandardMaterial {
        let (colors, relief) = painting.textures();
        let mut add = |texels, format| images.add(image(SIZE, texels, format, ImageAddressMode::Repeat));
        StandardMaterial {
            base_color_texture: Some(add(colors, TextureFormat::Rgba8UnormSrgb)),
            normal_map_texture: Some(add(relief, TextureFormat::Rgba8Unorm)),
            perceptual_roughness: 1.0,
            metallic: 1.0,
            metallic_roughness_channel: UvChannel::Uv1,
            metallic_roughness_texture: Some(self.surface.clone()),
            emissive_channel: UvChannel::Uv1,
            emissive_texture: Some(self.glow.clone()),
            // Hair, leaves and blades have no thickness.
            cull_mode: None,
            ..default()
        }
    }
}

/// The surface of a family while it is being painted. That takes a while, so it is done in strips, one per frame.
pub struct Painting {
    grain: Grain,
    /// Colour and height of the texels that are ready, row by row.
    texels: Vec<(Vec3, f32)>,
}

impl Painting {
    const STRIP: usize = SIZE / 8;

    pub fn new(grain: Grain) -> Self {
        Self {
            grain,
            texels: Vec::with_capacity(SIZE * SIZE),
        }
    }

    /// Paints the next strip. Returns how much is done.
    pub fn go_on(&mut self) -> f32 {
        let first = self.texels.len();
        let last = (first + Self::STRIP * SIZE).min(SIZE * SIZE);
        self.texels.extend((first..last).map(|i| (self.grain.paint)(place(i))));
        last as f32 / (SIZE * SIZE) as f32
    }

    /// Colours with the pattern of the dissolving, and the normal map.
    fn textures(&self) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
        let dissolving = noise::Tile::new(9, 3, 41);
        let height = |x: usize, y: usize| self.texels[(y % SIZE) * SIZE + x % SIZE].1;
        let colors = self.texels.iter().enumerate().map(|(i, (color, _))| {
            let dissolve = 0.5 + 0.75 * dissolving.at(place(i));
            [color.x, color.y, color.z, dissolve.clamp(0.02, 0.98)]
        });
        let relief = (0..SIZE * SIZE).map(|i| {
            let (x, y) = (i % SIZE, i / SIZE);
            let right = height(x + 1, y) - height(x + SIZE - 1, y);
            let down = height(x, y + 1) - height(x, y + SIZE - 1);
            let normal = vec3(-right * self.grain.relief, down * self.grain.relief, 1.0).normalize();
            let normal = 0.5 * normal + Vec3::splat(0.5);
            [normal.x, normal.y, normal.z, 1.0]
        });
        (colors.collect(), relief.collect())
    }
}

/// Middle of a texel, from 0 to 1.
fn place(index: usize) -> Vec2 {
    vec2((index % SIZE) as f32 + 0.5, (index / SIZE) as f32 + 0.5) / SIZE as f32
}

/// Nobody looks at this image: it only says how rough or bright something is. In smaller versions both would be mixed, and thin metal in the
/// distance would shine like the eyes.
fn table(texels: Vec<[f32; 4]>) -> Image {
    let mut table = image(STEPS, texels, TextureFormat::Rgba8Unorm, ImageAddressMode::ClampToEdge);
    table.texture_descriptor.mip_level_count = 1;
    if let Some(bytes) = &mut table.data {
        bytes.truncate(4 * STEPS * STEPS);
    }
    table
}

/// An image with all its smaller versions. The browser cannot make them, and without them surfaces glitter in the distance.
fn image(size: usize, texels: Vec<[f32; 4]>, format: TextureFormat, address: ImageAddressMode) -> Image {
    let extent = Extent3d {
        width: size as u32,
        height: size as u32,
        depth_or_array_layers: 1,
    };
    let mut bytes = Vec::with_capacity(size * size * 16 / 3 + 4);
    let (mut size, mut level, mut levels) = (size, texels, 1);
    loop {
        bytes.extend(
            level
                .iter()
                .flatten()
                .map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8),
        );
        if size == 1 {
            break;
        }
        let half = size / 2;
        level = (0..half * half)
            .map(|i| {
                let (x, y) = (i % half * 2, i / half * 2);
                let block = [
                    y * size + x,
                    y * size + x + 1,
                    (y + 1) * size + x,
                    (y + 1) * size + x + 1,
                ];
                std::array::from_fn(|c| block.iter().map(|i| level[*i][c]).sum::<f32>() / 4.0)
            })
            .collect();
        size = half;
        levels += 1;
    }
    let mut image = Image::new_uninit(extent, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(bytes);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address,
        address_mode_v: address,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_holds_all_its_levels() {
        let picture = image(
            8,
            vec![[0.5; 4]; 64],
            TextureFormat::Rgba8Unorm,
            ImageAddressMode::Repeat,
        );
        assert_eq!(picture.texture_descriptor.mip_level_count, 4);
        assert_eq!(picture.data.map(|data| data.len()), Some((64 + 16 + 4 + 1) * 4));
    }

    #[test]
    fn rough_things_do_not_glow() {
        let dull = finish(&Look::new([255; 3], 1.0, 0.0));
        let bright = finish(&Look::glowing([255; 3], 1.0));
        assert!(dull.x < 0.5 - 1.0 / STEPS as f32 && bright.x == 1.0);
        // Far away neither: there is no smaller version in which the two halves touch.
        let mut images = Assets::default();
        let Finish { surface, glow } = Finish::new(&mut images);
        for table in [surface, glow].map(|table| images.get(&table).unwrap()) {
            assert_eq!(table.texture_descriptor.mip_level_count, 1);
            assert_eq!(table.data.as_ref().map(Vec::len), Some(STEPS * STEPS * 4));
        }
    }

    #[test]
    fn a_finish_is_read_back_as_it_was_written() {
        for look in [
            Look::new([200, 100, 50], 0.62, 0.8),
            Look::new([9, 9, 9], 0.0, 0.0),
            Look::glowing([255, 120, 0], 0.03),
            Look::glowing([255, 120, 0], 1.0),
        ] {
            assert!(finish(&super::look(look.tint, finish(&look))).abs_diff_eq(finish(&look), 1e-6));
        }
    }
}
