//! The pictures that are painted while the game loads, because no photograph shows them or not all of them.

use std::f32::consts::TAU;

use bevy::math::{Vec2, Vec3, vec2, vec3};
use bevy::prelude::Image;
use bevy::render::render_resource::TextureFormat;
use ts_core::Rng;

use super::photos;
use super::pictures::image;

/// Linear colour, and the height of the relief.
type Texel = [f32; 4];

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

    fn into_image(self, format: TextureFormat, anisotropy: u16) -> Image {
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
        image(side, levels.len(), format, bytes.collect(), anisotropy)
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

/// r light through the roof of leaves, g large soft patches, both painted; b height of moss, a the root of its brightness, both from a
/// photograph. `None` if the file is not what `tools/surfaces` makes.
pub fn patterns(moss: &Image) -> Option<Image> {
    let (side, moss) = photos::greys(moss)?;
    let patches = Cloud::new(41, (5, 5));
    let mut canvas = Canvas::paint(side, |at| {
        let index = (at.y * side as f32) as usize * side + (at.x * side as f32) as usize;
        let [light, height] = moss[index];
        texel(vec3(0.0, smooth(0.2, 0.8, patches.at(at)), height), light)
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
    Some(canvas.into_image(TextureFormat::Rgba8Unorm, 1))
}

/// Twisted fibres, light and neutral: the colour comes with the mesh.
pub fn vine() -> Image {
    let fibres = Noise::new(51, (40, 6));
    let canvas = Canvas::paint(256, |at| {
        let turned = vec2(at.x + at.y, at.y);
        let strands = 0.5 + 0.5 * (turned.x * TAU * 4.0).sin();
        let fibres = fibres.at(turned);
        let height = 0.55 * strands + 0.45 * fibres;
        texel(Vec3::splat(0.16 + 0.46 * height) * vec3(1.0, 1.0, 0.90), height)
    });
    canvas.into_image(TextureFormat::Rgba8UnormSrgb, 1)
}

/// Small waves on water: r how steep it rises to the right, g down, 128 is level, and 1 and 255 are as steep as [`photos::STEEPEST`] says for no
/// picture: `surfaces.ron` says how steep they get. b: how high the wave is there.
pub fn ripples(anisotropy: u16) -> Image {
    const WAVES: usize = 22;
    let mut rng = Rng::new(9, "ripples");
    // Long ones and short ones, from everywhere. A whole number of each fits into the picture.
    let waves = [(); WAVES].map(|()| {
        let often = rng.range(1.0, 3.6).exp2();
        let way = (Vec2::from_angle(rng.range(0.0, TAU)) * often).round();
        let way = if way == Vec2::ZERO { Vec2::X } else { way };
        (way, rng.range(0.0, TAU), way.length().powf(-0.45))
    });
    let loudest = waves.iter().map(|wave| wave.2 * wave.2 / 2.0).sum::<f32>().sqrt();
    // Straight waves would lie across each other like a grid.
    let bends = [61, 64].map(|salt| Cloud::new(salt, (3, 3)));
    let canvas = Canvas::paint(256, |at| {
        let at = at + 0.10 * (vec2(bends[0].at(at), bends[1].at(at)) - 0.5);
        let (mut slope, mut height) = (Vec2::ZERO, 0.0);
        for (way, begin, steep) in &waves {
            let (sine, cosine) = (TAU * way.dot(at) + begin).sin_cos();
            slope += way.normalize() * (steep * cosine);
            height += steep / way.length() * sine;
        }
        // Three times the usual slope is the steepest that the picture can say.
        let slope = 0.5 * slope / (3.0 * loudest);
        texel(vec3(0.5 + slope.x, 0.5 + slope.y, 0.5 + 0.35 * height), 1.0)
    });
    canvas.into_image(TextureFormat::Rgba8Unorm, anisotropy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_has_all_its_smaller_versions() {
        let patterns = patterns(&photos::tests::photo("moss")).unwrap();
        for (image, side) in [(patterns, 512u32), (vine(), 256), (ripples(1), 256)] {
            let levels = image.texture_descriptor.mip_level_count;
            assert_eq!((image.width(), levels), (side, side.ilog2() + 1));
            let texels = (0..levels).map(|level| (side >> level).pow(2));
            let bytes = image.data.as_ref().map(|data| data.len() as u32);
            assert_eq!(bytes, Some(texels.sum::<u32>() * 4));
        }
    }

    /// The petals on a vine take their colour from one place of its picture (`SMOOTH` in `ts_flora`): there it is brighter than elsewhere.
    #[test]
    fn the_picture_of_the_vine_has_a_bright_place_for_petals() {
        let vine = vine();
        let texels = vine.data.as_ref().unwrap()[..4 * 256 * 256].as_chunks::<4>().0;
        let light = |x: usize, y: usize| f32::from(texels[y * 256 + x][1]) / 255.0;
        let mean = (0..256 * 256).map(|i| light(i % 256, i / 256)).sum::<f32>() / 65536.0;
        let (x, y) = ((0.872 * 256.0) as usize, (0.690 * 256.0) as usize);
        for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let here = light(x + i, y + j);
            assert!(
                here > 0.77 && here > 1.18 * mean,
                "{here} at {x} {y}, {mean} on average"
            );
        }
    }

    #[test]
    fn moss_has_cushions_with_dark_cracks_between_them() {
        let patterns = patterns(&photos::tests::photo("moss")).unwrap();
        let texels = &patterns.data.as_ref().unwrap()[..4 * 512 * 512];
        let brightness = |is_wanted: fn(u8) -> bool| {
            let wanted = texels.as_chunks::<4>().0.iter().filter(|texel| is_wanted(texel[2]));
            let light: Vec<f32> = wanted.map(|texel| f32::from(texel[3]) / 255.0).collect();
            (
                light.iter().sum::<f32>() / light.len() as f32,
                light.len() as f32 / (512.0 * 512.0),
            )
        };
        let ((cracks, few), (cushions, many)) = (brightness(|height| height < 50), brightness(|height| height > 150));
        assert!(few > 0.02 && many > 0.3, "{few} of it cracks, {many} cushions");
        assert!(cushions > 1.3 * cracks, "{cushions} against {cracks}");
    }

    /// `surfaces.ron` says how steep the ripples are, so the picture says it in shares of the usual slope: a sixth of its range. And nowhere does the
    /// water rise for ever.
    #[test]
    fn ripples_are_level_on_average_and_as_steep_as_agreed() {
        let ripples = ripples(1);
        let data = ripples.data.as_ref().unwrap();
        let slopes = data[..4 * 256 * 256].as_chunks::<4>().0.iter();
        let slopes: Vec<Vec2> = slopes
            .map(|texel| (vec2(f32::from(texel[0]), f32::from(texel[1])) - 128.0) / 255.0)
            .collect();
        let count = slopes.len() as f32;
        let mean = slopes.iter().sum::<Vec2>() / count;
        let usual = (slopes.iter().map(|slope| slope.length_squared()).sum::<f32>() / count).sqrt();
        assert!(mean.length() < 0.01, "{mean}");
        assert!((usual * 6.0 - 1.0).abs() < 0.15, "{usual}");
        assert!(slopes.iter().any(|slope| slope.x > 0.2) && slopes.iter().any(|slope| slope.x < -0.2));
    }

    #[test]
    fn noise_repeats_without_a_seam() {
        let noise = Noise::new(3, (7, 9));
        for i in 0..50 {
            let y = i as f32 / 50.0;
            let (left, right) = (vec2(0.0, y), vec2(1.0 - 1e-6, y));
            assert!((noise.at(left) - noise.at(right)).abs() < 0.01);
        }
    }
}
