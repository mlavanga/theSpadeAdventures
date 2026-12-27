//! The app for iPhone and iPad. What the system has to know before the game starts is in `xtask/package/ios/Info.plist`.
//!
//! Nothing here ends the app. That is up to the player and to the system: the loop of the window (`winit`) ignores the wish, and the engine
//! would take the window away and go on without it. So nobody may write `AppExit` here, and the menu has no *Esci*.
//!
//! The sounds need nothing more. The engine leaves the system's own choice (`SoloAmbient`), and that is the one for games: the switch for silence
//! counts, the music of another app stops, and a call or the lock of the screen ends the sound.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::WgpuLimits;
use bevy::window::{AppLifecycle, MonitorSelection, PrimaryWindow, ScreenEdge, WindowMode};
use bevy::winit::WINIT_WINDOWS;
use objc2_foundation::MainThreadMarker;
use objc2_ui_kit::UIApplication;
use ts_i18n::Language;

use crate::away::AwayPlugin;
use crate::hole::Holes;

/// How often the game asks how much of the screen has to stay free.
const EVERY_LOOK: Duration = Duration::from_millis(500);

/// The game cannot draw any more, and the player has been told.
static HAS_STOPPED: AtomicBool = AtomicBool::new(false);

/// The engine looks beside the program, and in the app this folder lies there.
pub fn assets() -> String {
    "assets".into()
}

/// It fills the whole screen, below the camera and the round corners as well. Whoever swipes over an edge while he fights must not leave the
/// game: the first swipe belongs to the game and only a second one to the system. The line at the lower edge is dark for that long. It could
/// be hidden instead, but then the first swipe would be the system's.
pub fn window() -> Window {
    Window {
        title: crate::TITLE.into(),
        mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
        prefers_status_bar_hidden: true,
        prefers_home_indicator_hidden: false,
        preferred_screen_edges_deferring_system_gestures: ScreenEdge::All,
        ..default()
    }
}

/// The simulator needs two more limits, and no chip of a device minds them. Every block of numbers for a shader has to begin at a multiple of 256
/// bytes there. The engine knows that in one place and forgets it in another, where it asks the chip, and the chip says 32. And a block is no
/// larger than on the phones and in the browsers where the game is played, instead of sixteen times that size.
pub fn graphics() -> RenderPlugin {
    crate::chip::modest(WgpuLimits {
        min_uniform_buffer_offset_alignment: 256,
        max_uniform_buffer_binding_size: 1 << 16,
        ..WgpuLimits::unlimited()
    })
}

/// Whether the device can play sounds and says how. The engine crashes if it names a rate of nothing, as a virtual device may do on a Mac without
/// sound. Then the game is silent, as on every computer that has none.
pub fn has_sound() -> bool {
    use cpal::traits::{DeviceTrait, HostTrait};
    let device = cpal::default_host().default_output_device();
    let sound = device.and_then(|device| device.default_output_config().ok());
    sound.is_some_and(|sound| sound.sample_rate() > 0)
}

/// The language that the player has chosen for the device, or for this app in the settings of the device. A script looks for Italian words, on every
/// device.
pub fn language() -> Language {
    if cfg!(feature = "testhooks") {
        return Language::It;
    }
    let wishes: Vec<_> = sys_locale::get_locales().collect();
    Language::preferred(wishes.iter().map(String::as_str))
}

/// Nobody but the game has to know that.
pub fn speaks(_: Language) {}

/// Before the engine looks for a graphics chip. A crash closes the app without a word, as the player knows it from every other app. Its reason
/// goes into the log of the device, because nobody there sees what a program writes to its standard error.
pub fn begin() -> bool {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        before(panic);
        error!("{panic}");
    }));
    true
}

pub fn prepare(app: &mut App) {
    // The window never gets another size while nobody looks. To set the one that it has would even shrink it to the part that stays free.
    app.add_plugins(AwayPlugin(|| None))
        .add_systems(Startup, stay_awake)
        .add_systems(First, look_for_holes);
    #[cfg(feature = "testhooks")]
    crate::hooks::listen_to_port();
}

pub fn ready() {
    #[cfg(feature = "testhooks")]
    crate::hooks::set_ready();
}

/// The game cannot draw any more. It goes to sleep as if the player had put it away: it pauses, is stored and falls silent. The message stays
/// over the last picture until he closes the app.
pub fn fail(message: &str, world: &mut World) {
    // From now on the engine reports the same failure in every frame.
    if HAS_STOPPED.swap(true, Ordering::Relaxed) {
        return;
    }
    error!("{message}");
    #[cfg(feature = "testhooks")]
    crate::hooks::set_failure(message);
    world.write_message(AppLifecycle::Suspended);
    // It would cover the pictures of a script.
    #[cfg(not(feature = "testhooks"))]
    notice::tell(message);
}

/// The loop of the window never comes back: the system ends the whole process.
pub fn end(exit: AppExit) -> AppExit {
    exit
}

/// Whoever reads or listens to somebody does not touch the screen, and it must not go dark meanwhile.
#[expect(unsafe_code, reason = "the library offers no safe call for it")]
fn stay_awake(_: NonSendMarker) {
    if let Some(main_thread) = MainThreadMarker::new() {
        // SAFETY: this sets a property of the app that exists by now, on the only thread that may do so.
        unsafe { UIApplication::sharedApplication(main_thread).setIdleTimerDisabled(true) };
    }
}

/// The system does not say where the camera is. It says how much has to stay free on each side, which counts for the round corners as well.
fn look_for_holes(
    windows: Query<Entity, With<PrimaryWindow>>,
    mut asked: Local<Option<Instant>>,
    mut before: Local<Option<[Rect; 2]>>,
    mut holes: ResMut<Holes>,
    _: NonSendMarker,
) {
    if asked.is_some_and(|asked| asked.elapsed() < EVERY_LOOK) {
        return;
    }
    *asked = Some(Instant::now());
    let now = windows.iter().next().and_then(whole_and_free);
    // Only what is new, so that a script can pretend a hole.
    if let Some([whole, free]) = now
        && *before != now
    {
        *holes = Holes::beside(whole, free);
        *before = now;
    }
}

/// The window and the part of it where nothing covers anything, in pixels of the screen.
fn whole_and_free(window: Entity) -> Option<[Rect; 2]> {
    WINIT_WINDOWS.with_borrow(|windows| {
        let window = windows.get_window(window)?;
        let places = [
            (window.outer_position().ok()?, window.outer_size()),
            (window.inner_position().ok()?, window.inner_size()),
        ];
        Some(places.map(|(at, size)| {
            let corner = IVec2::new(at.x, at.y).as_vec2();
            Rect::from_corners(corner, corner + UVec2::new(size.width, size.height).as_vec2())
        }))
    })
}

/// The message of the system over the game.
#[cfg(not(feature = "testhooks"))]
mod notice {
    use objc2_foundation::{MainThreadMarker, NSString};
    use objc2_ui_kit::{UIAlertController, UIAlertControllerStyle, UIApplication};
    use ts_i18n::{Value, key};

    /// Longest technical detail that is shown.
    const LONGEST: usize = 200;

    /// Says that the game has stopped, and why.
    pub fn tell(reason: &str) {
        let reason: String = reason.chars().take(LONGEST).collect();
        show(&ts_i18n::fill(
            key!("guasto-iphone"),
            &[("motivo", Value::from(reason))],
        ));
    }

    /// It has no button: there is nothing to go on with, and an app must not close itself.
    #[expect(unsafe_code, reason = "the library offers no safe calls for it")]
    fn show(text: &str) {
        let Some(main_thread) = MainThreadMarker::new() else {
            return;
        };
        #[expect(
            deprecated,
            reason = "the engine opens its window without a scene, as all apps did once"
        )]
        let windows = UIApplication::sharedApplication(main_thread).windows();
        let Some(below) = windows.iter().find_map(|window| window.rootViewController()) else {
            return;
        };
        let [title, text] = [crate::TITLE, text].map(NSString::from_str);
        let looks = UIAlertControllerStyle::Alert;
        // SAFETY: all this happens on the only thread that may touch the screen, with objects that live there, and nobody is called back.
        unsafe {
            let message = UIAlertController::alertControllerWithTitle_message_preferredStyle(
                Some(&title),
                Some(&text),
                looks,
                main_thread,
            );
            below.presentViewController_animated_completion(&message, true, None);
        }
    }
}
