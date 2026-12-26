//! A clearing with everything that can be heard, in a window or in the browser: `cargo run -p ts_audio --example sounds`.
//!
//! The first key or click starts a game. Then the camera turns, steps and calls come from their places, and every half minute three
//! enemies attack for a while: the three oldest, then three of those who came later, then the lords with their own music. Enter plays the
//! next sound of the game, V switches everything off and on, 1 the music, 2 the forest, 3 the effects, and P pauses.

use bevy::prelude::*;
use ts_audio::AudioPlugin;
use ts_contracts::{
    AppState, BossFight, ContractsPlugin, Enemy, Hero, Life, MainCamera, Options, Phase, PlaySound, Sound,
};
use ts_core::{EnemyKind, HeroId, PersonId, PowerId, WeaponId};

/// Who attacks, one round after the other.
const ROUNDS: [[EnemyKind; 3]; 3] = [
    [
        EnemyKind::RagnoTessitore,
        EnemyKind::TrollDiFango,
        EnemyKind::DroneSegatore,
    ],
    [
        EnemyKind::GiaguaroDOmbra,
        EnemyKind::TrollDelleRadici,
        EnemyKind::SentinellaTrivella,
    ],
    [
        EnemyKind::Mapinguari,
        EnemyKind::ReDellaFangaia,
        EnemyKind::ColossoDisboscatore,
    ],
];

/// What is heard in a round, and after how many seconds.
fn story([first, second, third]: [EnemyKind; 3]) -> [(f32, Sound); 10] {
    [
        (0.0, Sound::Ambush),
        (1.0, Sound::Voice(first)),
        (2.6, Sound::Voice(second)),
        (4.2, Sound::Voice(third)),
        (5.4, Sound::Weapon(WeaponId::GuantoVoltaico)),
        (6.0, Sound::Power(PowerId::ScossaTellurica)),
        (7.5, Sound::Voice(second)),
        (9.0, Sound::EnemyDown(first)),
        (11.0, Sound::EnemyDown(second)),
        (13.0, Sound::EnemyDown(third)),
    ]
}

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
        const ALL: [Sound; 21] = [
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
            Sound::Speech(PersonId::Mirta),
            Sound::Speech(PersonId::Ambra),
            Sound::Speech(PersonId::Toro),
            Sound::Speech(PersonId::Iara),
            Sound::Speech(PersonId::Zeno),
            Sound::Sip,
            Sound::ErrandNew,
            Sound::ErrandDone,
            Sound::Bell,
        ];
        sounds.write(PlaySound {
            sound: ALL[*count % ALL.len()],
            at: Some(Vec3::Y),
        });
        *count += 1;
    }
    let settings = &mut options.0;
    for (key, volume, loud) in [
        (KeyCode::KeyV, &mut settings.volume, 0.8),
        (KeyCode::Digit1, &mut settings.music, 1.0),
        (KeyCode::Digit2, &mut settings.ambience, 1.0),
        (KeyCode::Digit3, &mut settings.effects, 1.0),
    ] {
        if keys.just_pressed(key) {
            *volume = if *volume > 0.0 { 0.0 } else { loud };
        }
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
    mut boss: ResMut<BossFight>,
    mut round: Local<usize>,
    mut clock: Local<f32>,
    mut steps: Local<f32>,
) {
    let before = *clock;
    *clock = (*clock + time.delta_secs()) % 30.0;
    let kinds = ROUNDS[*round % ROUNDS.len()];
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
        for (kind, turn) in kinds.into_iter().zip([0.0_f32, 2.1, 4.2]) {
            let enemy = commands.spawn((
                Enemy { kind },
                Life { now: 1.0, full: 1.0 },
                Transform::from_xyz(11.0 * turn.sin(), 0.0, 11.0 * turn.cos()),
            ));
            if kind.is_boss() {
                boss.0 = Some(enemy.id());
            }
        }
    } else if !is_fight && !enemies.is_empty() {
        enemies.iter().for_each(|enemy| commands.entity(enemy).despawn());
        boss.0 = None;
        *round += 1;
    }
    if is_fight {
        for (index, (at, sound)) in story(kinds).into_iter().enumerate() {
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
            Sound::Struck(kinds[*clock as usize % 3]),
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
