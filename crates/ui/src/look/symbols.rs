//! Symbols of heroes, weapons, powers and hints, and the soft grounds behind words, drawn once into a single image while the game starts, so
//! that all of them share one draw call.
//!
//! The next symbol: a value in [`Symbol`] and its strokes in [`strokes`], on a square of 24 x 24 with y down.

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use ts_core::{HeroId, PowerId, WeaponId};

use super::NIGHT;
use super::raster::Shape::{Area, Curve, Disc, Line, Ring};
use super::raster::Stroke::{self, Add, Cut, Twice};
use super::raster::coverage;

pub const ATLAS: Handle<Image> = uuid_handle!("5b0c7c0e-3f0b-4f6e-9a57-6d5f0b8c2a03");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    Hero(HeroId),
    Weapon(WeaponId),
    Power(PowerId),
    /// An ancient seed
    Seed,
    /// The company's sword between leaves
    Emblem,
    /// Points at a goal
    Marker,
    /// Standing stones with a light between them
    Altar,
    /// To the right. Turn it for the other directions.
    Chevron,
    /// Upwards. Turn it for the other directions.
    Arrow,
    /// Down at an enemy
    Aim,
    /// Somebody whom nobody sees is about to strike.
    Star,
    /// Part of a ring, to be turned
    Busy,
    Done,
    Failed,
    /// Somebody speaks.
    Talk,
    /// Linfa
    Flask,
    /// In flower: somebody can swing on it.
    Vine,
    Ladder,
    /// An open hand
    LetGo,
    /// The heart of the forest
    Heart,
    /// Somebody who darts away
    Dodge,
    Map,
    /// The page of a hero with his quests
    Sheet,
    Pause,
    /// A thumb leads the hero with it.
    Stick,
    /// A finger touches something once.
    Tap,
    /// A finger turns the view.
    Swipe,
}

const LAST: [Symbol; 24] = [
    Symbol::Seed,
    Symbol::Emblem,
    Symbol::Marker,
    Symbol::Altar,
    Symbol::Chevron,
    Symbol::Arrow,
    Symbol::Aim,
    Symbol::Star,
    Symbol::Busy,
    Symbol::Done,
    Symbol::Failed,
    Symbol::Talk,
    Symbol::Flask,
    Symbol::Vine,
    Symbol::Ladder,
    Symbol::LetGo,
    Symbol::Heart,
    Symbol::Dodge,
    Symbol::Map,
    Symbol::Sheet,
    Symbol::Pause,
    Symbol::Stick,
    Symbol::Tap,
    Symbol::Swipe,
];

/// Pixels of one symbol, and symbols in a row.
const CELL: usize = 96;
const COLUMNS: usize = 8;
/// Units around the square of 24 that stay empty, so that no symbol touches its neighbour.
const MARGIN: f32 = 1.0;

fn all() -> impl Iterator<Item = Symbol> {
    let heroes = HeroId::ALL.iter().map(|id| Symbol::Hero(*id));
    let weapons = WeaponId::ALL.iter().map(|id| Symbol::Weapon(*id));
    let powers = PowerId::ALL.iter().map(|id| Symbol::Power(*id));
    heroes.chain(weapons).chain(powers).chain(LAST)
}

/// The corner of a cell in the image.
fn corner(index: usize) -> Vec2 {
    Vec2::new((index % COLUMNS) as f32, (index / COLUMNS) as f32) * CELL as f32
}

impl Symbol {
    /// Where it is in the image.
    pub fn area(self) -> Rect {
        let corner = corner(all().position(|symbol| symbol == self).unwrap_or(0));
        Rect::from_corners(corner, corner + Vec2::splat(CELL as f32))
    }

    /// Units of the rim around it, which stays dark in every colour. Whatever has a dark ground of its own needs none.
    fn rim(self) -> f32 {
        match self {
            Self::Aim => 1.7,
            Self::Star => 1.4,
            _ => 0.0,
        }
    }
}

/// Where a soft ground is dark. It is gone at the opposite side, and the one in the middle at its left and right ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dark {
    Middle,
    Left,
    Right,
    Top,
    Bottom,
}

/// Share of the way from the darkest place to the end on which a soft ground is equally dark.
const EVEN: f32 = 0.4;
/// Pixels at the border of a cell that a soft ground leaves out: the outermost stay empty, the next ones keep them away.
const RIM: f32 = 2.0;
/// How bright a white wall looks behind a usual ground, and what the eye makes of light.
const DARKEST: f32 = 0.32;
const GAMMA: f32 = 2.2;

impl Dark {
    /// Where it is in the image: in the two cells after the symbols, of which one fades to the left and to the right and the other one to the
    /// top and to the bottom.
    fn area(self) -> Rect {
        let (from, middle, to) = (RIM, CELL as f32 / 2.0, CELL as f32 - RIM);
        let (cell, area) = match self {
            Self::Middle => (0, Rect::new(from, from, to, to)),
            Self::Left => (0, Rect::new(middle, from, to, to)),
            Self::Right => (0, Rect::new(from, from, middle, to)),
            Self::Top => (1, Rect::new(from, middle, to, to)),
            Self::Bottom => (1, Rect::new(from, from, to, middle)),
        };
        let corner = corner(all().count() + cell);
        Rect::from_corners(area.min + corner, area.max + corner)
    }
}

/// How dark a soft ground is at this pixel of its cell. `along` counts in the direction in which it fades.
fn softness(along: usize, beside: usize) -> f32 {
    if along.min(beside) == 0 || along.max(beside) == CELL - 1 {
        return 0.0;
    }
    let middle = CELL as f32 / 2.0;
    let way = (along as f32 + 0.5 - middle).abs() / (middle - RIM);
    let way = ((way - EVEN) / (1.0 - EVEN)).clamp(0.0, 1.0);
    // It is the brightness for the eye that begins and ends to rise as if nothing happened: in the dark the eye sees steps that are hardly
    // there in the numbers.
    let bright = DARKEST.lerp(1.0, way * way * (3.0 - 2.0 * way));
    (1.0 - bright.powf(GAMMA)) / (1.0 - DARKEST.powf(GAMMA))
}

/// The ground behind words that lie right on the picture of the game: as dark as `alpha`, and then gone without any edge, at every size of
/// the window. It fills its node with the padding.
///
/// A gradient of the engine would show where it begins, and a dark line at every stop between the first and the last: it paints the pixels on a
/// stop twice.
pub fn dark(at: Dark, alpha: f32) -> ImageNode {
    ImageNode {
        image: ATLAS,
        color: NIGHT.with_alpha(alpha),
        rect: Some(at.area()),
        image_mode: NodeImageMode::Stretch,
        visual_box: VisualBox::BorderBox,
        ..default()
    }
}

/// A picture of `size` in one colour. The pointer goes through.
pub fn symbol(symbol: Symbol, size: f32, color: Color) -> impl Bundle {
    (
        ImageNode {
            image: ATLAS,
            color,
            rect: Some(symbol.area()),
            ..default()
        },
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            ..default()
        },
        Pickable::IGNORE,
    )
}

pub fn atlas() -> Image {
    let count = all().count();
    let rows = (count + 2).div_ceil(COLUMNS);
    let width = COLUMNS * CELL;
    let mut pixels = [255_u8, 255, 255, 0].repeat(width * rows * CELL);
    // How much of its colour a pixel gets, and how much it covers.
    let mut paint = |index: usize, ink: &dyn Fn(usize, usize) -> (f32, f32)| {
        let corner = (index / COLUMNS * CELL) * width + index % COLUMNS * CELL;
        for y in 0..CELL {
            for x in 0..CELL {
                let first = (corner + y * width + x) * 4;
                let (color, alpha) = ink(x, y);
                pixels[first..first + 3].fill((color * 255.0) as u8);
                pixels[first + 3] = (alpha * 255.0) as u8;
            }
        }
    };
    let sharpness = CELL as f32 / (24.0 + 2.0 * MARGIN);
    for (index, symbol) in all().enumerate() {
        let (strokes, rim) = (strokes(symbol), symbol.rim());
        paint(index, &|x, y| {
            let at = (Vec2::new(x as f32, y as f32) + 0.5) / sharpness - MARGIN;
            let inside = coverage(strokes, at, sharpness, 0.0);
            if rim > 0.0 {
                (inside, coverage(strokes, at, sharpness, rim))
            } else {
                (1.0, inside)
            }
        });
    }
    paint(count, &|x, y| (1.0, softness(x, y)));
    paint(count + 1, &|x, y| (1.0, softness(y, x)));
    let size = Extent3d {
        width: width as u32,
        height: (rows * CELL) as u32,
        depth_or_array_layers: 1,
    };
    Image::new(
        size,
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

const BLADE: Stroke = Add(Area(&[(21.5, 2.5), (20.6, 6.8), (9.6, 17.8), (6.2, 14.4), (17.2, 3.4)]));
const BOLT: &[(f32, f32)] = &[
    (13.8, 4.2),
    (7.4, 13.2),
    (11.3, 13.2),
    (10.0, 20.0),
    (16.7, 10.6),
    (12.7, 10.6),
];

// A hand from below that points up with one finger, for whatever a finger does.
const FINGER: Stroke = Add(Line(&[(9.2, 9.4), (9.2, 18.0)], 3.1));
const FOLDED: [Stroke; 3] = [
    Add(Line(&[(12.9, 14.0), (12.9, 18.0)], 2.9)),
    Add(Line(&[(16.4, 14.8), (16.4, 18.4)], 2.8)),
    Add(Line(&[(19.7, 15.9), (19.7, 18.8)], 2.6)),
];
const PALM: Stroke = Add(Area(&[
    (7.7, 17.0),
    (20.9, 17.6),
    (20.9, 19.4),
    (19.0, 23.6),
    (10.6, 23.6),
    (7.4, 20.6),
]));
const THUMB: Stroke = Add(Line(&[(4.9, 16.2), (8.8, 20.8)], 2.9));

fn strokes(symbol: Symbol) -> &'static [Stroke] {
    match symbol {
        // An arrow that points up
        Symbol::Hero(HeroId::Ambra) => &[
            Add(Area(&[(12.0, 1.0), (18.0, 12.5), (12.0, 9.8), (6.0, 12.5)])),
            Add(Line(&[(12.0, 9.0), (12.0, 22.5)], 1.7)),
            Twice(Line(&[(12.0, 22.0), (7.6, 18.6)], 1.7)),
            Twice(Line(&[(12.0, 18.0), (7.6, 14.6)], 1.7)),
        ],
        // The head of a bull
        Symbol::Hero(HeroId::Toro) => &[
            Twice(Curve([(2.6, 2.8), (1.4, 9.0), (5.0, 10.6), (9.0, 10.2)], 2.8)),
            Add(Area(&[
                (7.4, 8.8),
                (16.6, 8.8),
                (16.4, 14.0),
                (14.6, 20.4),
                (12.0, 22.2),
                (9.4, 20.4),
                (7.6, 14.0),
            ])),
            Twice(Line(&[(7.6, 12.2), (4.0, 13.8)], 2.2)),
            Cut(Line(&[(9.4, 13.2), (10.6, 14.0)], 1.2), 0.0),
            Cut(Line(&[(14.6, 13.2), (13.4, 14.0)], 1.2), 0.0),
            Cut(Line(&[(11.0, 18.8), (13.0, 18.8)], 1.1), 0.0),
        ],
        // Waves
        Symbol::Hero(HeroId::Iara) => &[
            Add(Curve([(1.6, 8.6), (8.0, -1.0), (12.5, 15.0), (22.4, 5.0)], 2.3)),
            Add(Curve([(1.6, 14.4), (8.0, 4.8), (12.5, 20.8), (22.4, 10.8)], 2.3)),
            Add(Curve([(1.6, 20.2), (8.0, 10.6), (12.5, 26.6), (22.4, 16.6)], 2.3)),
        ],
        // A gear
        Symbol::Hero(HeroId::Zeno) => &[
            Add(Ring((12.0, 12.0), 5.9, 3.4)),
            Add(Line(&[(12.0, 5.0), (12.0, 2.6)], 3.6)),
            Add(Line(&[(12.0, 19.0), (12.0, 21.4)], 3.6)),
            Twice(Line(&[(5.0, 12.0), (2.6, 12.0)], 3.6)),
            Twice(Line(&[(7.0, 7.0), (5.3, 5.3)], 3.6)),
            Twice(Line(&[(7.0, 17.0), (5.3, 18.7)], 3.6)),
        ],
        Symbol::Weapon(WeaponId::ArcoDiOssidiana) => &[
            Add(Curve([(7.6, 1.8), (19.4, 6.4), (19.4, 17.6), (7.6, 22.2)], 1.9)),
            Add(Line(&[(7.6, 1.8), (4.4, 12.0), (7.6, 22.2)], 0.8)),
            Cut(Line(&[(4.4, 12.0), (19.0, 12.0)], 1.3), 0.8),
            Add(Line(&[(2.6, 12.0), (20.0, 12.0)], 1.3)),
            Add(Area(&[(23.6, 12.0), (18.4, 9.2), (19.6, 12.0), (18.4, 14.8)])),
        ],
        Symbol::Weapon(WeaponId::LameGemelle) => &[
            BLADE,
            Add(Line(&[(5.0, 13.4), (10.6, 19.0)], 1.7)),
            Add(Line(&[(6.6, 17.4), (3.2, 20.8)], 2.3)),
            Cut(
                Area(&[(2.5, 2.5), (3.4, 6.8), (14.4, 17.8), (17.8, 14.4), (6.8, 3.4)]),
                0.9,
            ),
            Add(Area(&[(2.5, 2.5), (3.4, 6.8), (14.4, 17.8), (17.8, 14.4), (6.8, 3.4)])),
            Add(Line(&[(19.0, 13.4), (13.4, 19.0)], 1.7)),
            Add(Line(&[(17.4, 17.4), (20.8, 20.8)], 2.3)),
        ],
        Symbol::Weapon(WeaponId::MartelloSismico) => &[
            Add(Line(&[(4.0, 21.4), (14.0, 9.8)], 2.4)),
            Cut(Area(&[(22.7, 9.6), (18.2, 14.8), (8.2, 6.2), (12.7, 1.0)]), 0.9),
            Add(Area(&[(22.7, 9.6), (18.2, 14.8), (8.2, 6.2), (12.7, 1.0)])),
            Cut(Line(&[(13.3, 10.4), (17.6, 5.4)], 0.9), 0.0),
            Add(Line(&[(20.6, 17.6), (21.8, 20.0)], 1.3)),
            Add(Line(&[(17.2, 18.4), (17.0, 21.2)], 1.3)),
        ],
        Symbol::Weapon(WeaponId::AsciaBipenne) => &[
            Twice(Area(&[
                (11.0, 7.2),
                (7.4, 5.6),
                (4.6, 2.2),
                (2.4, 5.6),
                (1.8, 9.0),
                (2.4, 12.4),
                (4.6, 15.8),
                (7.4, 12.4),
                (11.0, 10.8),
            ])),
            Cut(Line(&[(12.0, 2.0), (12.0, 22.6)], 2.0), 0.7),
            Add(Line(&[(12.0, 2.4), (12.0, 22.4)], 2.0)),
        ],
        Symbol::Weapon(WeaponId::BastoneDelleMaree) => &[
            Add(Line(&[(5.6, 22.4), (12.4, 10.0)], 2.0)),
            Add(Disc((15.2, 6.4), 3.1)),
            Add(Curve([(10.2, 10.6), (6.6, 2.4), (15.0, -2.4), (21.2, 3.6)], 1.7)),
            Add(Curve([(21.2, 3.6), (22.6, 7.0), (20.4, 11.6), (16.0, 12.2)], 1.5)),
            Add(Disc((19.0, 16.4), 1.5)),
            Add(Disc((15.2, 19.4), 1.0)),
        ],
        Symbol::Weapon(WeaponId::FalceDiLuna) => &[
            Add(Disc((12.6, 9.8), 8.8)),
            Cut(Disc((9.4, 13.2), 8.4), 0.0),
            Add(Line(&[(18.4, 15.0), (12.6, 22.6)], 2.2)),
        ],
        // A fist with sparks
        Symbol::Weapon(WeaponId::GuantoVoltaico) => &[
            Add(Area(&[
                (5.0, 9.8),
                (6.0, 8.8),
                (16.0, 8.8),
                (17.0, 9.8),
                (17.0, 16.6),
                (5.0, 16.6),
            ])),
            Add(Line(&[(17.0, 12.0), (19.4, 14.0), (16.4, 16.0)], 2.4)),
            Cut(Line(&[(8.0, 8.0), (8.0, 12.8)], 0.8), 0.0),
            Cut(Line(&[(11.0, 8.0), (11.0, 12.8)], 0.8), 0.0),
            Cut(Line(&[(14.0, 8.0), (14.0, 12.8)], 0.8), 0.0),
            Add(Area(&[(6.0, 18.0), (16.4, 18.0), (17.6, 22.8), (4.8, 22.8)])),
            Add(Line(&[(12.4, 0.8), (9.6, 3.6), (12.6, 4.0), (10.4, 6.8)], 1.2)),
            Add(Line(&[(4.6, 2.6), (3.6, 5.0), (5.4, 5.4), (4.4, 7.4)], 1.0)),
            Add(Line(&[(19.4, 2.8), (18.0, 5.0), (20.2, 5.6), (18.8, 7.8)], 1.0)),
        ],
        Symbol::Weapon(WeaponId::BalestraARampino) => &[
            Add(Line(&[(12.0, 6.0), (12.0, 22.6)], 2.4)),
            Add(Curve([(2.0, 11.6), (5.0, 5.4), (19.0, 5.4), (22.0, 11.6)], 1.9)),
            Add(Line(&[(2.0, 11.6), (12.0, 16.0), (22.0, 11.6)], 0.8)),
            Add(Area(&[(12.0, 0.4), (9.6, 5.2), (14.4, 5.2)])),
            Twice(Curve([(12.0, 4.6), (9.6, 5.0), (7.6, 4.0), (7.2, 1.6)], 1.2)),
        ],
        // Thorns come down on a circle
        Symbol::Power(PowerId::PioggiaDiSpine) => &[
            Add(Area(&[(9.8, 0.8), (12.0, 2.2), (6.0, 11.6)])),
            Add(Area(&[(16.4, 1.6), (18.6, 3.0), (12.0, 14.6)])),
            Add(Area(&[(21.2, 5.4), (23.2, 6.8), (17.6, 16.0)])),
            Add(Area(&[(5.4, 5.4), (7.2, 6.6), (2.6, 14.0)])),
            Add(Curve([(1.8, 18.4), (4.6, 23.6), (19.4, 23.6), (22.2, 18.4)], 1.6)),
            Add(Curve([(6.0, 17.8), (8.0, 20.4), (16.0, 20.4), (18.0, 17.8)], 1.2)),
        ],
        // The paw of a jaguar
        Symbol::Power(PowerId::BalzoDelGiaguaro) => &[
            Add(Disc((12.0, 15.6), 4.2)),
            Twice(Disc((8.8, 18.0), 2.8)),
            Add(Line(&[(9.0, 19.4), (15.0, 19.4)], 2.8)),
            Twice(Disc((4.2, 11.8), 2.3)),
            Twice(Disc((8.8, 7.2), 2.5)),
            Twice(Area(&[(7.4, 4.6), (9.8, 4.2), (8.0, 0.8)])),
            Twice(Area(&[(2.6, 9.6), (4.8, 8.8), (2.4, 5.8)])),
        ],
        // The ground breaks and waves run outwards
        Symbol::Power(PowerId::ScossaTellurica) => &[
            Add(Ring((12.0, 17.6), 6.0, 1.8)),
            Add(Ring((12.0, 17.6), 10.4, 1.8)),
            Cut(Area(&[(-2.0, 16.6), (26.0, 16.6), (26.0, 30.0), (-2.0, 30.0)]), 0.0),
            Add(Line(&[(1.6, 18.4), (22.4, 18.4)], 1.8)),
            Add(Area(&[(12.0, 9.2), (14.8, 16.8), (9.2, 16.8)])),
            Add(Line(&[(12.0, 18.4), (10.2, 20.4), (13.2, 21.4), (12.0, 23.4)], 1.4)),
            Twice(Line(&[(6.4, 18.4), (4.8, 21.8)], 1.4)),
        ],
        // A shield of bark
        Symbol::Power(PowerId::CortecciaDiFerro) => &[
            Add(Area(&[
                (12.0, 1.0),
                (21.0, 4.4),
                (20.8, 12.0),
                (18.0, 18.0),
                (12.0, 23.2),
                (6.0, 18.0),
                (3.2, 12.0),
                (3.0, 4.4),
            ])),
            Cut(Curve([(8.0, 5.4), (6.4, 9.0), (9.4, 12.0), (8.2, 16.8)], 1.1), 0.0),
            Cut(Curve([(12.2, 4.2), (10.6, 9.0), (13.8, 14.0), (12.0, 20.0)], 1.1), 0.0),
            Cut(Curve([(16.4, 5.4), (15.0, 9.0), (17.6, 12.0), (15.8, 16.8)], 1.1), 0.0),
        ],
        // A drop that heals
        Symbol::Power(PowerId::MareaCurativa) => &[
            Add(Disc((12.0, 15.0), 7.8)),
            Add(Area(&[(12.0, 0.4), (18.4, 10.6), (5.6, 10.6)])),
            Cut(Line(&[(12.0, 11.4), (12.0, 18.8)], 2.3), 0.0),
            Cut(Line(&[(8.3, 15.1), (15.7, 15.1)], 2.3), 0.0),
        ],
        // A serpent
        Symbol::Power(PowerId::SpiritoDellAnaconda) => &[
            Add(Curve([(2.4, 20.4), (10.0, 25.0), (22.0, 20.4), (13.0, 14.0)], 3.0)),
            Add(Curve([(13.0, 14.0), (4.0, 8.6), (7.0, 2.2), (16.0, 4.6)], 3.4)),
            Add(Area(&[(14.6, 1.6), (18.8, 1.8), (22.8, 5.4), (18.8, 8.4), (14.8, 7.6)])),
            Cut(Disc((18.2, 4.2), 0.9), 0.0),
            Add(Line(&[(22.0, 6.0), (23.6, 7.8)], 0.8)),
        ],
        Symbol::Power(PowerId::ImpulsoEmp) => &[
            Add(Ring((12.0, 12.0), 10.2, 1.7)),
            Cut(Area(BOLT), 1.4),
            Add(Area(BOLT)),
        ],
        // Fireflies
        Symbol::Power(PowerId::SciameDiLucciole) => &[
            Add(Disc((11.8, 12.4), 2.7)),
            Add(Ring((11.8, 12.4), 5.0, 0.9)),
            Add(Disc((4.6, 5.6), 1.7)),
            Add(Ring((4.6, 5.6), 3.4, 0.7)),
            Add(Disc((19.0, 5.2), 1.9)),
            Add(Ring((19.0, 5.2), 3.7, 0.7)),
            Add(Disc((4.8, 19.0), 1.5)),
            Add(Disc((19.0, 19.2), 1.8)),
            Add(Ring((19.0, 19.2), 3.5, 0.7)),
            Add(Disc((11.8, 21.6), 1.0)),
            Add(Disc((11.4, 2.6), 0.9)),
        ],
        Symbol::Seed => &[
            Add(Area(&[
                (12.0, 5.4),
                (15.0, 7.4),
                (17.2, 10.4),
                (18.0, 13.8),
                (17.2, 17.2),
                (15.0, 20.6),
                (12.0, 23.0),
                (9.0, 20.6),
                (6.8, 17.2),
                (6.0, 13.8),
                (6.8, 10.4),
                (9.0, 7.4),
            ])),
            Cut(Curve([(12.0, 8.6), (9.6, 12.4), (14.4, 15.6), (12.0, 19.8)], 1.2), 0.0),
            Add(Curve([(12.0, 6.0), (11.8, 3.2), (13.4, 1.4), (16.6, 1.2)], 1.5)),
        ],
        Symbol::Emblem => &[
            Add(Area(&[
                (10.4, 8.4),
                (13.6, 8.4),
                (13.6, 19.4),
                (12.0, 23.4),
                (10.4, 19.4),
            ])),
            Cut(Line(&[(12.0, 9.8), (12.0, 19.6)], 0.5), 0.0),
            Add(Line(&[(7.6, 7.6), (16.4, 7.6)], 1.7)),
            Add(Line(&[(12.0, 7.0), (12.0, 3.4)], 1.9)),
            Add(Disc((12.0, 2.2), 1.5)),
            Twice(Curve([(9.4, 21.0), (3.6, 19.4), (1.8, 13.0), (4.6, 7.4)], 1.0)),
            Twice(Area(&[(4.6, 7.4), (2.6, 5.4), (3.0, 2.4), (5.6, 4.4)])),
            Twice(Area(&[(2.8, 12.4), (0.4, 11.4), (-0.6, 8.6), (2.4, 9.4)])),
            Twice(Area(&[(3.0, 12.0), (5.4, 10.6), (7.6, 11.8), (5.2, 13.4)])),
            Twice(Area(&[(4.2, 16.8), (1.6, 16.8), (-0.2, 14.6), (2.8, 14.2)])),
            Twice(Area(&[(4.6, 17.0), (6.4, 14.8), (8.8, 15.4), (7.2, 17.8)])),
        ],
        Symbol::Marker => &[Add(Area(&[(12.0, 2.0), (19.0, 12.0), (12.0, 22.0), (5.0, 12.0)]))],
        Symbol::Altar => &[
            Twice(Area(&[(2.6, 20.0), (2.2, 10.6), (4.2, 8.0), (7.2, 9.4), (7.4, 20.0)])),
            Add(Area(&[
                (9.6, 20.0),
                (9.4, 14.6),
                (12.0, 13.2),
                (14.6, 14.6),
                (14.4, 20.0),
            ])),
            Add(Line(&[(1.4, 21.8), (22.6, 21.8)], 1.6)),
            Add(Disc((12.0, 7.4), 2.4)),
            Add(Line(&[(12.0, 1.4), (12.0, 3.2)], 1.4)),
            Twice(Line(&[(7.0, 3.4), (8.2, 4.4)], 1.4)),
        ],
        Symbol::Chevron => &[Add(Line(&[(8.4, 4.6), (15.8, 12.0), (8.4, 19.4)], 2.8))],
        Symbol::Arrow => &[
            Add(Area(&[(12.0, 1.0), (20.4, 11.6), (3.6, 11.6)])),
            Add(Line(&[(12.0, 11.0), (12.0, 20.0)], 5.4)),
        ],
        Symbol::Aim => &[Add(Line(&[(4.8, 7.4), (12.0, 15.6), (19.2, 7.4)], 5.2))],
        // Four long and four short rays, as in the forest
        Symbol::Star => &[Add(Area(&[
            (12.0, 2.4),
            (13.1, 9.3),
            (15.5, 8.5),
            (14.7, 10.9),
            (21.6, 12.0),
            (14.7, 13.1),
            (15.5, 15.5),
            (13.1, 14.7),
            (12.0, 21.6),
            (10.9, 14.7),
            (8.5, 15.5),
            (9.3, 13.1),
            (2.4, 12.0),
            (9.3, 10.9),
            (8.5, 8.5),
            (10.9, 9.3),
        ]))],
        Symbol::Busy => &[
            Add(Ring((12.0, 12.0), 9.0, 2.6)),
            Cut(Area(&[(12.0, 12.0), (12.0, -4.0), (30.0, -4.0), (30.0, 12.0)]), 0.0),
        ],
        Symbol::Done => &[Add(Line(&[(4.6, 12.8), (10.0, 18.0), (19.6, 6.4)], 2.8))],
        Symbol::Failed => &[
            Add(Line(&[(12.0, 3.6), (12.0, 14.4)], 3.0)),
            Add(Disc((12.0, 19.6), 1.9)),
        ],
        // A bubble with three dots
        Symbol::Talk => &[
            Add(Area(&[
                (4.6, 3.2),
                (19.4, 3.2),
                (22.4, 6.2),
                (22.4, 13.6),
                (19.4, 16.6),
                (12.4, 16.6),
                (6.6, 22.4),
                (7.2, 16.6),
                (4.6, 16.6),
                (1.6, 13.6),
                (1.6, 6.2),
            ])),
            Cut(Disc((7.2, 9.9), 1.5), 0.0),
            Cut(Disc((12.0, 9.9), 1.5), 0.0),
            Cut(Disc((16.8, 9.9), 1.5), 0.0),
        ],
        // A round bottle, half full
        Symbol::Flask => &[
            Add(Disc((12.0, 15.0), 5.4)),
            Cut(Area(&[(4.0, 6.0), (20.0, 6.0), (20.0, 13.2), (4.0, 13.2)]), 0.0),
            Add(Ring((12.0, 15.0), 7.2, 1.7)),
            Cut(Area(&[(10.2, 5.0), (13.8, 5.0), (13.8, 10.0), (10.2, 10.0)]), 0.0),
            Twice(Line(&[(9.4, 8.4), (9.4, 4.4)], 1.7)),
            Add(Line(&[(8.0, 2.6), (16.0, 2.6)], 2.4)),
        ],
        Symbol::Vine => &[
            Add(Curve([(14.6, 0.6), (8.4, 5.4), (16.0, 9.6), (12.0, 14.4)], 2.2)),
            Add(Area(&[
                (11.6, 5.2),
                (8.6, 7.4),
                (4.6, 6.8),
                (2.2, 3.6),
                (6.4, 2.4),
                (9.6, 3.4),
            ])),
            Add(Area(&[
                (13.4, 8.8),
                (15.6, 6.4),
                (19.4, 6.0),
                (22.4, 8.2),
                (18.8, 10.4),
                (15.4, 10.6),
            ])),
            Cut(Disc((12.0, 17.6), 5.6), 0.0),
            Add(Disc((12.0, 14.5), 2.25)),
            Twice(Disc((8.95, 16.7), 2.25)),
            Twice(Disc((10.1, 20.3), 2.25)),
            Cut(Disc((12.0, 17.7), 1.5), 0.0),
        ],
        Symbol::Ladder => &[
            Twice(Curve([(6.4, 0.8), (8.0, 8.0), (4.8, 16.0), (6.4, 23.2)], 2.1)),
            Add(Line(&[(6.4, 4.4), (17.6, 4.4)], 1.8)),
            Add(Line(&[(6.4, 9.5), (17.6, 9.5)], 1.8)),
            Add(Line(&[(6.4, 14.6), (17.6, 14.6)], 1.8)),
            Add(Line(&[(6.4, 19.7), (17.6, 19.7)], 1.8)),
        ],
        Symbol::LetGo => &[
            Add(Line(&[(8.9, 13.6), (6.5, 5.6)], 2.7)),
            Add(Line(&[(11.4, 13.0), (10.6, 2.6)], 2.7)),
            Add(Line(&[(14.0, 13.0), (14.9, 3.2)], 2.7)),
            Add(Line(&[(16.3, 14.2), (18.9, 6.9)], 2.5)),
            Add(Area(&[
                (7.5, 12.6),
                (17.6, 13.2),
                (17.2, 18.4),
                (15.0, 23.4),
                (9.8, 23.4),
                (7.6, 20.0),
            ])),
            Add(Line(&[(3.4, 13.4), (8.8, 19.4)], 2.9)),
        ],
        // It has the veins of a leaf.
        Symbol::Heart => &[
            Twice(Disc((7.3, 7.6), 5.5)),
            Add(Area(&[
                (3.0, 11.0),
                (12.0, 22.6),
                (21.0, 11.0),
                (16.7, 7.6),
                (12.0, 7.2),
                (7.3, 7.6),
            ])),
            Cut(Line(&[(12.0, 9.0), (12.0, 18.6)], 1.2), 0.0),
            Cut(Line(&[(12.0, 13.2), (8.4, 9.6)], 1.1), 0.0),
            Cut(Line(&[(12.0, 13.2), (15.6, 9.6)], 1.1), 0.0),
            Cut(Line(&[(12.0, 17.0), (9.4, 14.4)], 1.1), 0.0),
            Cut(Line(&[(12.0, 17.0), (14.6, 14.4)], 1.1), 0.0),
        ],
        Symbol::Dodge => &[
            Add(Disc((17.4, 4.6), 2.7)),
            Add(Line(&[(14.6, 8.8), (10.6, 14.2)], 3.7)),
            Add(Line(&[(10.6, 14.4), (15.2, 16.8), (13.6, 22.2)], 2.6)),
            Add(Line(&[(10.4, 14.6), (7.4, 18.8), (2.6, 19.8)], 2.6)),
            Add(Line(&[(14.8, 8.4), (18.0, 12.0), (21.6, 10.8)], 2.1)),
            Add(Line(&[(14.0, 8.0), (9.4, 6.6), (7.0, 9.6)], 2.1)),
            Add(Line(&[(1.6, 4.4), (6.4, 4.4)], 1.5)),
            Add(Line(&[(0.9, 9.2), (3.9, 9.2)], 1.5)),
            Add(Line(&[(1.6, 14.0), (5.4, 14.0)], 1.5)),
        ],
        // Folded twice, with a way to a cross
        Symbol::Map => &[
            Add(Area(&[(1.4, 5.0), (8.1, 2.2), (8.1, 19.2), (1.4, 22.0)])),
            Add(Area(&[(9.0, 2.2), (15.0, 5.0), (15.0, 22.0), (9.0, 19.2)])),
            Add(Area(&[(15.9, 5.0), (22.6, 2.2), (22.6, 19.2), (15.9, 22.0)])),
            Cut(Line(&[(3.6, 16.6), (5.8, 14.6)], 1.4), 0.0),
            Cut(Line(&[(10.6, 11.6), (13.2, 12.8)], 1.4), 0.0),
            Cut(Line(&[(17.5, 7.8), (20.9, 11.2)], 1.4), 0.0),
            Cut(Line(&[(20.9, 7.8), (17.5, 11.2)], 1.4), 0.0),
        ],
        Symbol::Sheet => &[
            Add(Area(&[(4.0, 1.4), (15.4, 1.4), (20.0, 6.0), (20.0, 22.6), (4.0, 22.6)])),
            Cut(Disc((11.4, 6.6), 2.4), 0.0),
            Cut(
                Area(&[
                    (6.8, 13.2),
                    (7.6, 10.8),
                    (9.6, 9.9),
                    (13.2, 9.9),
                    (15.2, 10.8),
                    (16.0, 13.2),
                ]),
                0.0,
            ),
            Cut(Line(&[(7.4, 16.4), (16.6, 16.4)], 1.4), 0.0),
            Cut(Line(&[(7.4, 19.6), (13.4, 19.6)], 1.4), 0.0),
        ],
        Symbol::Pause => &[Twice(Line(&[(7.7, 5.0), (7.7, 19.0)], 4.6))],
        Symbol::Stick => &[
            Add(Ring((12.0, 12.0), 10.4, 1.5)),
            Add(Disc((12.0, 12.0), 4.0)),
            Add(Area(&[(12.0, 3.0), (14.2, 6.0), (9.8, 6.0)])),
            Add(Area(&[(12.0, 21.0), (14.2, 18.0), (9.8, 18.0)])),
            Twice(Area(&[(3.0, 12.0), (6.0, 9.8), (6.0, 14.2)])),
        ],
        Symbol::Tap => &[
            Add(Ring((9.2, 9.4), 5.0, 1.4)),
            Add(Ring((9.2, 9.4), 8.2, 1.4)),
            Cut(Area(&[(-2.0, 9.0), (26.0, 9.0), (26.0, 30.0), (-2.0, 30.0)]), 0.0),
            FINGER,
            FOLDED[0],
            FOLDED[1],
            FOLDED[2],
            PALM,
            THUMB,
        ],
        Symbol::Swipe => &[
            Add(Line(&[(2.4, 3.6), (21.6, 3.6)], 1.7)),
            Twice(Line(&[(5.0, 1.0), (2.4, 3.6), (5.0, 6.2)], 1.7)),
            FINGER,
            FOLDED[0],
            FOLDED[1],
            FOLDED[2],
            PALM,
            THUMB,
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dark up to its end, without any step that the eye could find, and clean at its borders.
    #[test]
    fn a_soft_ground_has_no_edges() {
        let image = atlas();
        let data = image.data.as_ref().expect("the image is in memory");
        let alpha = |at: Vec2| i32::from(data[(at.y as usize * COLUMNS * CELL + at.x as usize) * 4 + 3]);
        let sides = [
            (Dark::Left, Vec2::X),
            (Dark::Right, Vec2::NEG_X),
            (Dark::Top, Vec2::Y),
            (Dark::Bottom, Vec2::NEG_Y),
        ];
        for (dark, way) in sides {
            let area = dark.area();
            let half = way * area.half_size();
            for beside in [-0.99, -0.5, 0.0, 0.5, 0.99] {
                let from = area.center() - half + way.perp() * area.half_size() * beside;
                let steps = (2.0 * half.length()) as i32;
                let line: Vec<i32> = (0..steps).map(|step| alpha(from + way * (step as f32 + 0.5))).collect();
                assert_eq!((line[0], line.last()), (255, Some(&0)), "{dark:?} {line:?}");
                let falls = line.windows(2).map(|pair| pair[0] - pair[1]);
                let falls: Vec<i32> = falls.collect();
                assert!(falls.iter().all(|fall| (0..=17).contains(fall)), "{dark:?} {line:?}");
                // A straight ramp would begin and end with a jump of 9: the eye finds an edge there.
                assert!(
                    falls.windows(2).all(|pair| (pair[0] - pair[1]).abs() <= 5),
                    "{dark:?}: {falls:?}"
                );
            }
        }
        let [left, right, middle] = [Dark::Left, Dark::Right, Dark::Middle].map(Dark::area);
        assert_eq!((right.min, right.max.x, left.max), (middle.min, left.min.x, middle.max));
    }

    /// Between bright leaves only the rim shows where a red arrow ends.
    #[test]
    fn the_arrow_at_an_enemy_has_a_dark_rim_all_around() {
        let image = atlas();
        let data = image.data.as_ref().expect("the image is in memory");
        let corner = Symbol::Aim.area().min.as_uvec2();
        // Down through the middle, from the free air into the notch and out at the tip.
        let line = (0..CELL).map(|y| {
            let first = ((corner.y as usize + y) * COLUMNS * CELL + corner.x as usize + CELL / 2) * 4;
            (data[first], data[first + 3])
        });
        let covered: Vec<u8> = line
            .filter(|(_, alpha)| *alpha == 255)
            .map(|(color, _)| color)
            .collect();
        let is_bright = |color: &u8| *color == 255;
        let (first, last) = (covered.iter().position(is_bright), covered.iter().rposition(is_bright));
        let (first, last) = (first.expect("it has a colour"), last.expect("it has a colour"));
        assert!(first >= 5 && covered.len() - last > 5, "{covered:?}");
        assert!(last - first > 15, "it is thin: {covered:?}");
    }

    #[test]
    fn every_symbol_has_its_own_picture_and_keeps_away_from_its_neighbours() {
        let image = atlas();
        let data = image.data.as_ref().expect("the image is in memory");
        let width = COLUMNS * CELL;
        let alpha = |x: usize, y: usize| data[(y * width + x) * 4 + 3];
        for symbol in all() {
            let area = symbol.area().as_urect();
            let (left, top) = (area.min.x as usize, area.min.y as usize);
            let inked = (0..CELL * CELL)
                .filter(|at| alpha(left + at % CELL, top + at / CELL) > 128)
                .count();
            assert!(inked > CELL * CELL / 20, "{symbol:?} is nearly empty");
            for at in 0..CELL {
                let border = [(at, 0), (at, CELL - 1), (0, at), (CELL - 1, at)];
                assert!(
                    border.iter().all(|(x, y)| alpha(left + x, top + y) == 0),
                    "{symbol:?} touches its neighbour"
                );
            }
        }
    }
}
