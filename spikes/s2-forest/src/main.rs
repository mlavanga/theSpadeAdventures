//! Spike S2 forest stress: stock PBR versus lean shader, render scale with native UI. Throw-away experiment (plan section 9, M0).

mod config;
mod forest;
mod geometry;
mod hooks;
mod looks;
mod panel;
mod rng;
mod run;
mod scaler;
mod scene;
mod stats;
mod textures;

use bevy::{
    anti_alias::fxaa::Fxaa,
    audio::AudioPlugin,
    camera::Hdr,
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    light::{DirectionalLightShadowMap, ShadowFilteringMethod},
    post_process::bloom::Bloom,
    prelude::*,
    window::{MonitorSelection, PresentMode, WindowMode},
    winit::WinitSettings,
};
use config::{Aa, Config, Look, ShadowFilter};

fn main() -> AppExit {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();
    let config = match hooks::read_config() {
        Ok(config) => config,
        Err(error) => {
            hooks::refuse(&error);
            return AppExit::error();
        }
    };
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(window(&config)),
                ..default()
            })
            .disable::<AudioPlugin>(),
    )
    // Full speed without focus too: a bench must not depend on which window is active.
    .insert_resource(WinitSettings::continuous())
    .insert_resource(DirectionalLightShadowMap { size: 2048 })
    .insert_resource(ClearColor(looks::background(config.bloom)))
    .insert_resource(looks::ambient_light())
    .insert_resource(config)
    .add_plugins((
        looks::LooksPlugin,
        forest::ForestPlugin,
        scaler::ScalerPlugin,
        run::RunPlugin,
        hooks::plugin,
    ))
    .add_systems(Startup, build);
    #[cfg(not(target_arch = "wasm32"))]
    if app.world().resource::<Config>().gpu {
        app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
    }
    app.run()
}

fn window(config: &Config) -> Window {
    let mut window = Window {
        title: "S2 forest".into(),
        canvas: Some("#game".into()),
        fit_canvas_to_parent: true,
        present_mode: if config.vsync {
            PresentMode::AutoVsync
        } else {
            PresentMode::AutoNoVsync
        },
        ..default()
    };
    if cfg!(not(target_arch = "wasm32")) {
        match config.window {
            Some(size) => window.resolution.set(size.x as f32, size.y as f32),
            None => window.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
        }
    }
    window
}

fn build(
    mut commands: Commands,
    config: Res<Config>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut stock: ResMut<Assets<StandardMaterial>>,
    mut lean: ResMut<Assets<looks::LeanMaterial>>,
    mut fonts: ResMut<Assets<Font>>,
) {
    let forest = scene::Forest::generate(config.seed);
    commands.insert_resource(run::SceneHash(forest.hash()));
    let wardrobe = looks::Wardrobe::new(&config, &mut images, &mut stock, &mut lean);
    forest::spawn(&mut commands, &mut meshes, forest, &config, |entity, layer| {
        wardrobe.dress(entity, layer);
    });
    commands.spawn(forest::sun(config.shadow));

    let mut eye = commands.spawn((
        forest::Eye,
        Camera3d::default(),
        forest::lens(16.0 / 9.0),
        Msaa::Off,
        Tonemapping::Reinhard,
        DebandDither::Disabled,
        match config.shadow_filter() {
            ShadowFilter::Gauss => ShadowFilteringMethod::Gaussian,
            ShadowFilter::Hw => ShadowFilteringMethod::Hardware2x2,
        },
    ));
    if config.look == Look::Stock {
        eye.insert(looks::stock_fog());
    }
    if config.aa == Aa::Fxaa {
        eye.insert(Fxaa::default());
    }
    if config.bloom {
        eye.insert((Hdr, Bloom::NATURAL));
    }
    let eye = eye.id();
    scaler::spawn(&mut commands, eye, config.scaler, &mut images);
    if config.ui {
        panel::spawn(&mut commands, &mut fonts);
    }
}
