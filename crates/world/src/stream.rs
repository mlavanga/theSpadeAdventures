//! Keeps the meshes around the camera as fine as they have to be.
//!
//! The farthest level of detail exists for every block of the forest, so there is never a hole. The two nearer levels are built ahead
//! of the camera, a small piece per frame and the nearest block first, and dropped behind it. A block changes to another level only
//! when all of its meshes are ready.

use std::time::Duration;

use bevy::camera::primitives::MeshAabb;
use bevy::light::NotShadowCaster;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use ts_contracts::{AppState, Detail, MainCamera, Surroundings};
use ts_flora::{Forest, Layer, Parts, STEPS};
use ts_worldgen::{CELL, CELLS, Grid, Level, Stream};

use crate::{Woods, mesh_of, surface_of};

/// The three levels of detail, from near to far.
const LEVELS: usize = 3;
const FAR: usize = LEVELS - 1;
/// Frames until the graphics card has received a mesh for certain.
const DELIVERY: u32 = 3;
/// A block changes back to a coarser level only when it is this much farther away.
const HYSTERESIS: f32 = 3.0;
/// Metres in one frame that only a cut to another scene can be. Then the new surroundings are built as fast as while loading.
const JUMP: f32 = 15.0;

/// One mesh of the forest.
#[derive(Component)]
pub(crate) struct Chunk;

/// All meshes of a block at one level of detail.
#[derive(Default)]
struct Built {
    entities: Vec<Entity>,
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
    /// Where the camera is, seen from above.
    eye: Vec2,
    reach: f32,
    /// By how much the second level ends earlier than it should, to save memory. Only strong machines ask for so much.
    saved: f32,
    frame: u32,
    bytes: usize,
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
            eye: start.xz(),
            reach: 1.0,
            saved: 0.0,
            frame: 0,
            bytes: 0,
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

    fn is_missing(&self, block: usize, level: usize) -> bool {
        self.blocks[block].built[level].is_none() && self.distance(block) < self.wanted(level)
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

    /// Does one small piece of the work. Returns false when there is nothing to do.
    fn work(&mut self, forest: &Forest, commands: &mut Commands, meshes: &mut Assets<Mesh>) -> bool {
        let Some(mut job) = self.job.take().or_else(|| self.next_job()) else {
            return false;
        };
        let cell = self.grid.cells_of(job.block).nth(job.cell).unwrap_or_default();
        // Close to the camera every cell has meshes of its own, because fewer of them are in view.
        let is_split = job.level == 0;
        let origin = if is_split {
            self.grid.cell_center(self.grid.cell(cell))
        } else {
            self.grid.block_center(job.block)
        };
        if job.step == 0 && (is_split || job.cell == 0) {
            self.parts.clear(Vec3::new(origin.x, 0.0, origin.y));
        }
        let is_last = job.cell + 1 == CELLS * CELLS;
        if job.step < STEPS {
            forest.draw(cell, job.step, job.level, &mut self.parts);
        } else if let Some(layer) = Layer::ALL.get(job.step - STEPS) {
            self.deliver(*layer, &mut job.built, job.level, commands, meshes);
        }
        job.step += 1;
        let steps = if is_split || is_last {
            STEPS + Layer::ALL.len()
        } else {
            STEPS
        };
        if job.step == steps {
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
        true
    }

    /// Turns the finished geometry of a layer into a hidden mesh.
    fn deliver(
        &self,
        layer: Layer,
        built: &mut Built,
        level: usize,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
    ) {
        let geometry = self.parts.get(layer);
        if geometry.triangles() == 0 {
            return;
        }
        let detail = &self.levels[level];
        let casts = match layer {
            Layer::Ground | Layer::Mud => false,
            Layer::Wood | Layer::Planks => detail.wood_casts,
            Layer::Foliage | Layer::Stone | Layer::Metal => detail.small_casts,
        };
        let mesh = mesh_of(geometry);
        let bounds = mesh.get_aabb().unwrap_or_default();
        let mut entity = commands.spawn((
            Chunk,
            surface_of(layer),
            Mesh3d(meshes.add(mesh)),
            Transform::from_translation(geometry.origin),
            Visibility::Hidden,
            bounds,
        ));
        if !casts {
            entity.insert(NotShadowCaster);
        }
        built.entities.push(entity.id());
        built.bytes += geometry.bytes();
    }

    /// The level that a block should be shown with, or none beyond the view.
    fn suitable(&self, block: usize) -> Option<usize> {
        let distance = self.distance(block);
        let shown = self.blocks[block].shown;
        (0..LEVELS).find(|level| {
            let stays = shown.is_some_and(|shown| shown <= *level);
            distance < self.edge(*level) + if stays { HYSTERESIS } else { 0.0 }
        })
    }

    /// The best level that is ready: the suitable one, or a coarser one, or a finer one.
    fn best(&self, block: usize) -> Option<usize> {
        let suitable = self.suitable(block)?;
        let is_ready = |level: &usize| {
            self.blocks[block].built[*level]
                .as_ref()
                .is_some_and(|built| built.ready <= self.frame)
        };
        (suitable..LEVELS)
            .find(is_ready)
            .or_else(|| (0..suitable).rev().find(is_ready))
    }
}

pub(crate) fn stream(
    mut commands: Commands,
    woods: Option<Res<Woods>>,
    streamer: Option<ResMut<Streamer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    detail: Res<Detail>,
    state: Option<Res<State<AppState>>>,
    camera: Query<&Transform, With<MainCamera>>,
    mut chunks: Query<&mut Visibility, With<Chunk>>,
    mut surroundings: ResMut<Surroundings>,
) {
    let (Some(woods), Some(mut streamer)) = (woods, streamer) else {
        return;
    };
    let began = Instant::now();
    let streamer = &mut *streamer;
    let is_loading = state.is_some_and(|state| *state.get() == AppState::Loading);
    streamer.frame += 1;
    streamer.reach = detail.reach;
    streamer.save_memory();
    // While loading, the surroundings of the start count, wherever the camera is.
    if !is_loading && let Ok(camera) = camera.single() {
        let eye = camera.translation.xz();
        streamer.has_jumped |= eye.distance(streamer.eye) > JUMP;
        streamer.eye = eye;
    }
    for block in 0..streamer.blocks.len() {
        let best = streamer.best(block);
        let shown = streamer.blocks[block].shown;
        if best != shown {
            let mut set = |level: Option<usize>, wanted: Visibility| {
                let built = level.and_then(|level| streamer.blocks[block].built[level].as_ref());
                for entity in built.iter().flat_map(|built| &built.entities) {
                    if let Ok(mut visibility) = chunks.get_mut(*entity) {
                        visibility.set_if_neq(wanted);
                    }
                }
            };
            set(shown, Visibility::Hidden);
            set(best, Visibility::Inherited);
            streamer.blocks[block].shown = best;
        }
        for level in 0..LEVELS {
            let is_behind = streamer.distance(block) > streamer.wanted(level) + streamer.rules.behind;
            if is_behind
                && best != Some(level)
                && let Some(built) = streamer.blocks[block].built[level].take()
            {
                streamer.bytes -= built.bytes;
                built
                    .entities
                    .iter()
                    .for_each(|entity| commands.entity(*entity).despawn());
            }
        }
    }
    let budget = if is_loading || streamer.has_jumped {
        streamer.rules.loading
    } else if streamer.is_missing(streamer.below(), 0) {
        streamer.rules.urgent
    } else {
        streamer.rules.calm
    };
    let budget = Duration::from_secs_f32(budget / 1000.0);
    while began.elapsed() < budget && streamer.work(&woods.0, &mut commands, &mut meshes) {}
    let share = streamer.share();
    streamer.has_jumped &= share < 1.0;
    surroundings.set_if_neq(Surroundings(share));
}

#[cfg(test)]
mod tests;
