//! The size of the interface on every screen, how the pages are laid out there, and the full screen.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::DefaultUiCamera;
use ts_contracts::{Means, Options, Phase, TOUCH_DESIGN};

use crate::look::{Letters, larger};

/// The interface is designed for this size. On other screens it grows or shrinks until it fits.
pub const DESIGN: Vec2 = Vec2::new(1280.0, 720.0);
/// Even in a tiny window letters stay larger than this share.
const SMALLEST: f32 = 0.4;
/// The least and the most for [`TOUCH_DESIGN`]. With less a finger would not hit and an eye not read, so then more scrolls.
const FOR_FINGERS: [f32; 2] = [0.8, 1.6];
/// From this scale on, on a tablet, the pages for [`DESIGN`] are large enough for fingers.
const LARGE: f32 = 0.92;
/// The display is so many times as large for players who want larger texts: it has room between its edges. The buttons for fingers keep the size
/// of a finger, but they stand closer together then.
const GROWN: [f32; 2] = [1.25, 1.12];

/// How the pages are laid out. Written by [`fit`], and every change draws the page anew.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Form {
    /// The player uses his fingers: what he can press is larger, and no key is named.
    pub is_touch: bool,
    /// The screen of a phone: less at once, and the rest scrolls.
    pub is_small: bool,
    /// Size of the screen in the pixels of a page. With keys only the scale follows the window.
    pub room: Vec2,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            is_touch: false,
            is_small: false,
            room: DESIGN,
        }
    }
}

impl Form {
    /// The least width and height of whatever can be pressed, in pixels of a page: for fingers 44 logical ones on every screen.
    pub fn finger(self) -> f32 {
        match (self.is_touch, self.is_small) {
            (false, _) => 0.0,
            (true, true) => 44.0 / FOR_FINGERS[0],
            (true, false) => 48.0,
        }
    }

    /// The first one on a large screen, the second one on that of a phone.
    pub fn pick<T>(self, large: T, small: T) -> T {
        if self.is_small { small } else { large }
    }
}

pub fn build(app: &mut App) {
    app.init_resource::<UiScale>().init_resource::<Form>();
}

/// Follows the size of whatever the interface is drawn on, and what the player uses.
pub fn fit(
    interface: DefaultUiCamera,
    cameras: Query<&Camera>,
    (means, options): (Res<Means>, Res<Options>),
    phase: Option<Res<State<Phase>>>,
    mut form: ResMut<Form>,
    mut scale: ResMut<UiScale>,
) {
    let camera = interface.get().and_then(|camera| cameras.get(camera).ok());
    let size = camera.and_then(Camera::logical_target_size);
    // A window that has been put away has no size on Windows. It comes back as it was.
    let Some(size) = size.filter(|size| size.min_element() > 0.0) else {
        return;
    };
    let is_touch = *means == Means::Touch;
    let is_running = phase.is_some_and(|phase| *phase.get() == Phase::Running);
    let (mut wanted, is_small) = scale_for(size, is_touch, is_running);
    if is_running && options.0.has_large_texts {
        wanted *= GROWN[usize::from(is_touch)];
    }
    if scale.0 != wanted {
        scale.0 = wanted;
    }
    form.set_if_neq(Form {
        is_touch,
        is_small,
        room: if is_touch { size / wanted } else { DESIGN },
    });
}

/// The scale on a screen of this size, and whether the pages take the form for a phone. While the game runs there is no page, and the display
/// is made for [`TOUCH_DESIGN`] on every screen.
fn scale_for(size: Vec2, is_touch: bool, is_running: bool) -> (f32, bool) {
    let large = (size / DESIGN).min_element();
    if !is_touch {
        (large.max(SMALLEST), false)
    } else if large >= LARGE && !is_running {
        (large, false)
    } else {
        let [least, most] = FOR_FINGERS;
        ((size / TOUCH_DESIGN).min_element().clamp(least, most), true)
    }
}

/// Writes everything on the pages larger as long as the player wants it.
pub fn enlarge(options: Res<Options>, mut was: Local<bool>, mut words: Query<(Ref<Letters>, &mut TextFont)>) {
    let is_large = options.0.has_large_texts;
    let has_changed = std::mem::replace(&mut *was, is_large) != is_large;
    for (letters, mut font) in &mut words {
        if has_changed || is_large && letters.is_added() {
            font.font_size = FontSize::Px(if is_large { larger(letters.0) } else { letters.0 });
        }
    }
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

    /// An app fills the screen of its phone anyway.
    pub fn is_offered(&self) -> bool {
        !ts_contracts::IS_HANDHELD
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

    /// No browser on an iPhone does it.
    pub fn is_offered(&self) -> bool {
        let document = web_sys::window().and_then(|window| window.document());
        document.is_some_and(|document| document.fullscreen_enabled())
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
            for is_running in [false, true] {
                let (scale, is_small) = scale_for(size, false, is_running);
                let room = size / scale;
                assert!(
                    room.x >= DESIGN.x - 0.01 && room.y >= DESIGN.y - 0.01,
                    "{size} leaves {room}"
                );
                assert!(!is_small);
            }
        }
        assert_eq!(scale_for(Vec2::new(3840.0, 2160.0), false, false), (3.0, false));
        assert_eq!(scale_for(Vec2::new(100.0, 100.0), false, false), (SMALLEST, false));
    }

    /// The display has the whole of [`TOUCH_DESIGN`]. A phone shows its pages in the same scale, a tablet those of a computer.
    #[test]
    fn on_a_touch_screen_everything_is_large_enough_for_fingers() {
        for (size, is_phone) in [
            ((740.0, 360.0), true),
            ((800.0, 360.0), true),
            ((891.0, 411.0), true),
            ((915.0, 412.0), true),
            ((1024.0, 768.0), true),
            ((1280.0, 800.0), false),
            ((1280.0, 854.0), false),
        ] {
            let size = Vec2::from(size);
            let (display, _) = scale_for(size, true, true);
            let room = size / display;
            assert!(
                (0.8..=1.6).contains(&display) && room.cmpge(TOUCH_DESIGN - 0.01).all(),
                "{room}"
            );
            let (scale, is_small) = scale_for(size, true, false);
            assert_eq!(is_small, is_phone, "{size}");
            let form = Form {
                is_touch: true,
                is_small,
                room: size / scale,
            };
            assert!(form.finger() * scale >= 44.0, "{size}: {}", form.finger() * scale);
            if is_phone {
                assert_eq!(scale, display, "nothing changes its size when the pause begins");
            }
        }
        // Behind the bars of a browser there may be less than anything is made for.
        assert_eq!(scale_for(Vec2::new(667.0, 280.0), true, false), (0.8, true));
    }
}
