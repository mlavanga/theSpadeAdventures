//! The pictures on the surfaces, painted while the game loads.
//!
//! All of them repeat without a seam and bring their smaller versions along: the engine makes those with a compute shader, which
//! WebGL2 does not have. Pictures with holes keep their coverage in every size, otherwise distant leaves would vanish.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::{Vec2, Vec3, vec2, vec3};
use bevy::prelude::Image;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use ts_core::Rng;

/// Alpha below this is cut out.
pub const CUT_OFF: f32 = 0.5;

/// Linear colour, and coverage of leaves or else the height of the relief.
type Texel = [f32; 4];

/// What is painted, in the order of painting. The first ones are seen first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Texture {
    /// Not a surface: light through the leaves, patches, fibres and grain, for all shaders.
    Patterns,
    Litter,
    Bark,
    /// Four plants in the order of the contract, and below them four more twigs.
    Leaves,
    Vine,
    Planks,
    Stone,
    Mud,
    Metal,
}

impl Texture {
    pub const ALL: [Self; 9] = [
        Self::Patterns,
        Self::Litter,
        Self::Bark,
        Self::Leaves,
        Self::Vine,
        Self::Planks,
        Self::Stone,
        Self::Mud,
        Self::Metal,
    ];

    pub fn paint(self) -> Image {
        match self {
            Self::Patterns => patterns().into_image(TextureFormat::Rgba8Unorm, 1),
            Self::Litter => litter().into_image(TextureFormat::Rgba8UnormSrgb, 2),
            Self::Bark => bark().into_image(TextureFormat::Rgba8UnormSrgb, 2),
            Self::Leaves => leaves().into_image(TextureFormat::Rgba8UnormSrgb, 1),
            Self::Vine => vine().into_image(TextureFormat::Rgba8UnormSrgb, 1),
            Self::Planks => planks().into_image(TextureFormat::Rgba8UnormSrgb, 2),
            Self::Stone => stone().into_image(TextureFormat::Rgba8UnormSrgb, 1),
            Self::Mud => mud().into_image(TextureFormat::Rgba8UnormSrgb, 2),
            Self::Metal => metal().into_image(TextureFormat::Rgba8UnormSrgb, 1),
        }
    }
}

struct Canvas {
    width: usize,
    height: usize,
    texels: Vec<Texel>,
    /// What runs out on one side comes in on the other, so that the picture can be repeated.
    is_endless: bool,
}

impl Canvas {
    /// `color` gets coordinates from 0 to 1.
    fn paint(side: usize, color: impl Fn(Vec2) -> Texel) -> Self {
        let place = |index: usize| (index as f32 + 0.5) / side as f32;
        let texels = (0..side * side).map(|i| color(vec2(place(i % side), place(i / side))));
        Self {
            width: side,
            height: side,
            texels: texels.collect(),
            is_endless: true,
        }
    }

    /// Lays a small thing over the picture. `shape` gets the place along and across it, both from -1 to 1, and what is below.
    fn stamp(&mut self, center: Vec2, along: Vec2, half: Vec2, shape: impl Fn(Vec2, Texel) -> Option<Texel>) {
        let size = vec2(self.width as f32, self.height as f32);
        let reach = vec2(
            (along.x * half.x).abs() + (along.y * half.y).abs(),
            (along.y * half.x).abs() + (along.x * half.y).abs(),
        );
        let (first, last) = (((center - reach) * size).floor(), ((center + reach) * size).ceil());
        for y in first.y as i32..=last.y as i32 {
            for x in first.x as i32..=last.x as i32 {
                let offset = (vec2(x as f32, y as f32) + 0.5) / size - center;
                let at = vec2(offset.dot(along), along.perp_dot(offset)) / half;
                let is_outside = !(0..self.width as i32).contains(&x) || !(0..self.height as i32).contains(&y);
                if at.abs().max_element() < 1.0 && (self.is_endless || !is_outside) {
                    let (x, y) = (x.rem_euclid(self.width as i32), y.rem_euclid(self.height as i32));
                    let below = &mut self.texels[y as usize * self.width + x as usize];
                    if let Some(texel) = shape(at, *below) {
                        *below = texel;
                    }
                }
            }
        }
    }

    /// Joins square pictures of the same size, `columns` in a row.
    fn join(pictures: &[Self], columns: usize) -> Self {
        let side = pictures[0].width;
        let (width, height) = (side * columns, side * pictures.len().div_ceil(columns));
        let texel = |i: usize| {
            let (x, y) = (i % width, i / width);
            pictures[y / side * columns + x / side].texels[y % side * side + x % side]
        };
        Self {
            width,
            height,
            texels: (0..width * height).map(texel).collect(),
            is_endless: false,
        }
    }

    fn into_image(self, format: TextureFormat, anisotropy: u16) -> Image {
        let wanted = self.coverage(1.0);
        let mut levels = vec![self];
        while let Some(next) = levels.last().filter(|level| level.height > 1).map(Self::half) {
            levels.push(next);
        }
        let has_holes = format == TextureFormat::Rgba8UnormSrgb && levels[0].texels.iter().any(|texel| texel[3] == 0.0);
        if has_holes {
            levels.iter_mut().skip(1).for_each(|level| level.keep_coverage(wanted));
        }
        let size = Extent3d {
            width: levels[0].width as u32,
            height: levels[0].height as u32,
            depth_or_array_layers: 1,
        };
        let mut image = Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
        image.texture_descriptor.mip_level_count = levels.len() as u32;
        let tones: Vec<u8> = (0..=TONES).map(|i| srgb(i as f32 / TONES as f32)).collect();
        let is_srgb = format == TextureFormat::Rgba8UnormSrgb;
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let tone = |value: f32| {
            if is_srgb {
                tones[(value.clamp(0.0, 1.0) * TONES as f32) as usize]
            } else {
                byte(value)
            }
        };
        let mut bytes = Vec::with_capacity(levels.iter().map(|level| 4 * level.texels.len()).sum());
        for [red, green, blue, alpha] in levels.iter().flat_map(|level| &level.texels).copied() {
            bytes.extend_from_slice(&[tone(red), tone(green), tone(blue), byte(alpha)]);
        }
        image.data = Some(bytes);
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            anisotropy_clamp: anisotropy,
            // Smaller than this the pictures of plants have no border left.
            lod_max_clamp: if has_holes {
                (PICTURE as f32 * BORDER).log2()
            } else {
                32.0
            },
            ..ImageSamplerDescriptor::linear()
        });
        image
    }

    /// Half the size. In pictures of plants colours count by their coverage, so that the empty background does not bleed into the leaves.
    fn half(&self) -> Self {
        let (width, height) = ((self.width / 2).max(1), self.height / 2);
        let texel = |i: usize| {
            let (x, y) = (i % width * 2, i / width * 2);
            let block = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(x, y)| self.texels[y * self.width + x]);
            let weights = block.map(|texel| if self.is_endless { 1.0 } else { texel[3] + 0.001 });
            let whole: f32 = weights.iter().sum();
            let color = [0, 1, 2].map(|c| (0..4).map(|i| block[i][c] * weights[i]).sum::<f32>() / whole);
            let alpha: f32 = block.iter().map(|texel| texel[3]).sum();
            [color[0], color[1], color[2], alpha / 4.0]
        };
        Self {
            width,
            height,
            texels: (0..width * height).map(texel).collect(),
            is_endless: self.is_endless,
        }
    }

    /// Share of the texels that are not cut out when alpha is multiplied by `boost`.
    fn coverage(&self, boost: f32) -> f32 {
        let kept = self.texels.iter().filter(|texel| texel[3] * boost >= CUT_OFF).count();
        kept as f32 / self.texels.len() as f32
    }

    fn keep_coverage(&mut self, wanted: f32) {
        let (mut low, mut high) = (0.0, 8.0);
        for _ in 0..10 {
            let middle = (low + high) / 2.0;
            if self.coverage(middle) < wanted {
                low = middle;
            } else {
                high = middle;
            }
        }
        let texels = self.texels.iter_mut();
        texels.for_each(|texel| texel[3] = (texel[3] * high).min(1.0));
    }
}

const TONES: usize = 4095;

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
        canvas.stamp(center, Vec2::X, Vec2::splat(size), |at, below| {
            let light = below[0] + strength * smooth(1.0, 0.35, at.length());
            Some([light.min(1.0), below[1], below[2], below[3]])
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

/// The floor: humus with roots and several layers of fallen leaves. 3.5 m wide.
fn litter() -> Canvas {
    let mut rng = Rng::new(1, "litter");
    let (crumbs, clods) = (Noise::new(1, (190, 190)), Cloud::new(2, (22, 22)));
    let mut canvas = Canvas::paint(1024, |at| {
        let (crumbs, clods) = (crumbs.at(at), clods.at(at));
        let color = vec3(0.085, 0.060, 0.040).lerp(vec3(0.20, 0.145, 0.095), clods * 0.7 + crumbs * 0.4);
        texel(color * (0.55 + 0.6 * crumbs), 0.22 * clods + 0.10 * crumbs)
    });
    // Leaves of the last years, dark, and of this one.
    const TONES: [Vec3; 6] = [
        vec3(0.20, 0.125, 0.070),
        vec3(0.31, 0.190, 0.095),
        vec3(0.44, 0.285, 0.130),
        vec3(0.38, 0.165, 0.075),
        vec3(0.52, 0.400, 0.170),
        vec3(0.30, 0.330, 0.110),
    ];
    let count = 1500;
    for i in 0..count {
        let age = 1.0 - i as f32 / count as f32;
        if i % 60 == 20 {
            root(&mut canvas, &mut rng, 0.30 + 0.25 * (1.0 - age));
        }
        let tone = TONES[rng.below(TONES.len())] * (0.35 + 0.75 * (1.0 - age)) * rng.range(0.75, 1.2);
        let half = Vec2::new(rng.range(0.010, 0.026), 0.0);
        let half = vec2(half.x, half.x * rng.range(0.30, 0.50));
        let (curl, base) = (rng.range(-0.10, 0.16), 0.24 + 0.42 * (1.0 - age));
        let along = Vec2::from_angle(rng.range(0.0, TAU));
        canvas.stamp(vec2(rng.unit(), rng.unit()), along, half, |at, below| {
            let edge = leaf_edge(at.x);
            let across = at.y.abs();
            if across > edge {
                // A soft shadow on what lies below.
                return (across < edge + 0.35).then(|| texel(Vec3::from_slice(&below[..3]) * 0.72, below[3]));
            }
            let rib = if across < 0.10 { 1.35 } else { 1.0 };
            let vein = 0.90 + 0.10 * (at.x * 17.0 - across * 6.0).sin();
            let rim = 1.0 - 0.35 * smooth(0.6, 1.0, across / edge.max(0.01));
            Some(texel(tone * rib * vein * rim, base + curl * at.x + 0.10 * across))
        });
    }
    canvas
}

/// A thin root that winds through the leaves.
fn root(canvas: &mut Canvas, rng: &mut Rng, height: f32) {
    let mut at = vec2(rng.unit(), rng.unit());
    let mut angle = rng.range(0.0, TAU);
    let thick = rng.range(0.003, 0.0075);
    let steps = 60 + rng.below(60);
    for step in 0..steps {
        angle += rng.range(-0.22, 0.22);
        let way = Vec2::from_angle(angle);
        at += way * 0.007;
        let taper = 1.0 - 0.7 * step as f32 / steps as f32;
        canvas.stamp(at, way, vec2(0.009, thick * taper), |at, _| {
            let round = (1.0 - at.y * at.y).max(0.0).sqrt();
            Some(texel(
                vec3(0.24, 0.175, 0.115) * (0.35 + 0.75 * round),
                height + 0.35 * round,
            ))
        });
    }
}

/// Half the width of a pointed leaf at a place along it, from -1 at the stalk to 1 at the tip.
fn leaf_edge(along: f32) -> f32 {
    let body = (1.0 - along * along).max(0.0);
    body * (1.0 - 0.42 * along)
}

/// Bark of old trees: long plates with deep cracks, fibres and lichen. 3.4 m high.
fn bark() -> Canvas {
    let bends = [(11, (5, 4)), (12, (22, 12)), (13, (9, 5))].map(|(salt, waves)| Noise::new(salt, waves));
    let (large, small) = (Plates::new(14, (13, 4)), Plates::new(17, (30, 13)));
    let (fibres, grain) = (Noise::new(20, (150, 18)), Noise::new(21, (240, 90)));
    let clouds = Cloud::new(22, (6, 6));
    Canvas::paint(1024, |at| {
        let [wide, fine, along] = bends.each_ref().map(|noise| noise.at(at) - 0.5);
        let bend = vec2(0.055 * wide + 0.012 * fine, 0.05 * along);
        let (large, tone) = large.at(at + bend);
        let (small, _) = small.at(at + bend * 1.6);
        let (fibres, grain) = (fibres.at(at + bend), grain.at(at));
        let plate = smooth(0.02, 0.34, large);
        let split = smooth(0.0, 0.20, small);
        let height = plate * (0.52 + 0.26 * split) + 0.14 * fibres + 0.08 * grain;
        let lichen = smooth(0.60, 0.72, clouds.at(at) + 0.12 * (fibres - 0.5)) * plate;
        let wood = vec3(0.30, 0.225, 0.160).lerp(vec3(0.42, 0.340, 0.260), tone);
        let color = wood.lerp(vec3(0.40, 0.430, 0.330), 0.75 * lichen);
        let dirt = 0.16 + 0.84 * plate * (0.45 + 0.55 * split);
        texel(color * dirt * (0.62 + 0.5 * fibres + 0.12 * grain), height)
    })
}

/// Four plants in the order of `ts_flora::Leaf`, below them four more twigs of other trees.
fn leaves() -> Canvas {
    Canvas::join(
        &[
            twig(1, 24, 0.155, 0.42, 0.0),
            fern(),
            broad(),
            grass(),
            // Large and round, small and many, long and hanging, with several fingers.
            twig(2, 13, 0.200, 0.58, 0.0),
            twig(3, 44, 0.095, 0.50, 0.0),
            twig(4, 26, 0.190, 0.24, 0.0),
            twig(5, 13, 0.120, 0.44, 5.0),
        ],
        4,
    )
}

const PICTURE: usize = 512;
/// Free border of the pictures of plants, so that neighbours do not run into each other in the smaller versions. The lower edge of a
/// card shows the picture at `1 - BORDER`: `picture_of` in `surface.wesl` leaves out the same share.
const BORDER: f32 = 1.0 / 16.0;
const GREEN: Vec3 = vec3(0.200, 0.275, 0.110);

fn empty() -> Canvas {
    Canvas {
        is_endless: false,
        ..Canvas::paint(PICTURE, |_| texel(GREEN * 0.7, 0.0))
    }
}

/// One leaf with ribs, darker towards its edges, somewhat yellow or blue.
fn blade(canvas: &mut Canvas, stalk: Vec2, along: Vec2, length: f32, width: f32, shade: f32, warmth: f32) {
    let green = GREEN * vec3(1.0 + 0.45 * warmth, 1.0 + 0.08 * warmth, 1.0 - 0.35 * warmth) * shade;
    let half = vec2(length, length * width) * 0.5;
    canvas.stamp(stalk + along * half.x, along, half, |at, _| {
        let (edge, across) = (leaf_edge(at.x), at.y.abs());
        (across < edge).then(|| {
            let share = across / edge.max(0.01);
            let rib = 1.0 + 0.55 * smooth(0.075, 0.02, across);
            let veins = (at.x * 26.0 - across * 13.0).sin();
            let vein = 0.93 + 0.07 * veins + 0.10 * smooth(0.90, 1.0, veins);
            // The two halves lean to different sides.
            let fold = if at.y > 0.0 { 1.08 } else { 0.90 };
            texel(green * rib * vein * fold * (1.04 - 0.30 * share * share), 1.0)
        })
    });
}

fn line(canvas: &mut Canvas, from: Vec2, to: Vec2, thick: f32, color: Vec3) {
    let way = to - from;
    let length = way.length().max(0.001);
    canvas.stamp((from + to) * 0.5, way / length, vec2(0.5 * length, thick), |_, _| {
        Some(texel(color, 1.0))
    });
}

/// Leaves around a branched stem. With `fingers` every leaf is a hand.
fn twig(salt: u64, count: usize, length: f32, width: f32, fingers: f32) -> Canvas {
    let mut rng = Rng::new(salt, "twig");
    let mut canvas = empty();
    let wood = vec3(0.13, 0.095, 0.055);
    let middle = Vec2::splat(0.5);
    let leaves: Vec<(Vec2, f32)> = (0..count)
        .map(|i| {
            let angle = i as f32 * 2.4 + rng.range(-0.35, 0.35);
            let out = (0.43 - 0.80 * length).max(0.10) * ((i as f32 + 0.6) / count as f32).sqrt();
            (middle + Vec2::from_angle(angle) * out, angle)
        })
        .collect();
    for (at, _) in &leaves {
        let knee = middle.lerp(*at, 0.45) + vec2(rng.range(-0.03, 0.03), rng.range(-0.03, 0.03));
        line(&mut canvas, middle, knee, 0.006, wood);
        line(&mut canvas, knee, *at, 0.004, wood);
    }
    // The outer ones lie below.
    for (at, angle) in leaves.iter().rev() {
        let angle = angle + rng.range(-0.7, 0.7);
        let (shade, warmth) = (rng.range(0.55, 1.15), rng.range(-0.5, 0.8));
        let length = length * rng.range(0.8, 1.2) * 1.25;
        let fan = fingers.max(1.0) as i32;
        for finger in 0..fan {
            let turn = (finger as f32 - 0.5 * (fan - 1) as f32) * 0.62;
            let shorter = 1.0 - 0.14 * turn.abs();
            let along = Vec2::from_angle(angle + turn);
            let from = *at - Vec2::from_angle(angle) * (0.35 * length);
            blade(&mut canvas, from, along, length * shorter, width, shade, warmth);
        }
    }
    canvas
}

/// Fronds that grow from one point at the lower edge.
fn fern() -> Canvas {
    let mut rng = Rng::new(6, "fern");
    let mut canvas = empty();
    let mut fronds: Vec<i32> = (-3..=3).collect();
    fronds.sort_by_key(|i| -i.abs());
    for i in fronds {
        let lean = i as f32 * 0.29;
        let height = 0.86 - 0.085 * (i as f32).abs();
        let shade = rng.range(0.70, 1.05);
        let path = |share: f32| {
            let up = height * share;
            vec2(0.5 + lean * up * (0.45 + 0.65 * up), 1.0 - BORDER - up)
        };
        let count = 34;
        for k in 0..count {
            let share = 0.06 + 0.93 * k as f32 / count as f32;
            let (at, next) = (path(share), path(share + 0.02));
            let way = (next - at).normalize_or(Vec2::NEG_Y);
            line(
                &mut canvas,
                at,
                next + way * 0.01,
                0.0038,
                GREEN * vec3(1.5, 1.05, 0.8) * shade,
            );
            let long = 0.135 * (share * 5.0).min(1.0) * (1.0 - share).powf(0.65) + 0.012;
            for side in [-1.0, 1.0] {
                let along = (Vec2::from_angle(side * 1.12)).rotate(way);
                blade(&mut canvas, at, along, long, 0.30, shade * (0.75 + 0.4 * share), 0.25);
            }
        }
    }
    canvas
}

/// Large leaves on short stalks.
fn broad() -> Canvas {
    let mut rng = Rng::new(7, "broad");
    let mut canvas = empty();
    let foot = vec2(0.5, 1.0 - BORDER);
    let mut leaves: Vec<(f32, f32)> = (0..9)
        .map(|i| {
            let lean: f32 = (i as f32 - 4.0) * 0.33 + rng.range(-0.08, 0.08);
            // As far as the picture goes in this direction.
            (
                lean,
                rng.range(0.80, 1.0) * (0.45 / lean.sin().abs().max(0.01)).min(0.85),
            )
        })
        .collect();
    leaves.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (lean, reach) in leaves {
        let along = vec2(lean.sin(), -lean.cos());
        let from = foot + along * (0.40 * reach);
        line(&mut canvas, foot, from, 0.008, GREEN * 0.75);
        let width = rng.range(0.40, 0.50);
        blade(
            &mut canvas,
            from,
            along,
            0.60 * reach,
            width,
            rng.range(0.65, 1.15),
            rng.range(-0.4, 0.5),
        );
    }
    canvas
}

fn grass() -> Canvas {
    let mut rng = Rng::new(8, "grass");
    let mut canvas = empty();
    for i in 0..34 {
        let start = 0.5 + 0.30 * (i as f32 * 2.4).sin();
        let (lean, height) = (rng.range(-0.38, 0.38), rng.range(0.50, 0.87));
        let (shade, warmth) = (rng.range(0.6, 1.1), rng.range(-0.1, 1.0));
        let color = GREEN * vec3(1.0 + 0.5 * warmth, 1.0 + 0.1 * warmth, 1.0 - 0.3 * warmth) * shade;
        let path = |share: f32| vec2(start + lean * (share * height).powi(2), 1.0 - BORDER - share * height);
        for k in 0..16 {
            let share = k as f32 / 16.0;
            let thick = 0.0115 * (1.0 - share * share).max(0.15);
            let (from, to) = (path(share), path(share + 0.0675));
            line(&mut canvas, from, to, thick, color * (0.65 + 0.5 * share));
        }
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

/// Boards side by side, four to a metre, with the grain along u.
fn planks() -> Canvas {
    let (bends, waves) = (Noise::new(62, (3, 8)), Noise::new(63, (4, 16)));
    let (fibres, cracks) = (Noise::new(64, (9, 190)), Noise::new(65, (3, 60)));
    Canvas::paint(512, |at| {
        let board = at.y * 4.0;
        let (index, across) = (board.floor() as i32, board.fract());
        let own = corner(61, index, 0);
        let shifted = vec2(at.x, at.y + 0.02 * (bends.at(at) - 0.5));
        let rings = 0.5 + 0.5 * (shifted.y * 210.0 + 5.0 * waves.at(shifted) + own * 9.0).sin();
        let fibres = fibres.at(shifted);
        let gap = smooth(0.0, 0.05, across.min(1.0 - across));
        let crack = smooth(0.90, 0.97, cracks.at(shifted));
        let wood = vec3(0.30, 0.215, 0.135).lerp(vec3(0.46, 0.345, 0.225), own);
        let tone = (0.55 + 0.22 * rings + 0.35 * fibres) * (0.25 + 0.75 * gap) * (1.0 - 0.6 * crack);
        texel(wood * tone, gap * (0.55 + 0.20 * rings + 0.25 * fibres) - 0.4 * crack)
    })
}

/// Weathered and neutral: the colour comes with the mesh.
fn stone() -> Canvas {
    let bends = [71, 72].map(|salt| Noise::new(salt, (6, 6)));
    let (cracks, clouds) = (Plates::new(73, (4, 4)), Cloud::new(76, (9, 9)));
    let (grain, pits) = (Noise::new(79, (160, 160)), Noise::new(80, (46, 46)));
    Canvas::paint(512, |at| {
        let (crack, own) = cracks.at(at + Vec2::from(bends.each_ref().map(|noise| noise.at(at))) * 0.08);
        let (clouds, grain) = (clouds.at(at), grain.at(at));
        let line = smooth(0.0, 0.045, crack);
        let pits = smooth(0.18, 0.40, pits.at(at));
        let tone = (0.42 + 0.30 * clouds + 0.14 * own + 0.18 * grain) * (0.35 + 0.65 * line) * (0.75 + 0.25 * pits);
        let height = line * (0.45 + 0.30 * clouds) * (0.8 + 0.2 * pits) + 0.12 * grain;
        texel(vec3(0.58, 0.59, 0.53) * tone, height)
    })
}

/// Mud with bubbles and puddles in which the water stands.
fn mud() -> Canvas {
    let mut rng = Rng::new(9, "mud");
    let (lumps, ripples) = (Cloud::new(81, (6, 6)), Noise::new(84, (34, 34)));
    let mut canvas = Canvas::paint(512, |at| {
        let ripples = ripples.at(at);
        let height = smooth(0.42, 0.68, lumps.at(at)) * (0.6 + 0.4 * ripples);
        let color = vec3(0.115, 0.082, 0.050).lerp(vec3(0.34, 0.245, 0.150), height);
        texel(color * (0.8 + 0.3 * ripples), height)
    });
    for _ in 0..60 {
        let size = rng.range(0.004, 0.014);
        canvas.stamp(vec2(rng.unit(), rng.unit()), Vec2::X, Vec2::splat(size), |at, below| {
            let round = 1.0 - at.length_squared();
            (round > 0.0).then(|| {
                texel(
                    Vec3::from_slice(&below[..3]) * (0.8 + 0.5 * round),
                    below[3] + 0.35 * round.sqrt(),
                )
            })
        });
    }
    canvas
}

/// Old paint, scratches and rust.
fn metal() -> Canvas {
    let (clouds, grain) = (Cloud::new(91, (7, 7)), Noise::new(94, (150, 150)));
    let (runs, scratches) = (Noise::new(95, (48, 5)), Noise::new(96, (90, 4)));
    Canvas::paint(512, |at| {
        let (clouds, grain, runs) = (clouds.at(at), grain.at(at), runs.at(at));
        let rust = smooth(0.40, 0.62, clouds + 0.18 * (runs - 0.5) + 0.15 * (grain - 0.5));
        let old = vec3(0.26, 0.105, 0.040).lerp(vec3(0.42, 0.200, 0.075), grain);
        let color = vec3(0.60, 0.58, 0.53).lerp(old, rust);
        let scratch = smooth(0.93, 0.98, scratches.at(vec2(at.x + 2.0 * at.y, at.y)));
        texel(
            color * (0.70 + 0.40 * grain) + scratch * 0.12,
            0.45 + 0.35 * rust * grain - 0.2 * scratch,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_has_all_its_smaller_versions() {
        for texture in Texture::ALL {
            let image = texture.paint();
            let size = image.size();
            let levels = image.texture_descriptor.mip_level_count;
            assert_eq!(levels, size.y.ilog2() + 1, "{texture:?}");
            let texels = (0..levels).map(|level| (size.x >> level).max(1) * (size.y >> level));
            assert_eq!(
                image.data.map(|data| data.len() as u32),
                Some(texels.sum::<u32>() * 4),
                "{texture:?}"
            );
        }
    }

    #[test]
    fn leaves_cover_enough_and_keep_it_in_the_distance() {
        for (index, picture) in [
            twig(1, 24, 0.155, 0.42, 0.0),
            fern(),
            broad(),
            grass(),
            twig(5, 13, 0.120, 0.44, 5.0),
        ]
        .into_iter()
        .enumerate()
        {
            let full = picture.coverage(1.0);
            assert!((0.2..0.75).contains(&full), "picture {index} covers {full}");
            let mut level = picture;
            while level.height > 16 {
                level = level.half();
                level.keep_coverage(full);
                assert!(
                    (level.coverage(1.0) - full).abs() < 0.08,
                    "picture {index} at {}",
                    level.height
                );
            }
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
