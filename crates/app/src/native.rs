//! The desktop program on Windows, macOS and Linux.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::window::WindowResolution;
use ts_i18n::Language;

#[cfg(not(feature = "testhooks"))]
#[path = "notice.rs"]
mod notice;

/// The folder `assets` beside the program, as in the packages. While the game is being built it is the folder of the project. `None`: the
/// program is alone, so somebody has copied it without its folder or has started it inside an archive.
fn files() -> Option<PathBuf> {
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
    [beside, resources, here, project]
        .into_iter()
        .flatten()
        .find(|folder| folder.is_dir())
}

pub fn assets() -> String {
    let folder = files().unwrap_or_else(|| PathBuf::from("assets"));
    folder.to_string_lossy().into_owned()
}

pub fn window() -> Window {
    let mut window = Window {
        title: crate::TITLE.into(),
        name: Some("thespade".into()),
        resolution: WindowResolution::new(1280, 720),
        ..default()
    };
    // Many screens have no room for that size beside the bars of the system, and the key hints lie at the lower edge. Whoever makes pictures
    // counts on the size.
    window.set_maximized(!cfg!(feature = "testhooks"));
    window
}

/// Whatever the graphics chip offers.
pub fn graphics() -> RenderPlugin {
    RenderPlugin::default()
}

/// The language of whoever sits here. A script looks for Italian words, on every computer.
pub fn language() -> Language {
    if cfg!(feature = "testhooks") {
        return Language::It;
    }
    let wishes: Vec<_> = sys_locale::get_locales().collect();
    Language::preferred(wishes.iter().map(String::as_str))
}

/// Nobody but the game has to know that.
pub fn speaks(_: Language) {}

/// Before the engine looks for a graphics card. False if the game cannot start; the player has been told.
pub fn begin() -> bool {
    let is_complete = files().is_some();
    // Nobody would close the messages while a script plays.
    #[cfg(not(feature = "testhooks"))]
    {
        notice::watch();
        if !is_complete {
            notice::tell_of_missing_files();
        }
    }
    #[cfg(feature = "testhooks")]
    if !is_complete {
        eprintln!("there is no folder `assets` beside the program");
    }
    is_complete
}

pub fn prepare(app: &mut App) {
    #[cfg(windows)]
    app.add_systems(Startup, show_icon);
    #[cfg(not(feature = "testhooks"))]
    app.add_systems(Startup, warn_of_slowness);
    #[cfg(feature = "testhooks")]
    crate::hooks::listen_to_stdin(app);
}

/// Windows shows a blank sheet in the corner of a window and in the bar of all programs unless the window brings an icon. The program has one
/// inside: `bins/windows_icon.rs`.
#[cfg(windows)]
fn show_icon(windows: Query<Entity, With<bevy::window::PrimaryWindow>>, _: bevy::ecs::system::NonSendMarker) {
    use winit::dpi::PhysicalSize;
    use winit::platform::windows::{IconExtWindows, WindowExtWindows};
    use winit::window::Icon;

    // The small one stands in the corner. The other one is the largest that the program has: Windows makes it fit.
    let icon = |size| Icon::from_resource(1, size).ok();
    bevy::winit::WINIT_WINDOWS.with_borrow(|open| {
        for window in windows.iter().filter_map(|window| open.get_window(window)) {
            window.set_window_icon(icon(None));
            window.set_taskbar_icon(icon(Some(PhysicalSize::new(256, 256))));
        }
    });
}

/// Without a driver for its graphics card a computer lets the processor draw. The player may try it, but has to know why it is so slow.
#[cfg(not(feature = "testhooks"))]
fn warn_of_slowness(card: Option<Res<bevy::render::renderer::RenderAdapterInfo>>) {
    // The engine does not pass on the type of this field, only its name.
    if card.is_some_and(|card| format!("{:?}", card.device_type) == "Cpu") {
        notice::tell_of_slowness();
    }
}

pub fn ready() {
    #[cfg(feature = "testhooks")]
    crate::hooks::set_ready();
}

/// The program ends with the game.
pub fn end(exit: AppExit) -> AppExit {
    exit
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
