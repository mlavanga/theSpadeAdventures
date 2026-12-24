//! Fingers in the real loop of the engine: from what the window reports to the hero, the display and what the player plays with.

use bevy::camera::{CameraProjection, ComputedCameraValues, RenderTargetInfo};
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::ui::ResolvedBorderRadius;
use bevy::window::WindowResolution;

use super::*;

/// 900 x 400 logical pixels, each of which is 2.5 pixels of the screen wide
const DENSITY: f32 = 2.5;
const SIZE: Vec2 = Vec2::new(900.0, 400.0);

fn phone() -> App {
    let mut app = game(Duration::from_millis(17));
    let pixels = (SIZE * DENSITY).as_uvec2();
    let resolution = WindowResolution::new(pixels.x, pixels.y).with_scale_factor_override(DENSITY);
    app.world_mut().spawn(Window {
        resolution,
        ..default()
    });
    go_to(&mut app, AppState::InGame);
    app
}

fn touch(app: &mut App, id: u64, phase: TouchPhase, position: Vec2) {
    let window = Entity::PLACEHOLDER;
    let force = None;
    app.world_mut().write_message(WindowEvent::TouchInput(TouchInput {
        phase,
        position,
        window,
        force,
        id,
    }));
}

/// A part of the interface, round, in logical pixels.
fn round(middle: Vec2, radius: f32) -> impl Bundle {
    let radius = Vec2::splat(radius * DENSITY);
    let border_radius = ResolvedBorderRadius {
        top_left: radius,
        top_right: radius,
        bottom_right: radius,
        bottom_left: radius,
    };
    let node = ComputedNode {
        size: 2.0 * radius,
        border_radius,
        ..default()
    };
    let place = UiGlobalTransform::from_translation(middle * DENSITY);
    (node, place, InheritedVisibility::VISIBLE)
}

fn fingers(app: &App) -> &Fingers {
    app.world().resource::<Fingers>()
}

/// Whether the hero is asked for nothing at all.
fn is_idle(intent: &Intent) -> bool {
    format!("{intent:?}") == format!("{:?}", Intent::default())
}

fn intent(app: &App) -> &Intent {
    app.world().resource::<Intent>()
}

#[test]
fn a_finger_beside_a_button_means_the_nearest_one() {
    use Control::{Azione, Cura, Mappa, PotereUno};
    let mut app = phone();
    let world = app.world_mut();
    world.spawn((Pad(Azione), round(Vec2::new(800.0, 300.0), 40.0)));
    // 8 pixels are between the two.
    world.spawn((Pad(PotereUno), round(Vec2::new(722.0, 300.0), 30.0)));
    // It is not there for keys and mouse, or not now.
    world
        .spawn((Pad(Mappa), round(Vec2::new(600.0, 100.0), 30.0)))
        .insert(InheritedVisibility::HIDDEN);
    // Something else to press reaches up to this one.
    world.spawn((Pad(Cura), round(Vec2::new(850.0, 60.0), 30.0)));
    world.spawn((Button, round(Vec2::new(850.0, 114.0), 24.0)));
    for (x, y, expected) in [
        (800.0, 300.0, Some(Azione)),
        (840.0 + 7.0, 300.0, Some(Azione)),
        (840.0 + 9.0, 300.0, None),
        (800.0, 300.0 - 47.0, Some(Azione)),
        // They are round.
        (800.0 + 32.0, 300.0 + 32.0, Some(Azione)),
        (800.0 + 36.0, 300.0 + 36.0, None),
        (755.0, 300.0, Some(PotereUno)),
        (757.0, 300.0, Some(Azione)),
        (600.0, 100.0, None),
        (850.0, 60.0 + 29.0, Some(Cura)),
        (850.0, 60.0 + 31.0, None),
        (850.0 - 36.0, 60.0, Some(Cura)),
    ] {
        touch(&mut app, 1, TouchPhase::Started, Vec2::new(x, y));
        app.update();
        assert_eq!(fingers(&app).pads, Vec::from_iter(expected), "at {x}, {y}");
        touch(&mut app, 1, TouchPhase::Ended, Vec2::new(x, y));
        app.update();
        assert!(fingers(&app).pads.is_empty());
    }
}

/// Counts how often somebody who looks for changes finds one.
#[derive(Resource, Default)]
struct Changes {
    fingers: u32,
    means: u32,
}

#[test]
fn the_display_learns_what_the_fingers_hold_and_only_when_it_changes() {
    let mut app = phone();
    app.init_resource::<Changes>().add_systems(
        Update,
        |fingers: Res<Fingers>, means: Res<Means>, mut changes: ResMut<Changes>| {
            changes.fingers += u32::from(fingers.is_changed());
            changes.means += u32::from(means.is_changed());
        },
    );
    let action = Vec2::new(800.0, 300.0);
    app.world_mut().spawn((Pad(Control::Azione), round(action, 40.0)));
    let frames = |app: &mut App, count: u32| {
        *app.world_mut().resource_mut::<Changes>() = Changes::default();
        (0..count).for_each(|_| app.update());
        let changes = app.world().resource::<Changes>();
        [changes.fingers, changes.means]
    };
    frames(&mut app, 1);
    assert_eq!(*app.world().resource::<Means>(), Means::Keys);
    assert_eq!(frames(&mut app, 5), [0, 0]);
    // Two thumbs. A window system moves the mouse to the first finger, before it says that there is one.
    let thumb = Vec2::new(150.0, 300.0);
    app.world_mut().write_message(WindowEvent::CursorMoved(CursorMoved {
        window: Entity::PLACEHOLDER,
        position: thumb,
        delta: None,
    }));
    touch(&mut app, 0, TouchPhase::Started, thumb);
    touch(&mut app, 0, TouchPhase::Moved, thumb + Vec2::X * 26.0);
    touch(&mut app, 1, TouchPhase::Started, action);
    assert_eq!(frames(&mut app, 5), [1, 1]);
    assert_eq!(*app.world().resource::<Means>(), Means::Touch);
    let expected = Fingers {
        stick: Some([thumb, thumb + Vec2::X * 26.0]),
        pads: vec![Control::Azione],
    };
    assert_eq!(*fingers(&app), expected);
    assert!(intent(&app).is_main_held && intent(&app).pointer.is_none());
    // The game stops, for example because the player opens the map with a third finger.
    go_to(&mut app, Phase::Paused);
    assert_eq!(frames(&mut app, 3), [1, 0]);
    assert_eq!(*fingers(&app), Fingers::default());
    assert!(is_idle(intent(&app)), "{:?}", intent(&app));
    key(&mut app, KeyCode::ArrowUp, ButtonState::Pressed);
    assert_eq!(frames(&mut app, 3), [0, 1]);
    assert_eq!(*app.world().resource::<Means>(), Means::Keys);
}

#[test]
fn a_tap_is_a_click_on_what_is_there() {
    let mut app = phone();
    #[derive(Resource, Default)]
    struct Steps(Vec<Intent>);
    app.init_resource::<Steps>().add_systems(
        FixedUpdate,
        (|intent: Res<Intent>, mut steps: ResMut<Steps>| steps.0.push(*intent)).in_set(SimSet::Movement),
    );
    let lens = PerspectiveProjection {
        aspect_ratio: SIZE.x / SIZE.y,
        ..default()
    };
    let camera = Camera {
        computed: ComputedCameraValues {
            clip_from_view: lens.get_clip_from_view(),
            target_info: Some(RenderTargetInfo {
                physical_size: (SIZE * DENSITY).as_uvec2(),
                scale_factor: DENSITY,
            }),
            ..default()
        },
        ..default()
    };
    app.world_mut().spawn((MainCamera, camera));
    // The second time the picture in which the finger goes down takes much longer than a tap may.
    for (place, to_the_right, hangs) in [(Vec2::new(450.0, 200.0), 0.0, 0), (Vec2::new(700.0, 200.0), 1.0, 450)] {
        app.world_mut().resource_mut::<Steps>().0.clear();
        touch(&mut app, 4, TouchPhase::Started, place);
        app.update();
        std::thread::sleep(Duration::from_millis(hangs));
        (0..3).for_each(|_| app.update());
        let steps = &app.world().resource::<Steps>().0;
        assert!(steps.len() >= 4 && steps.iter().all(is_idle), "{steps:?}");
        touch(&mut app, 4, TouchPhase::Ended, place);
        (0..4).for_each(|_| app.update());
        let steps = &app.world().resource::<Steps>().0;
        let clicks: Vec<_> = steps.iter().filter(|intent| intent.click).collect();
        assert!(steps.iter().all(|intent| intent.click || is_idle(intent)), "{steps:?}");
        assert_eq!((clicks.len(), clicks[0].is_held), (1, false));
        let ray = clicks[0].pointer.expect("a click has a place");
        assert!(ray.direction.z < 0.0 && ray.direction.y.abs() < 1e-3, "{ray:?}");
        assert_eq!(ray.direction.x > 0.1, to_the_right > 0.0, "{ray:?}");
    }
    // And with it nothing that lasts: whoever drags holds no button of a mouse.
    touch(&mut app, 4, TouchPhase::Started, Vec2::new(600.0, 200.0));
    touch(&mut app, 4, TouchPhase::Moved, Vec2::new(700.0, 200.0));
    app.update();
    assert!(app.world().resource::<FrameInput>().orbit.x > 0.0);
    app.update();
    assert!(is_idle(intent(&app)), "{:?}", intent(&app));
}

/// The interface of the engine presses its buttons by itself. The forest behind them hears nothing of it.
#[test]
fn a_finger_on_a_button_of_the_interface_does_nothing_else() {
    let mut app = phone();
    let place = Vec2::new(150.0, 300.0);
    app.world_mut().spawn((Button, round(place, 30.0)));
    touch(&mut app, 1, TouchPhase::Started, place);
    app.update();
    touch(&mut app, 1, TouchPhase::Moved, place + Vec2::X * 60.0);
    (0..3).for_each(|_| app.update());
    assert_eq!(*fingers(&app), Fingers::default());
    assert!(is_idle(intent(&app)), "{:?}", intent(&app));
}

/// The browser source finds the notice for whoever holds his phone upright by its name. Only a browser would tell that it is missing.
#[test]
fn the_page_and_the_browser_source_call_the_notice_by_the_same_name() {
    let (page, source) = (include_str!("../../../../web/index.html"), include_str!("../dom.rs"));
    assert!(page.contains(r#"<div id="upright""#) && source.contains(r##""#upright""##));
}
