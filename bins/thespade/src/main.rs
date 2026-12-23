//! Composition root of TheSpade Adventures. The desktop program and the browser bundle share this entry point.

use bevy::app::AppExit;

mod parts;

fn main() -> AppExit {
    ts_app::run(parts::Parts)
}
