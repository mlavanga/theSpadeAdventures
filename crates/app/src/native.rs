//! The desktop program on Windows, macOS and Linux.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::window::WindowResolution;

/// The folder `assets` beside the program, as in the packages. While the game is being built it is the folder of the project.
pub fn assets() -> String {
    let program = std::env::current_exe().ok();
    let beside = program
        .as_deref()
        .and_then(Path::parent)
        .map(|folder| folder.join("assets"));
    // Only builds for development know where the project lies: that path is nobody else's business.
    #[cfg(debug_assertions)]
    let project = Some(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")));
    #[cfg(not(debug_assertions))]
    let project = None;
    let here = std::env::current_dir().ok().map(|folder| folder.join("assets"));
    let found = [beside, here, project]
        .into_iter()
        .flatten()
        .find(|folder| folder.is_dir());
    found
        .unwrap_or_else(|| PathBuf::from("assets"))
        .to_string_lossy()
        .into_owned()
}

pub fn window() -> Window {
    Window {
        title: crate::TITLE.into(),
        name: Some("thespade".into()),
        resolution: WindowResolution::new(1280, 720),
        ..default()
    }
}

pub fn prepare(_app: &mut App) {
    #[cfg(feature = "testhooks")]
    crate::hooks::listen_to_stdin(_app);
}

pub fn ready() {
    #[cfg(feature = "testhooks")]
    crate::hooks::set_ready();
}

pub fn fail(message: &str) {
    error!("{message}");
    #[cfg(feature = "testhooks")]
    crate::hooks::set_failure(message);
}
