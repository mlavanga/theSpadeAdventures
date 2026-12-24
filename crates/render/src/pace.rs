//! Measures the frames, asks `ts_quality` what to draw, and applies it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use bevy::light::{CascadeShadowConfig, DirectionalLightShadowMap};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use bevy::winit::{UpdateMode, WinitSettings};
use ts_contracts::{AppState, Detail, MainCamera, Options};
use ts_core::Quality;
use ts_quality::{Director, Frame, Picture};

use crate::finish::MainPassSize;
use crate::look::{Sun, cascade};

/// Moments of the present frame in microseconds. The game and the renderer both write here; in the browser they share one thread, on
/// the desktop each has its own.
#[derive(Resource, Clone)]
struct Watch(Arc<Moments>);

struct Moments {
    zero: Instant,
    /// Start of the frame, end of the game's part, start and end of the renderer's.
    began: AtomicU64,
    played: AtomicU64,
    drawing: AtomicU64,
    drawn: AtomicU64,
}

impl Watch {
    fn new() -> Self {
        let zero = || AtomicU64::new(0);
        Self(Arc::new(Moments {
            zero: Instant::now(),
            began: zero(),
            played: zero(),
            drawing: zero(),
            drawn: zero(),
        }))
    }

    fn now(&self) -> u64 {
        self.0.zero.elapsed().as_micros() as u64
    }

    /// Ends the last frame and begins the next one.
    fn next(&self) -> Frame {
        let read = |moment: &AtomicU64| moment.load(Ordering::Relaxed);
        let milliseconds = |from: u64, to: u64| to.saturating_sub(from) as f32 / 1000.0;
        let now = self.now();
        let began = self.0.began.swap(now, Ordering::Relaxed);
        let busy = if cfg!(target_arch = "wasm32") {
            milliseconds(began, read(&self.0.drawn))
        } else {
            let game = milliseconds(began, read(&self.0.played));
            // Without the wait for the screen, which lies before it.
            game.max(milliseconds(read(&self.0.drawing), read(&self.0.drawn)))
        };
        Frame {
            interval: milliseconds(began, now),
            busy,
        }
    }
}

#[derive(Resource, Default)]
struct Pace(Director);

pub fn plugin(app: &mut App) {
    let watch = Watch::new();
    app.init_resource::<Pace>()
        .init_resource::<Detail>()
        .insert_resource(watch.clone())
        .add_systems(First, measure)
        .add_systems(PreUpdate, apply)
        .add_systems(Last, |watch: Res<Watch>| {
            watch.0.played.store(watch.now(), Ordering::Relaxed);
        });
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(watch).add_systems(
            Render,
            (
                (|watch: Res<Watch>| watch.0.drawing.store(watch.now(), Ordering::Relaxed))
                    .in_set(RenderSystems::Queue),
                (|watch: Res<Watch>| watch.0.drawn.store(watch.now(), Ordering::Relaxed))
                    .in_set(RenderSystems::PostCleanup),
            ),
        );
    }
}

fn measure(
    watch: Res<Watch>,
    mut pace: ResMut<Pace>,
    clock: Res<TimeUpdateStrategy>,
    state: Option<Res<State<AppState>>>,
) {
    let frame = watch.next();
    // While loading, frames say nothing about the forest, and neither do those of a stage that plays without a clock.
    let is_loading = state.is_some_and(|state| *state.get() == AppState::Loading);
    if !is_loading && matches!(*clock, TimeUpdateStrategy::Automatic) {
        pace.0.frame(frame);
    }
}

fn apply(
    mut commands: Commands,
    options: Option<Res<Options>>,
    mut pace: ResMut<Pace>,
    mut detail: ResMut<Detail>,
    mut cameras: Query<(&Camera, &mut MainPassSize), With<MainCamera>>,
    mut suns: Query<&mut CascadeShadowConfig, With<Sun>>,
    mut loop_settings: Option<ResMut<WinitSettings>>,
    mut applied: Local<Option<(Picture, bool)>>,
) {
    let (quality, is_smooth) = options.map_or((Quality::Auto, true), |options| {
        (options.0.quality, options.0.is_smooth)
    });
    let Ok((camera, mut size)) = cameras.single_mut() else {
        return;
    };
    let window = camera.physical_target_size().unwrap_or_default();
    pace.0.set(window.into(), quality, is_smooth);
    let picture = pace.0.picture();
    size.set_if_neq(MainPassSize(picture.size.into()));
    let is_new = |same: fn(&Picture) -> f32| applied.is_none_or(|(last, _)| same(&last) != same(&picture));
    if is_new(|picture| picture.step.reach) {
        info!(
            "3D image {} x {} in {window}, reach {}",
            picture.size.0, picture.size.1, picture.step.reach
        );
        detail.set_if_neq(Detail {
            reach: picture.step.reach,
        });
    }
    if is_new(|picture| picture.step.shadow_size as f32) {
        commands.insert_resource(DirectionalLightShadowMap {
            size: picture.step.shadow_size as usize,
        });
    }
    if is_new(|picture| picture.step.shadow_reach) {
        for mut shadows in &mut suns {
            *shadows = cascade(picture.step.shadow_reach);
        }
    }
    if applied.is_none_or(|(_, last)| last != is_smooth)
        && let Some(settings) = &mut loop_settings
    {
        // Every frame lasts equally long only if the loop leaves out every other picture of a 60 Hz screen.
        settings.focused_mode = if is_smooth {
            UpdateMode::Continuous
        } else {
            UpdateMode::Reactive {
                wait: Duration::from_secs_f32(0.75 * pace.0.goal() / 1000.0),
                react_to_device_events: false,
                react_to_user_events: false,
                react_to_window_events: false,
            }
        };
    }
    *applied = Some((picture, is_smooth));
}
