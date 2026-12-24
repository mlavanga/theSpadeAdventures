//! The pictures that are painted while the game loads, because no photograph shows them.

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3, vec2, vec3};
use bevy::prelude::Image;
use bevy::render::render_resource::TextureFormat;
use ts_core::Rng;

use super::pictures::{Texture, image};

/// Linear colour, and the height of the relief.
type Texel = [f32; 4];

pub fn paint(texture: Texture) -> Image {
    match texture {
        Texture::Patterns => patterns().into_image(TextureFormat::Rgba8Unorm),
        _ => vine().into_image(TextureFormat::Rgba8UnormSrgb),
    }
}

/// A square picture. What runs out on one side comes in on the other, so that it can be repeated.
struct Canvas {
    side: usize,
    texels: Vec<Texel>,
}

impl Canvas {
    /// `color` gets coordinates from 0 to 1.
    fn paint(side: usize, color: impl Fn(Vec2) -> Texel) -> Self {
        let place = |index: usize| (index as f32 + 0.5) / side as f32;
        let texels = (0..side * side).map(|i| color(vec2(place(i % side), place(i / side))));
        Self {
            side,
            texels: texels.collect(),
        }
    }

    /// Lays a small round thing over the picture. `shape` gets the distance from its middle, 1 at its edge, and what is below.
    fn stamp(&mut self, center: Vec2, radius: f32, shape: impl Fn(f32, Texel) -> Texel) {
        let size = self.side as i32;
        let (first, last) = ((center - radius) * size as f32, (center + radius) * size as f32);
        for y in first.y as i32 - 1..=last.y as i32 {
            for x in first.x as i32 - 1..=last.x as i32 {
                let at = (vec2(x as f32, y as f32) + 0.5) / size as f32 - center;
                let away = at.length() / radius;
                if away < 1.0 {
                    let below = &mut self.texels[(y.rem_euclid(size) * size + x.rem_euclid(size)) as usize];
                    *below = shape(away, *below);
                }
            }
        }
    }

    fn into_image(self, format: TextureFormat) -> Image {
        let side = self.side;
        let mut levels = vec![self];
        while let Some(next) = levels.last().filter(|level| level.side > 1).map(Self::half) {
            levels.push(next);
        }
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let is_srgb = format == TextureFormat::Rgba8UnormSrgb;
        let tone = |value: f32| if is_srgb { srgb(value) } else { byte(value) };
        let texels = levels.iter().flat_map(|level| &level.texels);
        let bytes = texels.flat_map(|[red, green, blue, alpha]| [tone(*red), tone(*green), tone(*blue), byte(*alpha)]);
        image(side, levels.len(), format, bytes.collect(), 1)
    }

    fn half(&self) -> Self {
        let side = self.side / 2;
        let texel = |i: usize| {
            let (x, y) = (i % side * 2, i / side * 2);
            let block = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(x, y)| self.texels[y * self.side + x]);
            [0, 1, 2, 3].map(|part| block.iter().map(|texel| texel[part]).sum::<f32>() / 4.0)
        };
        Self {
            side,
            texels: (0..side * side).map(texel).collect(),
        }
    }
}

fn srgb(linear: f32) -> u8 {
    let encoded = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

fn texel(color: Vec3, alpha: f32) -> Texel {
    [color.x, color.y, color.z, alpha]
}

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// A random number from 0 to 1 for a corner of the lattice.
fn corner(salt: u32, x: i32, y: i32) -> f32 {
    let mixed =
        (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ salt.wrapping_mul(0xC2B2_AE3D);
    let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2C1B_3C6D);
    let mixed = (mixed ^ (mixed >> 12)).wrapping_mul(0x297A_2D39);
    (mixed >> 8) as f32 / (1 << 24) as f32
}

fn blend(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

/// Soft noise from 0 to 1 that repeats, with a number of waves across the picture. Millions of texels ask for it while the player
/// waits, so its random numbers lie in a table.
struct Noise {
    waves: Vec2,
    row: usize,
    corners: Vec<f32>,
}

impl Noise {
    fn new(salt: u32, (across, down): (i32, i32)) -> Self {
        // The first row and column once more behind the last ones.
        let corners = (0..=down).flat_map(|y| (0..=across).map(move |x| corner(salt, x % across, y % down)));
        Self {
            waves: vec2(across as f32, down as f32),
            row: across as usize + 1,
            corners: corners.collect(),
        }
    }

    fn at(&self, at: Vec2) -> f32 {
        let place = at.fract_gl() * self.waves;
        let cell = place.floor().min(self.waves - 1.0);
        let share = place - cell;
        let share = share * share * (3.0 - 2.0 * share);
        let first = cell.y as usize * self.row + cell.x as usize;
        let top = blend(self.corners[first], self.corners[first + 1], share.x);
        let bottom = blend(
            self.corners[first + self.row],
            self.corners[first + self.row + 1],
            share.x,
        );
        blend(top, bottom, share.y)
    }
}

/// Three layers of noise, each finer and weaker than the one before.
struct Cloud([Noise; 3]);

impl Cloud {
    fn new(salt: u32, waves: (i32, i32)) -> Self {
        Self([0, 1, 2].map(|i| Noise::new(salt + i, (waves.0 << i, waves.1 << i))))
    }

    fn at(&self, at: Vec2) -> f32 {
        let [large, middle, small] = &self.0;
        (large.at(at) * 4.0 + middle.at(at) * 2.0 + small.at(at)) / 7.0
    }
}

/// Plates like dry mud or old bark.
struct Plates {
    count: Vec2,
    row: usize,
    /// Middle of the plate in its cell, and its random number.
    plates: Vec<[f32; 3]>,
}

impl Plates {
    fn new(salt: u32, (across, down): (i32, i32)) -> Self {
        let plate = move |x: i32, y: i32| {
            let [x, y] = [x.rem_euclid(across), y.rem_euclid(down)];
            let [right, below, own] = [0, 1, 2].map(|i| corner(salt + i, x, y));
            [right * 0.9 + 0.05, below * 0.9 + 0.05, own]
        };
        // With a margin of one plate on every side.
        let plates = (-1..=down).flat_map(|y| (-1..=across).map(move |x| plate(x, y)));
        Self {
            count: vec2(across as f32, down as f32),
            row: across as usize + 2,
            plates: plates.collect(),
        }
    }

    /// How far it is to the next crack (0 in the crack), and the random number of the plate.
    fn at(&self, at: Vec2) -> (f32, f32) {
        let place = at.fract_gl() * self.count;
        let cell = place.floor().min(self.count - 1.0);
        let inside = place - cell + 1.0;
        let corner = cell.y as usize * self.row + cell.x as usize;
        let (mut first, mut second, mut own) = (9.0f32, 9.0f32, 0.0);
        for down in 0..3 {
            for across in 0..3 {
                let [right, below, number] = self.plates[corner + down * self.row + across];
                let distance = (vec2(across as f32 + right, down as f32 + below) - inside).length_squared();
                if distance < first {
                    (second, first, own) = (first, distance, number);
                } else {
                    second = second.min(distance);
                }
            }
        }
        (second.sqrt() - first.sqrt(), own)
    }
}

/// r light through the roof of leaves, g large soft patches, b fibres of moss, a fine grain.
fn patterns() -> Canvas {
    const SIDE: usize = 512;
    let (patches, tufts) = (Cloud::new(41, (5, 5)), Plates::new(45, (26, 26)));
    let (threads, grain) = (Noise::new(47, (128, 128)), Noise::new(48, (170, 170)));
    let mut canvas = Canvas::paint(SIDE, |at| {
        let fibres = (1.0 - tufts.at(at).0) * 0.55 + 0.45 * threads.at(at);
        texel(vec3(0.0, smooth(0.2, 0.8, patches.at(at)), fibres), grain.at(at))
    });
    // The sun is a disc, so every gap between the leaves throws a round spot. Many of them overlap to patches.
    let mut rng = Rng::new(7, "gaps");
    let mut spot = |center: Vec2, size: f32, strength: f32| {
        canvas.stamp(center, size, |away, below| {
            let light = below[0] + strength * smooth(1.0, 0.35, away);
            [light.min(1.0), below[1], below[2], below[3]]
        });
    };
    for _ in 0..20 {
        let (center, wide) = (vec2(rng.unit(), rng.unit()), rng.range(0.03, 0.085));
        for _ in 0..5 + rng.below(9) {
            let offset = Vec2::from_angle(rng.range(0.0, TAU)) * (wide * rng.unit());
            spot(
                center + offset * vec2(1.35, 0.8),
                rng.range(0.012, 0.040),
                rng.range(0.35, 0.85),
            );
        }
    }
    for _ in 0..240 {
        spot(
            vec2(rng.unit(), rng.unit()),
            rng.range(0.006, 0.020),
            rng.range(0.15, 0.75),
        );
    }
    canvas
}

/// Twisted fibres, light and neutral: the colour comes with the mesh.
fn vine() -> Canvas {
    let fibres = Noise::new(51, (40, 6));
    Canvas::paint(256, |at| {
        let turned = vec2(at.x + at.y, at.y);
        let strands = 0.5 + 0.5 * (turned.x * TAU * 4.0).sin();
        let fibres = fibres.at(turned);
        let height = 0.55 * strands + 0.45 * fibres;
        texel(Vec3::splat(0.34 + 0.60 * height) * vec3(1.0, 1.0, 0.92), height)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_has_all_its_smaller_versions() {
        for texture in [Texture::Patterns, Texture::Vine] {
            let image = paint(texture);
            let levels = image.texture_descriptor.mip_level_count;
            assert_eq!(levels, image.width().ilog2() + 1, "{texture:?}");
            let texels = (0..levels).map(|level| (image.width() >> level).pow(2));
            let bytes = image.data.as_ref().map(|data| data.len() as u32);
            assert_eq!(bytes, Some(texels.sum::<u32>() * 4), "{texture:?}");
        }
    }

    #[test]
    fn noise_and_plates_repeat_without_a_seam() {
        let (noise, plates) = (Noise::new(3, (7, 9)), Plates::new(3, (7, 9)));
        for i in 0..50 {
            let y = i as f32 / 50.0;
            let (left, right) = (vec2(0.0, y), vec2(1.0 - 1e-6, y));
            assert!((noise.at(left) - noise.at(right)).abs() < 0.01);
            assert!((plates.at(left).0 - plates.at(right).0).abs() < 0.01);
        }
    }
}
