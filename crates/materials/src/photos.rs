//! Pictures from photographs. `tools/surfaces` makes the files in `assets/textures`: colours in the upper half, and below them, in grey,
//! the height of the relief or the outline of the leaves.
//!
//! The smaller versions are made here, because the engine makes them with a compute shader, which WebGL2 does not have.

use bevy::prelude::Image;
use bevy::render::render_resource::TextureFormat;

use super::pictures::{Made, image};

/// Pictures of plants in a row, and rows.
const PLANTS: usize = 4;
/// Smaller versions of the plants. In smaller ones neighbours would run into each other.
const PLANT_LEVELS: usize = 6;
/// The steepest slope that is kept: so many times the whole height per width of the picture.
pub const STEEPEST: f32 = 128.0;

/// One size of a picture, four bytes per texel: colour, and height or coverage.
struct Level {
    side: usize,
    texels: Vec<u8>,
}

/// Between the colours of a file and linear light, in which colours are mixed.
struct Tones {
    linear: [u32; 256],
    encoded: Vec<u8>,
}

impl Tones {
    fn new() -> Self {
        let linear = |tone: usize| {
            let tone = tone as f32 / 255.0;
            let light = if tone <= 0.04045 {
                tone / 12.92
            } else {
                ((tone + 0.055) / 1.055).powf(2.4)
            };
            (light * 65535.0 + 0.5) as u32
        };
        let encoded = |light: usize| {
            let light = light as f32 / 4095.0;
            let tone = if light <= 0.003_130_8 {
                light * 12.92
            } else {
                1.055 * light.powf(1.0 / 2.4) - 0.055
            };
            (tone * 255.0 + 0.5) as u8
        };
        Self {
            linear: std::array::from_fn(linear),
            encoded: (0..4096).map(encoded).collect(),
        }
    }
}

impl Level {
    /// The two halves of a file, one over the other.
    fn new(photo: &Image) -> Option<Self> {
        let side = photo.width() as usize;
        let is_whole =
            photo.height() as usize == 2 * side && photo.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb;
        let bytes = photo
            .data
            .as_ref()
            .filter(|bytes| is_whole && bytes.len() == 8 * side * side)?;
        let (above, below) = bytes.split_at(4 * side * side);
        let mut texels = above.to_vec();
        for (texel, grey) in texels.as_chunks_mut::<4>().0.iter_mut().zip(below.as_chunks::<4>().0) {
            texel[3] = grey[0];
        }
        Some(Self { side, texels })
    }

    /// Half the size. With `holes` colours count by their coverage.
    fn half(&self, tones: &Tones, holes: bool) -> Self {
        let side = self.side / 2;
        let mut texels = vec![0; 4 * side * side];
        let rows = self.texels.chunks_exact(8 * self.side);
        for (row, rows) in texels.chunks_exact_mut(4 * side).zip(rows) {
            let (upper, lower) = rows.split_at(4 * self.side);
            let blocks = upper.as_chunks::<8>().0.iter().zip(lower.as_chunks::<8>().0);
            for (texel, (upper, lower)) in row.as_chunks_mut::<4>().0.iter_mut().zip(blocks) {
                let block = [&upper[..4], &upper[4..], &lower[..4], &lower[4..]];
                let mut light = [0; 3];
                let (mut whole, mut alpha) = (0, 0);
                for texel in block {
                    let weight = if holes { u32::from(texel[3]) + 1 } else { 1 };
                    for (light, tone) in light.iter_mut().zip(texel) {
                        *light += weight * tones.linear[usize::from(*tone)];
                    }
                    whole += weight;
                    alpha += u32::from(texel[3]);
                }
                for (tone, light) in texel.iter_mut().zip(light) {
                    *tone = tones.encoded[(light / whole / 16) as usize];
                }
                texel[3] = ((alpha + 2) / 4) as u8;
            }
        }
        Self { side, texels }
    }

    fn sizes(self, count: usize, tones: &Tones, holes: bool) -> Vec<Self> {
        let mut levels = vec![self];
        while let Some(last) = levels.last().filter(|last| last.side > 1 && levels.len() < count) {
            let next = last.half(tones, holes);
            levels.push(next);
        }
        levels
    }

    /// How steep the relief is to the right and down, two bytes per texel: 128 is flat, 1 and 255 are [`STEEPEST`].
    fn slopes(&self, slopes: &mut Vec<u8>) {
        let side = self.side;
        let texels = self.texels.as_chunks::<4>().0;
        let heights: Vec<f32> = texels.iter().map(|texel| f32::from(texel[3])).collect();
        let scale = 127.0 * side as f32 / (2.0 * 255.0 * STEEPEST);
        let byte = |rise: f32| (128.5 + (rise * scale).clamp(-127.0, 127.0)) as u8;
        // The picture repeats, so beyond its edge lies the other side.
        let row = |y: usize| &heights[y % side * side..][..side];
        for y in 0..side {
            let (above, here, below) = (row(y + side - 1), row(y), row(y + 1));
            let mut before = here[side - 1];
            for x in 0..side {
                let after = if x + 1 < side { here[x + 1] } else { here[0] };
                slopes.extend_from_slice(&[byte(after - before), byte(below[x] - above[x])]);
                before = here[x];
            }
        }
    }

    /// Visits the places of the alpha of every picture of a plant.
    fn plants(&self) -> impl Iterator<Item = impl Iterator<Item = usize> + Clone> {
        let (side, each) = (self.side, self.side / PLANTS);
        (0..PLANTS * PLANTS).map(move |number| {
            let (left, top) = (number % PLANTS * each, number / PLANTS * each);
            (0..each * each).map(move |index| 4 * ((top + index / each) * side + left + index % each) + 3)
        })
    }

    /// Share of every plant that is not cut out.
    fn coverage(&self) -> Vec<f32> {
        let share = |places: &mut dyn Iterator<Item = usize>| places.filter(|at| self.texels[*at] >= CUT_OFF).count();
        let each = (self.side / PLANTS).pow(2) as f32;
        self.plants()
            .map(|mut places| share(&mut places) as f32 / each)
            .collect()
    }

    /// Makes the plants in a small picture as dense as in the large one, or they would vanish in the distance.
    fn cover(&mut self, wanted: &[f32]) {
        let all: Vec<Vec<usize>> = self.plants().map(Iterator::collect).collect();
        for (places, wanted) in all.iter().zip(wanted) {
            let mut counts = [0; 256];
            places.iter().for_each(|at| counts[usize::from(self.texels[*at])] += 1);
            let wanted = (wanted * places.len() as f32 + 0.5) as usize;
            // From which alpha on it has to be there
            let mut covered = 0;
            let threshold = (1..256).rev().find(|alpha| {
                covered += counts[*alpha];
                covered >= wanted
            });
            let boost = f32::from(CUT_OFF) / threshold.unwrap_or(1) as f32;
            for at in places {
                self.texels[*at] = (f32::from(self.texels[*at]) * boost).min(255.0) as u8;
            }
        }
    }
}

/// Alpha below this is cut out.
const CUT_OFF: u8 = 128;

fn join(levels: &[Level]) -> Vec<u8> {
    let sizes: Vec<&[u8]> = levels.iter().map(|level| level.texels.as_slice()).collect();
    sizes.concat()
}

fn bumps(levels: &[Level], anisotropy: u16) -> Image {
    let mut slopes = Vec::with_capacity(3 * levels[0].side * levels[0].side);
    levels.iter().for_each(|level| level.slopes(&mut slopes));
    image(
        levels[0].side,
        levels.len(),
        TextureFormat::Rg8Unorm,
        slopes,
        anisotropy,
    )
}

/// How bright the smallest level is.
fn mean(levels: &[Level], tones: &Tones) -> f32 {
    let last = levels.last().map_or(&[][..], |level| &level.texels);
    let light = |part: usize| -> f32 {
        let parts = last
            .iter()
            .skip(part)
            .step_by(4)
            .map(|tone| tones.linear[usize::from(*tone)] as f32);
        parts.sum::<f32>() / (65535.0 * (last.len() / 4) as f32)
    };
    0.2126 * light(0) + 0.7152 * light(1) + 0.0722 * light(2)
}

/// Colours with the height as alpha, and the slopes of the relief. `None` if the file is not what `tools/surfaces` makes.
pub fn surface(photo: &Image, anisotropy: u16) -> Option<Made> {
    let tones = Tones::new();
    let levels = Level::new(photo)?.sizes(usize::MAX, &tones, false);
    Some(Made {
        colors: image(
            levels[0].side,
            levels.len(),
            TextureFormat::Rgba8UnormSrgb,
            join(&levels),
            anisotropy,
        ),
        slopes: Some(bumps(&levels, anisotropy)),
        mean: mean(&levels, &tones),
    })
}

/// All pictures of plants with their coverage as alpha.
pub fn plants(photo: &Image, anisotropy: u16) -> Option<Made> {
    let tones = Tones::new();
    let mut levels = Level::new(photo)?.sizes(PLANT_LEVELS, &tones, true);
    let wanted = levels[0].coverage();
    levels.iter_mut().skip(1).for_each(|level| level.cover(&wanted));
    Some(Made {
        colors: image(
            levels[0].side,
            levels.len(),
            TextureFormat::Rgba8UnormSrgb,
            join(&levels),
            anisotropy,
        ),
        slopes: None,
        mean: mean(&levels, &tones),
    })
}

/// The two halves of a grey file, for every texel from 0 to 1, and how many texels a side has.
pub fn greys(photo: &Image) -> Option<(usize, Vec<[f32; 2]>)> {
    let Level { side, texels } = Level::new(photo)?;
    let share = |byte: u8| f32::from(byte) / 255.0;
    let texels = texels.as_chunks::<4>().0.iter();
    Some((
        side,
        texels
            .map(|[_, above, _, below]| [share(*above), share(*below)])
            .collect(),
    ))
}

/// The slopes of a picture that has the height as alpha.
pub fn slopes(picture: &Image, anisotropy: u16) -> Option<Image> {
    let side = picture.width() as usize;
    let texels = picture.data.as_ref()?.get(..4 * side * side)?.to_vec();
    let levels = Level { side, texels }.sizes(usize::MAX, &Tones::new(), false);
    Some(bumps(&levels, anisotropy))
}

#[cfg(test)]
pub mod tests {
    use bevy::asset::RenderAssetUsages;
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};

    use super::*;

    pub fn photo(name: &str) -> Image {
        let file = format!("{}/../../assets/textures/{name}.jpg", env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(file).unwrap();
        let (kind, formats) = (ImageType::Extension("jpg"), CompressedImageFormats::NONE);
        let usage = RenderAssetUsages::MAIN_WORLD;
        Image::from_buffer(&bytes, kind, formats, true, ImageSampler::Default, usage).unwrap()
    }

    fn assert_is_whole(image: &Image, levels: u32, bytes: u32) {
        assert_eq!(image.texture_descriptor.mip_level_count, levels);
        let texels = (0..levels).map(|level| (image.width() >> level).pow(2));
        assert_eq!(
            image.data.as_ref().map(Vec::len),
            Some((bytes * texels.sum::<u32>()) as usize)
        );
    }

    #[test]
    fn every_photograph_becomes_a_surface() {
        for name in ["ground", "bark", "planks", "stone", "mud", "metal"] {
            let made = surface(&photo(name), 8).unwrap();
            let slopes = made.slopes.unwrap();
            assert_is_whole(&made.colors, 11, 4);
            assert_is_whole(&slopes, 11, 2);
            for image in [&made.colors, &slopes] {
                let ImageSampler::Descriptor(sampler) = &image.sampler else {
                    panic!("{name} has no sampler of its own");
                };
                assert_eq!(sampler.anisotropy_clamp, 8, "{name}");
            }
            assert!((0.08..0.5).contains(&made.mean), "{name}: {}", made.mean);
        }
    }

    #[test]
    fn plants_stay_as_dense_in_the_distance() {
        let tones = Tones::new();
        let mut levels = Level::new(&photo("plants")).unwrap().sizes(PLANT_LEVELS, &tones, true);
        let wanted = levels[0].coverage();
        assert!(wanted.iter().all(|share| (0.1..0.75).contains(share)), "{wanted:?}");
        for level in &mut levels[1..] {
            level.cover(&wanted);
            for (number, (is, wanted)) in level.coverage().iter().zip(&wanted).enumerate() {
                assert!(
                    (is - wanted).abs() < 0.06,
                    "plant {number} at {}: {is}, not {wanted}",
                    level.side
                );
            }
        }
    }

    #[test]
    fn slopes_say_where_the_relief_rises() {
        // A ramp that climbs to the right and falls back at once, by half the height over a quarter of the picture.
        let height = |x: usize| {
            if x < 16 {
                0
            } else if x < 32 {
                8 * (x - 16)
            } else {
                128
            }
        };
        let texels = (0..64 * 64).flat_map(|index| [9, 9, 9, height(index % 64) as u8]);
        let level = Level {
            side: 64,
            texels: texels.collect(),
        };
        let mut slopes = Vec::new();
        level.slopes(&mut slopes);
        let at = |x: usize, y: usize| [slopes[2 * (64 * y + x)], slopes[2 * (64 * y + x) + 1]];
        assert_eq!(at(5, 20), [128, 128]);
        // 8 / 255 of the height per texel, 64 texels wide
        let steep = 8.0 / 255.0 * 64.0 / STEEPEST * 127.0;
        assert_eq!(at(24, 20), [(128.5 + steep) as u8, 128]);
        assert_eq!(at(63, 0)[0], 112, "the picture repeats, so it falls at its edge");
    }
}
