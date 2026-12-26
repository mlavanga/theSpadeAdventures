//! Do the shaders of this crate work in a browser with WebGL2? This page shows the four heroes on the forest floor behind a pond, with everything in
//! the air. There is no forest around it, so the pond has no map of the trunks that it could mirror:
//!
//! `cargo xtask build-web -p ts_materials --example figures_page --out artifacts/page`
//!
//! Beside the folder `gl` it needs the folder `assets` and a page with a canvas `game` that imports `init` from `./gl/figures_page.js` and calls it with
//! `{ module_or_path: 'gl/figures_page_bg.wasm' }`. `node e2e/tools/run-page.mjs --serve` opens it, takes a picture, and says what the browser complains
//! about. On the desktop `cargo run -p ts_materials --example figures_page` shows the same.

use std::f32::consts::{PI, TAU};

use bevy::asset::{AssetMetaCheck, RenderAssetUsages};
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::gltf::GltfMaterialName;
use bevy::light::ShadowFilteringMethod;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues, VertexFormat};
use bevy::pbr::DistanceFog;
use bevy::prelude::*;
use ts_contracts::{AppState, CANVAS, ContractsPlugin, Figure, MainCamera, SHADE_LAYER, Surface};
use ts_core::HeroId;
use ts_materials::MaterialsPlugin;
use ts_quality::graphics;

/// Where they stand: spots of light lie there on everything.
const FOOT: Vec3 = Vec3::new(30.0, 0.0, 22.0);

fn main() {
    let window = Window {
        canvas: Some(CANVAS.into()),
        fit_canvas_to_parent: true,
        ..default()
    };
    let window = WindowPlugin {
        primary_window: Some(window),
        ..default()
    };
    let files = AssetPlugin {
        // There are none, and the browser would complain about each of them.
        meta_check: AssetMetaCheck::Never,
        ..default()
    };
    App::new()
        .add_plugins(DefaultPlugins.set(window).set(files))
        .add_plugins((ContractsPlugin, MaterialsPlugin))
        .add_systems(PreStartup, light_up)
        // What comes after the loading screen must not need a new shader.
        .add_systems(OnExit(AppState::Loading), bring)
        .add_systems(Update, (see, turn))
        .run();
}

fn light_up(mut commands: Commands) {
    let lens = PerspectiveProjection {
        fov: 40f32.to_radians(),
        ..default()
    };
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::Perspective(lens),
        Msaa::Off,
        Tonemapping::AcesFitted,
        DebandDither::Disabled,
        ShadowFilteringMethod::Hardware2x2,
        DistanceFog::default(),
        Transform::from_translation(FOOT + vec3(0.0, 2.2, 5.6)).looking_at(FOOT + Vec3::Y * 0.9, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.05,
            ..default()
        },
        RenderLayers::from_layers(&[0, SHADE_LAYER]),
        Transform::default().looking_to(-Vec3::from(graphics().light.to_sun), Vec3::Y),
    ));
}

fn bring(mut commands: Commands, files: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>) {
    commands.spawn((
        Surface::Ground,
        Mesh3d(meshes.add(sheet(
            |x, y| {
                (
                    FOOT + vec3(80.0 * x - 40.0, 0.0, 80.0 * y - 60.0),
                    Vec3::Y,
                    23.0 * vec2(x, y),
                )
            },
            |_, _| 255,
        ))),
    ));
    // A little above the ground, which has no hollow here. Its alpha says how deep it is, see `water.rs` of ts_flora: nothing at its edge.
    commands.spawn((
        Surface::Water,
        Mesh3d(meshes.add(sheet(
            |x, y| {
                let place = FOOT + vec3(12.0 * x - 6.0, 0.01, 3.0 * y + 0.5);
                (place, Vec3::Y, vec2(place.x, place.z) / 3.5)
            },
            |x, y| {
                let shore = (x * (1.0 - x) * 4.0).min(y * (1.0 - y) * 4.0);
                (121.0 + 90.0 * shore) as u8
            },
        ))),
    ));
    for (at, radius) in [(vec3(-3.4, 0.0, -4.0), 0.6), (vec3(4.2, 0.0, -7.0), 0.9)] {
        commands.spawn((
            Surface::Bark,
            Mesh3d(meshes.add(sheet(
                |x, y| {
                    let normal = Quat::from_rotation_y(TAU * x) * Vec3::X;
                    let place = FOOT + at + normal * radius + Vec3::Y * (20.0 - 21.0 * y);
                    (place, normal, vec2(TAU * radius * x, 21.0 * y) / 3.5)
                },
                |_, _| 255,
            ))),
        ));
    }
    for (index, hero) in HeroId::ALL.iter().enumerate() {
        let place = Transform::from_translation(FOOT + Vec3::X * (1.2 * (index as f32 - 1.5)));
        let figure = commands.spawn((Figure { hero: *hero, held: 0 }, place)).id();
        let model = files.load(GltfAssetLabel::Scene(0).from_asset(format!("characters/{}.glb", hero.key())));
        // The files look along +Z, the game along −Z.
        let turned = Transform::from_rotation(Quat::from_rotation_y(PI));
        commands.spawn((WorldAssetRoot(model), turned, ChildOf(figure)));
    }
}

/// A curved sheet with the same kinds of vertices as the meshes of the forest. `at` says for a place from 0 to 1, to the right and down, where it
/// is, where it looks, and where that is in the picture, and `alpha` the last number of its colour.
fn sheet(at: impl Fn(f32, f32) -> (Vec3, Vec3, Vec2), alpha: impl Fn(f32, f32) -> u8) -> Mesh {
    const SIDE: u16 = 24;
    let share = |index: u16| f32::from(index) / f32::from(SIDE);
    let places = || (0..=SIDE).flat_map(|y| (0..=SIDE).map(move |x| (x, y)));
    let corners: Vec<_> = places().map(|(x, y)| at(share(x), share(y))).collect();
    let squares = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| y * (SIDE + 1) + x));
    let triangles = squares.flat_map(|a| [a, a + SIDE + 1, a + 1, a + 1, a + SIDE + 1, a + SIDE + 2]);
    let mut color = Mesh::ATTRIBUTE_COLOR;
    color.format = VertexFormat::Unorm8x4;
    let colors = places().map(|(x, y)| [190, 172, 146, alpha(share(x), share(y))]);
    let colors = VertexAttributeValues::Unorm8x4(colors.collect());
    let part = |of: fn(&(Vec3, Vec3, Vec2)) -> [f32; 3]| corners.iter().map(of).collect::<Vec<_>>();
    let uvs: Vec<[f32; 2]> = corners.iter().map(|corner| corner.2.to_array()).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, part(|corner| corner.0.to_array()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, part(|corner| corner.1.to_array()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(color, colors)
        .with_inserted_indices(Indices::U16(triangles.collect()))
}

fn see(mut commands: Commands, meshes: Query<Entity, Added<GltfMaterialName>>) {
    for mesh in &meshes {
        commands.entity(mesh).insert(NoFrustumCulling);
    }
}

/// Slowly, so that the light passes over them. At first they look at the player.
fn turn(time: Res<Time>, mut figures: Query<&mut Transform, With<Figure>>) {
    for mut place in &mut figures {
        place.rotation = Quat::from_rotation_y(PI - 0.3 * time.elapsed_secs());
    }
}
