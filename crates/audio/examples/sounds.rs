//! A clearing with everything that can be heard, in a window or in the browser: `cargo run -p ts_audio --example sounds`.
//!
//! The first key or click starts a game. Then the camera turns, steps and calls come from their places, and every half minute three
//! enemies attack for a while. Enter plays the next sound of the game, V changes the volume, P pauses.

use bevy::prelude::*;
use ts_audio::AudioPlugin;
use ts_contracts::{AppState, ContractsPlugin, Enemy, Hero, Life, MainCamera, Options, Phase, PlaySound, Sound};
use ts_core::{EnemyKind, HeroId, PowerId, WeaponId};

const FIGHT: [(f32, Sound); 7] = [
    (0.0, Sound::Ambush),
    (1.0, Sound::Voice(EnemyKind::RagnoTessitore)),
    (2.2, Sound::Voice(EnemyKind::TrollDiFango)),
    (3.5, Sound::Voice(EnemyKind::DroneSegatore)),
    (4.0, Sound::Weapon(WeaponId::GuantoVoltaico)),
    (5.0, Sound::Power(PowerId::ScossaTellurica)),
    (6.5, Sound::EnemyDown(EnemyKind::TrollDiFango)),
];

fn main() {
    let window = Window {
        title: "ts_audio".into(),
        canvas: Some(ts_contracts::CANVAS.into()),
        fit_canvas_to_parent: true,
        prevent_default_event_handling: false,
        ..default()
    };
    let engine = DefaultPlugins
        .set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        })
        .set(bevy::log::LogPlugin {
            filter: "ts_audio=debug,wgpu=error,naga=warn".into(),
            ..default()
        });
    // In the browser our sound does not go through the engine.
    #[cfg(target_arch = "wasm32")]
    let engine = engine.disable::<bevy::audio::AudioPlugin>();
    let mut app = App::new();
    app.add_plugins(engine).add_plugins(ContractsPlugin);
    if !is_silent() {
        app.add_plugins(AudioPlugin);
    }
    app.insert_resource(GlobalAmbientLight {
        brightness: 700.0,
        ..default()
    })
    .add_systems(Startup, plant)
    .add_systems(OnEnter(AppState::Title), |time: Res<Time<Real>>| {
        info!("title after {:.1} s", time.elapsed_secs());
    })
    .add_systems(Update, (keys, turn, fight.run_if(in_state(Phase::Running))))
    .run();
}

/// `?silent` in the address leaves the sound out, to compare the frame times.
fn is_silent() -> bool {
    #[cfg(target_arch = "wasm32")]
    return web_sys::window()
        .and_then(|window| window.location().search().ok())
        .is_some_and(|search| search.contains("silent"));
    #[cfg(not(target_arch = "wasm32"))]
    false
}

fn plant(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let trunk = meshes.add(Cylinder::new(0.5, 24.0));
    let bark = materials.add(Color::srgb(0.32, 0.22, 0.14));
    for index in 0..120 {
        let turn = index as f32 * 2.4;
        let far = 9.0 + 3.6 * (index as f32).sqrt();
        commands.spawn((
            Mesh3d(trunk.clone()),
            MeshMaterial3d(bark.clone()),
            Transform::from_xyz(far * turn.sin(), 12.0, far * turn.cos()),
        ));
    }
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(80.0)))),
        MeshMaterial3d(materials.add(Color::srgb(0.18, 0.30, 0.12))),
    ));
    commands.spawn((
        Hero {
            id: HeroId::Ambra,
            held: 0,
        },
        Mesh3d(meshes.add(Capsule3d::new(0.35, 1.1))),
        MeshMaterial3d(materials.add(Color::srgb(0.85, 0.35, 0.1))),
        Transform::from_xyz(0.0, 0.9, 0.0),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(3.0, 8.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((MainCamera, Camera3d::default(), Transform::from_xyz(0.0, 3.0, 7.0)));
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    state: Res<State<AppState>>,
    phase: Option<Res<State<Phase>>>,
    mut next: ResMut<NextState<AppState>>,
    mut next_phase: ResMut<NextState<Phase>>,
    mut options: ResMut<Options>,
    mut sounds: MessageWriter<PlaySound>,
    mut count: Local<usize>,
) {
    let any = keys.get_just_pressed().next().is_some() || buttons.get_just_pressed().next().is_some();
    if *state.get() == AppState::Title && any {
        next.set(AppState::InGame);
        sounds.write(PlaySound {
            sound: Sound::MenuAccept,
            at: None,
        });
    } else if keys.just_pressed(KeyCode::Enter) {
        const ALL: [Sound; 12] = [
            Sound::Weapon(WeaponId::LameGemelle),
            Sound::Weapon(WeaponId::MartelloSismico),
            Sound::Weapon(WeaponId::ArcoDiOssidiana),
            Sound::Weapon(WeaponId::BastoneDelleMaree),
            Sound::Weapon(WeaponId::GuantoVoltaico),
            Sound::Struck(EnemyKind::RagnoTessitore),
            Sound::Cast,
            Sound::Power(PowerId::MareaCurativa),
            Sound::Seed,
            Sound::LevelUp,
            Sound::Altar,
            Sound::Victory,
        ];
        sounds.write(PlaySound {
            sound: ALL[*count % ALL.len()],
            at: Some(Vec3::Y),
        });
        *count += 1;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        options.0.volume = if options.0.volume > 0.0 { 0.0 } else { 0.8 };
    }
    if let Some(phase) = phase
        && keys.just_pressed(KeyCode::KeyP)
    {
        let is_running = *phase.get() == Phase::Running;
        next_phase.set(if is_running { Phase::Paused } else { Phase::Running });
    }
}

fn turn(time: Res<Time>, mut cameras: Query<&mut Transform, With<MainCamera>>) {
    let (side, ahead) = (time.elapsed_secs() * 0.3).sin_cos();
    for mut camera in &mut cameras {
        *camera = Transform::from_xyz(7.0 * side, 3.0, 7.0 * ahead).looking_at(Vec3::Y, Vec3::Y);
    }
}

fn fight(
    mut commands: Commands,
    time: Res<Time>,
    enemies: Query<Entity, With<Enemy>>,
    mut sounds: MessageWriter<PlaySound>,
    mut clock: Local<f32>,
    mut steps: Local<f32>,
) {
    let before = *clock;
    *clock = (*clock + time.delta_secs()) % 30.0;
    *steps += time.delta_secs();
    if *steps > 0.35 {
        *steps -= 0.35;
        sounds.write(PlaySound {
            sound: Sound::Step,
            at: Some(Vec3::ZERO),
        });
    }
    let is_fight = *clock > 15.0;
    if is_fight && enemies.is_empty() {
        for turn in [0.0_f32, 2.1, 4.2] {
            commands.spawn((
                Enemy {
                    kind: EnemyKind::TrollDiFango,
                },
                Life { now: 1.0, full: 1.0 },
                Transform::from_xyz(11.0 * turn.sin(), 0.0, 11.0 * turn.cos()),
            ));
        }
    } else if !is_fight {
        enemies.iter().for_each(|enemy| commands.entity(enemy).despawn());
    }
    if is_fight {
        for (index, (at, sound)) in FIGHT.into_iter().enumerate() {
            if (before..*clock).contains(&(15.0 + at)) {
                let turn = index as f32 * 2.1;
                sounds.write(PlaySound {
                    sound,
                    at: Some(Vec3::new(9.0 * turn.sin(), 1.0, 9.0 * turn.cos())),
                });
            }
        }
        let blows = [
            Sound::Weapon(WeaponId::LameGemelle),
            Sound::Struck(EnemyKind::RagnoTessitore),
            Sound::Weapon(WeaponId::MartelloSismico),
        ];
        for (index, sound) in blows.into_iter().enumerate() {
            if time.delta_secs() * 1.2 > rand(*clock + index as f32) {
                sounds.write(PlaySound {
                    sound,
                    at: Some(Vec3::Z),
                });
            }
        }
    }
}

/// Good enough for an example.
fn rand(x: f32) -> f32 {
    ((x * 78.233).sin() * 43_758.547).fract().abs()
}
