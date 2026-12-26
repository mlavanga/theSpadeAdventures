//! The surface of floods and streams, and what gets wet in them. The surface lies in the same squares as the ground below it, so that both meet
//! exactly at the shore, near and far.
//!
//! Its shader (`surface.wesl` of `ts_materials`) knows neither the ground nor the current. The corners of the surface tell it both:
//! - The alpha of the colour is the depth, from [`LEAST`] metres on over [`RANGE`] metres. On land it is less than nothing.
//! - The colour is that of the ground at the same corner, for the bottom that shines through.
//! - The normal leans with the current: by [`LEAN`] for every metre per second.
//! - At the coarsest level it lies in the mesh of the ground. The shader knows it by its place in the picture of the ground: [`OPEN`] pictures farther
//!   to the right, where no ground is.

use glam::{IVec2, Vec2, Vec3, vec2, vec3};
use ts_worldgen::{CELL, Land, Level, smooth};

use crate::draw::{Layer, Parts, Pen};
use crate::geometry::{Geometry, Tint, tint};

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
/// The depth in metres that alpha 0 stands for, and by how much alpha 255 is more. The highest bank and the deepest flood lie between them.
const LEAST: f32 = -0.85;
const RANGE: f32 = 1.785;
/// How much the normal leans for every metre per second.
const LEAN: f32 = 0.1;
/// By so many pictures the coarsest level is moved to the right in the picture of the ground.
const OPEN: f32 = 4096.0;
/// So far above the water and the wet ground beside it everything is dry, see [`Land::dryness`].
const SPLASH: f32 = 0.5;

impl Pen<'_> {
    /// Writes into the colours of all that is solid how dry it is, as alpha: from 0 in the water to 255. `starts` says how many corners and
    /// indices every layer had before the last step.
    pub(crate) fn soak(&self, starts: [(usize, usize); Layer::ALL.len()], parts: &mut Parts) {
        self.show_bottom(starts[Layer::Ground as usize].0, parts);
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

    /// Gives the water of the last step the colours of the ground below it, which had `first` corners before.
    fn show_bottom(&self, first: usize, parts: &mut Parts) {
        let quads = self.cell.wet.quads(self.level.ground);
        // A strip of the ground begins with all its corners, row by row.
        let ground = &parts.get(Layer::Ground).colors[first..];
        let (Some(start), row) = (parts.get(Layer::Ground).positions.get(first), quads + 1) else {
            return;
        };
        let (start, width) = (vec2(start[0], start[2]), CELL / quads as f32);
        let below = |position: &[f32; 3]| {
            let place = ((vec2(position[0], position[2]) - start) / width).round();
            ground.get(place.y as usize * row + place.x as usize).copied()
        };
        let water = parts.water();
        let bare = water
            .colors
            .iter()
            .rposition(|color| !is_bare(color))
            .map_or(0, |last| last + 1);
        let colors: Vec<Option<Tint>> = water.positions[bare..].iter().map(below).collect();
        for (color, below) in parts.water_at().colors[bare..].iter_mut().zip(colors) {
            if let Some([red, green, blue, _]) = below {
                *color = [red.max(1), green, blue, color[3]];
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
        let water = land.water(at);
        let ground = land.height(at.x, at.y);
        // The water has a level also a little beyond its shore, where the ground is higher. Only large squares reach farther: there it is the
        // lowest one around, or else the ground, which may be lower than the water behind its bank.
        let height = water.map(|water| water.level).unwrap_or_else(|| {
            let around = (0..9).map(|index| at + (vec2((index % 3) as f32, (index / 3) as f32) - 1.0) * width);
            let wet = around.filter_map(|at| land.water(at)).filter(|water| water.depth > 0.0);
            wet.map(|water| water.level).fold(ground - HIDDEN, f32::min)
        });
        let depth = height - ground;
        let flow = LEAN * water.map_or(Vec2::ZERO, |water| water.flow);
        let normal = vec3(flow.x, 1.0, flow.y).normalize();
        let mut uv = at / 3.5;
        let mut color = BARE;
        if self.far >= 2 {
            // Nobody sees the bottom from there.
            uv.x += OPEN;
            let deep = smooth(0.0, 0.5, depth);
            color = tint(
                vec3(0.30, 0.24, 0.13).lerp(vec3(0.17, 0.16, 0.075), deep),
                self.forest.light_below(at),
            );
        }
        color[3] = ((depth - LEAST) / RANGE * 255.0).round().clamp(0.0, 255.0) as u8;
        geometry.vertex(vec3(at.x, height, at.y), normal, uv, color)
    }
}

/// A corner of the water that has not got its colour yet: no ground is as black as this.
const BARE: Tint = [0; 4];

fn is_bare(color: &Tint) -> bool {
    color[..3] == BARE[..3]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use ts_worldgen::WorldData;

    use super::*;
    use crate::{Forest, STEPS};

    fn depth_of(color: Tint) -> f32 {
        f32::from(color[3]) / 255.0 * RANGE + LEAST
    }

    /// Every cell with water, drawn as the game does it, at a level of detail.
    fn drawn(forest: &Forest, level: usize, mut look: impl FnMut(&Parts)) {
        let mut parts = Parts::for_the_game();
        for cell in (0..forest.cells.len()).filter(|cell| forest.cells[*cell].wet != Wet::Dry) {
            parts.clear(Vec3::ZERO);
            (0..STEPS - 13).for_each(|step| forest.draw(cell, step, level, &mut parts));
            look(&parts);
        }
    }

    /// Corners by their place in centimetres.
    fn key(position: &[f32; 3]) -> [i32; 2] {
        [position[0], position[2]].map(|value| (value * 100.0).round() as i32)
    }

    /// At the shore, where the surface runs into the ground, its shader is told that it is 0 m deep, and what the bottom looks like that begins
    /// there: so the water begins without an edge.
    #[test]
    fn at_every_shore_the_water_is_nothing_deep_and_looks_like_the_ground() {
        let forest = Forest::grow(WorldData::of_the_game());
        for level in 0..2 {
            let (mut shores, mut wrong, mut deepest, mut highest) = (0, 0.0f32, 0.0f32, 0.0f32);
            drawn(&forest, level, |parts| {
                let (ground, water) = (parts.get(Layer::Ground), parts.water());
                // The first corner at a place is that of the ground, the next ones hang below it.
                let mut below = BTreeMap::new();
                for (position, color) in ground.positions.iter().zip(&ground.colors) {
                    below.entry(key(position)).or_insert((position[1], *color));
                }
                let corner = |index: &u32| {
                    let (position, color) = (water.positions[*index as usize], water.colors[*index as usize]);
                    let (height, ground) = below[&key(&position)];
                    assert!(!is_bare(&color), "{position:?}");
                    assert!(
                        (0..3).all(|part| color[part].abs_diff(ground[part]) <= 1),
                        "{color:?} on {ground:?}"
                    );
                    (position[1] - height, depth_of(color))
                };
                for ends in water.indices.as_chunks::<3>().0 {
                    let ends = ends.each_ref().map(corner);
                    for (is, told) in ends {
                        deepest = deepest.max(is);
                        // Half a step of the alpha.
                        let allowed = (LEAST - is).max(0.0) + RANGE / 510.0 + 1e-4;
                        assert!((is - told).abs() <= allowed, "{is} m deep, the shader hears {told}");
                    }
                    for ((from, told_from), (to, told_to)) in
                        [(ends[0], ends[1]), (ends[1], ends[2]), (ends[2], ends[0])]
                    {
                        if from > 0.0 && to < 0.0 {
                            let share = from / (from - to);
                            wrong = wrong.max((told_from + (told_to - told_from) * share).abs());
                            shores += 1;
                            highest = highest.max(-to);
                        }
                    }
                }
            });
            println!(
                "level {level}: {shores} shores up to {highest} m high, where the shader hears at most {wrong} m, deepest {deepest} m"
            );
            assert!(
                shores > 500 && wrong < 0.02 && deepest < LEAST + RANGE,
                "{shores} {wrong} {deepest}"
            );
        }
    }

    /// Whether a corner is marked as water in the mesh of the ground.
    fn is_open(uv: &[f32; 2]) -> bool {
        uv[0] > 0.5 * OPEN
    }

    /// The shader reads the current from the normals. Where the water stands they point straight up.
    #[test]
    fn the_water_says_where_it_flows_to() {
        let forest = Forest::grow(WorldData::of_the_game());
        for level in 0..3 {
            let (mut flowing, mut standing, mut fastest) = (0, 0, 0.0f32);
            drawn(&forest, level, |parts| {
                let water = if level < 2 {
                    parts.water()
                } else {
                    parts.get(Layer::Ground)
                };
                let corners = water.positions.iter().zip(&water.normals).zip(&water.uvs);
                for ((position, normal), _) in corners.filter(|(_, uv)| level < 2 || is_open(uv)) {
                    let normal = Vec3::from(*normal);
                    assert!((normal.length() - 1.0).abs() < 1e-3, "{normal} at level {level}");
                    let told = vec2(normal.x, normal.z) / (normal.y * LEAN);
                    let flow = forest.land.water(vec2(position[0], position[2]));
                    let flow = flow.map_or(Vec2::ZERO, |water| water.flow);
                    assert!(told.distance(flow) < 1e-3, "{told} instead of {flow}");
                    fastest = fastest.max(flow.length());
                    if flow == Vec2::ZERO {
                        standing += 1;
                    } else {
                        flowing += 1;
                    }
                }
            });
            println!("level {level}: {flowing} corners flow, {standing} stand, the fastest {fastest} m/s");
            assert!(flowing > 100 && standing > 300 && fastest > 0.2);
        }
    }

    /// Only the water is taken for water in the distance. Nearby nothing is: there it has a mesh of its own.
    #[test]
    fn no_ground_is_taken_for_water() {
        let forest = Forest::grow(WorldData::of_the_game());
        for level in 0..3 {
            let mut open = 0;
            drawn(&forest, level, |parts| {
                let ground = parts.get(Layer::Ground);
                let corners = ground.positions.iter().zip(&ground.uvs);
                for (position, _) in corners.filter(|(_, uv)| is_open(uv)) {
                    let at = vec2(position[0], position[2]);
                    let water = forest.land.water(at).map_or(f32::MIN, |water| water.level);
                    let is_hidden = position[1] < forest.land.height(at.x, at.y);
                    assert!(position[1] == water || is_hidden, "{position:?} is no water");
                    open += 1;
                }
                assert!(!parts.water().uvs.iter().any(is_open));
            });
            assert_eq!(open > 1000, level == 2, "{open} corners at level {level}");
        }
    }
}
