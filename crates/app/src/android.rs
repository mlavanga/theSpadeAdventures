//! The app for Android. Whatever only Java can do is in `system.rs`.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use bevy::android::ANDROID_APP;
use bevy::android::android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent, WindowManagerFlags};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::{WgpuFeatures, WgpuLimits, WgpuSettings};
use bevy::window::WindowFocused;
use ts_i18n::{Language, Value, key};

use crate::away::AwayPlugin;
use crate::hole::Holes;

mod system;

/// How often somebody asks whether the player has read a message, and whether the system has thrown the app away.
const EVERY: Duration = Duration::from_millis(100);
const EVERY_LOOK: Duration = Duration::from_secs(1);
/// How often the game asks where the camera is.
const EVERY_HOLE: Duration = Duration::from_millis(500);
/// So long the last frame may take to store the game: `rest` of `ts_net` gives up after two seconds.
const LAST_SAVE: Duration = Duration::from_millis(2500);
/// Android shows a message within so long, or never.
const LONGEST_WAIT: Duration = Duration::from_secs(10);
/// The time that Android gets to close the app before its process ends.
const FAREWELL: Duration = Duration::from_millis(300);

/// Longest technical detail that is shown.
const LONGEST: usize = 200;
/// How the engine begins its complaint if there is no graphics chip that it could use.
const NO_CHIP: &str = "Unable to find a GPU";

/// The thread of the game. As long as it does not answer the system nothing on the screen moves, not even a message.
static GAME: OnceLock<ThreadId> = OnceLock::new();
/// The game has stopped, and the player is told why.
static HAS_STOPPED: AtomicBool = AtomicBool::new(false);

/// The engine reads them out of the app itself, whatever this says.
pub fn assets() -> String {
    "assets".into()
}

/// It always fills the screen. The description of the app says that it lies on its side (`xtask/package/android/AndroidManifest.xml`).
pub fn window() -> Window {
    Window {
        title: crate::TITLE.into(),
        ..default()
    }
}

/// The game takes no more of a graphics chip than a browser gives it. It is made for that and tested with it. With everything that Vulkan offers the
/// engine leaves the choice of what is drawn to the chip, and the driver of a Galaxy S26 Ultra (Adreno 840) gives up three seconds after the
/// start: `Device is lost`. On a virtual phone nothing of that is seen.
pub fn graphics() -> RenderPlugin {
    let limits = WgpuLimits {
        max_storage_buffers_per_shader_stage: 0,
        max_storage_textures_per_shader_stage: 0,
        max_dynamic_storage_buffers_per_pipeline_layout: 0,
        max_storage_buffer_binding_size: 0,
        max_compute_workgroup_storage_size: 0,
        max_compute_invocations_per_workgroup: 0,
        max_compute_workgroup_size_x: 0,
        max_compute_workgroup_size_y: 0,
        max_compute_workgroup_size_z: 0,
        max_compute_workgroups_per_dimension: 0,
        ..WgpuLimits::unlimited()
    };
    let settings = WgpuSettings {
        disabled_features: Some(WgpuFeatures::all() - WgpuFeatures::DEPTH_CLIP_CONTROL),
        constrained_limits: Some(limits),
        ..default()
    };
    RenderPlugin {
        render_creation: settings.into(),
        ..default()
    }
}

/// The language that the system has, or the one that somebody has given to this app in its settings. A script looks for Italian words.
pub fn language() -> Language {
    if cfg!(feature = "testhooks") {
        return Language::It;
    }
    let own = ANDROID_APP.get().and_then(|app| app.config().language());
    Language::preferred(own.as_deref())
}

/// Nobody but the game has to know that.
pub fn speaks(_: Language) {}

/// Before the engine looks for a graphics chip.
pub fn begin() -> bool {
    let _ = GAME.set(thread::current().id());
    if let Some(app) = ANDROID_APP.get() {
        let always = WindowManagerFlags::KEEP_SCREEN_ON | WindowManagerFlags::FULLSCREEN;
        app.set_window_flags(always, WindowManagerFlags::empty());
    }
    system::take_the_screen();
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        before(panic);
        tell(panic.payload_as_str().unwrap_or_default());
        leave();
    }));
    true
}

pub fn prepare(app: &mut App) {
    app.add_plugins(AwayPlugin(size))
        .add_systems(First, (stay_full_screen, look_for_holes));
    end_with_the_activity();
    #[cfg(feature = "testhooks")]
    crate::hooks::listen_to_socket();
}

pub fn ready() {
    #[cfg(feature = "testhooks")]
    crate::hooks::set_ready();
}

/// The game cannot draw any more. It tells the player and ends, because nothing on its screen would ever move again.
pub fn fail(message: &str, world: &mut World) {
    error!("{message}");
    #[cfg(feature = "testhooks")]
    crate::hooks::set_failure(message);
    tell(message);
    world.write_message(AppExit::error());
}

/// An app is a guest in a process of the system, which would go on without the game.
pub fn end(_: AppExit) -> AppExit {
    leave()
}

/// Ends the whole process, after the player has read why the game has stopped. The engine can be started only once in each, and Android would
/// use this one for the next game as well.
fn leave() -> ! {
    if HAS_STOPPED.load(Ordering::Relaxed) {
        let start = Instant::now();
        let is_open = || system::is_told().unwrap_or(start.elapsed() < LONGEST_WAIT);
        while is_open() && !system::is_gone() {
            wait();
        }
    }
    system::close();
    thread::sleep(FAREWELL);
    std::process::exit(0)
}

/// Says that the game has stopped, and why. Only once: what breaks after that is a consequence.
fn tell(reason: &str) {
    // Nobody would close the message while a script plays.
    let is_told = HAS_STOPPED.swap(!cfg!(feature = "testhooks"), Ordering::Relaxed);
    if !is_told && !cfg!(feature = "testhooks") {
        let text = if reason.starts_with(NO_CHIP) {
            key!("guasto-telefono-vecchio")
        } else {
            key!("guasto-telefono")
        };
        let reason: String = reason.chars().take(LONGEST).collect();
        let text = ts_i18n::fill(text, &[("motivo", Value::from(reason))]);
        system::tell(crate::TITLE, text, ts_i18n::text(key!("guasto-chiudi")).into_owned());
    }
}

fn wait() {
    match ANDROID_APP.get() {
        Some(app) if GAME.get() == Some(&thread::current().id()) => app.poll_events(Some(EVERY), |event| {
            if let PollEvent::Main(MainEvent::InputAvailable) = event {
                leave_unread(app);
            }
        }),
        _ => thread::sleep(EVERY),
    }
}

/// An app that does not take what the fingers do counts as hung up.
fn leave_unread(app: &AndroidApp) {
    if let Ok(mut inputs) = app.input_events_iter() {
        while inputs.next(|_| InputStatus::Unhandled) {}
    }
}

/// Size of the window in pixels, or nothing while the app is out of sight.
fn size() -> Option<UVec2> {
    let window = ANDROID_APP.get()?.native_window()?;
    let [width, height] = [window.width(), window.height()].map(u32::try_from);
    Some(UVec2::new(width.ok()?, height.ok()?))
}

/// The camera changes its side when the phone is turned round, and leaves the window if another app stands there.
fn look_for_holes(mut asked: Local<Option<Instant>>, mut before: Local<Option<Vec<Rect>>>, mut holes: ResMut<Holes>) {
    if asked.is_none_or(|asked| asked.elapsed() >= EVERY_HOLE) {
        *asked = Some(Instant::now());
        system::ask_for_holes();
    }
    // Only what is new, so that a script can pretend a hole.
    if let Some(now) = system::holes()
        && before.as_ref() != Some(&now)
    {
        holes.0.clone_from(&now);
        *before = Some(now);
    }
}

fn stay_full_screen(mut focus: MessageReader<WindowFocused>) {
    if focus.read().filter(|change| change.focused).count() > 0 {
        system::take_the_screen();
    }
}

/// Android may throw the activity away and keep the process: because it needs memory, because the player wipes the app off the list, or while the
/// game still starts. The loop of the window never hears of that, and whatever the player sees next would wait for it. So the process has to go.
fn end_with_the_activity() {
    let watch = || {
        while !system::is_gone() {
            thread::sleep(EVERY_LOOK);
        }
        thread::sleep(LAST_SAVE);
        std::process::exit(0);
    };
    if let Err(error) = thread::Builder::new().name("watch".into()).spawn(watch) {
        error!("nobody sees when the system closes the app: {error}");
    }
}
