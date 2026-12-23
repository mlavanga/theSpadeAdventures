//! Puts the generated forest into the engine: chunk meshes, sun, camera flight, distance culling and draw counting.

use crate::{
    config::{Config, Order},
    rng::Rng,
    scene::{FIELD_OF_VIEW, Forest, Layer, Part, SHADOW_DISTANCE, view_at},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::{CascadesVisibleEntities, VisibleEntities},
    light::{CascadeShadowConfigBuilder, NotShadowCaster},
    prelude::*,
};
use serde::Serialize;
use std::{any::TypeId, ops::Range};

/// The camera that flies through the forest.
#[derive(Component)]
pub struct Eye;

#[derive(Component)]
pub struct Sun;

/// Second of the camera path that is shown now.
#[derive(Resource, Default)]
pub struct PathClock(pub f32);

/// One mesh of the forest: what it costs to draw and at which distances from the camera it is shown.
#[derive(Component)]
struct Drawn {
    layer: Layer,
    triangles: u32,
    distances: Range<f32>,
}

/// What the engine's culling let through in the last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Resource, Serialize)]
pub struct Counts {
    /// Main view, in the order of `Layer::ALL`: ground, wood, vines, canopy, undergrowth.
    pub layer_draws: [u32; 5],
    pub main_draws: u32,
    pub main_triangles: u32,
    pub shadow_draws: u32,
    pub shadow_triangles: u32,
}

impl Counts {
    pub fn draws(&self) -> u32 {
        self.main_draws + self.shadow_draws
    }

    pub fn triangles(&self) -> u32 {
        self.main_triangles + self.shadow_triangles
    }
}

pub struct ForestPlugin;

impl Plugin for ForestPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PathClock>()
            .init_resource::<Counts>()
            .add_systems(Update, (place_camera, choose_details).chain())
            .add_systems(Last, count_visible);
    }
}

pub fn lens(aspect_ratio: f32) -> Projection {
    Projection::Perspective(PerspectiveProjection {
        fov: FIELD_OF_VIEW,
        aspect_ratio,
        ..default()
    })
}

/// One sun with one cascade, on every target. WebGL2 supports no more than that.
pub fn sun(has_shadow: bool) -> impl Bundle {
    (
        Sun,
        DirectionalLight {
            color: Color::srgb(1.0, 0.93, 0.80),
            illuminance: 15_000.0,
            shadow_maps_enabled: has_shadow,
            shadow_depth_bias: 0.06,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: SHADOW_DISTANCE,
            ..default()
        }
        .build(),
        Transform::default().looking_to(-SUN_DIRECTION, Vec3::Y),
    )
}

/// Towards the sun, about 52 degrees high, from the front left.
pub const SUN_DIRECTION: Vec3 = Vec3::new(-0.44, 0.788, -0.43);

/// Creates the wanted share of the meshes in the requested order and dresses each one.
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mut forest: Forest,
    config: &Config,
    dress: impl Fn(&mut EntityCommands, Layer),
) {
    let from_start = |part: &Part| part.origin.distance(view_at(0.0).position.with_y(0.0));
    match config.order {
        Order::Shuffled => Rng::stream(config.seed, "draw order", 0, 0).shuffle(&mut forest.parts),
        Order::Near => forest.parts.sort_by(|a, b| from_start(a).total_cmp(&from_start(b))),
        Order::Far => forest.parts.sort_by(|a, b| from_start(b).total_cmp(&from_start(a))),
    }
    let usage = if config.keep {
        RenderAssetUsages::default()
    } else {
        RenderAssetUsages::RENDER_WORLD
    };
    let is_wanted = |index: usize| (index as f32 * config.share).fract() + config.share >= 1.0;
    let parts = forest.parts.into_iter().enumerate();
    for (_, part) in parts.filter(|(index, _)| is_wanted(*index)) {
        let drawn = Drawn {
            layer: part.layer,
            triangles: part.geometry.triangles() as u32,
            distances: part.distances,
        };
        let mesh = Mesh3d(meshes.add(part.geometry.into_mesh(usage)));
        let mut entity = commands.spawn((mesh, Transform::from_translation(part.origin), drawn));
        if !part.casts_shadow {
            entity.insert(NotShadowCaster);
        }
        dress(&mut entity, part.layer);
    }
}

fn place_camera(clock: Res<PathClock>, mut eye: Single<&mut Transform, With<Eye>>) {
    let view = view_at(clock.0);
    **eye = Transform::from_translation(view.position).looking_to(view.forward(), Vec3::Y);
}

/// Level of detail and view distance. The engine itself culls by the sides of the view only.
fn choose_details(
    eye: Single<&Transform, (With<Eye>, Without<Drawn>)>,
    mut parts: Query<(&Transform, &Drawn, &mut Visibility)>,
) {
    let eye = eye.translation.xz();
    for (transform, drawn, mut visibility) in &mut parts {
        let is_shown = drawn.distances.contains(&transform.translation.xz().distance(eye));
        visibility.set_if_neq(if is_shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn count_visible(
    mut counts: ResMut<Counts>,
    eye: Single<(Entity, &VisibleEntities), With<Eye>>,
    sun: Single<&CascadesVisibleEntities, With<Sun>>,
    parts: Query<&Drawn>,
) {
    let (eye, seen) = *eye;
    let total = |entities: &[Entity]| {
        let parts = parts.iter_many(entities).matched();
        parts.fold((0, 0), |(draws, triangles), part| {
            (draws + 1, triangles + part.triangles)
        })
    };
    let seen = seen.get(TypeId::of::<Mesh3d>());
    let (main_draws, main_triangles) = total(seen);
    let mut layer_draws = [0; 5];
    parts
        .iter_many(seen)
        .matched()
        .for_each(|part| layer_draws[part.layer as usize] += 1);
    let cascades = sun
        .entities
        .get(&eye)
        .into_iter()
        .flatten()
        .map(|cascade| total(&cascade.entities));
    let (shadow_draws, shadow_triangles) = cascades.fold((0, 0), |sum, cascade| (sum.0 + cascade.0, sum.1 + cascade.1));
    *counts = Counts {
        layer_draws,
        main_draws,
        main_triangles,
        shadow_draws,
        shadow_triangles,
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        camera::CameraPlugin,
        gizmos::GizmoAsset,
        light::{LightPlugin, cluster::GlobalClusterSettings},
        mesh::MeshPlugin,
    };

    /// The engine's own transform, culling and cascade systems without a renderer.
    fn headless(config: Config) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            MeshPlugin,
            CameraPlugin,
            LightPlugin,
            ForestPlugin,
        ));
        app.init_asset::<Image>().init_asset::<GizmoAsset>();
        app.insert_resource(GlobalClusterSettings {
            supports_storage_buffers: false,
            clustered_decals_are_usable: false,
            gpu_clustering: None,
            max_uniform_buffer_clusterable_objects: 204,
            view_cluster_bindings_max_indices: 16384,
        });
        app.add_systems(
            Startup,
            move |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>| {
                commands.spawn((Camera3d::default(), lens(16.0 / 9.0), Eye));
                commands.spawn(sun(config.shadow));
                let forest = Forest::generate(config.seed);
                spawn(&mut commands, &mut meshes, forest, &config, |_, _| {});
            },
        );
        app.update();
        app
    }

    fn counts_at(app: &mut App, second: f32) -> Counts {
        app.world_mut().resource_mut::<PathClock>().0 = second;
        // The light's view of the scene follows the camera one frame later.
        app.update();
        app.update();
        *app.world().resource::<Counts>()
    }

    /// The load the brief asks for: 360 to 440 draw calls and 540 to 660 thousand triangles, along the whole benchmark
    /// stretch. Post-processing and interface add about ten draws, which the counting run in the browser measures.
    #[test]
    fn the_load_stays_representative_along_the_benchmark() {
        let mut app = headless(Config::default());
        let stretch: Vec<Counts> = (0..=40).map(|step| counts_at(&mut app, step as f32 * 0.5)).collect();
        for (step, counts) in stretch.iter().enumerate() {
            println!(
                "{:4.1} s: {} draws, {} triangles, {counts:?}",
                step as f32 * 0.5,
                counts.draws(),
                counts.triangles()
            );
        }
        for counts in stretch {
            assert!((360..=430).contains(&counts.draws()), "{counts:?}");
            assert!((540_000..=660_000).contains(&counts.triangles()), "{counts:?}");
            assert!(counts.shadow_draws > 0);
            assert!(counts.layer_draws.iter().all(|&draws| draws > 20), "{counts:?}");
        }
    }

    #[test]
    fn without_shadow_nothing_is_drawn_twice() {
        let mut app = headless(Config {
            shadow: false,
            ..default()
        });
        let counts = counts_at(&mut app, 5.0);
        assert_eq!((counts.shadow_draws, counts.shadow_triangles), (0, 0));
        assert!(counts.main_draws > 200);
    }

    #[test]
    fn a_share_of_the_meshes_costs_that_share_of_the_draws() {
        let [all, half, none] = [1.0, 0.5, 0.0].map(|share| {
            let mut app = headless(Config { share, ..default() });
            counts_at(&mut app, 5.0)
        });
        let ratio = |part: u32, whole: u32| part as f32 / whole as f32;
        assert!(
            (0.4..0.6).contains(&ratio(half.draws(), all.draws())),
            "{half:?} of {all:?}"
        );
        assert!(
            (0.4..0.6).contains(&ratio(half.triangles(), all.triangles())),
            "{half:?} of {all:?}"
        );
        assert_eq!(none.draws(), 0);
    }
}
