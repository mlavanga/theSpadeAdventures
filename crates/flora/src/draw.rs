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

    /// Whether it throws the shade of something solid at a level of detail. The leaves have a [`Cover`] for theirs.
    pub fn casts(self, level: &Level) -> bool {
        match self {
            Self::Ground | Self::Mud | Self::Foliage => false,
            Self::Wood | Self::Planks => level.wood_casts,
            Self::Stone | Self::Metal => level.small_casts,
        }
    }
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

/// Vertices and indices of every layer at some moment.
type Ends = [(usize, usize); Layer::ALL.len()];

/// The meshes of a cell or a block while they are drawn.
#[derive(Default)]
pub struct Parts {
    layers: [Geometry; Layer::ALL.len()],
    covers: [Geometry; Cover::ALL.len()],
    /// Both are empty if this is not [for the game](Parts::for_the_game).
    water: Geometry,
    solid: Geometry,
    /// Memory for [`throw`](Self::throw): which corner of `solid` a corner has become.
    moved: Vec<Option<u32>>,
    is_for_the_game: bool,
}

/// What is narrower than so many metres throws no shade: the threads of webs, the ropes of railings. It is thinner than a point of the shadow
/// map (8 cm at the normal quality), so its shade would only flicker, and the densest part of the forest has no triangles to spare for it.
const THIN: f32 = 0.045;

/// Whether a triangle is narrower than this, measured from its longest side.
fn is_thin([a, b, c]: [Vec3; 3]) -> bool {
    let longest = [a - b, b - c, c - a]
        .map(Vec3::length_squared)
        .into_iter()
        .fold(0.0, f32::max);
    (b - a).cross(c - a).length_squared() < THIN * THIN * longest
}

impl Parts {
    /// Every mesh costs a draw call, and one that throws shade a second one. So the game sorts a little differently:
    /// - the surface of floods and streams is apart from the mud of the pools, because it has a material of its own: [`water`](Self::water);
    /// - what throws the shade of everything that is solid is one mesh and not four: [`solid`](Self::solid);
    /// - at the coarsest level, where nobody can tell one picture from the other, there are three solid layers and not six: water and mud are
    ///   wet ground, and planks and metal are stone, in the colours that they had.
    pub fn for_the_game() -> Self {
        Self {
            is_for_the_game: true,
            ..Self::default()
        }
    }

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

    /// The surface of floods and streams. If this is not for the game, it is in [`Layer::Mud`].
    pub fn water(&self) -> &Geometry {
        if self.is_for_the_game {
            &self.water
        } else {
            self.get(Layer::Mud)
        }
    }

    pub fn water_at(&mut self) -> &mut Geometry {
        if self.is_for_the_game {
            &mut self.water
        } else {
            self.at(Layer::Mud)
        }
    }

    /// What throws the shade of all that is solid, if this is for the game: nothing but places and triangles. It is never drawn.
    pub fn solid(&self) -> &Geometry {
        &self.solid
    }

    /// Like [`Geometry::drop_first`].
    pub fn drop_first_of_solid(&mut self, (vertices, indices): (usize, usize)) {
        self.solid.positions.drain(..vertices);
        self.solid.indices.drain(..indices);
        let rest = self.solid.indices.iter_mut();
        rest.for_each(|index| *index -= vertices as u32);
    }

    /// Empties all of them for the next mesh around `origin`.
    pub fn clear(&mut self, origin: Vec3) {
        let all = self.layers.iter_mut().chain(&mut self.covers);
        all.chain([&mut self.water, &mut self.solid])
            .for_each(|geometry| geometry.clear(origin));
    }

    /// How many triangles are drawn.
    pub fn triangles(&self) -> usize {
        let all = self.layers.iter().chain([&self.water]);
        all.map(Geometry::triangles).sum()
    }

    /// Adds to the shade of what is solid what the layers got since `starts`, except what is too thin for it, if this is for the game. Corners
    /// that nothing needs any more stay behind.
    fn throw(&mut self, starts: Ends, level: &Level) {
        if !self.is_for_the_game {
            return;
        }
        for (layer, (vertices, indices)) in Layer::ALL.into_iter().zip(starts) {
            if !layer.casts(level) {
                continue;
            }
            let drawn = &self.layers[layer as usize];
            let places = &drawn.positions[vertices..];
            self.moved.clear();
            self.moved.resize(places.len(), None);
            for corners in drawn.indices[indices..].as_chunks::<3>().0 {
                let corners = corners.map(|corner| corner as usize - vertices);
                if is_thin(corners.map(|corner| places[corner].into())) {
                    continue;
                }
                for corner in corners {
                    let index = *self.moved[corner].get_or_insert_with(|| {
                        self.solid.positions.push(places[corner]);
                        self.solid.positions.len() as u32 - 1
                    });
                    self.solid.indices.push(index);
                }
            }
        }
    }

    /// Lets the plants that were drawn since `start` throw their shade, exactly as they are, if they do so at this level.
    pub(crate) fn throw_plants(&mut self, start: (usize, usize), level: &Level) {
        if level.shade.is_some() {
            self.covers[Cover::Plants as usize].append(&self.layers[Layer::Foliage as usize], start);
        }
    }

    /// Turns water and mud into wet ground, and planks and metal into stone.
    fn join(&mut self) {
        let [ground, _, _, stone, mud, metal, planks] = &mut self.layers;
        for wet in [&mut self.water, mud] {
            pour(wet, ground, MUD_AS_GROUND, Some(0));
        }
        pour(metal, stone, METAL_AS_STONE, None);
        pour(planks, stone, PLANKS_AS_STONE, None);
    }

    pub fn hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325;
        let all = self.layers.iter().chain(&self.covers);
        all.chain([&self.water, &self.solid].into_iter().filter(|_| self.is_for_the_game))
            .for_each(|geometry| geometry.hash_into(&mut hash));
        hash
    }
}

/// How much brighter the picture of one layer is than that of the other on average (`assets/textures`): the colours that go from the first to
/// the second are multiplied by it, and look as before from afar.
const MUD_AS_GROUND: Vec3 = vec3(1.14, 1.26, 1.75);
const METAL_AS_STONE: Vec3 = vec3(0.91, 0.67, 0.62);
const PLANKS_AS_STONE: Vec3 = vec3(0.80, 0.56, 0.42);

/// Moves everything from one geometry to another one with the same origin. `dry`: from now on it is so dry, see [`Pen::soak`].
fn pour(from: &mut Geometry, into: &mut Geometry, brighter: Vec3, dry: Option<u8>) {
    let first = into.colors.len();
    into.append(from, (0, 0));
    for color in &mut into.colors[first..] {
        let [red, green, blue, alpha] = *color;
        let color_there = Vec3::from([red, green, blue].map(f32::from)) * brighter / 255.0;
        *color = tint(color_there, 1.0);
        color[3] = dry.unwrap_or(alpha);
    }
    from.clear(from.origin);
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
        let starts = parts.layers.each_ref().map(Geometry::end);
        match step {
            0 => {
                pen.trunks(parts.at(Layer::Wood));
                parts.throw(starts, pen.level);
                pen.ground_roots(parts.at(Layer::Wood));
            }
            1..WOOD => {
                pen.branches(step - 1, parts.at(Layer::Wood));
                if parts.is_for_the_game && pen.level.wood_casts {
                    pen.stems(step - 1, &mut parts.solid);
                }
            }
            WOOD => pen.lianas(parts),
            PROPS => {
                props::things(&pen, parts);
                parts.throw(starts, pen.level);
            }
            BUILT => {
                props::buildings(&pen, parts);
                parts.throw(starts, pen.level);
            }
            PERCHED => pen.perches(parts),
            THINGS..LAND => pen.ground(step - THINGS, parts),
            LAND..PLANTS => {
                let part = step - LAND;
                let geometry = parts.at(Layer::Foliage);
                let start = geometry.end();
                pen.undergrowth(part, GROWTH, geometry);
                parts.throw_plants(start, pen.level);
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
            pen.soak(starts, parts);
        }
        if parts.is_for_the_game && level >= 2 {
            parts.join();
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
            self.water(start..end, quads, parts.water_at());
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
            let below = self.forest.light_below(at);
            tint(color, shade * patches * (0.50 + 0.42 * smooth(0.0, 4.5, gap)) * below)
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
        }
    }

    /// What goes on from the roots of the giants. It lies so flat on the ground that its shade falls on nothing but itself.
    fn ground_roots(&self, geometry: &mut Geometry) {
        let Some(size) = [(6, 4), (4, 3)].get(self.far) else {
            return;
        };
        for tree in self.cell.trees.iter().filter(|tree| tree.is_giant()) {
            tree.draw_ground_roots(geometry, &self.forest.land, self.light(0.0), self.moss().0, *size);
        }
    }

    /// One of the equal shares of the branches.
    fn branches(&self, part: usize, geometry: &mut Geometry) {
        for (tree, branch) in boughs(self.cell, part, self.far) {
            let light = |height: f32| self.light(height - tree.foot.y);
            tree.draw_branch(branch, geometry, self.moss(), light, self.level);
        }
    }

    /// What throws the shade of the same branches.
    fn stems(&self, part: usize, solid: &mut Geometry) {
        boughs(self.cell, part, self.far).for_each(|(tree, branch)| tree.throw_branch(branch, solid));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ts_worldgen::WorldData;

    /// What one step draws in a cell at a level of detail.
    fn drawn(forest: &Forest, cell: usize, step: usize, level: usize, mut parts: Parts) -> Parts {
        parts.clear(Vec3::ZERO);
        forest.draw(cell, step, level, &mut parts);
        parts
    }

    fn places(geometry: &Geometry) -> Vec<[Vec3; 3]> {
        let place = |index: u32| Vec3::from(geometry.positions[index as usize]);
        let triangles = geometry.indices.as_chunks::<3>().0.iter();
        triangles.map(|corners| corners.map(place)).collect()
    }

    /// The game gets the same triangles in fewer meshes.
    #[test]
    fn the_game_gets_the_same_forest_in_fewer_meshes() {
        let forest = Forest::grow(WorldData::of_the_game());
        let mut poured = 0;
        let mut water = [0; 3];
        for cell in (0..forest.land.grid.cell_count()).step_by(29) {
            for (level, step) in (0..3).flat_map(|level| (0..STEPS).map(move |step| (level, step))) {
                let plain = drawn(&forest, cell, step, level, Parts::default());
                let game = drawn(&forest, cell, step, level, Parts::for_the_game());
                assert_eq!(plain.triangles(), game.triangles(), "cell {cell} at level {level}");
                assert!(plain.solid().positions.is_empty(), "nobody has asked for it");
                water[level] += game.water().triangles();
                let has = |layer: Layer| !game.get(layer).indices.is_empty();
                if level == 2 {
                    assert!(!has(Layer::Mud) && !has(Layer::Metal) && !has(Layer::Planks));
                    let stone = game.get(Layer::Stone).triangles() - plain.get(Layer::Stone).triangles();
                    let ground = game.get(Layer::Ground).triangles() - plain.get(Layer::Ground).triangles();
                    assert_eq!(ground, plain.get(Layer::Mud).triangles());
                    poured += stone + ground;
                } else {
                    let mud = game.get(Layer::Mud).triangles() + game.water().triangles();
                    assert_eq!(mud, plain.get(Layer::Mud).triangles());
                }
            }
        }
        println!("{poured} triangles poured together, water {water:?}");
        assert!(poured > 200);
        assert!(water[0] > 0 && water[1] > 0 && water[2] == 0);
    }

    /// One mesh throws the shade of all that is solid, always that of the second level. Trunks, things and platforms throw it as they are drawn
    /// there, except what is too thin. Branches have stems for it. What lies flat on the ground, what climbs on the bark and the vines that only
    /// decorate throw none.
    #[test]
    fn the_shade_of_the_forest_costs_less_than_half_of_its_picture() {
        /// So far above the ground lies what throws no shade on it, in metres.
        const FLAT: f32 = 0.3;
        let forest = Forest::grow(WorldData::of_the_game());
        let casting = |level: usize| {
            let rules = &forest.land.data.levels[level];
            Layer::ALL.into_iter().filter(|layer| layer.casts(rules))
        };
        assert_eq!([0, 2].map(|level| casting(level).count()), [0; 2], "they borrow it");
        let (mut thrown, mut solid, mut flat) = (0, 0, 0);
        for cell in (0..forest.land.grid.cell_count()).step_by(13) {
            for step in 0..STEPS {
                let plain = drawn(&forest, cell, step, 1, Parts::default());
                let all: Vec<_> = casting(1).flat_map(|layer| places(plain.get(layer))).collect();
                let game = drawn(&forest, cell, step, 1, Parts::for_the_game());
                let shade = places(game.solid());
                let used = game.solid().indices.iter().max().map_or(0, |last| *last as usize + 1);
                assert_eq!(used, game.solid().positions.len(), "no corner without a triangle");
                thrown += shade.len();
                solid += all.len();
                let wide: Vec<_> = all.into_iter().filter(|corners| !is_thin(*corners)).collect();
                let name = format!("step {step} of cell {cell}");
                match step {
                    0 => {
                        let (trunks, rest) = wide.split_at(shade.len());
                        assert_eq!(shade, trunks, "{name}");
                        for corner in rest.iter().flatten() {
                            // On the ridge, where nobody comes, the ground is as steep as a roof.
                            let is_ridge = forest.land.outside(vec2(corner.x, corner.z)) > 0.0;
                            let above = corner.y - forest.land.height(corner.x, corner.z);
                            assert!(is_ridge || above < FLAT, "{name}: {corner} throws no shade");
                        }
                        flat += rest.len();
                    }
                    // Stems, see `tests/branches.rs`.
                    1..WOOD => {}
                    PROPS | BUILT => assert_eq!(shade, wide, "{name}"),
                    WOOD | PERCHED.. => assert!(shade.is_empty(), "{name}"),
                }
            }
        }
        println!("{thrown} triangles throw the shade of {solid}, {flat} are flat on the ground");
        assert!(thrown > 10_000 && flat > 5_000);
        assert!(2 * thrown < solid, "{thrown} triangles for the shade of {solid}");
    }

    /// Close to the hero things are drawn more finely than what throws their shade. So nothing may be missing there, or it would stand in the sun
    /// without a shade; and nothing may stick out farther than the light tolerates, or there would be dark spots on its sunny side.
    #[test]
    fn what_is_close_by_throws_the_shade_of_the_second_level() {
        /// Metres from the middle of what is drawn to its shade, at most. The brim of a hat of a mushroom is that wide.
        const AWAY: f32 = 0.35;
        /// Metres by which the shade may lie outside of what is drawn: for one in a hundred, and at most. The light looks 14 cm above every
        /// surface for what throws shade on it, and 5 cm farther to the sun.
        const OUTSIDE: [f32; 2] = [0.14, 0.25];
        let forest = Forest::grow(WorldData::of_the_game());
        let middle = |[a, b, c]: &[Vec3; 3]| (*a + *b + *c) / 3.0;
        // The nearest point of some triangles.
        let nearest = |place: Vec3, all: &[[Vec3; 3]]| {
            let points = all.iter().map(|corners| nearest_on(*corners, place));
            points.min_by(|a, b| a.distance_squared(place).total_cmp(&b.distance_squared(place)))
        };
        let (mut outside, mut count) = (Vec::new(), 0);
        for cell in (0..forest.land.grid.cell_count()).step_by(17) {
            for step in [0, PROPS, BUILT] {
                let wide = |level: usize| {
                    let plain = drawn(&forest, cell, step, level, Parts::default());
                    let layers = Layer::ALL
                        .into_iter()
                        .filter(|layer| layer.casts(&forest.land.data.levels[1]));
                    let all = layers.flat_map(|layer| places(plain.get(layer)));
                    all.filter(|corners| !is_thin(*corners)).collect::<Vec<_>>()
                };
                let shade = places(drawn(&forest, cell, step, 1, Parts::for_the_game()).solid());
                let picture = wide(0);
                let is_solid = |place: Vec3| {
                    let ground = forest.land.height(place.x, place.z);
                    // Roots on the ground throw none.
                    step > 0 || place.y > ground + 0.3 && forest.land.outside(vec2(place.x, place.z)) <= 0.0
                };
                for place in picture.iter().map(middle).filter(|place| is_solid(*place)).step_by(3) {
                    let from = nearest(place, &shade).map_or(f32::MAX, |point| point.distance(place));
                    assert!(
                        from < AWAY,
                        "{place:.1} in step {step} of cell {cell} has its shade {from} m away"
                    );
                    count += 1;
                }
                // The other way round, all that is drawn counts, however thin it is.
                let plain = drawn(&forest, cell, step, 0, Parts::default());
                let all: Vec<_> = Layer::ALL.iter().flat_map(|layer| places(plain.get(*layer))).collect();
                for corners in shade.iter().step_by(3) {
                    let place = middle(corners);
                    let Some(point) = nearest(place, &all) else {
                        panic!("nothing is drawn at {place:.1} in step {step} of cell {cell}");
                    };
                    let out = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
                    let is_outside = (place - point).dot(out) > 0.0;
                    outside.push(if is_outside { place.distance(point) } else { 0.0 });
                }
            }
        }
        outside.sort_by(f32::total_cmp);
        let farthest = [outside[outside.len() * 99 / 100], outside[outside.len() - 1]];
        println!(
            "{count} places have their shade; {} of the shade are outside by {farthest:.3?} m",
            outside.len()
        );
        assert!(
            count > 5_000 && farthest[0] < OUTSIDE[0] && farthest[1] < OUTSIDE[1],
            "{farthest:?}"
        );
    }

    /// The point of a triangle that is nearest to a place.
    fn nearest_on([a, b, c]: [Vec3; 3], place: Vec3) -> Vec3 {
        let on_edge = |from: Vec3, to: Vec3| {
            let way = to - from;
            from + way * ((place - from).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0)
        };
        let normal = (b - a).cross(c - a);
        let is_above = |from: Vec3, to: Vec3| normal.cross(to - from).dot(place - from) >= 0.0;
        if normal.length_squared() > 1e-12 && is_above(a, b) && is_above(b, c) && is_above(c, a) {
            return place - normal * ((place - a).dot(normal) / normal.length_squared());
        }
        let edges = [on_edge(a, b), on_edge(b, c), on_edge(c, a)].into_iter();
        edges
            .min_by(|a, b| a.distance_squared(place).total_cmp(&b.distance_squared(place)))
            .unwrap_or(a)
    }

    #[test]
    fn what_is_poured_together_keeps_its_colour() {
        let mut stone = Geometry::default();
        let mut planks = Geometry::default();
        for geometry in [&mut stone, &mut planks] {
            geometry.disc(Vec3::ONE, Vec3::Y, 1.0, 5, [200, 100, 50, 90]);
        }
        let (corners, before) = (stone.colors.len(), stone.triangles());
        pour(&mut planks, &mut stone, vec3(0.5, 2.0, 9.0), None);
        assert!(planks.positions.is_empty() && planks.indices.is_empty());
        assert_eq!(stone.triangles(), 2 * before);
        assert_eq!(
            stone.colors[corners - 1],
            [200, 100, 50, 90],
            "what was there stays as it is"
        );
        assert_eq!(stone.colors[corners], [100, 200, 255, 90]);
        pour(&mut stone, &mut planks, Vec3::ONE, Some(0));
        assert!(planks.colors.iter().all(|color| color[3] == 0), "wet");
    }

    #[test]
    fn the_beginning_of_the_shade_can_be_taken_away() {
        let mut parts = Parts::for_the_game();
        let level = &WorldData::small().levels[0];
        for height in 0..2 {
            let starts = parts.layers.each_ref().map(Geometry::end);
            let at = Vec3::Y * height as f32;
            parts.at(Layer::Wood).disc(at, Vec3::Y, 1.0, 6, [255; 4]);
            parts.throw(starts, level);
        }
        let whole = places(parts.solid());
        let (vertices, indices) = parts.solid().end();
        parts.drop_first_of_solid((vertices / 2, indices / 2));
        assert_eq!(places(parts.solid()), whole[whole.len() / 2..]);
    }
}
