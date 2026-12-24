//! `ts_input` (engine): from keys, wheel and pointer to [`FrameInput`] (camera, pause, pages) and [`Intent`] (the hero).
//!
//! ```text
//! dom (browser)    ┐              ┌ FrameInput, every frame
//!                  ├ RawEvent ─ Mapper
//! engine (native)  ┘              └ Intent, every fixed step: each press reaches exactly one
//! ```
//!
//! A source does nothing but translate events of its platform into [`raw::RawEvent`]. What they mean is decided once, in
//! [`mapper::Mapper`], which knows neither the browser nor a window. The next thing to do with a key is a `ts_core::Control` and its
//! line in [`keys::Command`], the next action one variant of [`presses::Action`]; a gamepad becomes a third source.
//!
//! The player can give every control another key. While [`Listening`] is set, the next key does nothing but say its name
//! ([`KeyHeard`]): neither the game nor the menus nor the browser act on it.

use bevy::ecs::observer::ObservedBy;
use bevy::input::InputSystems;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button;
use ts_contracts::{FrameInput, Intent, KeyHeard, Listening, MainCamera, Options, Phase};

#[cfg(target_arch = "wasm32")]
mod dom;
#[cfg(not(target_arch = "wasm32"))]
mod engine;
mod keys;
mod mapper;
mod pointer;
mod presses;
mod raw;
#[cfg(any(target_arch = "wasm32", test))]
mod sorter;
mod wheel;

use keys::Keys;
use mapper::{Mapper, Tuning};
use presses::Action;

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct InputPlugin;

/// New events are in the [`Mapper`] after this set.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
struct EventsRead;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(target_arch = "wasm32")]
        let is_mac = dom::is_mac();
        #[cfg(not(target_arch = "wasm32"))]
        let is_mac = engine::IS_MAC;
        app.insert_resource(Mapper::new(Tuning::read(), is_mac))
            // What the events of this frame mean depends on the state in which the player caused them.
            .add_systems(PreUpdate, take_control.before(EventsRead))
            .add_systems(PreUpdate, (look_for_interface, publish_frame).chain().after(EventsRead))
            .add_systems(FixedFirst, publish_step)
            .add_systems(Last, learn_keys);
        #[cfg(target_arch = "wasm32")]
        {
            if let Err(error) = dom::listen(ts_contracts::CANVAS) {
                error!("the page takes no input: {error:?}");
            }
            app.add_systems(
                PreUpdate,
                (dom::read.in_set(EventsRead), dom::tell_engine).before(InputSystems),
            );
        }
        #[cfg(not(target_arch = "wasm32"))]
        app.add_systems(
            PreUpdate,
            (
                engine::take_answers.before(InputSystems),
                (engine::read.in_set(EventsRead), engine::toggle_fullscreen)
                    .chain()
                    .after(InputSystems),
            ),
        );
    }
}

/// What the next key means is settled at the end of a frame, because the browser does not wait for the next one: it wants to know at
/// once whether the page keeps a key for itself.
fn learn_keys(options: Res<Options>, listening: Res<Listening>, mut mapper: ResMut<Mapper>) {
    if options.is_changed() || listening.is_changed() {
        mapper.keys = Keys::new(&options.0, listening.0.is_some());
        #[cfg(target_arch = "wasm32")]
        dom::learn(mapper.keys);
    }
}

/// The player controls the hero only while the game runs.
fn take_control(mut mapper: ResMut<Mapper>, phase: Option<Res<State<Phase>>>) {
    mapper.set_active(phase.is_some_and(|phase| *phase.get() == Phase::Running));
}

/// What can be pressed: a button of the engine, or anything else that listens to the pointer by itself.
type Pressable = Or<(With<Button>, With<Hovered>, With<ObservedBy>)>;

/// What happens on a button of the interface does not concern the hero. Everything else there is only shown: whoever clicks on a
/// text or on a bar means the forest behind it. So no part of the interface has to be told to let the pointer through.
///
/// The engine only knows what is below the pointer at the end of a frame, and by then it may have moved on from its last click.
/// So this looks at the buttons themselves.
fn look_for_interface(
    mut mapper: ResMut<Mapper>,
    windows: Query<&Window>,
    buttons: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), Pressable>,
) {
    let window = windows.iter().next();
    // The interface counts in pixels of the screen.
    let scale = window.zip(area(&windows)).map_or(Vec2::ONE, |(window, area)| {
        window.physical_size().as_vec2() / area.max(Vec2::ONE)
    });
    mapper.leave_to_interface(|position| {
        buttons.iter().any(|(node, place, is_visible)| {
            is_visible.get() && !node.is_empty() && node.contains_point(*place, position * scale)
        })
    });
}

/// Size of the area in which pointer positions are counted.
fn area(_windows: &Query<&Window>) -> Option<Vec2> {
    #[cfg(target_arch = "wasm32")]
    return dom::area();
    #[cfg(not(target_arch = "wasm32"))]
    return engine::area(_windows);
}

fn publish_frame(mut mapper: ResMut<Mapper>, mut frame: ResMut<FrameInput>, mut heard: MessageWriter<KeyHeard>) {
    *frame = mapper.take_frame();
    heard.write_batch(mapper.heard.drain(..));
}

fn publish_step(
    mut mapper: ResMut<Mapper>,
    mut intent: ResMut<Intent>,
    cameras: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    windows: Query<&Window>,
) {
    let step = mapper.take_step();
    let camera = cameras.single().ok();
    let ray = |position: Vec2| {
        let (camera, place) = camera?;
        // The camera may count in other pixels, if the game draws fewer than the screen has.
        let position = position / area(&windows)? * camera.logical_viewport_size()?;
        camera.viewport_to_world(place, position).ok()
    };
    // W leads away from the camera, whatever way it looks.
    let go = camera.map_or(Vec3::ZERO, |(_, place)| {
        let level = |direction: Dir3| direction.with_y(0.0).normalize_or_zero();
        level(place.right()) * step.go.x + level(place.forward()) * step.go.y
    });
    let has = |action: Action| step.pressed.contains(action);
    // For a moment nobody may know what a place on the screen shows, for example while the page changes its size after full
    // screen. The click waits until then.
    let clicked = step.click.and_then(ray);
    if let Some(position) = step.click {
        mapper.wait(position, clicked.is_some());
    }
    *intent = Intent {
        go: go.clamp_length_max(1.0),
        // A click counts where it happened, even if the pointer has moved on since.
        pointer: clicked.or_else(|| step.pointer.and_then(ray)),
        click: clicked.is_some(),
        is_held: step.is_held,
        main: has(Action::Main),
        is_main_held: step.is_main_held,
        powers: [has(Action::Power1), has(Action::Power2)],
        dodge: has(Action::Dodge),
        weapon: match (has(Action::Weapon1), has(Action::Weapon2)) {
            (true, _) => Some(0),
            (_, true) => Some(1),
            _ => None,
        },
        heal: has(Action::Heal),
        travel: has(Action::Travel),
    };
}

/// Milliseconds, for [`raw::RawEvent::at`]. Events of the browser bring their own.
#[cfg(not(target_arch = "wasm32"))]
fn now() -> f64 {
    static START: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);
    START.elapsed().as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests;
