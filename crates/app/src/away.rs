//! What a phone does to a game that a computer never does: it puts the game out of sight in the middle of a fight, it gives it another window
//! meanwhile, and it has a key for "back". (A message above the game takes the focus away. That pauses it on every computer, see `ts_ui`.)

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::{AppLifecycle, PrimaryWindow, WindowEvent};
use ts_contracts::{Keep, Phase};

/// Tells how large the window is on the screen, in pixels. Nothing while there is none.
pub struct AwayPlugin(pub fn() -> Option<UVec2>);

#[derive(Resource)]
struct RealSize(fn() -> Option<UVec2>);

impl Plugin for AwayPlugin {
    fn build(&self, app: &mut App) {
        // Before anybody reads a key, and early enough for the hero to be stored in the same frame: there is no other one.
        app.add_message::<AppLifecycle>()
            .insert_resource(RealSize(self.0))
            .add_systems(First, (back_is_escape, pause_and_keep, take_the_size));
    }
}

/// Whether the app goes out of sight. This frame is its last one, and in the background the system may end it without a word.
fn is_leaving(change: &AppLifecycle) -> bool {
    matches!(change, AppLifecycle::WillSuspend | AppLifecycle::Suspended)
}

/// The engine hears of a new size only while the game is in front. Whoever comes back to half a screen, or from it, would get a squeezed picture
/// and buttons beside the places where they listen.
fn take_the_size(real: Res<RealSize>, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    let Some(size) = (real.0)().filter(|size| size.min_element() > 0) else {
        return;
    };
    for mut window in &mut windows {
        if window.physical_size() != size {
            // The engine tells the others, because it compares.
            window.resolution.set_physical_resolution(size.x, size.y);
        }
    }
}

/// Whoever comes back finds the page of the pause, and *Continua* the same place if the system has ended the app meanwhile.
fn pause_and_keep(
    mut changes: MessageReader<AppLifecycle>,
    phase: Option<Res<State<Phase>>>,
    next: Option<ResMut<NextState<Phase>>>,
    mut keep: MessageWriter<Keep>,
) {
    if changes.read().filter(|change| is_leaving(change)).count() == 0 {
        return;
    }
    let (Some(phase), Some(mut next)) = (phase, next) else {
        return;
    };
    match phase.get() {
        Phase::Running => {
            next.set(Phase::Paused);
            keep.write(Keep);
        }
        Phase::Paused | Phase::Talking => {
            keep.write(Keep);
        }
        // The stored game is the one before the defeat, or the one that the victory has stored already.
        Phase::Fallen | Phase::Won => {}
    }
}

/// The key, or the gesture that replaces it, does what Esc does on a keyboard: it pauses, and it leaves a page. The engine tells every key twice.
fn back_is_escape(mut keys: MessageMutator<KeyboardInput>, mut everything: MessageMutator<WindowEvent>) {
    let translate = |key: &mut KeyboardInput| {
        if matches!(key.logical_key, Key::BrowserBack | Key::GoBack) {
            key.key_code = KeyCode::Escape;
            key.logical_key = Key::Escape;
        }
    };
    keys.read().for_each(translate);
    for event in everything.read() {
        if let WindowEvent::KeyboardInput(key) = event {
            translate(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::input::keyboard::NativeKeyCode;
    use bevy::input::{ButtonState, InputPlugin};
    use bevy::state::app::StatesPlugin;
    use ts_contracts::{AppState, ContractsPlugin};

    use super::*;

    /// The window as it is on the screen.
    const REAL: UVec2 = UVec2::new(1160, 1080);

    fn size() -> Option<UVec2> {
        Some(REAL)
    }

    fn app(phase: Option<Phase>) -> App {
        let mut app = App::new();
        app.add_plugins((StatesPlugin, InputPlugin, ContractsPlugin, AwayPlugin(size)));
        app.add_message::<WindowEvent>();
        if let Some(phase) = phase {
            app.world_mut()
                .resource_mut::<NextState<AppState>>()
                .set(AppState::InGame);
            app.update();
            app.world_mut().resource_mut::<NextState<Phase>>().set(phase);
        }
        app.update();
        app
    }

    /// The phase after the last frame, and whether the hero has been stored in it.
    fn leave(phase: Option<Phase>) -> (Option<Phase>, bool) {
        let mut app = app(phase);
        app.world_mut().write_message(AppLifecycle::Suspended);
        app.update();
        let is_kept = !app.world().resource::<Messages<Keep>>().is_empty();
        (
            app.world().get_resource::<State<Phase>>().map(|phase| *phase.get()),
            is_kept,
        )
    }

    #[test]
    fn a_game_that_goes_out_of_sight_pauses_and_is_stored_in_its_last_frame() {
        assert_eq!(leave(Some(Phase::Running)), (Some(Phase::Paused), true));
        assert_eq!(leave(Some(Phase::Paused)), (Some(Phase::Paused), true));
        assert_eq!(leave(Some(Phase::Talking)), (Some(Phase::Talking), true));
    }

    #[test]
    fn a_fallen_hero_is_not_stored_and_a_menu_has_nothing_to_store() {
        assert_eq!(leave(Some(Phase::Fallen)), (Some(Phase::Fallen), false));
        assert_eq!(leave(Some(Phase::Won)), (Some(Phase::Won), false));
        assert_eq!(leave(None), (None, false));
    }

    #[test]
    fn a_window_that_has_changed_out_of_sight_gets_its_real_size() {
        let mut app = app(None);
        let window = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
        app.update();
        let looks = |app: &mut App| {
            let window = app.world_mut().entity_mut(window).into_mut::<Window>();
            window.expect("a window").into_inner().physical_size()
        };
        assert_eq!(looks(&mut app), REAL);
        app.world_mut().clear_trackers();
        app.update();
        let changed = app
            .world_mut()
            .query_filtered::<(), Changed<Window>>()
            .iter(app.world())
            .count();
        assert_eq!(changed, 0, "the engine would work on it in every frame");
    }

    #[test]
    fn coming_back_stores_nothing() {
        let mut app = app(Some(Phase::Running));
        app.world_mut().write_message(AppLifecycle::Running);
        app.update();
        assert_eq!(*app.world().resource::<State<Phase>>().get(), Phase::Running);
        assert!(app.world().resource::<Messages<Keep>>().is_empty());
    }

    #[test]
    fn the_back_key_of_a_phone_is_escape_for_everybody() {
        let mut app = app(None);
        let window = app.world_mut().spawn_empty().id();
        // As the engine passes it on: Android's keys have no place on a keyboard.
        let back = KeyboardInput {
            key_code: KeyCode::Unidentified(NativeKeyCode::Android(4)),
            logical_key: Key::BrowserBack,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        };
        app.world_mut().write_message(WindowEvent::from(back.clone()));
        app.world_mut().write_message(back);
        app.update();
        assert!(
            app.world()
                .resource::<ButtonInput<KeyCode>>()
                .just_pressed(KeyCode::Escape)
        );
        assert!(app.world().resource::<ButtonInput<Key>>().just_pressed(Key::Escape));
        let told: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<WindowEvent>>()
            .drain()
            .collect();
        let [WindowEvent::KeyboardInput(key)] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert_eq!((key.key_code, &key.logical_key), (KeyCode::Escape, &Key::Escape));
    }
}
