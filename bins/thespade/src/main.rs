//! Composition root of TheSpade Adventures. The desktop program and the browser bundle share this entry point.

// Without this a console window stands behind the game on Windows. Builds for developers keep it, for the messages.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use bevy::app::AppExit;

#[cfg(target_os = "macos")]
mod blur;
mod parts;

fn main() -> AppExit {
    ts_app::run(parts::Parts)
}
