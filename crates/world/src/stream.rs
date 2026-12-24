//! Keeps the meshes around the camera as fine as they have to be.
//!
//! The farthest level of detail exists for every block of the forest, so there is never a hole. The two nearer levels are built ahead
//! of the camera, a small piece per frame and the nearest block first, and dropped behind it. A block changes to another level only
//! when all of its meshes are ready. The level from which it takes its shade is another matter, see `shade.rs`.

use bevy::camera::primitives::MeshAabb;
use bevy::light::NotShadowCaster;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use ts_contracts::{AppState, Detail, MainCamera, Surroundings};
use ts_flora::{Cover, Forest, Geometry, Layer, Parts, STEPS};
use ts_worldgen::{CELL, CELLS, Grid, Level, Stream};

use crate::shade::{Shade, Sunlight, casts};
use crate::{Woods, mesh_until, surface_of};

/// The three levels of detail, from near to far.
const LEVELS: usize = 3;
const FAR: usize = LEVELS - 1;
/// Frames until the graphics card has received a mesh for certain.
const DELIVERY: u32 = 3;
/// What is drawn piles up in so many geometries: one for every layer, and then the covers.
const PILES: usize = Layer::ALL.len() + Cover::ALL.len();
/// Metres in one frame that only a cut to another scene can be. Then the new surroundings are built as fast as while loading.
const JUMP: f32 = 15.0;

/// One mesh of the forest.
#[derive(Component)]
pub(crate) struct Chunk;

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

impl Job {
    fn shade(&self, layer: Layer) -> Shade {
        Shade {
            block: self.block,
            level: self.level,
            layer,
        }
    }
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
            Self::Send(_, end, _) => Geometry::bytes_of(end),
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

/// The first so many vertices and indices of a geometry as a mesh that nobody sees yet, if there is anything in it.
fn hidden(
    geometry: &Geometry,
    end: (usize, usize),
    layer: Layer,
    meshes: &mut Assets<Mesh>,
) -> Option<impl Bundle + Clone> {
    if end.1 == 0 {
        return None;
    }
    let mesh = mesh_until(geometry, end);
    let bounds = mesh.get_aabb().unwrap_or_default();
    Some((
        surface_of(layer),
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
    /// The highest leaf of every block, and the lowest ground of all.
    tops: Vec<f32>,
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
}

/// How far the forest is drawn at the moment.
pub(crate) fn view_of(streamer: &Streamer, reach: f32) -> f32 {
    streamer.view * reach
}

impl Streamer {
    pub(crate) fn new(forest: &Forest, start: Vec3) -> Self {
        let data = &forest.land.data;
        let grid = forest.land.grid;
        let highest = |cell: usize| {
            let twigs = forest.cells[cell].trees.iter().flat_map(|tree| &tree.twigs);
            twigs
                .map(|twig| twig.from.y + twig.way.length())
                .fold(f32::MIN, f32::max)
        };
        let everywhere = (0..grid.cell_count()).flat_map(|cell| {
            let center = grid.cell_center(grid.cell(cell));
            (0..49).map(move |i| center + (Vec2::new((i % 7) as f32, (i / 7) as f32) - 3.0) * (CELL / 7.0))
        });
        // The coarsest level at which something throws shade.
        let last = |layer: Layer| (0..LEVELS).rev().find(|level| casts(layer, &data.levels[*level]));
        let mut streamer = Self {
            grid,
            levels: data.levels,
            view: data.view,
            rules: data.stream,
            blocks: std::iter::repeat_with(Block::default)
                .take(grid.block_count())
                .collect(),
            job: None,
            parts: Parts::default(),
            ends: [(0, 0); PILES],
            pace: Pace::default(),
            eye: start.xz(),
            reach: 1.0,
            tops: (0..grid.block_count())
                .map(|block| grid.cells_of(block).map(highest).fold(f32::MIN, f32::max))
                .collect(),
            lowest: everywhere
                .map(|at| forest.land.height(at.x, at.y))
                .fold(f32::MAX, f32::min)
                - 1.0,
            lends_shade: std::array::from_fn(|level| Layer::ALL.iter().any(|layer| last(*layer) == Some(level))),
            shades: vec![f32::MIN; grid.block_count()],
            measured: [f32::MAX; 5],
            saved: 0.0,
            frame: 0,
            bytes: 0,
            sent: 0,
            missing: 1,
            has_jumped: false,
        };
        streamer.missing = streamer.count_missing().max(1);
        streamer
    }

    /// Where the camera is, seen from above.
    pub(crate) fn eye(&self) -> Vec2 {
        self.eye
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
        for block in 0..self.blocks.len() {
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

    fn count_missing(&self) -> usize {
        let blocks = (0..self.blocks.len()).flat_map(|block| (0..LEVELS).map(move |level| (block, level)));
        blocks.filter(|(block, level)| self.is_missing(*block, *level)).count()
    }

    /// What to build next: first the farthest level, so that there is no hole, and then whatever is nearest.
    fn next_job(&self) -> Option<Job> {
        let is_full = self.bytes as f32 > self.rules.most * 1e6;
        let mut best: Option<(f32, usize, usize)> = None;
        for block in 0..self.blocks.len() {
            let distance = self.distance(block);
            for level in 0..LEVELS {
                if self.is_missing(block, level) && (level == FAR || !is_full) {
                    let urgency = match level {
                        FAR => distance - 1e6,
                        0 => distance,
                        // Behind the finest level this one is needed later.
                        _ if distance < self.levels[0].reach * self.reach => {
                            distance + self.levels[0].reach * self.reach
                        }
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
        match Layer::ALL.get(pile) {
            Some(layer) => self.parts.get(*layer),
            None => self.parts.cover(Cover::ALL[pile - Layer::ALL.len()]),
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
            if self.pile(pile).bytes() as f32 > most && end.1 > 0 {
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
                    let geometry = match Layer::ALL.get(pile) {
                        Some(layer) => self.parts.at(*layer),
                        None => self.parts.cover_at(Cover::ALL[pile - Layer::ALL.len()]),
                    };
                    geometry.drop_first(end);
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

    /// Turns the first so many vertices and indices of a pile into a mesh, with a twin for the sun if it throws shade.
    fn send(&mut self, pile: usize, end: (usize, usize), job: &mut Job, world: &mut World) {
        // Behind the layers come the covers, which only throw the shade of leaves.
        let drawn = Layer::ALL.get(pile).copied();
        let layer = drawn.unwrap_or(Layer::Foliage);
        let meshes = &mut world.resource_mut::<Assets<Mesh>>();
        let Some(mesh) = hidden(self.pile(pile), end, layer, meshes) else {
            return;
        };
        if drawn.is_none() || (layer != Layer::Foliage && casts(layer, &self.levels[job.level])) {
            let twin = world.spawn((job.shade(layer), mesh.clone()));
            job.built.twins.push(twin.id());
        }
        if drawn.is_some() {
            let picture = world.spawn((Chunk, NotShadowCaster, mesh));
            job.built.entities.push(picture.id());
        }
        let bytes = Geometry::bytes_of(end);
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
    pub(crate) fn caster(&self, block: usize, layer: Layer) -> Option<usize> {
        let shown = self.blocks[block].shown.unwrap_or(FAR);
        Self::first_level(shown, |level| {
            casts(layer, &self.levels[*level]) && self.is_ready(block, *level)
        })
    }

    /// Shows every block at its best level and drops what is far behind.
    fn show(&mut self, world: &mut World) {
        for block in 0..self.blocks.len() {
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
                if is_behind
                    && best != Some(level)
                    && let Some(built) = self.blocks[block].built[level].take()
                {
                    self.bytes -= built.bytes;
                    for entity in built.entities.iter().chain(&built.twins) {
                        world.despawn(*entity);
                    }
                }
            }
        }
    }

    /// Builds as much as fits into this frame, which began then.
    fn build(&mut self, forest: &Forest, world: &mut World, is_loading: bool, began: Instant) {
        let (budget, most) = if is_loading || self.has_jumped {
            (self.rules.loading, f32::MAX)
        } else if self.is_missing(self.below(), 0) {
            (self.rules.urgent, self.rules.sent)
        } else {
            (self.rules.calm, self.rules.sent)
        };
        self.sent = 0;
        let passed = |since: Instant| since.elapsed().as_secs_f32() * 1000.0;
        let mut is_first = true;
        while let Some(piece) = self.next_piece(forest) {
            let level = self.job.as_ref().map_or(FAR, |job| job.level);
            // The first piece of a frame always begins, or a weak machine would never get anywhere.
            if !is_first && !self.fits(piece, level, budget - passed(began), most) {
                break;
            }
            is_first = false;
            let begins = Instant::now();
            self.work(piece, forest, world);
            self.pace.learn(level, piece, passed(begins), budget);
        }
    }
}

/// Goes on with the forest around the camera. Everything that this costs has to be inside the limit, so meshes and what shows them come into
/// the world and leave it right here: commands would do it after the clock has stopped.
pub(crate) fn stream(world: &mut World, cameras: &mut QueryState<&Transform, With<MainCamera>>) {
    let began = Instant::now();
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
            streamer.measure_shades(world.resource::<Sunlight>());
            streamer.show(world);
            let share = streamer.share();
            streamer.has_jumped &= share < 1.0;
            world.resource_mut::<Surroundings>().set_if_neq(Surroundings(share));
            streamer.build(&woods.0, world, is_loading, began);
        })
    });
}

#[cfg(test)]
mod tests;
