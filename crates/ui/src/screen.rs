//! The size of the interface on every screen, and the full screen.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::DefaultUiCamera;

/// The interface is designed for this size. On other screens it grows or shrinks until it fits.
pub const DESIGN: Vec2 = Vec2::new(1280.0, 720.0);
/// Even in a tiny window letters stay larger than this share.
const SMALLEST: f32 = 0.4;

pub fn build(app: &mut App) {
    app.init_resource::<UiScale>();
}

/// Follows the size of whatever the interface is drawn on.
pub fn fit(interface: DefaultUiCamera, cameras: Query<&Camera>, mut scale: ResMut<UiScale>) {
    let camera = interface.get().and_then(|camera| cameras.get(camera).ok());
    let Some(size) = camera.and_then(Camera::logical_target_size) else {
        return;
    };
    let wanted = scale_for(size);
    if scale.0 != wanted {
        scale.0 = wanted;
    }
}

fn scale_for(size: Vec2) -> f32 {
    (size / DESIGN).min_element().max(SMALLEST)
}

/// Whether the game fills the screen.
#[cfg(not(target_arch = "wasm32"))]
#[derive(SystemParam)]
pub struct FullScreen<'w, 's> {
    windows: Query<'w, 's, &'static mut Window>,
}

#[cfg(not(target_arch = "wasm32"))]
impl FullScreen<'_, '_> {
    pub fn is_on(&self) -> bool {
        use bevy::window::WindowMode;
        self.windows.iter().any(|window| window.mode != WindowMode::Windowed)
    }

    pub fn set(&mut self, is_on: bool) {
        use bevy::window::WindowMode;
        for mut window in &mut self.windows {
            window.mode = if is_on {
                WindowMode::BorderlessFullscreen(MonitorSelection::Current)
            } else {
                WindowMode::Windowed
            };
        }
    }
}

/// The whole page fills the screen, as it does with the key F (`ts_input`). The browser allows it shortly after a click or a key.
#[cfg(target_arch = "wasm32")]
#[derive(SystemParam)]
pub struct FullScreen<'w, 's> {
    // It belongs to the page. This only makes it a parameter like the one of the desktop program.
    _windows: Query<'w, 's, &'static Window>,
}

#[cfg(target_arch = "wasm32")]
impl FullScreen<'_, '_> {
    pub fn is_on(&self) -> bool {
        let document = web_sys::window().and_then(|window| window.document());
        document.is_some_and(|document| document.fullscreen_element().is_some())
    }

    pub fn set(&mut self, is_on: bool) {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        if !is_on {
            document.exit_fullscreen();
        } else if let Some(page) = document.document_element() {
            // A browser that refuses says so in its console.
            let _ = page.request_fullscreen();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_design_fits_on_every_screen() {
        for size in [
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (3840.0, 2160.0),
            (1280.0, 960.0),
            (1024.0, 768.0),
            (2560.0, 1080.0),
        ] {
            let size = Vec2::from(size);
            let room = size / scale_for(size);
            assert!(
                room.x >= DESIGN.x - 0.01 && room.y >= DESIGN.y - 0.01,
                "{size} leaves {room}"
            );
        }
        assert_eq!(scale_for(Vec2::new(3840.0, 2160.0)), 3.0);
        assert_eq!(scale_for(Vec2::new(100.0, 100.0)), SMALLEST);
    }
}
