//! Procedural textures with complete mip chains.
//!
//! The engine makes mips with a compute shader, which WebGL2 does not have, and a foliage texture without mips would be
//! both ugly and far too slow on this GPU. Cut-out textures keep their coverage in every mip, otherwise distant leaves
//! would vanish and the far half of the picture would be too cheap.

use crate::rng::Rng;
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    math::{Vec2, Vec3},
    prelude::Image,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// Alpha below this is cut out, in both looks.
pub const CUT_OFF: f32 = 0.5;
const SIZE: usize = 512;

/// Linear colour and coverage of one texel.
type Texel = [f32; 4];

struct Level {
    size: usize,
    texels: Vec<Texel>,
}

pub struct Texture {
    levels: Vec<Level>,
}

impl Texture {
    /// `paint` gets coordinates from 0 to 1 and returns a linear colour with coverage.
    fn paint(size: usize, paint: impl Fn(Vec2) -> Texel) -> Self {
        let position = |index: usize| (index as f32 + 0.5) / size as f32;
        let texels = (0..size * size)
            .map(|i| paint(Vec2::new(position(i % size), position(i / size))))
            .collect();
        let mut levels = vec![Level { size, texels }];
        while let Some(next) = levels.last().filter(|level| level.size > 1).map(Level::half) {
            levels.push(next);
        }
        let wanted = levels[0].coverage(1.0);
        if wanted < 1.0 {
            levels.iter_mut().skip(1).for_each(|level| level.keep_coverage(wanted));
        }
        Self { levels }
    }

    pub fn into_image(self) -> Image {
        let size = self.levels[0].size as u32;
        let size = Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        };
        let usage = RenderAssetUsages::RENDER_WORLD;
        let mut image = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, usage);
        image.texture_descriptor.mip_level_count = self.levels.len() as u32;
        image.data = Some(
            self.levels
                .iter()
                .flat_map(|level| &level.texels)
                .flat_map(encode)
                .collect(),
        );
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        image
    }
}

impl Level {
    /// Averages blocks of four texels, weighting colour by coverage so that the empty background does not bleed in.
    fn half(&self) -> Self {
        let size = self.size / 2;
        let texel = |i: usize| {
            let (x, y) = (i % size * 2, i / size * 2);
            let block = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(x, y)| self.texels[y * self.size + x]);
            let alpha: f32 = block.iter().map(|texel| texel[3]).sum();
            let color = [0, 1, 2].map(|c| {
                let weighted: f32 = block.iter().map(|texel| texel[c] * texel[3]).sum();
                let plain: f32 = block.iter().map(|texel| texel[c]).sum();
                if alpha > 0.0 { weighted / alpha } else { plain / 4.0 }
            });
            [color[0], color[1], color[2], alpha / 4.0]
        };
        Self {
            size,
            texels: (0..size * size).map(texel).collect(),
        }
    }

    /// Share of texels that survive the cut-off when alpha is multiplied by `boost`.
    fn coverage(&self, boost: f32) -> f32 {
        let kept = self.texels.iter().filter(|texel| texel[3] * boost >= CUT_OFF).count();
        kept as f32 / self.texels.len() as f32
    }

    fn keep_coverage(&mut self, wanted: f32) {
        let (mut low, mut high) = (0.0, 8.0);
        for _ in 0..16 {
            let middle = (low + high) / 2.0;
            if self.coverage(middle) < wanted {
                low = middle
            } else {
                high = middle
            }
        }
        self.texels
            .iter_mut()
            .for_each(|texel| texel[3] = (texel[3] * high).min(1.0));
    }
}

fn encode(texel: &Texel) -> [u8; 4] {
    let srgb = |linear: f32| {
        let encoded = if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        };
        (encoded.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    [
        srgb(texel[0]),
        srgb(texel[1]),
        srgb(texel[2]),
        (texel[3].clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

/// Value noise that repeats every `cells` cells, from 0 to 1.
fn noise(part: &str, at: Vec2, cells: Vec2) -> f32 {
    let at = at * cells;
    let (cell, share) = (at.floor(), at.fract());
    let share = share * share * (3.0 - 2.0 * share);
    let corner = |x: f32, y: f32| {
        let wrapped = (cell + Vec2::new(x, y)).rem_euclid(cells);
        Rng::stream(0, part, wrapped.x as i32, wrapped.y as i32).unit()
    };
    let top = corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * share.x;
    let bottom = corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * share.x;
    top + (bottom - top) * share.y
}

fn opaque(color: Vec3) -> Texel {
    [color.x, color.y, color.z, 1.0]
}

/// Tropical bark: vertical ridges with cracks and pale lichen.
pub fn bark() -> Texture {
    Texture::paint(SIZE, |at| {
        let warp = 0.05 * noise("bark warp", at, Vec2::new(4.0, 4.0));
        let ridges = noise("bark ridges", at + Vec2::new(warp, 0.0), Vec2::new(26.0, 5.0));
        let grain = noise("bark grain", at, Vec2::new(90.0, 30.0));
        let lichen = noise("bark lichen", at, Vec2::splat(9.0));
        let crack = (ridges * 2.6 - 0.5).clamp(0.12, 1.0);
        let color =
            Vec3::new(0.40, 0.31, 0.23).lerp(Vec3::new(0.52, 0.52, 0.42), ((lichen - 0.55) * 4.0).clamp(0.0, 1.0));
        opaque(color * crack * (0.65 + 0.5 * grain))
    })
}

/// Forest floor: humus with leaf litter.
pub fn litter() -> Texture {
    Texture::paint(SIZE, |at| {
        let patches = noise("litter patches", at, Vec2::splat(6.0));
        let leaves = noise("litter leaves", at, Vec2::splat(52.0));
        let grain = noise("litter grain", at, Vec2::splat(150.0));
        let humus = Vec3::new(0.20, 0.14, 0.09);
        let leaf = Vec3::new(0.50, 0.33, 0.16).lerp(Vec3::new(0.42, 0.42, 0.18), patches);
        opaque(humus.lerp(leaf, ((leaves - 0.35) * 2.2).clamp(0.0, 1.0)) * (0.55 + 0.75 * grain))
    })
}

/// A twig with two dozen pointed leaves.
pub fn leaves() -> Texture {
    struct Leaf {
        center: Vec2,
        along: Vec2,
        half: Vec2,
        shade: f32,
    }
    let mut rng = Rng::stream(0, "leaves", 0, 0);
    let leaves: Vec<Leaf> = (0..22)
        .map(|i| {
            let turn = i as f32 * 2.4 + rng.range(-0.3, 0.3);
            let out = 0.35 * (i as f32 / 22.0).sqrt();
            let direction = Vec2::from_angle(turn);
            Leaf {
                center: Vec2::splat(0.5) + direction * out,
                along: Vec2::from_angle(turn + rng.range(-0.6, 0.6)),
                half: Vec2::new(rng.range(0.13, 0.18), rng.range(0.055, 0.08)),
                shade: rng.range(0.62, 1.1),
            }
        })
        .collect();
    let green = Vec3::new(0.21, 0.42, 0.09);
    Texture::paint(SIZE, |at| {
        // The last leaf lies on top.
        let hit = leaves.iter().rev().find_map(|leaf| {
            let offset = at - leaf.center;
            let (along, across) = (
                offset.dot(leaf.along) / leaf.half.x,
                offset.perp_dot(leaf.along) / leaf.half.y,
            );
            let edge = (1.0 - along * along) * (1.0 - 0.35 * along);
            (across.abs() < edge && along.abs() < 1.0).then(|| {
                let rib = if across.abs() < 0.09 { 1.5 } else { 1.0 };
                let vein = 0.92 + 0.08 * ((along * 9.0 - across.abs() * 3.0) * 6.0).sin();
                leaf.shade * rib * vein * (0.75 + 0.25 * (1.0 - across.abs() / edge))
            })
        });
        let color = green * hit.unwrap_or(0.8);
        [color.x, color.y, color.z, if hit.is_some() { 1.0 } else { 0.0 }]
    })
}

/// A fan of fern fronds growing from the bottom edge.
pub fn fern() -> Texture {
    let green = Vec3::new(0.20, 0.43, 0.10);
    Texture::paint(SIZE, |at| {
        let from_foot = Vec2::new(at.x - 0.5, 1.0 - at.y);
        let mut best: Option<f32> = None;
        for i in 0..7 {
            let lean = (i as f32 - 3.0) * 0.36;
            // Fronds bend outwards with height.
            let bent = Vec2::new(
                from_foot.x - lean * from_foot.y * (0.45 + 0.65 * from_foot.y),
                from_foot.y,
            );
            let length = 0.97 - 0.09 * (i as f32 - 3.0).abs();
            let along = bent.y / length;
            if !(0.02..1.0).contains(&along) {
                continue;
            }
            let leaflets = 0.35 + 0.65 * ((along * 46.0 + bent.x.abs() * 26.0).sin().abs());
            let width = 0.105 * (along * 5.0).min(1.0) * (1.0 - along).powf(0.7) * leaflets;
            if bent.x.abs() < width.max(0.004) {
                let shade = 0.68 + 0.4 * along + if bent.x.abs() < 0.004 { 0.3 } else { 0.0 };
                best = Some(best.map_or(shade, |other| other.max(shade)));
            }
        }
        let color = green * best.unwrap_or(0.8);
        [color.x, color.y, color.z, if best.is_some() { 1.0 } else { 0.0 }]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mip_chains_are_complete_and_fill_the_image() {
        let texture = bark();
        assert_eq!(
            texture.levels.iter().map(|level| level.size).collect::<Vec<_>>(),
            [512, 256, 128, 64, 32, 16, 8, 4, 2, 1]
        );
        let image = texture.into_image();
        assert_eq!(image.texture_descriptor.mip_level_count, 10);
        let texels: usize = (0..10).map(|level| (512usize >> level).pow(2)).sum();
        assert_eq!(image.data.map(|data| data.len()), Some(texels * 4));
    }

    #[test]
    fn cut_out_textures_keep_their_coverage_in_the_distance() {
        for (name, texture) in [("leaves", leaves()), ("fern", fern())] {
            let full = texture.levels[0].coverage(1.0);
            assert!((0.3..0.75).contains(&full), "{name} covers {full}");
            for level in texture.levels.iter().filter(|level| level.size >= 16) {
                let kept = level.coverage(1.0);
                assert!(
                    (kept - full).abs() < 0.08,
                    "{name} at {}: {kept} instead of {full}",
                    level.size
                );
            }
        }
    }
}
