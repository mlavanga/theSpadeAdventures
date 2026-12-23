//! One run: wait until everything is loaded, warm up, record, report.

use crate::{
    config::Config,
    forest::{Counts, PathClock},
    hooks,
    panel::{self, Panel},
    scaler::InternalSize,
    stats::{Samples, Summary},
};
use bevy::{
    diagnostic::DiagnosticsStore,
    platform::time::Instant,
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache, renderer::RenderAdapterInfo},
    window::PrimaryWindow,
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

/// Frames without a waiting pipeline before the scene counts as loaded.
const SETTLED_FRAMES: u32 = 30;
/// Room for this many frames per second, so that recording never allocates.
const MAX_RATE: f32 = 1000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Loading,
    Warmup,
    Recording,
    Done,
}

/// Hash of the generated geometry: equal on every target if the generator is deterministic.
#[derive(Resource)]
pub struct SceneHash(pub u64);

/// Frames in a row in which no pipeline was waiting to be compiled.
#[derive(Clone, Default, Resource)]
struct Settled(Arc<AtomicU32>);

#[derive(Resource)]
pub struct Run {
    phase: Phase,
    phase_start: Instant,
    frame_start: Instant,
    frames: Samples,
    /// Time of the main schedule. In the browser that includes rendering, natively another thread renders.
    main_thread: Samples,
    visible: Visible,
}

/// Running minimum, maximum and mean.
#[derive(Clone, Copy, Debug, Default, Serialize)]
struct Range {
    min: u32,
    avg: f32,
    max: u32,
    #[serde(skip)]
    count: u32,
}

impl Range {
    fn add(&mut self, value: u32) {
        self.min = if self.count == 0 { value } else { self.min.min(value) };
        self.max = self.max.max(value);
        self.count += 1;
        self.avg += (value as f32 - self.avg) / self.count as f32;
    }
}

/// What the page and the scripts can ask for at any time.
#[derive(Serialize)]
struct State<'a> {
    phase: Phase,
    config: &'a Config,
    adapter: &'a str,
    backend: String,
    driver: &'a str,
    window_px: UVec2,
    internal_px: UVec2,
    scale_factor: f32,
    path_seconds: f32,
    /// Left, top, width and height in physical pixels.
    panel_px: Option<[u32; 4]>,
    scene_hash: String,
    counts: Counts,
    #[serde(flatten)]
    result: Option<RunResult>,
}

#[derive(Serialize)]
struct RunResult {
    seconds: f32,
    frames: usize,
    avg_ms: f32,
    p50_ms: f32,
    p95_ms: f32,
    p99_ms: f32,
    max_ms: f32,
    main_thread_ms: f32,
    main_thread_p95_ms: f32,
    visible: Visible,
    /// Milliseconds per render pass, only with the `gpu` switch and only natively.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    gpu_passes: BTreeMap<String, f64>,
}

/// Forest meshes and triangles that passed the engine's culling, main view and shadow map together.
#[derive(Clone, Copy, Debug, Default, Serialize)]
struct Visible {
    draws: Range,
    triangles: Range,
}

pub struct RunPlugin;

impl Plugin for RunPlugin {
    fn build(&self, app: &mut App) {
        let config = app.world().resource::<Config>();
        let capacity = (config.bench * MAX_RATE) as usize;
        let now = Instant::now();
        app.insert_resource(Run {
            phase: Phase::Loading,
            phase_start: now,
            frame_start: now,
            frames: Samples::with_capacity(capacity),
            main_thread: Samples::with_capacity(capacity),
            visible: Visible::default(),
        });
        let settled = Settled::default();
        app.insert_resource(settled.clone())
            .add_systems(First, (advance, sweep).chain())
            .add_systems(Last, (measure_main_thread, publish).chain());
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .insert_resource(settled)
                .add_systems(Render, watch_pipelines.in_set(RenderSystems::Cleanup));
        }
    }
}

fn watch_pipelines(cache: Res<PipelineCache>, settled: Res<Settled>) {
    if cache.waiting_pipelines().next().is_none() {
        settled.0.fetch_add(1, Ordering::Relaxed);
    } else {
        settled.0.store(0, Ordering::Relaxed);
    }
}

fn advance(config: Res<Config>, settled: Res<Settled>, mut run: ResMut<Run>, mut clock: ResMut<PathClock>) {
    let now = Instant::now();
    let frame = (now - run.frame_start).as_secs_f32();
    run.frame_start = now;
    let in_phase = (now - run.phase_start).as_secs_f32();
    let next = match run.phase {
        Phase::Loading if settled.0.load(Ordering::Relaxed) >= SETTLED_FRAMES => Phase::Warmup,
        Phase::Warmup if config.bench > 0.0 && in_phase >= config.warmup => Phase::Recording,
        Phase::Recording => {
            run.frames.push(frame * 1000.0);
            if in_phase >= config.bench {
                Phase::Done
            } else {
                Phase::Recording
            }
        }
        phase => phase,
    };
    if next != run.phase {
        run.phase = next;
        run.phase_start = now;
    }
    let in_phase = (now - run.phase_start).as_secs_f32();
    // Second 0 of the path is always the first recorded frame, so every run sees the same stretch.
    clock.0 = config.freeze.unwrap_or(match run.phase {
        Phase::Loading => -config.warmup,
        Phase::Warmup => in_phase - config.warmup,
        Phase::Recording => in_phase,
        Phase::Done => config.bench + in_phase,
    });
}

/// Moves the scale the way a resolution governor would: one step every half second between 0.67 and 0.83.
fn sweep(mut config: ResMut<Config>, clock: Res<PathClock>) {
    const STEPS: [f32; 8] = [0.67, 0.71, 0.75, 0.79, 0.83, 0.79, 0.75, 0.71];
    if config.sweep {
        let step = (clock.0 * 2.0).floor().rem_euclid(STEPS.len() as f32) as usize;
        if config.scale != STEPS[step] {
            config.scale = STEPS[step];
        }
    }
}

fn measure_main_thread(mut run: ResMut<Run>, counts: Res<Counts>) {
    if run.phase == Phase::Recording {
        let busy = run.frame_start.elapsed().as_secs_f32() * 1000.0;
        run.main_thread.push(busy);
        run.visible.draws.add(counts.draws());
        run.visible.triangles.add(counts.triangles());
    }
}

/// Hands the state out: once when a phase begins, and a few times per second outside the recording.
pub fn publish(
    config: Res<Config>,
    run: Res<Run>,
    clock: Res<PathClock>,
    counts: Res<Counts>,
    internal: Res<InternalSize>,
    hash: Res<SceneHash>,
    adapter: Res<RenderAdapterInfo>,
    diagnostics: Option<Res<DiagnosticsStore>>,
    window: Single<&Window, With<PrimaryWindow>>,
    panel: Option<Single<(&ComputedNode, &UiGlobalTransform), With<Panel>>>,
    mut last: Local<(Phase, u32)>,
) {
    let (last_phase, frame) = &mut *last;
    let is_new = *last_phase != run.phase;
    *frame = if is_new { 0 } else { *frame + 1 };
    if !is_new && (run.phase == Phase::Recording || !frame.is_multiple_of(20)) {
        return;
    }
    *last_phase = run.phase;
    let is_done = run.phase == Phase::Done;
    let state = State {
        phase: run.phase,
        config: &config,
        adapter: &adapter.name,
        backend: format!("{:?}", adapter.backend).to_lowercase(),
        driver: &adapter.driver_info,
        window_px: window.physical_size(),
        internal_px: internal.0,
        scale_factor: window.scale_factor(),
        path_seconds: clock.0,
        panel_px: panel.map(|panel| panel::rect(panel.0, panel.1)),
        scene_hash: format!("{:016x}", hash.0),
        counts: *counts,
        result: is_done.then(|| run.result(diagnostics.as_deref())),
    };
    match serde_json::to_string_pretty(&state) {
        Ok(json) => hooks::publish(run.phase, is_new, json),
        Err(error) => error!("cannot write the state: {error}"),
    }
}

impl Run {
    fn result(&self, diagnostics: Option<&DiagnosticsStore>) -> RunResult {
        let Summary {
            count,
            avg,
            p50,
            p95,
            p99,
            max,
        } = self.frames.summary();
        let main_thread = self.main_thread.summary();
        let passes = diagnostics
            .into_iter()
            .flat_map(DiagnosticsStore::iter)
            .filter_map(|diagnostic| {
                let pass = diagnostic.path().as_str().strip_suffix("/elapsed_gpu")?;
                Some((pass.trim_start_matches("render/").to_owned(), diagnostic.average()?))
            });
        RunResult {
            seconds: avg * count as f32 / 1000.0,
            frames: count,
            avg_ms: avg,
            p50_ms: p50,
            p95_ms: p95,
            p99_ms: p99,
            max_ms: max,
            main_thread_ms: main_thread.avg,
            main_thread_p95_ms: main_thread.p95,
            visible: self.visible,
            gpu_passes: passes.collect(),
        }
    }
}
