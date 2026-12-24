//! Keeps the meshes around the camera as fine as they have to be.
//!
//! The farthest level of detail exists for every block that is in view and for those behind them (`Stream::keep`), so there is never a hole.
//! All levels are built ahead of the camera, a small piece per frame and what is needed first, and dropped behind it. A block changes to
//! another level only when all of its meshes are ready. The level from which it takes its shade is another matter, see `shade.rs`.
//!
//! Only a [`Window`] of blocks around the camera is ever looked at, and outside of it nothing has a mesh. So a frame costs the same in a
//! forest of any size.

use bevy::camera::primitives::MeshAabb;
use bevy::light::NotShadowCaster;
#[cfg(not(test))]
use bevy::platform::time::Instant;
use bevy::prelude::*;
use ts_contracts::{AppState, Coarse, Detail, MainCamera, Surface, Surroundings};
use ts_flora::{Cover, Forest, Geometry, Layer, Parts, STEPS};
use ts_worldgen::{CELL, CELLS, Grid, Level, Stream};

use crate::shade::{Caster, Shade, Sunlight};
use crate::{Woods, corners_until, mesh_until, surface_of};

/// The three levels of detail, from near to far.
const LEVELS: usize = 3;
const FAR: usize = LEVELS - 1;
/// Frames until the graphics card has received a mesh for certain.
const DELIVERY: u32 = 3;
/// What is drawn piles up in so many geometries: one for every layer, one for the water, and then those that only throw shade: one for all
/// that is solid, and the covers.
const PILES: usize = SOLID + 1 + Cover::ALL.len();
const WATER: usize = Layer::ALL.len();
const SOLID: usize = WATER + 1;
/// Metres in one frame that only a cut to another scene can be. Then the new surroundings are built as fast as while loading.
const JUMP: f32 = 15.0;

/// One mesh of the forest.
#[derive(Component)]
pub(crate) struct Chunk;

/// A rectangle of blocks, from its first corner to its last one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Window {
    low: IVec2,
    high: IVec2,
    /// Blocks per side of the whole forest.
    side: usize,
}

impl Window {
    /// Without a single block.
    const EMPTY: Self = Self {
        low: IVec2::ONE,
        high: IVec2::ZERO,
        side: 1,
    };

    /// All blocks that come so close to a place.
    fn around(grid: Grid, place: Vec2, reach: f32) -> Self {
        let [low, high] = [place - reach, place + reach].map(|corner| grid.cell_at(corner) / CELLS as i32);
        Self {
            low,
            high,
            side: grid.blocks,
        }
    }

    fn holds(self, block: usize) -> bool {
        let at = IVec2::new((block % self.side) as i32, (block / self.side) as i32);
        at.cmpge(self.low).all() && at.cmple(self.high).all()
    }

    fn blocks(self) -> impl Iterator<Item = usize> + use<> {
        (self.low.y..=self.high.y).flat_map(move |row| {
            let first = row as usize * self.side;
            first + self.low.x as usize..=first + self.high.x as usize
        })
    }
}

/// All meshes of a block at one level of detail.
#[derive(Default)]
struct Built {
    entities: Vec<Entity>,
    /// Their twins that throw shade.
    twins: Vec<Entity>,
    bytes: usize,
    /// Frame from which it can be shown.
    ready: u32,
}

#[derive(Default)]
struct Block {
    built: [Option<Built>; LEVELS],
    shown: Option<usize>,
}

/// A block that is being built.
struct Job {
    block: usize,
    level: usize,
    /// How many of its cells and of the steps of the next one are done.
    cell: usize,
    step: usize,
    built: Built,
}

/// A small piece of the work.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Piece {
    /// One step of drawing, and how much there is to draw in it.
    Draw(usize, usize),
    /// So many vertices and indices of a pile become a mesh. Is it the last one of this pile?
    Send(usize, (usize, usize), bool),
}

impl Piece {
    fn bytes(self) -> usize {
        match self {
            Self::Draw(..) => 0,
            Self::Send(pile, end, _) => bytes_of(pile, end),
        }
    }
}

/// Size of a mesh with so many vertices and indices of a pile.
fn bytes_of(pile: usize, end: (usize, usize)) -> usize {
    /// Of a normal, a place in the picture and a colour, which the shade of what is solid does without.
    const LOOKS: usize = 24;
    Geometry::bytes_of(end) - if pile == SOLID { LOOKS * end.0 } else { 0 }
}

/// Tells how many milliseconds of a frame have passed.
enum Clock {
    #[cfg(not(test))]
    Real(Instant),
    /// So many have passed, however long it really took: see `tests::pay`.
    #[cfg(test)]
    Pretended(std::cell::Cell<f32>),
}

impl Clock {
    fn passed(&self) -> f32 {
        match self {
            #[cfg(not(test))]
            Self::Real(began) => began.elapsed().as_secs_f32() * 1000.0,
            #[cfg(test)]
            Self::Pretended(passed) => passed.get(),
        }
    }
}

/// How long the pieces take on this machine, in milliseconds. So none begins that does not fit into the rest of a frame.
struct Pace {
    /// For every step, per thing that it draws. A cell with a platform or with the great tree takes many times as long as the one before.
    draw: [[f32; STEPS]; LEVELS],
    /// For a byte.
    send: f32,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            draw: [[0.0; STEPS]; LEVELS],
            send: 0.0,
        }
    }
}

impl Pace {
    /// A cell with much in it takes longer than the one before, so the longest times of late are what counts. Every other piece brings
    /// the expectation nearer to itself by this share.
    const FORGETS: f32 = 0.1;

    fn expected(&self, level: usize, piece: Piece) -> f32 {
        match piece {
            Piece::Draw(step, amount) => self.draw[level][step] * amount as f32,
            Piece::Send(..) => self.send * piece.bytes() as f32,
        }
    }

    /// `most`: a piece that somebody else has interrupted counts no more than this.
    fn learn(&mut self, level: usize, piece: Piece, took: f32, most: f32) {
        let (known, took) = match piece {
            // Empty or small ones say nothing about large ones.
            Piece::Draw(_, 0) => return,
            Piece::Send(..) if piece.bytes() < 20_000 => return,
            Piece::Draw(step, amount) => (&mut self.draw[level][step], took.min(most) / amount as f32),
            Piece::Send(..) => (&mut self.send, took.min(most) / piece.bytes() as f32),
        };
        *known = took.max(*known + Self::FORGETS * (took - *known));
    }
}

/// The first so many vertices and indices of a pile as a mesh that nobody sees yet, if there is anything in it.
fn hidden(
    pile: usize,
    geometry: &Geometry,
    end: (usize, usize),
    meshes: &mut Assets<Mesh>,
) -> Option<impl Bundle + use<>> {
    if end.1 == 0 {
        return None;
    }
    let (surface, mesh) = match pile {
        ..WATER => (surface_of(Layer::ALL[pile]), mesh_until(geometry, end)),
        WATER => (Surface::Water, mesh_until(geometry, end)),
        // Only the sun sees it, for whom all that is solid is alike.
        SOLID => (Surface::Bark, corners_until(geometry, end)),
        _ => (Surface::Leaves, mesh_until(geometry, end)),
    };
    let bounds = mesh.get_aabb().unwrap_or_default();
    Some((
        surface,
        Mesh3d(meshes.add(mesh)),
        Transform::from_translation(geometry.origin),
        Visibility::Hidden,
        bounds,
    ))
}

#[derive(Resource)]
pub struct Streamer {
    grid: Grid,
    levels: [Level; LEVELS],
    view: f32,
    rules: Stream,
    blocks: Vec<Block>,
    job: Option<Job>,
    /// Memory for the meshes that are being built. It is used again and again.
    parts: Parts,
    /// How much was in every pile before the last step of drawing.
    ends: [(usize, usize); PILES],
    pace: Pace,
    /// Where the camera is, seen from above.
    eye: Vec2,
    reach: f32,
    /// The blocks around it. All others have no meshes and throw no shade.
    window: Window,
    /// The highest leaf of every block, the highest one of all, and the lowest ground of all.
    tops: Vec<f32>,
    highest: f32,
    lowest: f32,
    /// Whether blocks that are drawn at a coarser level throw the shade of this one.
    lends_shade: [bool; LEVELS],
    /// How many metres every block is within the range from which shade can fall into view. Negative beyond it.
    shades: Vec<f32>,
    /// Camera, range and sun when this was measured, all in metres.
    measured: [f32; 5],
    /// By how much the second level ends earlier than it should, to save memory. Only strong machines ask for so much.
    saved: f32,
    frame: u32,
    bytes: usize,
    /// Bytes of the meshes that went to the graphics card in this frame.
    sent: usize,
    /// Blocks and levels that were missing at first.
    missing: usize,
    /// The camera has jumped, and something is still missing around it.
    has_jumped: bool,
    /// Nobody sees the forest at the moment, so it may take as long as it wants in every frame.
    hurries: bool,
}

/// How far the forest is drawn at the moment.
pub(crate) fn view_of(streamer: &Streamer, reach: f32) -> f32 {
    streamer.view * reach
}

impl Streamer {
    pub(crate) fn new(forest: &Forest, start: Vec3) -> Self {
        let data = &forest.land.data;
        let grid = forest.land.grid;
        let everywhere = (0..grid.cell_count()).flat_map(|cell| {
            let center = grid.cell_center(grid.cell(cell));
            (0..49).map(move |i| center + (Vec2::new((i % 7) as f32, (i / 7) as f32) - 3.0) * (CELL / 7.0))
        });
        // The coarsest level at which something throws shade.
        let last = |caster: Caster| (0..LEVELS).rev().find(|level| caster.casts(&data.levels[*level]));
        let tops = (0..grid.block_count()).map(|block| {
            grid.cells_of(block)
                .map(|cell| forest.top(cell))
                .fold(f32::MIN, f32::max)
        });
        let tops: Vec<f32> = tops.collect();
        let mut streamer = Self {
            grid,
            levels: data.levels,
            view: data.view,
            rules: data.stream,
            blocks: std::iter::repeat_with(Block::default)
                .take(grid.block_count())
                .collect(),
            job: None,
            parts: Parts::for_the_game(),
            ends: [(0, 0); PILES],
            pace: Pace::default(),
            eye: start.xz(),
            reach: 1.0,
            window: Window::EMPTY,
            highest: tops.iter().copied().fold(f32::MIN, f32::max),
            tops,
            lowest: everywhere
                .map(|at| forest.land.height(at.x, at.y))
                .fold(f32::MAX, f32::min)
                - 1.0,
            lends_shade: std::array::from_fn(|level| Caster::ALL.iter().any(|caster| last(*caster) == Some(level))),
            shades: vec![f32::MIN; grid.block_count()],
            measured: [f32::MAX; 5],
            saved: 0.0,
            frame: 0,
            bytes: 0,
            sent: 0,
            missing: 1,
            has_jumped: false,
            hurries: true,
        };
        streamer.window = streamer.window_now(&Sunlight::default());
        streamer.missing = streamer.count_missing().max(1);
        streamer
    }

    /// Where the camera is, seen from above.
    pub(crate) fn eye(&self) -> Vec2 {
        self.eye
    }

    /// Whether nobody sees the forest at the moment, because it is still loading or because the camera has jumped.
    pub(crate) fn hurries(&self) -> bool {
        self.hurries
    }

    /// How much of what is needed around the camera is there, from 0 to 1.
    pub fn share(&self) -> f32 {
        1.0 - (self.count_missing() as f32 / self.missing as f32).min(1.0)
    }

    /// Size of all meshes in bytes, counted once. The graphics card holds the same again.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Height below which there is no ground.
    pub(crate) fn lowest(&self) -> f32 {
        self.lowest
    }

    /// The block in which the camera is.
    fn below(&self) -> usize {
        let block = self.grid.cell_at(self.eye) / CELLS as i32;
        block.y as usize * self.grid.blocks + block.x as usize
    }

    fn distance(&self, block: usize) -> f32 {
        self.grid.block_distance(block, self.eye)
    }

    /// Distance up to which a level is built ahead of time.
    fn wanted(&self, level: usize) -> f32 {
        if level == FAR {
            self.rules.keep.max(self.view * self.reach + self.rules.ahead)
        } else {
            let reach = |level: usize| self.levels[level].reach * self.reach;
            reach(level).min(reach(FAR - 1) - self.saved) + self.rules.ahead
        }
    }

    /// Distance up to which a level is shown.
    fn edge(&self, level: usize) -> f32 {
        if level == FAR {
            // The view distance counts to the middle of a cell.
            self.view * self.reach - 0.5 * CELL
        } else {
            self.wanted(level) - self.rules.ahead
        }
    }

    /// Uses the memory but never overruns it.
    fn save_memory(&mut self) {
        /// Metres per frame.
        const PACE: f32 = 0.5;
        let used = self.bytes as f32 / (self.rules.most * 1e6);
        if used > 1.0 {
            self.saved += PACE;
        } else if used < 0.9 {
            self.saved = (self.saved - 0.2 * PACE).max(0.0);
        }
    }

    /// The blocks from which something can be seen around the camera, or was seen a moment ago.
    fn window_now(&self, sunlight: &Sunlight) -> Window {
        // The higher something is, the farther from it falls its shade.
        let away = sunlight.slope.length() * (self.highest - self.lowest).max(0.0);
        let shade = sunlight.reach + self.rules.ahead + away;
        // Everything is measured to a metre.
        let reach = self.wanted(FAR).max(shade) + self.rules.behind + 1.0;
        Window::around(self.grid, self.eye, reach)
    }

    /// Moves the window along with the camera, and drops what is outside of it now.
    fn look_around(&mut self, sunlight: &Sunlight, world: &mut World) {
        let window = self.window_now(sunlight);
        if window != self.window {
            for block in self.window.blocks().filter(|block| !window.holds(*block)) {
                self.shades[block] = f32::MIN;
                self.blocks[block].shown = None;
                (0..LEVELS).for_each(|level| self.give_back(block, level, world));
            }
            self.window = window;
        }
        // Work for a place that the camera has left is in vain.
        let is_vain = self
            .job
            .as_ref()
            .is_some_and(|job| !window.holds(job.block) || self.within(job.block, job.level) < -self.rules.behind);
        if is_vain && let Some(job) = self.job.take() {
            for entity in job.built.entities.iter().chain(&job.built.twins) {
                world.despawn(*entity);
            }
            self.parts.clear(Vec3::ZERO);
            self.ends = [(0, 0); PILES];
        }
    }

    /// Drops the meshes of a block at a level of detail.
    fn give_back(&mut self, block: usize, level: usize, world: &mut World) {
        let Some(built) = self.blocks[block].built[level].take() else {
            return;
        };
        self.bytes -= built.bytes;
        for entity in built.entities.iter().chain(&built.twins) {
            world.despawn(*entity);
        }
    }

    /// Measures which blocks can throw shade into the view, in whatever direction the camera turns.
    fn measure_shades(&mut self, sunlight: &Sunlight) {
        let reach = sunlight.reach + self.rules.ahead - self.saved;
        let shift = sunlight.slope * 50.0;
        let now = [self.eye.x, self.eye.y, reach, shift.x, shift.y];
        // Everything is built much earlier than needed, so a metre makes no difference.
        if now
            .iter()
            .zip(&self.measured)
            .all(|(now, then)| (now - then).abs() < 1.0)
        {
            return;
        }
        self.measured = now;
        for block in self.window.blocks() {
            // The higher something is, the farther from it falls its shade.
            let away = |height: f32| self.grid.block_distance(block, self.eye + sunlight.slope * height);
            let highest = (self.tops[block] - self.lowest).max(0.0);
            if sunlight.reach == 0.0 || away(0.0) - sunlight.slope.length() * highest > reach + self.rules.behind {
                self.shades[block] = f32::MIN;
                continue;
            }
            // The distance to a square is convex along a line, so narrowing the range finds the nearest point.
            let (mut low, mut high) = (0.0, highest);
            for _ in 0..9 {
                let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
                if away(a) < away(b) { high = b } else { low = a }
            }
            self.shades[block] = reach - away(low).min(away(high));
        }
    }

    /// How many metres a block is within the range in which a level has to be ready. Negative beyond it.
    fn within(&self, block: usize, level: usize) -> f32 {
        let picture = self.wanted(level) - self.distance(block);
        if self.lends_shade[level] {
            picture.max(self.shades[block])
        } else {
            picture
        }
    }

    fn is_missing(&self, block: usize, level: usize) -> bool {
        self.blocks[block].built[level].is_none() && self.within(block, level) > 0.0
    }

    /// Whether a block is so far away that nobody sees it soon: its farthest level is wanted, but the picture does not wait for it.
    fn is_ahead(&self, block: usize, level: usize) -> bool {
        level == FAR && self.distance(block) > self.edge(FAR) + self.rules.ahead
    }

    fn count_missing(&self) -> usize {
        let blocks = self.window.blocks();
        let all = blocks.flat_map(|block| (0..LEVELS).map(move |level| (block, level)));
        all.filter(|(block, level)| self.is_missing(*block, *level) && !self.is_ahead(*block, *level))
            .count()
    }

    /// What to build next: first the farthest level, so that there is no hole, and then whatever is nearest. But nobody has to wait for what is
    /// ahead before he sees the forest.
    fn next_job(&self) -> Option<Job> {
        let is_full = self.bytes as f32 > self.rules.most * 1e6;
        // Up to here the finest level is shown.
        let near = self.edge(0);
        let mut best: Option<(f32, usize, usize)> = None;
        for block in self.window.blocks() {
            let distance = self.distance(block);
            for level in 0..LEVELS {
                if self.is_missing(block, level) && (level == FAR || !is_full) {
                    let urgency = match level {
                        FAR if !(self.hurries && self.is_ahead(block, level)) => distance - 1e6,
                        // Behind the finest level this one is needed later.
                        1 if distance < near => distance + near,
                        _ => distance,
                    };
                    if best.is_none_or(|(least, ..)| urgency < least) {
                        best = Some((urgency, block, level));
                    }
                }
            }
        }
        best.map(|(_, block, level)| Job {
            block,
            level,
            cell: 0,
            step: 0,
            built: Built::default(),
        })
    }

    fn pile(&self, pile: usize) -> &Geometry {
        match pile {
            ..WATER => self.parts.get(Layer::ALL[pile]),
            WATER => self.parts.water(),
            SOLID => self.parts.solid(),
            _ => self.parts.cover(Cover::ALL[pile - SOLID - 1]),
        }
    }

    /// Takes away the beginning of a pile, which is a mesh by now.
    fn drop_first(&mut self, pile: usize, end: (usize, usize)) {
        match pile {
            ..WATER => self.parts.at(Layer::ALL[pile]).drop_first(end),
            WATER => self.parts.water_at().drop_first(end),
            SOLID => self.parts.drop_first_of_solid(end),
            _ => self.parts.cover_at(Cover::ALL[pile - SOLID - 1]).drop_first(end),
        }
    }

    /// The next piece of the work, if there is anything to do.
    fn next_piece(&mut self, forest: &Forest) -> Option<Piece> {
        if self.job.is_none() {
            self.job = self.next_job();
        }
        let step = self.job.as_ref()?.step;
        // No mesh is larger than what may be sent in one frame. A pile that has grown beyond that goes at once, without what the last step
        // has added.
        let most = self.rules.sent * 1000.0;
        for pile in 0..PILES {
            let end = self.ends[pile];
            if bytes_of(pile, self.pile(pile).end()) as f32 > most && end.1 > 0 {
                return Some(Piece::Send(pile, end, false));
            }
        }
        Some(if step < STEPS {
            let job = self.job.as_ref()?;
            let cell = self.grid.cells_of(job.block).nth(job.cell).unwrap_or_default();
            Piece::Draw(step, forest.amount(cell, step, job.level))
        } else {
            Piece::Send(step - STEPS, self.pile(step - STEPS).end(), true)
        })
    }

    /// Whether a piece fits into what is left of a frame: into so many milliseconds, and into the kilobytes that may be sent.
    fn fits(&self, piece: Piece, level: usize, left: f32, most: f32) -> bool {
        /// No two cells are alike. A piece also has to fit if it takes so many times as long as expected.
        const CARE: f32 = 1.5;
        self.pace.expected(level, piece) * CARE <= left && (self.sent + piece.bytes()) as f32 <= most * 1000.0
    }

    /// Does one piece of the work.
    fn work(&mut self, piece: Piece, forest: &Forest, world: &mut World) {
        let Some(mut job) = self.job.take() else {
            return;
        };
        // Close to the camera every cell has meshes of its own, because fewer of them are in view.
        let is_split = job.level == 0;
        match piece {
            Piece::Draw(step, _) => {
                let cell = self.grid.cells_of(job.block).nth(job.cell).unwrap_or_default();
                if step == 0 && (is_split || job.cell == 0) {
                    let origin = if is_split {
                        self.grid.cell_center(self.grid.cell(cell))
                    } else {
                        self.grid.block_center(job.block)
                    };
                    self.parts.clear(Vec3::new(origin.x, 0.0, origin.y));
                }
                self.ends = std::array::from_fn(|pile| self.pile(pile).end());
                forest.draw(cell, step, job.level, &mut self.parts);
            }
            Piece::Send(pile, end, is_last) => {
                self.send(pile, end, &mut job, world);
                self.ends[pile] = (0, 0);
                if !is_last {
                    self.drop_first(pile, end);
                    self.job = Some(job);
                    return;
                }
            }
        }
        job.step += 1;
        let is_last = job.cell + 1 == CELLS * CELLS;
        if job.step == if is_split || is_last { STEPS + PILES } else { STEPS } {
            job.step = 0;
            job.cell += 1;
        }
        if job.cell < CELLS * CELLS {
            self.job = Some(job);
        } else {
            job.built.ready = self.frame + DELIVERY;
            self.bytes += job.built.bytes;
            self.blocks[job.block].built[job.level] = Some(job.built);
        }
    }

    /// Turns the first so many vertices and indices of a pile into a mesh, for the picture or for the sun.
    fn send(&mut self, pile: usize, end: (usize, usize), job: &mut Job, world: &mut World) {
        let meshes = &mut world.resource_mut::<Assets<Mesh>>();
        let Some(mesh) = hidden(pile, self.pile(pile), end, meshes) else {
            return;
        };
        if pile > WATER {
            let caster = if pile == SOLID { Caster::Solid } else { Caster::Leaves };
            let shade = Shade {
                block: job.block,
                level: job.level,
                caster,
            };
            job.built.twins.push(world.spawn((shade, mesh)).id());
        } else {
            let mut picture = world.spawn((Chunk, NotShadowCaster, mesh));
            if job.level > 0 {
                picture.insert(Coarse);
            }
            job.built.entities.push(picture.id());
        }
        let bytes = bytes_of(pile, end);
        job.built.bytes += bytes;
        self.sent += bytes;
    }

    /// The level that a block should be shown with, or none beyond the view.
    fn suitable(&self, block: usize) -> Option<usize> {
        let distance = self.distance(block);
        let shown = self.blocks[block].shown;
        (0..LEVELS).find(|level| {
            let stays = shown.is_some_and(|shown| shown <= *level);
            distance < self.edge(*level) + if stays { self.rules.hysteresis } else { 0.0 }
        })
    }

    fn is_ready(&self, block: usize, level: usize) -> bool {
        let built = self.blocks[block].built[level].as_ref();
        built.is_some_and(|built| built.ready <= self.frame)
    }

    /// The first level that fits, beginning with this one, then the coarser ones, then the finer ones.
    fn first_level(level: usize, fits: impl Fn(&usize) -> bool) -> Option<usize> {
        (level..LEVELS).chain((0..level).rev()).find(fits)
    }

    /// The best level that is ready: the suitable one, or a coarser one, or a finer one.
    fn best(&self, block: usize) -> Option<usize> {
        Self::first_level(self.suitable(block)?, |level| self.is_ready(block, *level))
    }

    /// The level whose shade a block throws: the one that is drawn, or the nearest one that has this shade. Blocks beyond the view can
    /// still throw shade into it.
    pub(crate) fn level_of_shade(&self, block: usize, caster: Caster) -> Option<usize> {
        let shown = self.blocks[block].shown.unwrap_or(FAR);
        Self::first_level(shown, |level| {
            caster.casts(&self.levels[*level]) && self.is_ready(block, *level)
        })
    }

    /// Shows every block at its best level and drops what is far behind.
    fn show(&mut self, world: &mut World) {
        for block in self.window.blocks() {
            let best = self.best(block);
            let shown = self.blocks[block].shown;
            if best != shown {
                let mut set = |level: Option<usize>, wanted: Visibility| {
                    let built = level.and_then(|level| self.blocks[block].built[level].as_ref());
                    for entity in built.iter().flat_map(|built| &built.entities) {
                        if let Some(mut visibility) = world.get_mut::<Visibility>(*entity) {
                            visibility.set_if_neq(wanted);
                        }
                    }
                };
                set(shown, Visibility::Hidden);
                set(best, Visibility::Inherited);
                self.blocks[block].shown = best;
            }
            for level in 0..LEVELS {
                let is_behind = self.within(block, level) < -self.rules.behind;
                if is_behind && best != Some(level) {
                    self.give_back(block, level, world);
                }
            }
        }
    }

    /// Builds as much as fits into this frame, which began then.
    fn build(&mut self, forest: &Forest, world: &mut World, clock: &Clock) {
        let (budget, most) = if self.hurries {
            (self.rules.loading, f32::MAX)
        } else if self.is_missing(self.below(), 0) {
            (self.rules.urgent, self.rules.sent)
        } else {
            (self.rules.calm, self.rules.sent)
        };
        self.sent = 0;
        let mut is_first = true;
        while let Some(piece) = self.next_piece(forest) {
            let level = self.job.as_ref().map_or(FAR, |job| job.level);
            // The first piece of a frame always begins, or a weak machine would never get anywhere.
            if !is_first && !self.fits(piece, level, budget - clock.passed(), most) {
                break;
            }
            is_first = false;
            let begins = clock.passed();
            #[cfg(test)]
            let before = tests::piled(self);
            self.work(piece, forest, world);
            #[cfg(test)]
            tests::pay(clock, piece, tests::piled(self).saturating_sub(before));
            self.pace.learn(level, piece, clock.passed() - begins, budget);
        }
    }
}

/// Goes on with the forest around the camera. Everything that this costs has to be inside the limit, so meshes and what shows them come into
/// the world and leave it right here: commands would do it after the clock has stopped.
pub(crate) fn stream(world: &mut World, cameras: &mut QueryState<&Transform, With<MainCamera>>) {
    #[cfg(not(test))]
    let clock = Clock::Real(Instant::now());
    #[cfg(test)]
    let clock = tests::clock();
    let state = world.get_resource::<State<AppState>>();
    let is_loading = state.is_some_and(|state| *state.get() == AppState::Loading);
    let reach = world.resource::<Detail>().reach;
    // While loading, the surroundings of the start count, wherever the camera is.
    let camera = cameras.single(world).ok().filter(|_| !is_loading);
    let eye = camera.map(|camera| camera.translation.xz());
    world.try_resource_scope(|world, woods: Mut<Woods>| {
        world.try_resource_scope(|world, mut streamer: Mut<Streamer>| {
            let streamer = &mut *streamer;
            streamer.frame += 1;
            streamer.reach = reach;
            streamer.save_memory();
            if let Some(eye) = eye {
                streamer.has_jumped |= eye.distance(streamer.eye) > JUMP;
                streamer.eye = eye;
            }
            world.resource_scope(|world, sunlight: Mut<Sunlight>| {
                streamer.look_around(&sunlight, world);
                streamer.measure_shades(&sunlight);
            });
            streamer.show(world);
            let share = streamer.share();
            streamer.has_jumped &= share < 1.0;
            streamer.hurries = is_loading || streamer.has_jumped;
            world.resource_mut::<Surroundings>().set_if_neq(Surroundings(share));
            streamer.build(&woods.0, world, &clock);
        })
    });
}

#[cfg(test)]
mod tests;
