//! Runs the plugin in the real loop of the engine, with frames of any length.

use std::time::Duration;

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButtonInput;
use bevy::picking::events::PointerClick;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use bevy::window::WindowEvent;
use ts_contracts::{AppState, ContractsPlugin, Panel, SimSet};
use ts_core::Control;

use super::*;

mod chosen;
mod touch;

/// What the fixed steps have seen, and the frames.
#[derive(Resource, Default)]
struct Seen {
    enter: u32,
    heal: u32,
    steps: u32,
    just_pressed: u32,
    map: u32,
    sheet: u32,
}

fn look(intent: Res<Intent>, keys: Res<ButtonInput<KeyCode>>, mut seen: ResMut<Seen>) {
    seen.enter += u32::from(intent.main);
    seen.heal += u32::from(intent.heal);
    seen.just_pressed += u32::from(keys.just_pressed(KeyCode::Enter));
    seen.steps += 1;
}

fn look_for_pages(frame: Res<FrameInput>, mut seen: ResMut<Seen>) {
    seen.map += u32::from(frame.panel == Some(Panel::Map));
    seen.sheet += u32::from(frame.panel == Some(Panel::Sheet));
}

fn game(frame: Duration) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        bevy::input::InputPlugin,
        ContractsPlugin,
        InputPlugin,
    ))
    .add_message::<WindowEvent>()
    .insert_resource(TimeUpdateStrategy::ManualDuration(frame))
    .init_resource::<Seen>()
    .add_systems(FixedUpdate, look.in_set(SimSet::Movement))
    .add_systems(Update, look_for_pages);
    app.finish();
    app.cleanup();
    app.update();
    app
}

fn enter(app: &mut App, state: ButtonState) {
    key(app, KeyCode::Enter, state);
}

fn key(app: &mut App, key_code: KeyCode, state: ButtonState) {
    let logical_key = match key_code {
        KeyCode::Enter => Key::Enter,
        // The game knows keys only by their place.
        _ => Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
    };
    send(app, key_code, logical_key, state, false);
}

fn send(app: &mut App, key_code: KeyCode, logical_key: Key, state: ButtonState, repeat: bool) {
    let event = KeyboardInput {
        key_code,
        logical_key,
        state,
        text: None,
        repeat,
        window: Entity::PLACEHOLDER,
    };
    app.world_mut().write_message(event.clone());
    app.world_mut().write_message(WindowEvent::KeyboardInput(event));
}

fn go_to<S: bevy::state::state::FreelyMutableState>(app: &mut App, state: S) {
    app.world_mut().resource_mut::<NextState<S>>().set(state);
    app.update();
}

#[test]
fn a_press_acts_exactly_once_with_no_step_one_or_three_steps_in_a_frame() {
    const PRESSES: u32 = 40;
    for milliseconds in [4, 7, 16, 17, 25, 50, 100] {
        let mut app = game(Duration::from_millis(milliseconds));
        go_to(&mut app, AppState::InGame);
        for _ in 0..PRESSES {
            for code in [KeyCode::Enter, KeyCode::KeyH, KeyCode::KeyM, KeyCode::KeyC] {
                key(&mut app, code, ButtonState::Pressed);
                key(&mut app, code, ButtonState::Released);
                // Two pages in one frame are one.
                if code == KeyCode::KeyM {
                    app.update();
                }
            }
            for _ in 0..6 {
                app.update();
            }
        }
        let seen = app.world().resource::<Seen>();
        assert_eq!(
            [seen.enter, seen.heal, seen.map, seen.sheet],
            [PRESSES; 4],
            "{milliseconds} ms per frame, {} steps",
            seen.steps
        );
        // The reason for all this: what the engine itself offers misses presses or sees them twice.
        match milliseconds {
            4 => assert!(seen.just_pressed < PRESSES),
            50.. => assert!(seen.just_pressed > PRESSES),
            _ => {}
        }
    }
}

#[test]
fn the_enter_of_a_menu_never_acts_in_the_game() {
    let mut app = game(Duration::from_millis(16));
    go_to(&mut app, AppState::MainMenu);
    // Enter goes down in the menu, which starts the game in the same frame.
    enter(&mut app, ButtonState::Pressed);
    app.update();
    go_to(&mut app, AppState::InGame);
    for _ in 0..10 {
        app.update();
        assert!(!app.world().resource::<Intent>().is_main_held);
    }
    enter(&mut app, ButtonState::Released);
    app.update();
    assert_eq!(app.world().resource::<Seen>().enter, 0);
    // The next one does, even in the very first frame after a pause.
    go_to(&mut app, Phase::Paused);
    enter(&mut app, ButtonState::Pressed);
    enter(&mut app, ButtonState::Released);
    app.update();
    go_to(&mut app, Phase::Running);
    assert_eq!(app.world().resource::<Seen>().enter, 0);
    enter(&mut app, ButtonState::Pressed);
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(app.world().resource::<Seen>().enter, 1);
}

/// On the title, in a menu, in the pause, while somebody talks and after the end, H, M and C do nothing at all, neither now nor later.
#[test]
fn the_keys_for_linfa_and_pages_only_count_while_the_game_runs() {
    let mut app = game(Duration::from_millis(16));
    let press = |app: &mut App| {
        for code in [KeyCode::KeyH, KeyCode::KeyM, KeyCode::KeyC] {
            for state in [ButtonState::Pressed, ButtonState::Released] {
                key(app, code, state);
            }
            (0..3).for_each(|_| app.update());
        }
        let seen = app.world().resource::<Seen>();
        [seen.heal, seen.map, seen.sheet]
    };
    let states = [AppState::Title, AppState::MainMenu, AppState::CharacterSelect];
    for state in states {
        go_to(&mut app, state);
        assert_eq!(press(&mut app), [0; 3], "{state:?}");
    }
    go_to(&mut app, AppState::InGame);
    (0..5).for_each(|_| app.update());
    assert_eq!(press(&mut app), [1; 3], "exactly once, and nothing from before");
    for phase in [Phase::Paused, Phase::Talking, Phase::Fallen, Phase::Won] {
        go_to(&mut app, phase);
        assert_eq!(press(&mut app), [1; 3], "{phase:?}");
    }
    // Held down while the game goes on: nor does that count.
    key(&mut app, KeyCode::KeyM, ButtonState::Pressed);
    app.update();
    go_to(&mut app, Phase::Running);
    (0..5).for_each(|_| app.update());
    key(&mut app, KeyCode::KeyM, ButtonState::Released);
    assert_eq!(press(&mut app), [2; 3]);
}

#[test]
fn clicks_on_a_button_stay_there_and_clicks_on_a_text_reach_the_forest() {
    let mut app = game(Duration::from_millis(17));
    go_to(&mut app, AppState::InGame);
    let at = |x: f32| Vec2::new(x, 50.0);
    // Every node is a square of 80 pixels.
    let node = |x: f32| {
        let size = Vec2::splat(80.0);
        let place = UiGlobalTransform::from_translation(at(x));
        (ComputedNode { size, ..default() }, place, InheritedVisibility::VISIBLE)
    };
    let world = app.world_mut();
    world.spawn((node(100.0), Text::new("Vita")));
    world.spawn((node(200.0), Button));
    world.spawn(node(300.0)).observe(|_: On<PointerClick>| {});
    world.spawn((node(400.0), Button)).insert(InheritedVisibility::HIDDEN);
    for (x, reaches_hero) in [
        (30.0, true),
        (100.0, true),
        (200.0, false),
        (300.0, false),
        (400.0, true),
    ] {
        let window = Entity::PLACEHOLDER;
        app.world_mut().write_message(WindowEvent::CursorMoved(CursorMoved {
            window,
            position: at(x),
            delta: None,
        }));
        let mut held = 0;
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let button = MouseButton::Left;
            app.world_mut()
                .write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                    button,
                    state,
                    window,
                }));
            for _ in 0..3 {
                app.update();
                held += u32::from(app.world().resource::<Intent>().is_held);
            }
        }
        assert_eq!(held > 0, reaches_hero, "at {x}");
    }
}

#[test]
fn a_click_waits_until_the_camera_knows_the_size_of_the_page() {
    use bevy::camera::{CameraProjection, ComputedCameraValues, RenderTargetInfo};
    let mut app = game(Duration::from_millis(17));
    go_to(&mut app, AppState::InGame);
    #[derive(Resource, Default)]
    struct Clicks(Vec<Option<Ray3d>>);
    app.init_resource::<Clicks>().add_systems(
        FixedUpdate,
        (|intent: Res<Intent>, mut clicks: ResMut<Clicks>| {
            if intent.click {
                clicks.0.push(intent.pointer);
            }
        })
        .in_set(SimSet::Movement),
    );
    let window = app.world_mut().spawn(Window::default()).id();
    let camera = app.world_mut().spawn((MainCamera, Camera::default())).id();
    let size = app.world().get::<Window>(window).expect("just made").size();
    app.world_mut().write_message(WindowEvent::CursorMoved(CursorMoved {
        window,
        position: 0.5 * size,
        delta: None,
    }));
    for state in [ButtonState::Pressed, ButtonState::Released] {
        app.world_mut()
            .write_message(WindowEvent::MouseButtonInput(MouseButtonInput {
                button: MouseButton::Left,
                state,
                window,
            }));
    }
    // As right after full screen: the camera does not know yet how large its picture is.
    (0..10).for_each(|_| app.update());
    assert!(
        app.world().resource::<Clicks>().0.is_empty(),
        "nobody could aim with it"
    );
    app.world_mut().get_mut::<Camera>(camera).expect("just made").computed = ComputedCameraValues {
        clip_from_view: PerspectiveProjection {
            aspect_ratio: size.x / size.y,
            ..default()
        }
        .get_clip_from_view(),
        target_info: Some(RenderTargetInfo {
            physical_size: size.as_uvec2(),
            scale_factor: 1.0,
        }),
        ..default()
    };
    (0..10).for_each(|_| app.update());
    let clicks = &app.world().resource::<Clicks>().0;
    assert_eq!(clicks.len(), 1, "the click arrives once: {clicks:?}");
    assert!(
        clicks[0].is_some_and(|ray| ray.direction.abs_diff_eq(Vec3::NEG_Z, 1e-3)),
        "{clicks:?}"
    );
}
