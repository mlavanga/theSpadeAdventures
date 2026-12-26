//! Every effect over and over, in a window or in the browser: `cargo run -p ts_combat --example effects`.
//! It shows how the effects look on another graphics card, and what they cost there.

use bevy::prelude::*;
use ts_collision::Shape;
use ts_combat::CombatPlugin;
use ts_contracts::{Body, Burst, CANVAS, Conditions, ContractsPlugin, Effect, Enemy, Harm, Life, MainCamera};
use ts_core::EnemyKind;

/// Seconds after which everything begins anew.
const ROUND: f32 = 1.8;

/// Which effect, where to the right, ahead and above the middle, and its direction or size.
const SCENE: [(Effect, [f32; 3], Vec3); 19] = [
    (Effect::Thorns, [-10.0, 9.0, 0.0], Vec3::new(4.0, 0.0, 0.0)),
    (Effect::Pulse, [0.0, 12.0, 0.9], Vec3::new(5.0, 0.0, 0.0)),
    (Effect::Shockwave, [10.0, 9.0, 0.0], Vec3::new(5.0, 0.0, 0.0)),
    (Effect::Serpent, [-4.0, 4.0, 0.0], Vec3::new(8.0, 0.0, 0.0)),
    (Effect::Healing, [-8.0, 1.0, 0.0], Vec3::ZERO),
    (Effect::Bark, [-5.0, 1.0, 0.0], Vec3::new(0.0, 1.8, 0.0)),
    (Effect::Fireflies, [6.0, 2.0, 1.0], Vec3::X),
    (Effect::LevelUp, [8.0, 1.0, 0.0], Vec3::ZERO),
    (Effect::Seed, [4.0, 1.0, 1.0], Vec3::ZERO),
    (Effect::Vanish, [1.5, 1.0, 0.0], Vec3::new(0.0, 1.3, 0.0)),
    (Effect::Dust, [-1.0, 1.0, 0.0], Vec3::ZERO),
    (Effect::Leaves, [-2.0, 0.0, 2.5], Vec3::ZERO),
    (Effect::Hit(Harm::Blade), [-6.0, -2.5, 1.0], Vec3::X),
    (Effect::Hit(Harm::Blunt), [-4.0, -2.5, 1.0], Vec3::X),
    (Effect::Hit(Harm::Arrow), [-2.0, -2.5, 1.0], Vec3::X),
    (Effect::Hit(Harm::Water), [0.0, -2.5, 1.0], Vec3::X),
    (Effect::Hit(Harm::Spark), [2.0, -2.5, 1.0], Vec3::X),
    (Effect::Hit(Harm::Venom), [4.0, -2.5, 1.0], Vec3::X),
    (Effect::Hit(Harm::Mud), [6.0, -2.5, 1.0], Vec3::X),
];

fn main() -> AppExit {
    let window = Window {
        title: "Effects".into(),
        canvas: Some(CANVAS.into()),
        fit_canvas_to_parent: true,
        ..default()
    };
    let window = WindowPlugin {
        primary_window: Some(window),
        ..default()
    };
    App::new()
        .add_plugins(DefaultPlugins.set(window))
        .add_plugins((ContractsPlugin, CombatPlugin))
        .insert_resource(ClearColor(Color::srgb(0.22, 0.31, 0.30)))
        .add_systems(Startup, build)
        .add_systems(Update, go_round)
        .run()
}

fn build(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut paints: ResMut<Assets<StandardMaterial>>) {
    let mut paint = |red, green, blue| MeshMaterial3d(paints.add(Color::srgb(red, green, blue)));
    let eye = Transform::from_xyz(0.0, 6.0, 12.0).looking_at(Vec3::NEG_Z * 4.0, Vec3::Y);
    commands.spawn((MainCamera, Camera3d::default(), eye));
    let sun = DirectionalLight {
        illuminance: 3500.0,
        ..default()
    };
    let slanting = Transform::from_xyz(4.0, 9.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y);
    commands.spawn((sun, slanting));
    let ground = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(80.0)));
    commands.spawn((Mesh3d(ground), paint(0.20, 0.27, 0.12)));
    let color = paint(0.75, 0.32, 0.12);
    let mesh = meshes.add(Capsule3d::new(0.35, 1.1));
    for x in [-8.0, -5.0, 1.5, 11.0] {
        let middle = Transform::from_xyz(0.0, 0.9, 0.0);
        commands.spawn((
            Body::new(Shape::HERO, Vec3::new(x, 0.0, -1.0), 0.0),
            // Robots, because lightning only runs over them.
            Enemy {
                kind: EnemyKind::DroneSegatore,
            },
            Life { now: 1.0, full: 1.0 },
            children![(Mesh3d(mesh.clone()), color.clone(), middle)],
        ));
    }
}

fn go_round(time: Res<Time>, mut bursts: MessageWriter<Burst>, mut bodies: Query<&mut Conditions>) {
    let (now, step) = (time.elapsed_secs(), time.delta_secs());
    for (i, (effect, [right, ahead, up], toward)) in SCENE.into_iter().enumerate() {
        let begin = ROUND * i as f32 / SCENE.len() as f32;
        // Fireflies trail behind something that flies.
        let is_time =
            effect == Effect::Fireflies || ((now - begin) / ROUND).floor() != ((now - step - begin) / ROUND).floor();
        if is_time {
            let at = Vec3::new(right, up, -ahead);
            bursts.write(Burst { effect, at, toward });
        }
    }
    let lasting: [fn(&mut Conditions); 4] = [
        |it| it.healing = 1.0,
        |it| it.guarded = 1.0,
        |it| it.stunned = 1.0,
        |it| (it.slowed, it.is_eager) = (1.0, true),
    ];
    for (mut conditions, set) in bodies.iter_mut().zip(lasting) {
        set(&mut conditions);
    }
}
