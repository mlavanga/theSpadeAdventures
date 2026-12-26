//! The app for Android. The system loads this library and calls `android_main`, which `bevy_main` writes around `main`.
//!
//! `cargo xtask android` makes the app out of it. What a phone needs beside the parts of the game is in `crates/app/src/android.rs`.

#![cfg(target_os = "android")]

use bevy::prelude::*;

#[path = "../../thespade/src/parts.rs"]
mod parts;

#[bevy_main]
fn main() {
    // Only an app goes into the background.
    ts_app::run(parts::Parts.build().add(ts_audio::asleep::AsleepPlugin));
}
