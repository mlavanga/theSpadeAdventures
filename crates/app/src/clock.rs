//! Where the time of a frame goes, for the test hooks. In the browser one thread does all of this, one after the other.

use std::sync::{Mutex, MutexGuard, PoisonError};

use bevy::app::MainScheduleOrder;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::{Render, RenderApp, RenderSystems};
use serde::Serialize;

/// Milliseconds per frame, on average. What is missing up to the whole frame is spent by the browser, the graphics card or nobody.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Spent {
    /// Input, messages, states.
    pub before: f32,
    /// All fixed steps of the frame: the simulation.
    pub steps: f32,
    /// `Update`: camera, animation, effects, interface.
    pub update: f32,
    /// Layout of the interface, places and visibility of all entities.
    pub post: f32,
    /// Copies for the renderer. In the desktop program with the wait for the last picture.
    pub extract: f32,
    /// Prepares the picture and hands it over. In the desktop program on a thread of its own.
    pub render: f32,
}

#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Moment {
    Begin,
    Steps,
    Update,
    Post,
    End,
}

struct Clock {
    spent: Spent,
    frames: u32,
    /// The last moment in the game and in the renderer.
    game: Option<Instant>,
    render: Option<Instant>,
}

static CLOCK: Mutex<Clock> = Mutex::new(Clock::new());

impl Clock {
    const fn new() -> Self {
        let spent = Spent {
            before: 0.0,
            steps: 0.0,
            update: 0.0,
            post: 0.0,
            extract: 0.0,
            render: 0.0,
        };
        Self {
            spent,
            frames: 0,
            game: None,
            render: None,
        }
    }
}

fn clock() -> MutexGuard<'static, Clock> {
    CLOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Forgets everything so far.
pub fn restart() {
    *clock() = Clock::new();
}

pub fn result() -> Spent {
    let clock = clock();
    let share = 1.0 / clock.frames.max(1) as f32;
    let Spent {
        before,
        steps,
        update,
        post,
        extract,
        render,
    } = clock.spent;
    Spent {
        before: before * share,
        steps: steps * share,
        update: update * share,
        post: post * share,
        extract: extract * share,
        render: render * share,
    }
}

pub fn build(app: &mut App) {
    for moment in [Moment::Begin, Moment::Steps, Moment::Update, Moment::Post, Moment::End] {
        app.add_systems(moment, move || pass(moment));
    }
    let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
    order.insert_before(First, Moment::Begin);
    order.insert_before(RunFixedMainLoop, Moment::Steps);
    order.insert_after(RunFixedMainLoop, Moment::Update);
    order.insert_after(Update, Moment::Post);
    order.insert_after(Last, Moment::End);
    app.sub_app_mut(RenderApp)
        .add_systems(Render, begin_picture.before(RenderSystems::ExtractCommands))
        .add_systems(Render, end_picture.after(RenderSystems::PostCleanup));
}

/// A moment ends the part before it.
fn pass(moment: Moment) {
    let now = Instant::now();
    let mut clock = clock();
    let since = clock.game.replace(now).map_or(0.0, |last| milliseconds(last, now));
    match moment {
        Moment::Begin => clock.frames += 1,
        Moment::Steps => clock.spent.before += since,
        Moment::Update => clock.spent.steps += since,
        Moment::Post => clock.spent.update += since,
        Moment::End => clock.spent.post += since,
    }
}

fn begin_picture() {
    let now = Instant::now();
    let mut clock = clock();
    clock.spent.extract += clock.game.map_or(0.0, |last| milliseconds(last, now));
    clock.render = Some(now);
}

fn end_picture() {
    let mut clock = clock();
    clock.spent.render += clock.render.map_or(0.0, |last| milliseconds(last, Instant::now()));
}

fn milliseconds(from: Instant, to: Instant) -> f32 {
    to.duration_since(from).as_secs_f32() * 1000.0
}
