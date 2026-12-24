//! The surface of floods and streams, and what gets wet in them. Until the surface has a layer of its own it is made of [`Layer::Mud`]: brown
//! water that lies in the same squares as the ground below it, so that both meet exactly at the shore, near and far.

use glam::{IVec2, Vec2, Vec3, vec2, vec3};
use ts_worldgen::{CELL, Land, Level, noise, smooth};

use crate::draw::{Layer, Parts, Pen};
use crate::geometry::{Geometry, tint};

/// Whether a cell has water to be drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Wet {
    #[default]
    Dry,
    /// Water that stands, wide enough for any squares.
    Wide,
    /// A stream. In large squares it would break up into puddles.
    Narrow,
}

impl Wet {
    /// Looks at every sample of the ground of a cell. The number is the height up to which something there can be wet.
    pub fn of(land: &Land, cell: IVec2) -> (Self, f32) {
        const SIDE: usize = CELL as usize + 1;
        let corner = land.grid.cell_center(cell) - 0.5 * CELL;
        let (mut wet, mut damp) = (Self::Dry, f32::MIN);
        // Most cells are far from any water, and the generator knows them.
        for index in 0..SIDE * SIDE {
            let at = corner + vec2((index % SIDE) as f32, (index / SIDE) as f32);
            let water = land.water(at);
            if land.dryness(land.on(at)) < 1.0 {
                let level = water.map_or(f32::MIN, |water| water.level);
                damp = damp.max(level.max(land.height(at.x, at.y)) + SPLASH);
            }
            if let Some(water) = water.filter(|water| water.depth > 0.0)
                && wet != Self::Narrow
            {
                wet = if water.flow == Vec2::ZERO {
                    Self::Wide
                } else {
                    Self::Narrow
                };
            }
        }
        (wet, damp)
    }

    /// Squares per side of a cell, for the ground and the water on it, at a level that draws so many otherwise.
    pub fn quads(self, quads: usize) -> usize {
        /// Squares of 2 m: narrower than any stream.
        const LEAST: usize = 7;
        if self == Self::Narrow { quads.max(LEAST) } else { quads }
    }
}

/// Where the water has no level any more, behind its banks, the surface ends so far below the ground at least, in metres.
const HIDDEN: f32 = 0.04;
/// So far above the water and the wet ground beside it everything is dry, see [`Land::dryness`].
const SPLASH: f32 = 0.5;

impl Pen<'_> {
    /// Writes into the colours of all that is solid how dry it is, as alpha: from 0 in the water to 255. `starts` says how many corners and
    /// indices every layer had before the last step.
    pub(crate) fn soak(&self, starts: [(usize, usize); Layer::ALL.len()], parts: &mut Parts) {
        let solid = Layer::ALL.into_iter().zip(starts);
        for (layer, (count, _)) in solid.filter(|(layer, _)| !matches!(layer, Layer::Foliage | Layer::Mud)) {
            let geometry = parts.at(layer);
            let corners = geometry.positions[count..].iter().zip(&mut geometry.colors[count..]);
            for (position, color) in corners {
                let at = geometry.origin + Vec3::from(*position);
                if at.y < self.cell.damp {
                    color[3] = (255.0 * self.forest.land.dryness(at)) as u8;
                }
            }
        }
    }

    /// The water over some rows of the squares of the ground, of which a side has `quads`. Every triangle that is wet at one of its corners is
    /// covered. At the dry ones the surface goes on below the ground.
    pub(crate) fn water(&self, rows: std::ops::Range<usize>, quads: usize, geometry: &mut Geometry) {
        /// The corners of one row of squares, as far as somebody has needed them.
        type Row = [Option<u32>; Level::MOST_GROUND + 1];
        let mut known: [Row; 2] = [[None; Level::MOST_GROUND + 1]; 2];
        let width = CELL / quads as f32;
        let place = |[column, row]: [usize; 2]| self.center - 0.5 * CELL + vec2(column as f32, row as f32) * width;
        let is_wet = |corner: [usize; 2]| {
            let water = self.forest.land.water(place(corner));
            water.is_some_and(|water| water.depth > 0.0)
        };
        for row in rows {
            // The lower side of the row before is the upper one of this row.
            known = [known[1], [None; Level::MOST_GROUND + 1]];
            for column in 0..quads {
                let [a, b, c, d] = [
                    [column, row],
                    [column + 1, row],
                    [column, row + 1],
                    [column + 1, row + 1],
                ];
                // Split like the ground.
                for triangle in [[a, c, b], [b, c, d]] {
                    if !triangle.into_iter().any(is_wet) {
                        continue;
                    }
                    for corner in triangle {
                        let vertex = &mut known[corner[1] - row][corner[0]];
                        let index = *vertex.get_or_insert_with(|| self.surface(place(corner), width, geometry));
                        geometry.indices.push(index);
                    }
                }
            }
        }
    }

    /// One corner of the surface, in or beside the water. The next corners are `width` away.
    fn surface(&self, at: Vec2, width: f32, geometry: &mut Geometry) -> u32 {
        let land = &self.forest.land;
        let seed = land.data.seed;
        let water = land.water(at);
        // The water has a level also a little beyond its shore, where the ground is higher. Only large squares reach farther: there it is the
        // lowest one around, or else the ground, which may be lower than the water behind its bank.
        let height = water.map(|water| water.level).unwrap_or_else(|| {
            let around = (0..9).map(|index| at + (vec2((index % 3) as f32, (index / 3) as f32) - 1.0) * width);
            let wet = around.filter_map(|at| land.water(at)).filter(|water| water.depth > 0.0);
            wet.map(|water| water.level)
                .fold(land.height(at.x, at.y) - HIDDEN, f32::min)
        });
        let depth = water.map_or(0.0, |water| water.depth);
        // Small waves that never stand still in the light, and brown water in which one does not see far.
        let slope = |salt: u64| 0.05 * noise(seed ^ salt, at.x / 1.1, at.y / 1.1);
        let normal = vec3(slope(25), 1.0, slope(26)).normalize();
        let deep = smooth(0.0, 0.6, depth);
        let color = vec3(0.34, 0.28, 0.18).lerp(vec3(0.20, 0.185, 0.115), deep);
        let shade = 0.74 + 0.12 * noise(seed ^ 27, at.x / 6.0, at.y / 6.0);
        geometry.vertex(vec3(at.x, height, at.y), normal, at / 3.5, tint(color, shade))
    }
}
