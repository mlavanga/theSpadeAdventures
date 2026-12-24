//! Turns one cell of the forest into meshes, step by step, so that a frame never has to draw more than a little.

use glam::{IVec2, Vec2, Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::{CELL, Level, Look, cell_rng, noise, smooth};

use crate::forest::{Cell, Forest};
use crate::geometry::{Geometry, Tint, tint};
use crate::props;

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
pub const STEPS: usize = OTHERS + GROUND + GROWTH + CANOPY;
const OTHERS: usize = 3;
const GROUND: usize = 3;
const GROWTH: usize = 2;
const CANOPY: usize = 6;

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
        const LAND: usize = OTHERS + GROUND;
        const PLANTS: usize = LAND + GROWTH;
        match step {
            0 => pen.trees(parts),
            1 => pen.lianas(parts.at(Layer::Wood)),
            2 => props::draw(&pen, parts),
            OTHERS..LAND => pen.ground(step - OTHERS, parts),
            LAND..PLANTS => {
                let part = step - LAND;
                let geometry = &mut parts.layers[Layer::Foliage as usize];
                let start = geometry.end();
                pen.undergrowth(part, GROWTH, geometry);
                if pen.level.shade.is_some() {
                    parts.covers[Cover::Plants as usize].append(geometry, start);
                }
                if part == 0 {
                    pen.perches(geometry);
                }
            }
            _ => {
                let part = step - PLANTS;
                pen.canopy(part, CANOPY, parts.at(Layer::Foliage));
                if let Some((leaf, crown)) = pen.level.shade {
                    let level = &Level {
                        leaf,
                        crown,
                        ..*pen.level
                    };
                    Pen { level, ..pen }.canopy(part, CANOPY, &mut parts.covers[Cover::Leaves as usize]);
                }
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

    /// One of the [`GROUND`] strips of the ground, and the mud in it.
    fn ground(&self, part: usize, parts: &mut Parts) {
        let land = &self.forest.land;
        let grid = land.grid;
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
        let quads = self.level.ground;
        let step = CELL / quads as f32;
        let corner = self.center - 0.5 * CELL;
        let first = geometry.positions.len() as u32;
        let uv = |at: Vec2| at / 3.5;
        let (start, end) = (part * quads / GROUND, (part + 1) * quads / GROUND);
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
        for pool in &land.pools {
            if part == 0 && grid.cell_at(pool.center) == self.place {
                self.pool(pool, parts.at(Layer::Mud));
            }
        }
    }

    fn pool(&self, pool: &ts_worldgen::Pool, geometry: &mut Geometry) {
        let seed = self.forest.land.data.seed;
        let rings = [4, 3, 2][self.far.min(2)];
        let (points, sides) = crate::geometry::circle([24, 16, 10][self.far.min(2)]);
        let mut add = |at: Vec2| {
            let wave = noise(seed ^ 21, at.x / 1.3, at.y / 1.3);
            let slope = 0.12 * noise(seed ^ 22, at.x / 0.9, at.y / 0.9);
            let normal = vec3(slope, 1.0, 0.12 * wave).normalize();
            let shade = 0.55 + 0.18 * noise(seed ^ 23, at.x / 2.4, at.y / 2.4);
            let point = vec3(at.x, pool.level + 0.015 * wave, at.y);
            geometry.vertex(point, normal, at / 3.5, tint(vec3(0.60, 0.47, 0.32), shade))
        };
        let middle = add(pool.center);
        for ring in 1..=rings {
            let radius = (pool.radius + 1.3) * ring as f32 / rings as f32;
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

    fn trees(&self, parts: &mut Parts) {
        let geometry = parts.at(Layer::Wood);
        for tree in &self.cell.trees {
            let ground = tree.foot.y;
            let light = |height: f32| self.light(height - ground);
            tree.draw_trunk(geometry, self.moss(), light, self.level);
            for branch in &tree.branches {
                // Thin ones vanish in the distance.
                if self.far < 2 || branch.radius > 0.1 {
                    tree.draw_branch(branch, geometry, self.moss(), light, self.level);
                }
            }
        }
    }
}
