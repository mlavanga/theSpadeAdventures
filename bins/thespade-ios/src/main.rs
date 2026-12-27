//! The app for iPhone and iPad. The system starts it like any program.
//!
//! `cargo xtask ios` makes the app out of it, on a Mac. What an iPhone needs beside the parts of the game is in `crates/app/src/ios.rs`.

#[cfg(target_os = "ios")]
#[path = "../../thespade/src/parts.rs"]
mod parts;

#[cfg(target_os = "ios")]
fn main() {
    use bevy::prelude::*;

    // Only an app goes into the background.
    ts_app::run(parts::Parts.build().add(ts_audio::asleep::AsleepPlugin));
}

/// On every other system there is nothing to start.
#[cfg(not(target_os = "ios"))]
fn main() {}
