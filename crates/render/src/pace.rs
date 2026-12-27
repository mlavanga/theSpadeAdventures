//! Measures the frames, asks `ts_quality` what to draw, and applies it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use bevy::light::{CascadeShadowConfig, DirectionalLightShadowMap};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::render_resource::PollType;
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use bevy::window::PrimaryWindow;
use ts_contracts::{AppState, Detail, ImageSize, MainCamera, Options, Surroundings};
use ts_core::Quality;
use ts_quality::{Director, Frame, Picture, graphics};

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

#[derive(Resource)]
pub struct Pace {
    pub director: Director,
    is_loading: bool,
}

/// Whether this is a phone or a tablet: its browser says that the player points with his fingers.
#[cfg(target_arch = "wasm32")]
fn is_handheld() -> bool {
    use wasm_bindgen::prelude::wasm_bindgen;

    // What `web_sys` offers only with a feature that would compile the engine again
    #[wasm_bindgen]
    extern "C" {
        type MediaQuery;
        #[wasm_bindgen(js_name = matchMedia)]
        fn match_media(query: &str) -> MediaQuery;
        #[wasm_bindgen(method, getter)]
        fn matches(this: &MediaQuery) -> bool;
    }

    match_media("(pointer: coarse)").matches()
}

#[cfg(not(target_arch = "wasm32"))]
fn is_handheld() -> bool {
    ts_contracts::IS_HANDHELD
}

impl Pace {
    /// Without "60 frames per second" every picture has to stay for the same number of refreshes. But nothing holds up the loading.
    pub fn is_even(&self) -> bool {
        !self.director.is_smooth() && !self.is_loading
    }
}

pub fn plugin(app: &mut App) {
    let watch = Watch::new();
    let pace = Pace {
        director: Director::new(is_handheld()),
        is_loading: false,
    };
    app.insert_resource(pace)
        .init_resource::<Detail>()
        .init_resource::<ImageSize>()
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
                finish_slow_pictures.in_set(RenderSystems::Cleanup),
                (|watch: Res<Watch>| watch.0.drawn.store(watch.now(), Ordering::Relaxed))
                    .in_set(RenderSystems::PostCleanup),
            ),
        );
    }
}

/// Without a graphics card, or without its driver, the processor draws, and a picture may take it longer than a second. No longer than that does the
/// engine wait on Windows until there is room for the next one: the pictures pile up, show what was minutes ago and fill the memory until the game
/// ends. So there every picture is finished before the next one begins.
fn finish_slow_pictures(card: Res<RenderAdapterInfo>, device: Res<RenderDevice>, mut is_slow: Local<bool>) {
    if card.is_changed() {
        // The engine does not pass on the type of this field, only its name.
        *is_slow = format!("{:?}", card.device_type) == "Cpu";
    }
    if *is_slow {
        // Whatever takes longer than this will never be finished. The next picture finds out why.
        let _ = device.poll(PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        });
    }
}

fn measure(
    watch: Res<Watch>,
    mut pace: ResMut<Pace>,
    clock: Res<TimeUpdateStrategy>,
    state: Option<Res<State<AppState>>>,
    surroundings: Option<Res<Surroundings>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    mut eye: Local<Option<Vec3>>,
) {
    let frame = watch.next();
    let (before, now) = (*eye, cameras.iter().next().map(GlobalTransform::translation));
    *eye = now;
    let has_jumped = before
        .zip(now)
        .is_some_and(|(before, now)| before.distance(now) > graphics().change.jump);
    let is_new_screen = state.as_ref().is_some_and(DetectChanges::is_changed);
    // On the desktop a window without the focus gets fewer frames, and a covered one hardly any.
    let is_aside = !cfg!(target_arch = "wasm32") && windows.iter().any(|window| !window.focused);
    if has_jumped || is_new_screen || is_aside {
        pace.director.excuse();
    }
    // While loading, frames say nothing about the forest, and neither do those of a stage that plays without a clock.
    pace.is_loading = state.is_some_and(|state| *state.get() == AppState::Loading);
    if !pace.is_loading && matches!(*clock, TimeUpdateStrategy::Automatic) {
        let built = surroundings.map_or(1.0, |surroundings| surroundings.0);
        pace.director.frame(frame, built);
    }
}

pub fn apply(
    mut commands: Commands,
    options: Option<Res<Options>>,
    mut pace: ResMut<Pace>,
    mut detail: ResMut<Detail>,
    mut image: ResMut<ImageSize>,
    mut cameras: Query<(&Camera, &mut MainPassSize), With<MainCamera>>,
    mut suns: Query<&mut CascadeShadowConfig, With<Sun>>,
    mut applied: Local<Option<Picture>>,
) {
    let (quality, is_smooth) = options.map_or((Quality::Auto, true), |options| {
        (options.0.quality, options.0.is_smooth)
    });
    let Ok((camera, mut size)) = cameras.single_mut() else {
        return;
    };
    let window = camera.physical_target_size().unwrap_or_default();
    pace.director.set(window.into(), quality, is_smooth);
    let picture = pace.director.picture();
    size.set_if_neq(MainPassSize(picture.size.into()));
    image.set_if_neq(ImageSize(picture.size.into()));
    // Forest, haze and air follow the reach between the rows as well.
    detail.set_if_neq(Detail {
        reach: picture.step.reach,
    });
    let is_new = |same: fn(&Picture) -> f32| applied.is_none_or(|last| same(&last) != same(&picture));
    if is_new(|picture| picture.step.shadow_size as f32) {
        commands.insert_resource(DirectionalLightShadowMap {
            size: picture.step.shadow_size as usize,
        });
    }
    // It is different in every row.
    if is_new(|picture| picture.step.shadow_reach) {
        info!(
            "3D image {} x {} in {window}, reach {:.2}",
            picture.size.0, picture.size.1, picture.step.reach
        );
        for mut shadows in &mut suns {
            *shadows = cascade(picture.step.shadow_reach);
        }
    }
    *applied = Some(picture);
}
