//! Spike S7: the four heroes on the baseline of the browser, WebGL2, with the crate that the game uses. They stand beside each
//! other and show what they can do, over and over. The title of the page is `pronto` as soon as all of it is loaded and drawn.

use std::f32::consts::PI;

use bevy::asset::AssetMetaCheck;
use bevy::audio::AudioPlugin;
use bevy::light::CascadeShadowConfigBuilder;
use bevy::prelude::*;
use bevy::winit::WinitSettings;
use ts_animation::AnimationPlugin;
use ts_collision::{Ground, Shape};
use ts_contracts::{
    Act, AppState, Body, CANVAS, ContractsPlugin, Deed, Energy, Figure, Hero, MainCamera, Phase, SimSet, Way,
};
use ts_core::HeroId;

/// What all of them do, one after the other: seconds, speed, weapon and deed.
const SHOW: [(f32, f32, u8, Option<Deed>); 12] = [
    (2.0, 0.0, 0, None),
    (2.0, 1.2, 0, None),
    (2.0, 6.0, 0, None),
    (0.5, 6.0, 0, Some(Deed::Dodge)),
    (0.8, 0.0, 0, Some(Deed::Attack(0))),
    (0.8, 0.0, 0, Some(Deed::Attack(1))),
    (1.0, 0.0, 1, None),
    (0.8, 0.0, 1, Some(Deed::Attack(0))),
    (0.8, 0.0, 1, Some(Deed::Attack(1))),
    (0.8, 0.0, 1, Some(Deed::Cast(0))),
    (0.8, 0.0, 1, Some(Deed::Cast(1))),
    (2.5, 0.0, 1, Some(Deed::Down)),
];

fn main() -> AppExit {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();
    let window = Window {
        canvas: Some(CANVAS.into()),
        fit_canvas_to_parent: true,
        ..default()
    };
    let assets = AssetPlugin {
        file_path: if cfg!(target_arch = "wasm32") {
            "assets".into()
        } else {
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into()
        },
        meta_check: AssetMetaCheck::Never,
        ..default()
    };
    let plugins = DefaultPlugins.set(assets).set(WindowPlugin {
        primary_window: Some(window),
        ..default()
    });
    App::new()
        .add_plugins(plugins.disable::<AudioPlugin>())
        .insert_resource(WinitSettings::continuous())
        .insert_resource(ClearColor(Color::srgb(0.45, 0.5, 0.5)))
        .insert_resource(GlobalAmbientLight {
            brightness: 400.0,
            ..default()
        })
        .add_plugins((ContractsPlugin, AnimationPlugin))
        .add_systems(Startup, build)
        .add_systems(OnEnter(AppState::Title), begin)
        .add_systems(FixedUpdate, show.in_set(SimSet::Movement))
        .add_systems(Update, tell)
        .run()
}

fn build(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let eye = Vec3::new(0.0, 1.5, 6.2);
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 0.55, ..default() }),
        Transform::from_translation(eye).looking_at(Vec3::Y * 0.95, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(40.0, 40.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.3, 0.35, 0.25))),
    ));
    let cascades = CascadeShadowConfigBuilder {
        num_cascades: 1,
        maximum_distance: 15.0,
        ..default()
    };
    commands.spawn((
        DirectionalLight {
            illuminance: 8000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        cascades.build(),
        Transform::from_xyz(2.0, 5.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    for (i, hero) in HeroId::ALL.iter().enumerate() {
        let feet = Vec3::new(1.35 * (i as f32 - 1.5), 0.0, 0.0);
        commands.spawn((
            Hero { id: *hero, held: 0 },
            Figure { hero: *hero, held: 0 },
            Energy { now: 1.0, full: 1.0 },
            Way::Free,
            Body::new(Shape::HERO, feet, PI + 0.35),
        ));
    }
}

/// Bodies and deeds only go on while the game is running.
fn begin(mut next: ResMut<NextState<AppState>>) {
    next.set(AppState::InGame);
}

/// Everybody runs on the spot.
fn show(
    time: Res<Time>,
    mut seconds: Local<f32>,
    mut before: Local<Option<usize>>,
    mut heroes: Query<(&mut Body, &mut Act, &mut Figure)>,
) {
    *seconds += time.delta_secs();
    let mut left = *seconds % SHOW.iter().map(|(lasts, ..)| lasts).sum::<f32>();
    let now = SHOW.iter().position(|(lasts, ..)| {
        left -= lasts;
        left < 0.0
    });
    let now = now.unwrap_or(0);
    let (lasts, speed, held, deed) = SHOW[now];
    for (mut body, mut act, mut figure) in &mut heroes {
        let ahead = Quat::from_rotation_y(body.yaw) * Vec3::NEG_Z;
        body.mover.velocity = ahead * speed;
        body.mover.ground = Some(Ground {
            normal: Vec3::Y,
            capsule: None,
        });
        if *before != Some(now) {
            figure.held = held;
            match deed {
                Some(deed) => act.begin(deed, lasts),
                None => *act = Act::default(),
            }
        }
    }
    *before = Some(now);
}

fn tell(phase: Option<Res<State<Phase>>>, mut frames: Local<u32>) {
    if phase.is_some() {
        *frames += 1;
    }
    if *frames == 20 {
        #[cfg(target_arch = "wasm32")]
        if let Some(page) = web_sys::window().and_then(|window| window.document()) {
            page.set_title("pronto");
        }
        info!("pronto");
    }
}
