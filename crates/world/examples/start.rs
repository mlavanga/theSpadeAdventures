//! What the start of the game costs in the forest: `cargo run -p ts_world --example start -- [large]`.
//!
//! It loads the forest without a screen, as the game does before the title appears, and prints how long that takes and how much memory it
//! needs. With `large` it is the forest of 700 m, otherwise that of the game. The times are only indicative while others use the machine.

use std::f32::consts::TAU;
use std::time::Instant;

use bevy::camera::CameraPlugin;
use bevy::gizmos::GizmoAsset;
use bevy::light::cluster::GlobalClusterSettings;
use bevy::light::{CascadeShadowConfigBuilder, LightPlugin};
use bevy::mesh::MeshPlugin;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use ts_contracts::{ContractsPlugin, Loading, MainCamera};
use ts_flora::Forest;
use ts_world::{Map, Streamer, WorldPlugin};
use ts_worldgen::WorldData;

/// Megabytes of main memory that this program uses at the moment, and the most that it has used, if the system tells.
fn memory() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let number = |name: &str| {
        let line = status.lines().find_map(|line| line.strip_prefix(name))?;
        line.split_whitespace().next()?.parse::<usize>().ok()
    };
    match [number("VmRSS:"), number("VmHWM:")] {
        [Some(now), Some(most)] => format!("{} MB in use, {} MB at most", now / 1000, most / 1000),
        _ => "memory unknown".into(),
    }
}

fn main() {
    let is_large = std::env::args().any(|arg| arg == "large");
    let map = if is_large {
        WorldData::large()
    } else {
        WorldData::of_the_game()
    };
    let (side, keep) = (map.side, map.stream.keep);
    println!("{side} m, everything within {keep} m is kept. Before: {}", memory());
    let began = Instant::now();
    drop(Forest::grow(map.clone()));
    println!(
        "the plan of the forest alone takes {:.2} s",
        began.elapsed().as_secs_f32()
    );

    let mut app = App::new();
    app.insert_resource(Map(map));
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        TransformPlugin,
        AssetPlugin::default(),
        MeshPlugin,
        CameraPlugin,
        LightPlugin,
        ContractsPlugin,
        WorldPlugin,
    ));
    app.init_asset::<Image>().init_asset::<GizmoAsset>();
    app.insert_resource(GlobalClusterSettings {
        supports_storage_buffers: false,
        clustered_decals_are_usable: false,
        gpu_clustering: None,
        max_uniform_buffer_clusterable_objects: 204,
        view_cluster_bindings_max_indices: 16384,
    });
    let lens = PerspectiveProjection {
        fov: TAU / 6.0,
        ..default()
    };
    app.world_mut()
        .spawn((Camera3d::default(), MainCamera, Projection::Perspective(lens)));
    app.world_mut().spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 36.0,
            ..default()
        }
        .build(),
        Transform::default().looking_to(Vec3::new(0.44, -0.788, 0.43), Vec3::Y),
    ));
    let began = Instant::now();
    let (mut frames, mut longest) = (0, 0.0);
    while !app.world().resource::<Loading>().is_done() {
        let frame = Instant::now();
        app.update();
        frames += 1;
        longest = f32::max(longest, frame.elapsed().as_secs_f32());
    }
    let meshes = app.world().resource::<Assets<Mesh>>().len();
    let bytes = app.world().resource::<Streamer>().bytes();
    println!(
        "loaded after {:.2} s and {frames} frames, the longest one takes {longest:.2} s",
        began.elapsed().as_secs_f32()
    );
    println!(
        "{meshes} meshes of {} MB, and as much again on the graphics card",
        bytes / 1_000_000
    );
    println!("{}", memory());
}
