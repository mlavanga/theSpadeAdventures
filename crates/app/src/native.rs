//! The desktop program on Windows, macOS and Linux.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::window::WindowResolution;

#[cfg(not(feature = "testhooks"))]
#[path = "notice.rs"]
mod notice;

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
    // An app of macOS keeps everything but its program there.
    let resources = if cfg!(target_os = "macos") {
        let contents = program.as_deref().and_then(Path::parent).and_then(Path::parent);
        contents.map(|folder| folder.join("Resources").join("assets"))
    } else {
        None
    };
    let found = [beside, resources, here, project]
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

/// Before the engine looks for a graphics card.
pub fn begin() {
    // Nobody would close the message while a script plays.
    #[cfg(not(feature = "testhooks"))]
    notice::watch();
}

pub fn prepare(_app: &mut App) {
    #[cfg(feature = "testhooks")]
    crate::hooks::listen_to_stdin(_app);
}

pub fn ready() {
    #[cfg(feature = "testhooks")]
    crate::hooks::set_ready();
}

/// The game cannot draw any more. It tells the player and ends, because nothing in its window would ever move again.
pub fn fail(message: &str, world: &mut World) {
    error!("{message}");
    #[cfg(feature = "testhooks")]
    crate::hooks::set_failure(message);
    #[cfg(not(feature = "testhooks"))]
    notice::tell(message);
    world.write_message(AppExit::error());
}
