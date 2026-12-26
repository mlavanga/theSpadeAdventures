//! `ts_input` (engine): from keys, wheel, pointer and fingers to [`FrameInput`] (camera, pause, pages) and [`Intent`] (the hero).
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
//! What a finger does depends on what is below it ([`fingers::Hand`]). A part of the interface with a [`Pad`] does what the key of its
//! control does. [`Means`] says whether the player has used keys and mouse last or his fingers, and [`Fingers`] what these hold, for the
//! display.
//!
//! The player can give every control another key. While [`Listening`] is set, the next key does nothing but say its name
//! ([`KeyHeard`]): neither the game nor the menus nor the browser act on it.

use bevy::ecs::observer::ObservedBy;
use bevy::input::InputSystems;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button;
use ts_contracts::{Fingers, FrameInput, Intent, KeyHeard, Listening, MainCamera, Means, Options, Pad, Phase};

#[cfg(target_arch = "wasm32")]
mod dom;
#[cfg(not(target_arch = "wasm32"))]
mod engine;
mod fingers;
mod keys;
mod mapper;
mod pointer;
mod presses;
mod raw;
#[cfg(any(target_arch = "wasm32", test))]
mod sorter;
mod wheel;

use fingers::Under;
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
        let (is_mac, is_for_fingers) = (dom::is_mac(), dom::is_for_fingers());
        #[cfg(not(target_arch = "wasm32"))]
        let (is_mac, is_for_fingers) = (engine::IS_MAC, engine::IS_FOR_FINGERS);
        let mut mapper = Mapper::new(Tuning::read(), is_mac);
        if is_for_fingers {
            // The first page already says "Tocca" and nothing of keys.
            mapper.means = Means::Touch;
        }
        app.insert_resource(mapper.means)
            .insert_resource(mapper)
            // What the events of this frame mean depends on the state in which the player caused them.
            .add_systems(PreUpdate, take_control.before(EventsRead))
            .add_systems(
                PreUpdate,
                (look_for_interface, (publish_frame, tell_display))
                    .chain()
                    .after(EventsRead),
            )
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
fn learn_keys(
    (options, listening): (Res<Options>, Res<Listening>),
    phase: Option<Res<State<Phase>>>,
    mut mapper: ResMut<Mapper>,
) {
    let is_on_page = phase.is_none_or(|phase| *phase.get() != Phase::Running);
    if options.is_changed() || listening.is_changed() || is_on_page != mapper.keys.is_on_page {
        mapper.keys = Keys::new(&options.0, listening.0.is_some());
        mapper.keys.is_on_page = is_on_page;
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

/// A part of the interface, and where it is.
type Shown = (
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static InheritedVisibility,
);

/// What happens on a button of the interface does not concern the hero, except on a [`Pad`]. Everything else there is only shown:
/// whoever clicks on a text or on a bar means the forest behind it. So no part of the interface has to be told to let the pointer through.
///
/// The engine only knows what is below the pointer at the end of a frame, and by then it may have moved on from its last click.
/// So this looks at the buttons themselves.
fn look_for_interface(
    mut mapper: ResMut<Mapper>,
    windows: Query<&Window>,
    buttons: Query<Shown, (Pressable, Without<Pad>)>,
    pads: Query<(&Pad, Shown)>,
) {
    let area = area(&windows);
    // The interface counts in pixels of the screen.
    let scale = windows.iter().next().zip(area).map_or(Vec2::ONE, |(window, area)| {
        window.physical_size().as_vec2() / area.max(Vec2::ONE)
    });
    let is_on_button = |position: Vec2| {
        let mut buttons = buttons
            .iter()
            .filter(|(node, _, is_visible)| is_visible.get() && !node.is_empty());
        buttons.any(|(node, place, _)| node.contains_point(*place, position * scale))
    };
    // The nearest one, and how far it is
    let find_pad = |position: Vec2| {
        let shown = pads
            .iter()
            .filter(|(_, (node, _, is_visible))| is_visible.get() && !node.is_empty());
        let measured = shown.map(|(pad, (node, place, _))| (pad.0, distance(node, place, position * scale) / scale.x));
        measured.min_by(|(_, one), (_, other)| one.total_cmp(other))
    };
    mapper.leave_to_interface(|position| {
        find_pad(position).is_some_and(|(_, distance)| distance < 0.0) || is_on_button(position)
    });
    let beside = mapper.tuning.pointer.touch.beside;
    mapper.obey_fingers(area.unwrap_or_default(), |position| match find_pad(position) {
        Some((control, distance)) if distance < 0.0 => Under::Pad(control),
        _ if is_on_button(position) => Under::Interface,
        Some((control, distance)) if distance <= beside => Under::Pad(control),
        _ => Under::World,
    });
}

/// How far a place is from the edge of a part of the interface, in pixels of the screen, and less than nothing inside of it. Its corners
/// may be round, all in the same way.
fn distance(node: &ComputedNode, place: &UiGlobalTransform, position: Vec2) -> f32 {
    let Some(from_screen) = place.try_inverse() else {
        return f32::INFINITY;
    };
    let radius = node.border_radius.top_left.min_element();
    let corner = from_screen.transform_point2(position).abs() - 0.5 * node.size + radius;
    corner.max(Vec2::ZERO).length() + corner.max_element().min(0.0) - radius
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

/// Whoever looks for changes finds one only if there is one.
fn tell_display(mapper: Res<Mapper>, windows: Query<&Window>, mut means: ResMut<Means>, mut fingers: ResMut<Fingers>) {
    means.set_if_neq(mapper.means);
    let scale = windows.iter().next().zip(area(&windows));
    let scale = scale.map_or(Vec2::ONE, |(window, area)| window.size() / area.max(Vec2::ONE));
    let stick = mapper.hand.stick().map(|places| places.map(|place| place * scale));
    if fingers.stick != stick {
        fingers.stick = stick;
    }
    if !mapper.hand.pads().eq(fingers.pads.iter().copied()) {
        fingers.pads.clear();
        fingers.pads.extend(mapper.hand.pads());
    }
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
