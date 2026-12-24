//! Simple textures for the pictures of this example. The game gets its own from `ts_materials`.
//!
//! The one for leaves holds four plants side by side. They stand for the sixteen photographs of the game (`ts_flora::Leaf`).

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use ts_core::Rng;
use ts_worldgen::noise;

/// Alpha below this is cut out.
pub const CUT_OFF: f32 = 0.5;
const SIZE: usize = 512;

/// Linear colour and coverage.
type Texel = [f32; 4];

struct Level {
    width: usize,
    height: usize,
    texels: Vec<Texel>,
}

/// `paint` gets coordinates from 0 to 1 in each of the `tiles` that lie side by side.
fn image(tiles: usize, paint: impl Fn(usize, Vec2) -> Texel) -> Image {
    let (width, height) = (tiles * SIZE, SIZE);
    let texels = (0..width * height).map(|i| {
        let (x, y) = (i % width, i / width);
        paint(x / SIZE, (vec2((x % SIZE) as f32, y as f32) + 0.5) / SIZE as f32)
    });
    let mut levels = vec![Level {
        width,
        height,
        texels: texels.collect(),
    }];
    while let Some(next) = levels.last().filter(|level| level.height > 1).map(Level::half) {
        levels.push(next);
    }
    let wanted = levels[0].coverage(1.0);
    if wanted < 1.0 {
        levels.iter_mut().skip(1).for_each(|level| level.keep_coverage(wanted));
    }
    let size = Extent3d {
        width: width as u32,
        height: height as u32,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_uninit(
        size,
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels.len() as u32;
    image.data = Some(levels.iter().flat_map(|level| &level.texels).flat_map(encode).collect());
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        anisotropy_clamp: 4,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

impl Level {
    fn half(&self) -> Self {
        let (width, height) = (self.width / 2, self.height / 2);
        let texel = |i: usize| {
            let (x, y) = (i % width * 2, i / width * 2);
            let block = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(x, y)| self.texels[y * self.width + x]);
            let alpha: f32 = block.iter().map(|texel| texel[3]).sum();
            let color = [0, 1, 2].map(|c| {
                let weighted: f32 = block.iter().map(|texel| texel[c] * texel[3]).sum();
                let plain: f32 = block.iter().map(|texel| texel[c]).sum();
                if alpha > 0.0 { weighted / alpha } else { plain / 4.0 }
            });
            [color[0], color[1], color[2], alpha / 4.0]
        };
        Self {
            width,
            height,
            texels: (0..width * height).map(texel).collect(),
        }
    }

    fn coverage(&self, boost: f32) -> f32 {
        let kept = self.texels.iter().filter(|texel| texel[3] * boost >= CUT_OFF).count();
        kept as f32 / self.texels.len() as f32
    }

    fn keep_coverage(&mut self, wanted: f32) {
        let (mut low, mut high) = (0.0, 8.0);
        for _ in 0..12 {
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

/// Noise from 0 to 1 that repeats every `cells` cells.
fn grain(salt: u64, at: Vec2, cells: Vec2) -> f32 {
    let place = at * cells;
    let blend = |x: f32, y: f32| 0.5 + 0.5 * noise(salt, x, y);
    // Close to the border it fades over to the other side.
    let share = ((at - 0.85) / 0.15).clamp(Vec2::ZERO, Vec2::ONE);
    let row = |y: f32| blend(place.x, y).lerp(blend(place.x - cells.x, y), share.x);
    row(place.y).lerp(row(place.y - cells.y), share.y)
}

fn opaque(color: Vec3) -> Texel {
    [color.x, color.y, color.z, 1.0]
}

pub fn bark() -> Image {
    image(1, |_, at| {
        let warp = 0.05 * grain(1, at, Vec2::splat(4.0));
        let ridges = grain(2, at + vec2(warp, 0.0), vec2(24.0, 4.0));
        let fine = grain(3, at, vec2(90.0, 24.0));
        let lichen = grain(4, at, Vec2::splat(8.0));
        let crack = (ridges * 2.4 - 0.45).clamp(0.12, 1.0);
        let color = vec3(0.40, 0.31, 0.23).lerp(vec3(0.52, 0.52, 0.42), ((lichen - 0.6) * 4.0).clamp(0.0, 1.0));
        opaque(color * crack * (0.65 + 0.5 * fine))
    })
}

pub fn vine() -> Image {
    image(1, |_, at| {
        let fibres = grain(17, at, vec2(26.0, 5.0));
        opaque(Vec3::splat(0.55 + 0.4 * fibres))
    })
}

pub fn litter() -> Image {
    image(1, |_, at| {
        let patches = grain(5, at, Vec2::splat(6.0));
        let leaves = grain(6, at, Vec2::splat(46.0));
        let fine = grain(7, at, Vec2::splat(140.0));
        let leaf = vec3(0.50, 0.33, 0.16).lerp(vec3(0.42, 0.42, 0.18), patches);
        opaque(vec3(0.20, 0.14, 0.09).lerp(leaf, ((leaves - 0.35) * 2.2).clamp(0.0, 1.0)) * (0.55 + 0.75 * fine))
    })
}

pub fn stone() -> Image {
    image(1, |_, at| {
        let clouds = grain(8, at, Vec2::splat(7.0));
        let fine = grain(9, at, Vec2::splat(120.0));
        let vein = (grain(10, at, vec2(9.0, 13.0)) * 2.0 - 1.0).abs();
        opaque(vec3(0.50, 0.49, 0.45) * (0.55 + 0.35 * clouds + 0.25 * fine) * (0.55 + 0.45 * (vein * 9.0).min(1.0)))
    })
}

pub fn mud() -> Image {
    image(1, |_, at| {
        let clouds = grain(11, at, Vec2::splat(6.0));
        let ripples = grain(12, at, Vec2::splat(30.0));
        opaque(vec3(0.24, 0.17, 0.10) * (0.6 + 0.4 * clouds + 0.25 * ripples))
    })
}

pub fn metal() -> Image {
    image(1, |_, at| {
        let clouds = grain(13, at, Vec2::splat(8.0));
        let fine = grain(14, at, Vec2::splat(90.0));
        let rust = ((clouds - 0.45) * 5.0 + fine - 0.5).clamp(0.0, 1.0);
        opaque(vec3(0.62, 0.60, 0.56).lerp(vec3(0.40, 0.19, 0.08), rust) * (0.7 + 0.4 * fine))
    })
}

pub fn planks() -> Image {
    image(1, |_, at| {
        // Four boards side by side, with the grain along u.
        let board = (at.y * 4.0).fract();
        let grains = grain(15, at, vec2(5.0, 70.0));
        let tone = grain(16, vec2(0.5, (at.y * 4.0).floor() / 4.0), Vec2::splat(4.0));
        let gap = if (0.03..0.97).contains(&board) { 1.0 } else { 0.3 };
        opaque(vec3(0.50, 0.36, 0.22) * (0.5 + 0.55 * grains + 0.3 * tone) * gap)
    })
}

/// A twig, a fern, broad leaves and grass.
pub fn plants() -> Image {
    struct Blade {
        center: Vec2,
        along: Vec2,
        half: Vec2,
        shade: f32,
    }
    let blade = |at: Vec2, blade: &Blade, ribs: f32| {
        let offset = at - blade.center;
        let (along, across) = (
            offset.dot(blade.along) / blade.half.x,
            offset.perp_dot(blade.along) / blade.half.y,
        );
        let edge = (1.0 - along * along) * (1.0 - 0.35 * along);
        (across.abs() < edge && along.abs() < 1.0).then(|| {
            let rib = if across.abs() < 0.08 { 1.45 } else { 1.0 };
            let vein = 0.9 + 0.1 * ((along * ribs - across.abs() * 3.0) * 6.0).sin();
            blade.shade * rib * vein * (0.72 + 0.28 * (1.0 - across.abs() / edge))
        })
    };
    let mut rng = Rng::new(0, "leaves");
    let twig: Vec<Blade> = (0..22)
        .map(|i| {
            let turn = i as f32 * 2.4 + rng.range(-0.3, 0.3);
            Blade {
                center: Vec2::splat(0.5) + Vec2::from_angle(turn) * (0.34 * (i as f32 / 22.0).sqrt()),
                along: Vec2::from_angle(turn + rng.range(-0.6, 0.6)),
                half: vec2(rng.range(0.13, 0.16), rng.range(0.055, 0.08)),
                shade: rng.range(0.62, 1.1),
            }
        })
        .collect();
    let broad: Vec<Blade> = (0..7)
        .map(|i| {
            let lean = (i as f32 - 3.0) * 0.42 + rng.range(-0.08, 0.08);
            let up = vec2(lean.sin(), -lean.cos());
            Blade {
                center: vec2(0.5, 0.97) + up * rng.range(0.50, 0.60),
                along: up,
                half: vec2(rng.range(0.24, 0.31), rng.range(0.085, 0.12)),
                shade: rng.range(0.7, 1.1),
            }
        })
        .collect();
    let green = vec3(0.21, 0.42, 0.09);
    let texel = |shade: Option<f32>| {
        let color = green * shade.unwrap_or(0.8);
        [color.x, color.y, color.z, if shade.is_some() { 1.0 } else { 0.0 }]
    };
    image(4, |tile, at| {
        let foot = vec2(at.x - 0.5, 1.0 - at.y);
        match tile {
            0 => texel(twig.iter().rev().find_map(|leaf| blade(at, leaf, 9.0))),
            1 => {
                let fronds = (0..7).filter_map(|i| {
                    let lean = (i as f32 - 3.0) * 0.34;
                    let bent = foot.x - lean * foot.y * (0.45 + 0.65 * foot.y);
                    let along = foot.y / (0.97 - 0.09 * (i as f32 - 3.0).abs());
                    let leaflets = 0.35 + 0.65 * (along * 46.0 + bent.abs() * 26.0).sin().abs();
                    let width = 0.105 * (along * 5.0).min(1.0) * (1.0 - along).max(0.0).powf(0.7) * leaflets;
                    let is_leaf = (0.01..1.0).contains(&along) && bent.abs() < width.max(0.004);
                    is_leaf.then(|| 0.68 + 0.4 * along + if bent.abs() < 0.004 { 0.3 } else { 0.0 })
                });
                texel(fronds.reduce(f32::max))
            }
            2 => {
                let stems = broad.iter().any(|leaf| {
                    let along = (at - vec2(0.5, 1.0)).dot(leaf.along);
                    let across = (at - vec2(0.5, 1.0)).perp_dot(leaf.along);
                    (0.0..0.4).contains(&along) && across.abs() < 0.008
                });
                texel(
                    broad
                        .iter()
                        .rev()
                        .find_map(|leaf| blade(at, leaf, 7.0))
                        .or(stems.then_some(0.7)),
                )
            }
            _ => {
                let blades = (0..26).filter_map(|i| {
                    let i = i as f32;
                    let (start, lean) = (0.30 * (i * 2.4).sin(), 0.42 * (i * 5.1).sin());
                    let height = 0.55 + 0.42 * (i * 3.7).sin().abs();
                    let along = foot.y / height;
                    let bent = foot.x - start - lean * foot.y * foot.y;
                    let is_blade =
                        (0.0..1.0).contains(&along) && bent.abs() < 0.013 * (1.0 - along * along) && bent.is_finite();
                    is_blade.then(|| 0.6 + 0.5 * along + 0.15 * (i * 1.7).sin())
                });
                texel(blades.reduce(f32::max))
            }
        }
    })
}
