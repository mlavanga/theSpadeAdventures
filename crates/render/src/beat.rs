//! Browser only: without "60 frames per second" every picture stays for the same number of refreshes.
//!
//! The loop of the engine draws with every refresh, or by a clock of its own, which knows nothing about the screen. So the loop sleeps
//! here, and it is woken in those refreshes in which a picture is due.

use std::cell::RefCell;
use std::time::Duration;

use bevy::prelude::*;
use bevy::winit::{EventLoopProxy, EventLoopProxyWrapper, UpdateMode, WinitSettings, WinitUserEvent};
use ts_quality::{Rhythm, graphics};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::pace::{Pace, apply};

struct Beat {
    rhythm: Rhythm,
    game: EventLoopProxy<WinitUserEvent>,
    /// The browser calls the first one before a refresh, and the second one after the game has drawn.
    on_refresh: Closure<dyn FnMut(f64)>,
    after_picture: Closure<dyn FnMut()>,
    is_running: bool,
    /// The browser has been asked for the next refresh.
    is_waiting: bool,
}

thread_local! {
    static BEAT: RefCell<Option<Beat>> = const { RefCell::new(None) };
}

pub fn plugin(app: &mut App) {
    app.add_systems(PreUpdate, follow.after(apply));
}

fn follow(
    mut pace: ResMut<Pace>,
    settings: Option<ResMut<WinitSettings>>,
    game: Option<Res<EventLoopProxyWrapper>>,
    mut applied: Local<Option<bool>>,
) {
    let (Some(mut settings), Some(game)) = (settings, game) else {
        return;
    };
    let is_even = pace.is_even();
    if *applied != Some(is_even) {
        *applied = Some(is_even);
        let mode = if is_even {
            start(&game);
            UpdateMode::Reactive {
                wait: Duration::MAX,
                react_to_device_events: false,
                react_to_user_events: true,
                react_to_window_events: false,
            }
        } else {
            stop();
            UpdateMode::Continuous
        };
        // The focus may be on another part of the page while the player plays on. A hidden page gets no refreshes anyway.
        (settings.focused_mode, settings.unfocused_mode) = (mode, mode);
    }
    if is_even {
        let refresh = BEAT.with_borrow(|beat| beat.as_ref().map_or(0.0, |beat| beat.rhythm.refresh()));
        pace.director.set_refresh(refresh);
    }
}

fn start(game: &EventLoopProxy<WinitUserEvent>) {
    let rhythm = Rhythm::new(graphics().sharp);
    BEAT.with_borrow_mut(|beat| {
        let beat = beat.get_or_insert_with(|| Beat {
            rhythm,
            game: game.clone(),
            on_refresh: Closure::new(on_refresh),
            after_picture: Closure::new(wait),
            is_running: false,
            is_waiting: false,
        });
        (beat.rhythm, beat.is_running) = (rhythm, true);
    });
    wait();
}

fn stop() {
    BEAT.with_borrow_mut(|beat| {
        if let Some(beat) = beat {
            beat.is_running = false;
        }
    });
}

/// Asks the browser for the next refresh.
fn wait() {
    BEAT.with_borrow_mut(|beat| {
        if let (Some(beat), Some(window)) = (beat, web_sys::window())
            && beat.is_running
            && !beat.is_waiting
        {
            let call = beat.on_refresh.as_ref().unchecked_ref();
            beat.is_waiting = window.request_animation_frame(call).is_ok();
        }
    });
}

fn on_refresh(now: f64) {
    let is_due = BEAT.with_borrow_mut(|beat| {
        let (Some(beat), Some(window)) = (beat, web_sys::window()) else {
            return false;
        };
        beat.is_waiting = false;
        if !beat.is_running || !beat.rhythm.is_due(now) || beat.game.send_event(WinitUserEvent::WakeUp).is_err() {
            return false;
        }
        // The game draws in a microtask, which the event has just queued, and asks for the next refresh as well. The loop does not draw
        // again before it has seen that one, so it has to come before ours.
        window.queue_microtask(beat.after_picture.as_ref().unchecked_ref());
        true
    });
    if !is_due {
        wait();
    }
}
