//! Says what `ts_input` makes of real keys, wheels and pointers: `cargo run -p ts_input --example events`.
//!
//! The window shows a ground and a button. The log gets one line for everything that would reach the hero ("step") or the camera
//! and the menus ("frame"); in the browser it is the console of the page.

use bevy::prelude::*;
use bevy::ui_widgets::Button;
use ts_contracts::{AppState, CANVAS, ContractsPlugin, FrameInput, Intent, MainCamera};
use ts_input::InputPlugin;

fn main() {
    let window = Window {
        title: "ts_input".into(),
        canvas: Some(CANVAS.into()),
        fit_canvas_to_parent: true,
        prevent_default_event_handling: false,
        ..default()
    };
    let window = WindowPlugin {
        primary_window: Some(window),
        ..default()
    };
    App::new()
        .add_plugins(DefaultPlugins.set(window))
        .add_plugins((ContractsPlugin, InputPlugin))
        .add_systems(Startup, begin)
        .add_systems(FixedUpdate, say_step)
        .add_systems(Update, (play, say_frame))
        .run();
}

fn begin(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.spawn((
        Camera3d::default(),
        MainCamera,
        Transform::from_xyz(0.0, 8.0, 12.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(40.0, 40.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.3, 0.5, 0.25),
            unlit: true,
            ..default()
        })),
    ));
    commands.spawn((
        Button,
        Node {
            position_type: PositionType::Absolute,
            left: px(20),
            top: px(20),
            width: px(200),
            height: px(60),
            ..default()
        },
        BackgroundColor(Color::srgb(0.9, 0.7, 0.3)),
    ));
}

/// The input only counts while the game runs.
fn play(state: Res<State<AppState>>, mut next: ResMut<NextState<AppState>>) {
    if *state.get() != AppState::InGame {
        next.set(AppState::InGame);
        info!("ready");
    }
}

fn say_step(intent: Res<Intent>, mut before: Local<Intent>) {
    let place = || {
        let ray = intent.pointer?;
        let at = ray.plane_intersection_point(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y))?;
        Some((at.x, at.z))
    };
    if intent.click {
        info!("step: click at {:.1?}", place());
    }
    if intent.is_held != before.is_held {
        info!("step: button held {} at {:.1?}", intent.is_held, place());
    }
    if intent.main {
        info!("step: main");
    }
    if intent.is_main_held != before.is_main_held {
        info!("step: main held {}", intent.is_main_held);
    }
    for (power, _) in intent.powers.iter().enumerate().filter(|(_, is_asked)| **is_asked) {
        info!("step: power {power}");
    }
    if intent.dodge {
        info!("step: dodge");
    }
    if let Some(weapon) = intent.weapon {
        info!("step: weapon {weapon}");
    }
    if intent.go.distance(before.go) > 0.01 {
        info!("step: go {:.1} {:.1}", intent.go.x, intent.go.z);
    }
    *before = *intent;
}

fn say_frame(frame: Res<FrameInput>) {
    if (frame.zoom - 1.0).abs() > 1e-4 {
        info!("frame: zoom {:.3}", frame.zoom);
    }
    if frame.orbit != Vec2::ZERO {
        info!("frame: orbit {:.3} {:.3}", frame.orbit.x, frame.orbit.y);
    }
    if frame.toggle_pause {
        info!("frame: pause");
    }
    if frame.is_interrupted {
        info!("frame: interrupted");
    }
}
