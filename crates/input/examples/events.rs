//! Says what `ts_input` makes of real keys, wheels, pointers and fingers: `cargo run -p ts_input --example events`.
//!
//! The window shows a ground and a button. The log gets one line for everything that would reach the hero ("step"), the camera and the
//! pages ("frame") or the menus ("menu"); in the browser it is the console of the page. Each click on the button and each press of the key
//! Home (Inizio) asks for the key of the next control.
//!
//! As soon as a finger touches the screen there are buttons for it, and the stick shows itself where a thumb leads the hero ("fingers").

use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button};
use ts_contracts::{
    AppState, CANVAS, ContractsPlugin, Fingers, FrameInput, Intent, KeyHeard, Listening, MainCamera, Means, Options,
    Pad,
};
use ts_core::{Bound, Control};
use ts_input::InputPlugin;

/// Buttons for fingers: what for, how wide, and how far from the right and from the lower edge
const PADS: [(Control, f32, f32, f32); 8] = [
    (Control::Azione, 84.0, 24.0, 24.0),
    (Control::PotereUno, 62.0, 124.0, 20.0),
    (Control::PotereDue, 62.0, 112.0, 96.0),
    (Control::Schiva, 56.0, 38.0, 124.0),
    (Control::Cura, 48.0, 200.0, 20.0),
    (Control::ArmaDue, 48.0, 200.0, 82.0),
    (Control::Mappa, 44.0, 76.0, 348.0),
    (Control::Pausa, 44.0, 20.0, 348.0),
];
/// How wide the stick and the thumb on it are
const STICK: [f32; 2] = [104.0, 48.0];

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
        .init_resource::<Turn>()
        .add_systems(
            Update,
            (play, show_pads, show_fingers, say_frame, settle, ask_by_key).chain(),
        )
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
    commands
        .spawn((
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
        ))
        .observe(ask);
    for (control, width, right, bottom) in PADS {
        let node = Node {
            right: px(right),
            bottom: px(bottom),
            ..circle(width)
        };
        commands.spawn((Pad(control), node, Visibility::Hidden, BackgroundColor(FREE)));
    }
    for (part, width) in STICK.into_iter().enumerate() {
        commands.spawn((Stick(part), circle(width), Visibility::Hidden, BackgroundColor(FREE)));
    }
}

const FREE: Color = Color::srgba(1.0, 1.0, 1.0, 0.25);
const HELD: Color = Color::srgba(1.0, 0.8, 0.3, 0.8);

/// Part of the drawn stick: place in [`STICK`]
#[derive(Component)]
struct Stick(usize);

fn circle(width: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: px(width),
        height: px(width),
        border_radius: BorderRadius::MAX,
        ..default()
    }
}

fn show_pads(means: Res<Means>, mut pads: Query<&mut Visibility, With<Pad>>) {
    if means.is_changed() {
        info!("means: {:?}", *means);
        for mut visibility in &mut pads {
            *visibility = match *means {
                Means::Keys => Visibility::Hidden,
                Means::Touch => Visibility::Inherited,
            };
        }
    }
}

fn show_fingers(
    fingers: Res<Fingers>,
    mut pads: Query<(&Pad, &mut BackgroundColor)>,
    mut stick: Query<(&Stick, &mut Node, &mut Visibility)>,
    mut before: Local<Fingers>,
) {
    if !fingers.is_changed() {
        return;
    }
    if fingers.pads != before.pads {
        info!("fingers: {:?}", fingers.pads);
    }
    match (before.stick, fingers.stick) {
        (None, Some([middle, _])) => info!("fingers: stick out at {:.0} {:.0}", middle.x, middle.y),
        (Some(_), None) => info!("fingers: stick in"),
        _ => {}
    }
    *before = fingers.clone();
    for (pad, mut colour) in &mut pads {
        colour.0 = if fingers.pads.contains(&pad.0) { HELD } else { FREE };
    }
    for (part, mut node, mut visibility) in &mut stick {
        *visibility = match fingers.stick {
            None => Visibility::Hidden,
            Some(places) => {
                let corner = places[part.0] - 0.5 * STICK[part.0];
                (node.left, node.top) = (px(corner.x), px(corner.y));
                Visibility::Inherited
            }
        };
    }
}

/// Counts the questions.
#[derive(Resource, Default)]
struct Turn(usize);

fn ask(_: On<Activate>, mut listening: ResMut<Listening>, mut turn: ResMut<Turn>) {
    let control = Control::ALL[turn.0 % Control::ALL.len()];
    turn.0 += 1;
    info!("which key for {control:?}?");
    listening.0 = Some(control);
}

fn ask_by_key(keys: Res<ButtonInput<KeyCode>>, buttons: Query<Entity, With<Button>>, mut commands: Commands) {
    if keys.just_pressed(KeyCode::Home) {
        buttons.iter().for_each(|entity| commands.trigger(Activate { entity }));
    }
}

/// What the page of the keys makes of the answer.
fn settle(mut heard: MessageReader<KeyHeard>, mut listening: ResMut<Listening>, mut options: ResMut<Options>) {
    for key in heard.read() {
        info!("heard: {} {:?}, free {}", key.code, key.label, key.is_free);
        let Some(control) = listening.0 else { continue };
        if key.is_free {
            let (code, label) = (key.code.clone(), key.label.clone());
            options.0.bind(control, Bound { code, label });
        }
        if key.is_free || key.code == "Escape" {
            listening.0 = None;
        }
    }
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
    if intent.heal {
        info!("step: heal");
    }
    if intent.travel {
        info!("step: travel");
    }
    if intent.go.distance(before.go) > 0.01 {
        info!("step: go {:.1} {:.1}", intent.go.x, intent.go.z);
    }
    *before = *intent;
}

fn say_frame(frame: Res<FrameInput>, keys: Res<ButtonInput<KeyCode>>) {
    for key in keys.get_just_pressed() {
        info!("menu: {key:?}");
    }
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
    if let Some(panel) = frame.panel {
        info!("frame: {panel:?}");
    }
}
