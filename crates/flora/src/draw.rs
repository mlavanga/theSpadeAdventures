//! Turns one cell of the forest into meshes, step by step, so that a frame never has to draw more than a little.

use glam::{IVec2, Vec2, Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::{CELL, Kind, Level, Look, Pool, cell_rng, noise, smooth};

use crate::forest::{Cell, Forest};
use crate::geometry::{Geometry, Tint, tint};
use crate::props;
use crate::tree::{Branch, Tree};
use crate::water::Wet;

/// What a mesh is made of. All of one layer in a cell or block becomes one mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    Ground,
    /// Trunks, branches, logs, and the vines that only decorate.
    Wood,
    /// Leaves and plants on cards with holes, see [`Leaf`](crate::Leaf).
    Foliage,
    Stone,
    Mud,
    Metal,
    Planks,
}

impl Layer {
    pub const ALL: [Self; 7] = [
        Self::Ground,
        Self::Wood,
        Self::Foliage,
        Self::Stone,
        Self::Mud,
        Self::Metal,
        Self::Planks,
    ];
}

/// What throws the shade of [`Layer::Foliage`]. It is only for the sun and never drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cover {
    /// The plants on the ground, exactly as they are drawn.
    Plants,
    /// The leaves above them, from fewer and larger cards.
    Leaves,
}

impl Cover {
    pub const ALL: [Self; 2] = [Self::Plants, Self::Leaves];
}

/// The meshes of a cell or a block while they are drawn.
#[derive(Default)]
pub struct Parts {
    layers: [Geometry; Layer::ALL.len()],
    covers: [Geometry; Cover::ALL.len()],
}

impl Parts {
    pub fn get(&self, layer: Layer) -> &Geometry {
        &self.layers[layer as usize]
    }

    pub fn at(&mut self, layer: Layer) -> &mut Geometry {
        &mut self.layers[layer as usize]
    }

    pub fn cover(&self, cover: Cover) -> &Geometry {
        &self.covers[cover as usize]
    }

    pub fn cover_at(&mut self, cover: Cover) -> &mut Geometry {
        &mut self.covers[cover as usize]
    }

    /// Empties all of them for the next mesh around `origin`.
    pub fn clear(&mut self, origin: Vec3) {
        let all = self.layers.iter_mut().chain(&mut self.covers);
        all.for_each(|geometry| geometry.clear(origin));
    }

    /// How many triangles are drawn.
    pub fn triangles(&self) -> usize {
        self.layers.iter().map(Geometry::triangles).sum()
    }

    pub fn hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325;
        let all = self.layers.iter().chain(&self.covers);
        all.for_each(|geometry| geometry.hash_into(&mut hash));
        hash
    }
}

/// Steps in which a cell is drawn. What takes long is split, so that a frame never has to wait for much.
pub const STEPS: usize = PLANTS + 1 + CANOPY;
/// The trunks, and shares of the branches.
pub(crate) const WOOD: usize = 8;
/// Vines, things, what somebody has built, and what grows on the trees.
const OTHERS: usize = 4;
const GROUND: usize = 7;
const GROWTH: usize = 6;
const CANOPY: usize = 12;
/// Where the others begin.
const PROPS: usize = WOOD + 1;
const BUILT: usize = WOOD + 2;
const PERCHED: usize = WOOD + 3;
const THINGS: usize = WOOD + OTHERS;
const LAND: usize = THINGS + GROUND;
const PLANTS: usize = LAND + GROWTH;
/// In this step nothing is drawn: the leaves come out, unless they are already.
const LEAVES: usize = PLANTS + 1;

/// The branches that are drawn in one of the steps, with their trees. Thin ones vanish in the distance.
fn boughs(cell: &Cell, part: usize, level: usize) -> impl Iterator<Item = (&Tree, &Branch)> {
    cell.trees.iter().flat_map(move |tree| {
        let share = tree.branches.iter().skip(part).step_by(WOOD - 1);
        let drawn = share.filter(move |branch| level < 2 || branch.radius > 0.1);
        drawn.map(move |branch| (tree, branch))
    })
}

/// One cell at one level of detail.
#[derive(Clone, Copy)]
pub(crate) struct Pen<'a> {
    pub forest: &'a Forest,
    pub cell: &'a Cell,
    pub place: IVec2,
    pub center: Vec2,
    pub look: &'a Look,
    pub level: &'a Level,
    /// 0 is the nearest level.
    pub far: usize,
}

impl Forest {
    /// Draws one of the [`STEPS`] of a cell with the given level of detail and adds it to `parts`.
    pub fn draw(&self, cell: usize, step: usize, level: usize, parts: &mut Parts) {
        let place = self.land.grid.cell(cell);
        let center = self.land.grid.cell_center(place);
        let pen = Pen {
            forest: self,
            cell: &self.cells[cell],
            place,
            center,
            look: self.land.look(center),
            level: &self.land.data.levels[level],
            far: level,
        };
        let counts = parts.layers.each_ref().map(|geometry| geometry.positions.len());
        match step {
            0 => pen.trunks(parts.at(Layer::Wood)),
            1..WOOD => pen.branches(step - 1, parts.at(Layer::Wood)),
            WOOD => pen.lianas(parts),
            PROPS => props::things(&pen, parts),
            BUILT => props::buildings(&pen, parts),
            PERCHED => pen.perches(parts),
            THINGS..LAND => pen.ground(step - THINGS, parts),
            LAND..PLANTS => {
                let part = step - LAND;
                let geometry = &mut parts.layers[Layer::Foliage as usize];
                let start = geometry.end();
                pen.undergrowth(part, GROWTH, geometry);
                if pen.level.shade.is_some() {
                    parts.covers[Cover::Plants as usize].append(geometry, start);
                }
            }
            PLANTS => self.leaf_out(cell),
            _ => {
                let part = step - LEAVES;
                pen.canopy(part, CANOPY, parts.at(Layer::Foliage));
                if let Some(shade) = pen.level.shade {
                    let level = &Level {
                        leaf: shade,
                        crown: shade,
                        ..*pen.level
                    };
                    Pen { level, ..pen }.canopy(part, CANOPY, &mut parts.covers[Cover::Leaves as usize]);
                }
            }
        }
        if step < LAND && pen.cell.damp > f32::MIN {
            pen.soak(counts, parts);
        }
    }

    /// How much one of the [`STEPS`] has to draw in a cell at a level of detail, counted in what takes its time: corners of the
    /// trunks and of the branches, things, buildings, shoots. So whoever has little time knows beforehand how long it will take, from how long the same step
    /// took elsewhere. 0: nothing at all.
    pub fn amount(&self, index: usize, step: usize, level: usize) -> usize {
        let cell = &self.cells[index];
        let trees = || cell.trees.iter();
        // So many of a list belong to one of several equal shares.
        let share = |count: usize, part: usize, parts: usize| (count + parts - 1 - part) / parts;
        match step {
            0 => trees()
                .map(|tree| tree.mesh_size(&self.land.data.levels[level]))
                .map(|(sides, rings)| sides * rings)
                .sum(),
            1..WOOD => boughs(cell, step - 1, level)
                .map(|(_, branch)| branch.mesh_size(&self.land.data.levels[level]))
                .map(|(sides, rings)| (sides + 1) * rings)
                .sum(),
            WOOD => usize::from(!cell.trees.is_empty()),
            PROPS => cell.things.len() + cell.webs.len(),
            BUILT => cell.altars.len() + cell.stops.len() + trees().filter(|tree| tree.hut.is_some()).count(),
            PERCHED => trees().filter(|tree| tree.is_giant()).count(),
            // The ground is the same everywhere, except where there is water or mud on it.
            THINGS..LAND => {
                /// A pool of mud has as many corners as so many strips of the ground.
                const POOL: usize = 4;
                let grid = self.land.grid;
                let is_here = |pool: &&Pool| step == THINGS && grid.index(grid.cell_at(pool.center)) == Some(index);
                let pools = self.land.pools.iter().filter(is_here).count();
                let quads = self.land.data.levels[level].ground;
                let strip = cell.wet.quads(quads).pow(2).div_ceil(quads.pow(2));
                strip + usize::from(cell.wet != Wet::Dry) + POOL * pools
            }
            LAND..PLANTS => 1,
            PLANTS => trees().map(|tree| tree.twigs.to_come()).sum(),
            _ => {
                /// A shrub and a tree fern have about as many leaves as so many shoots of a tree. Their shade has just as many.
                const BUSH: usize = 10;
                let part = step - LEAVES;
                let shoots: usize = trees().map(|tree| share(tree.twigs.len(), part, CANOPY)).sum();
                let things = cell.things.iter().skip(part).step_by(CANOPY);
                let bushes = things.filter(|thing| matches!(thing.kind, Kind::Shrub | Kind::TreeFern));
                let twice = usize::from(self.land.data.levels[level].shade.is_some());
                shoots + BUSH * (1 + twice) * bushes.count()
            }
        }
    }
}

impl Pen<'_> {
    /// The same stream at every level of detail.
    pub fn rng(&self, part: &str) -> Rng {
        cell_rng(self.forest.land.data.seed, part, self.place)
    }

    /// Share of the light at a height: the ground lies in the shade of everything above it.
    pub fn light(&self, height: f32) -> f32 {
        let below = 0.62 * self.look.light;
        below + (1.0 - below) * smooth(-2.0, 30.0, height)
    }

    pub fn moss(&self) -> (Vec3, f32) {
        (self.look.moss.0.into(), self.look.moss.1)
    }

    /// One of the [`GROUND`] strips of the ground, and the mud and the water in it.
    fn ground(&self, part: usize, parts: &mut Parts) {
        let land = &self.forest.land;
        let grid = land.grid;
        for pool in &land.pools {
            if part == 0 && grid.cell_at(pool.center) == self.place {
                self.pool(pool, parts.at(Layer::Mud));
            }
        }
        let quads = self.cell.wet.quads(self.level.ground);
        let (start, end) = (part * quads / GROUND, (part + 1) * quads / GROUND);
        // A coarse ground has fewer rows than strips.
        if start == end {
            return;
        }
        if self.cell.wet != Wet::Dry {
            self.water(start..end, quads, parts.at(Layer::Mud));
        }
        let cells = grid
            .around(self.place, 1)
            .flat_map(|cell| &self.forest.cells[cell].trees);
        let trunks: Vec<(Vec2, f32)> = cells
            .map(|tree| (vec2(tree.foot.x, tree.foot.z), tree.radius))
            .collect();
        let color = |at: Vec2| -> Tint {
            let moss = 0.5
                + 0.35 * noise(land.data.seed ^ 11, at.x / 7.0, at.y / 7.0)
                + 0.3 * noise(land.data.seed ^ 12, at.x / 2.1, at.y / 2.1);
            let color = land.blend(at, |look| {
                Vec3::from(look.ground.0).lerp(look.ground.1.into(), smooth(0.25, 0.75, moss))
            });
            // Bare earth on the trails and around the pools.
            let trail = self.trail(at);
            let wet = smooth(2.2, -0.4, land.shore(at));
            let color = color
                .lerp(vec3(0.92, 0.72, 0.48), 0.75 * trail)
                .lerp(vec3(0.30, 0.22, 0.15), 0.8 * wet);
            let gap = trunks
                .iter()
                .map(|(foot, radius)| foot.distance(at) - 1.5 * radius)
                .fold(6.0, f32::min);
            let shade = land.blend(at, |look| Vec3::splat(look.light)).x;
            let patches = 0.88 + 0.16 * noise(land.data.seed ^ 13, at.x / 4.3, at.y / 4.3);
            tint(color, shade * patches * (0.50 + 0.42 * smooth(0.0, 4.5, gap)))
        };
        let geometry = parts.at(Layer::Ground);
        let step = CELL / quads as f32;
        let corner = self.center - 0.5 * CELL;
        let first = geometry.positions.len() as u32;
        let uv = |at: Vec2| land.unrolled(at) / 3.5;
        for row in start..=end {
            for column in 0..=quads {
                let at = corner + vec2(column as f32, row as f32) * step;
                geometry.vertex(land.on(at), land.normal(at.x, at.y), uv(at), color(at));
            }
        }
        let width = quads as u32 + 1;
        for row in 0..(end - start) as u32 {
            for column in 0..quads as u32 {
                // Split like the solid ground.
                let a = first + row * width + column;
                geometry
                    .indices
                    .extend([a, a + width, a + 1, a + 1, a + width, a + width + 1]);
            }
        }
        // A skirt closes the gaps between two levels of detail.
        let depth = Vec3::Y * (0.25 + 0.2 * step);
        let at = |x: usize, z: usize| first as usize + (z - start) * (quads + 1) + x;
        let mut hang = |a: usize, b: usize| {
            let [c, d] = [a, b].map(|above| geometry.repeat(above, -depth));
            geometry.indices.extend([d, c, a as u32, d, a as u32, b as u32]);
        };
        for z in start..end {
            hang(at(0, z + 1), at(0, z));
            hang(at(quads, z), at(quads, z + 1));
        }
        for x in 0..quads {
            if start == 0 {
                hang(at(x, 0), at(x + 1, 0));
            }
            if end == quads {
                hang(at(x + 1, quads), at(x, quads));
            }
        }
    }

    fn pool(&self, pool: &Pool, geometry: &mut Geometry) {
        let seed = self.forest.land.data.seed;
        let rings = [5, 3, 2][self.far.min(2)];
        let (points, sides) = crate::geometry::circle([40, 16, 10][self.far.min(2)]);
        let mut add = |at: Vec2| {
            // Towards its shore the mud is as dark as the wet earth there, and its edge winds.
            let shore = smooth(-1.4, 0.9, at.distance(pool.center) - pool.radius);
            let wave = noise(seed ^ 21, at.x / 1.3, at.y / 1.3);
            let slope = 0.12 * noise(seed ^ 22, at.x / 0.9, at.y / 0.9);
            let normal = vec3(slope, 1.0, 0.12 * wave).normalize();
            let shade = 0.55 + 0.18 * noise(seed ^ 23, at.x / 2.4, at.y / 2.4);
            let edge = 0.07 * shore * noise(seed ^ 24, at.x / 0.8, at.y / 0.8);
            let point = vec3(at.x, pool.level + 0.015 * wave + edge, at.y);
            let color = vec3(0.60, 0.47, 0.32).lerp(vec3(0.25, 0.20, 0.13), 0.9 * shore);
            geometry.vertex(point, normal, at / 3.5, tint(color, shade))
        };
        let middle = add(pool.center);
        for ring in 1..=rings {
            let radius = (pool.radius + Pool::EDGE) * ring as f32 / rings as f32;
            for point in &points[..=sides] {
                add(pool.center + vec2(point.x, -point.y) * radius);
            }
        }
        for k in 0..sides as u32 {
            geometry.indices.extend([middle, middle + 1 + k, middle + 2 + k]);
        }
        // Rings run outwards here, so the weave has to be turned over.
        let start = geometry.indices.len();
        geometry.weave(middle + 1, sides as u32 + 1, rings as u32);
        geometry.indices[start..]
            .chunks_mut(3)
            .for_each(|corners| corners.swap(1, 2));
    }

    /// How much of a trail there is, from 0 to 1.
    pub fn trail(&self, at: Vec2) -> f32 {
        let seed = self.forest.land.data.seed;
        let winding = 0.9 * noise(seed ^ 14, at.x / 5.0, at.y / 5.0) + 0.4 * noise(seed ^ 15, at.x / 1.7, at.y / 1.7);
        let spot = self.forest.land.room(at);
        let way = smooth(1.9, 0.7, self.forest.routes.trail(at) + winding);
        way.max(0.8 * smooth(0.6, -1.4, spot + winding))
    }

    fn trunks(&self, geometry: &mut Geometry) {
        for tree in &self.cell.trees {
            let light = |height: f32| self.light(height - tree.foot.y);
            tree.draw_trunk(geometry, &self.forest.land, self.moss(), light, self.level);
            if tree.is_giant() && self.far < 2 {
                let pieces = [6, 4][self.far];
                tree.draw_ground_roots(geometry, &self.forest.land, self.light(0.0), self.moss().0, pieces);
            }
        }
    }

    /// One of the equal shares of the branches.
    fn branches(&self, part: usize, geometry: &mut Geometry) {
        for (tree, branch) in boughs(self.cell, part, self.far) {
            let light = |height: f32| self.light(height - tree.foot.y);
            tree.draw_branch(branch, geometry, self.moss(), light, self.level);
        }
    }
}
