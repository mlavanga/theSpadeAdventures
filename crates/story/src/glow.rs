//! The ancient seeds: kernels that float and shine, and a beam of light that shows them from afar. The same light stands at the foot of
//! the great Ceiba when all seeds have been found, and a lower one in green at every altar.
//!
//! All of them share two meshes and three materials, so they cost few draw calls.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use ts_contracts::{AppState, Game, Loading, MainCamera, Realm, ShowSet};
use ts_core::SEEDS;

use crate::Course;

/// Metres above the ground at which a seed floats.
pub const HEIGHT: f32 = 1.25;
/// Metres of the beam.
const BEAM: f32 = 26.0;

/// The name under which this part reports to [`Loading`], and the frames in which it shows itself behind the loading screen.
const PART: &str = "story";
const SHOWN: u32 = 8;

#[derive(Resource)]
struct Looks {
    kernel: (Handle<Mesh>, Handle<StandardMaterial>),
    light: (Handle<Mesh>, Handle<StandardMaterial>),
    /// The same light in the colour of the altars
    altar: Handle<StandardMaterial>,
}

/// The seed with this number, waiting at its place.
#[derive(Component)]
pub struct Waiting(u8);

/// Turns around itself.
#[derive(Component)]
struct Kernel;

/// Turns towards the camera.
#[derive(Component)]
struct Light;

/// The light at the foot of the great Ceiba.
#[derive(Component)]
struct Heart;

/// Only shown while loading.
#[derive(Component)]
struct Specimen;

pub fn build(app: &mut App) {
    app.world_mut().resource_mut::<Loading>().report(PART, 0.0);
    app.init_resource::<Looks>()
        .add_systems(OnEnter(AppState::InGame), scatter)
        .add_systems(
            Update,
            (
                rehearse.run_if(in_state(AppState::Loading)),
                (vanish, move_lights).chain().run_if(in_state(AppState::InGame)),
            )
                .in_set(ShowSet::Effects),
        );
}

impl FromWorld for Looks {
    fn from_world(world: &mut World) -> Self {
        // It shines by itself, also in the shade. The mesh brings the light and dark of its ribs.
        let kernel = StandardMaterial {
            base_color: Color::linear_rgb(3.0, 1.55, 0.38),
            unlit: true,
            ..default()
        };
        let light = |color: Color| StandardMaterial {
            base_color: color,
            unlit: true,
            alpha_mode: AlphaMode::Add,
            cull_mode: None,
            // It shines through the mist.
            fog_enabled: false,
            ..default()
        };
        let gold = light(Color::linear_rgb(1.5, 0.90, 0.24));
        let altar = light(Color::linear_rgb(0.10, 0.62, 0.42));
        let [kernel_mesh, light_mesh] =
            [kernel_mesh(), light_mesh()].map(|mesh| world.resource_mut::<Assets<Mesh>>().add(mesh));
        let [kernel, light, altar] =
            [kernel, gold, altar].map(|material| world.resource_mut::<Assets<StandardMaterial>>().add(material));
        Self {
            kernel: (kernel_mesh, kernel),
            light: (light_mesh, light),
            altar,
        }
    }
}

/// A seed with its light, standing on this place.
fn seed(looks: &Looks, place: Vec3) -> impl Bundle {
    let kernel = Transform::from_translation(Vec3::Y * HEIGHT);
    (
        Transform::from_translation(place),
        Visibility::default(),
        children![
            (
                Kernel,
                kernel,
                Mesh3d(looks.kernel.0.clone()),
                MeshMaterial3d(looks.kernel.1.clone())
            ),
            light(looks, &looks.light.1, Vec3::ONE),
        ],
    )
}

fn light(looks: &Looks, material: &Handle<StandardMaterial>, scale: Vec3) -> impl Bundle {
    (
        Light,
        Transform::from_scale(scale),
        Mesh3d(looks.light.0.clone()),
        MeshMaterial3d(material.clone()),
        bevy::light::NotShadowCaster,
        bevy::light::NotShadowReceiver,
    )
}

/// Shows one seed behind the loading screen, so that the game does not stop when the hero sees the first one.
fn rehearse(
    mut commands: Commands,
    looks: Res<Looks>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    specimens: Query<Entity, With<Specimen>>,
    mut loading: ResMut<Loading>,
    mut frames: Local<u32>,
) {
    *frames += 1;
    let camera = cameras.iter().next();
    if specimens.is_empty()
        && *frames <= SHOWN
        && let Some(camera) = camera
    {
        let place = camera.translation() + camera.forward() * 5.0 - Vec3::Y * HEIGHT;
        commands.spawn((Specimen, seed(&looks, place), DespawnOnExit(AppState::Loading)));
    }
    if *frames == SHOWN {
        loading.report(PART, 1.0);
    }
}

/// A seed at every place where the hero has not found it yet.
fn scatter(mut commands: Commands, looks: Res<Looks>, realm: Option<Res<Realm>>, game: Option<Res<Game>>) {
    let (Some(realm), Some(game)) = (realm, game) else {
        return;
    };
    for (index, place) in (0..SEEDS).zip(realm.places.seeds) {
        if !game.0.has_seed(index) {
            commands.spawn((Waiting(index), seed(&looks, place), DespawnOnExit(AppState::InGame)));
        }
    }
    commands.spawn((
        Heart,
        Transform::from_translation(realm.places.heart),
        Visibility::Hidden,
        DespawnOnExit(AppState::InGame),
        children![light(&looks, &looks.light.1, Vec3::splat(1.6))],
    ));
    // A low light that is seen from the next clearing.
    for altar in &realm.places.altars {
        commands.spawn((
            Transform::from_translation(*altar),
            Visibility::default(),
            DespawnOnExit(AppState::InGame),
            children![light(&looks, &looks.altar, Vec3::new(2.4, 0.42, 2.4))],
        ));
    }
}

fn vanish(
    mut commands: Commands,
    game: Res<Game>,
    seeds: Query<(Entity, &Waiting)>,
    mut hearts: Query<&mut Visibility, With<Heart>>,
) {
    if !game.is_changed() {
        return;
    }
    for (entity, seed) in &seeds {
        if game.0.has_seed(seed.0) {
            commands.entity(entity).despawn();
        }
    }
    let is_ready = game.0.seed_count() == SEEDS;
    for mut heart in &mut hearts {
        heart.set_if_neq(if is_ready {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn move_lights(
    time: Res<Time>,
    course: Res<Course>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    mut kernels: Query<&mut Transform, (With<Kernel>, Without<Light>, Without<Heart>)>,
    mut lights: Query<(&mut Transform, &GlobalTransform), (With<Light>, Without<Heart>)>,
    mut hearts: Query<&mut Transform, With<Heart>>,
) {
    let seconds = time.elapsed_secs();
    for (index, mut kernel) in kernels.iter_mut().enumerate() {
        let beat = seconds * 1.7 + index as f32;
        kernel.translation.y = HEIGHT + 0.10 * beat.sin();
        kernel.rotation = Quat::from_rotation_y(seconds * 1.1) * Quat::from_rotation_z(0.22);
    }
    if let Some(camera) = cameras.iter().next() {
        for (mut light, place) in &mut lights {
            let way = camera.translation() - place.translation();
            light.rotation = Quat::from_rotation_y(f32::atan2(way.x, way.z));
        }
    }
    // In the end the light swallows the foot of the great Ceiba.
    let growth = course.ending.unwrap_or(0.0);
    let scale = Vec3::ONE + Vec3::new(1.2, 0.35, 1.2) * growth;
    for mut heart in &mut hearts {
        if heart.scale != scale {
            heart.scale = scale;
        }
    }
}

fn mesh(positions: Vec<Vec3>, colors: Vec<[f32; 4]>, indices: Vec<u32>) -> Mesh {
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    let uvs = vec![[0.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// An almond with six ribs, half a metre high, around the origin, and splinters of light that circle around it.
fn kernel_mesh() -> Mesh {
    const AROUND: u32 = 36;
    const ALONG: u32 = 12;
    const RIBS: f32 = 6.0;
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    for ring in 0..=ALONG {
        let share = ring as f32 / ALONG as f32;
        // Round below, pointed above.
        let radius = 0.17 * (PI * share.powf(0.8)).sin().max(0.0).powf(0.8);
        for step in 0..AROUND {
            // The ribs wind around it a little.
            let angle = TAU * step as f32 / AROUND as f32;
            let rib = 0.5 + 0.5 * (RIBS * (angle - 0.7 * share)).cos();
            let ribbed = radius * (0.90 + 0.18 * rib);
            positions.push(Vec3::new(
                ribbed * angle.cos(),
                (share - 0.5) * 0.52,
                ribbed * angle.sin(),
            ));
            let light = (0.42 + 0.58 * rib * rib) * (0.65 + 0.35 * share);
            colors.push([light, light * (0.72 + 0.28 * rib), light * (0.35 + 0.65 * rib), 1.0]);
        }
    }
    let mut indices = Vec::new();
    for ring in 0..ALONG {
        for step in 0..AROUND {
            let next = (step + 1) % AROUND;
            let [a, b, c, d] = [(ring, step), (ring, next), (ring + 1, step), (ring + 1, next)]
                .map(|(ring, step)| ring * AROUND + step);
            indices.extend([a, c, b, b, c, d]);
        }
    }
    const SPLINTERS: u32 = 9;
    for splinter in 0..SPLINTERS {
        let share = splinter as f32 / SPLINTERS as f32;
        let angle = TAU * 5.0 * share;
        let radius = 0.36 + 0.14 * (TAU * 2.0 * share).sin();
        let center = Vec3::new(radius * angle.cos(), 0.75 * (share - 0.5), radius * angle.sin());
        let size = 0.018 + 0.012 * (TAU * 3.0 * share).cos();
        let first = positions.len() as u32;
        let corners = [
            Vec3::X,
            Vec3::Z,
            Vec3::NEG_X,
            Vec3::NEG_Z,
            Vec3::Y * 1.9,
            Vec3::NEG_Y * 1.9,
        ];
        positions.extend(corners.map(|corner| center + corner * size));
        colors.extend([[1.0, 1.0, 0.9, 1.0]; 6]);
        for side in 0..4 {
            let next = (side + 1) % 4;
            indices.extend([side, 4, next, next, 5, side].map(|corner| first + corner));
        }
    }
    mesh(positions, colors, indices).with_computed_smooth_normals()
}

/// Everything about a seed that only shines: a beam, a halo around the kernel and a glow on the ground. It looks along +Z.
fn light_mesh() -> Mesh {
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    let paint = |strength: f32| [1.0, 1.0, 1.0, strength];

    // The beam: bright in the middle, clear at both sides and at the top.
    const RINGS: [(f32, f32); 5] = [(0.0, 0.0), (0.05, 0.34), (0.25, 0.36), (0.6, 0.18), (1.0, 0.0)];
    for (share, strength) in RINGS {
        for (side, bright) in [(-1.0, 0.0), (0.0, 1.0), (1.0, 0.0)] {
            positions.push(Vec3::new(side * (0.20 + 0.70 * share), BEAM * share, 0.0));
            colors.push(paint(strength * bright));
        }
    }
    for ring in 0..RINGS.len() as u32 - 1 {
        for side in 0..2 {
            let a = ring * 3 + side;
            indices.extend([a, a + 1, a + 3, a + 3, a + 1, a + 4]);
        }
    }

    // Discs with a bright middle.
    let mut disc = |center: Vec3, right: Vec3, up: Vec3, rings: &[(f32, f32)]| {
        const AROUND: u32 = 20;
        let first = positions.len() as u32;
        positions.push(center);
        colors.push(paint(rings[0].1));
        for (radius, strength) in &rings[1..] {
            for step in 0..AROUND {
                let angle = TAU * step as f32 / AROUND as f32;
                positions.push(center + (right * angle.cos() + up * angle.sin()) * *radius);
                colors.push(paint(*strength));
            }
        }
        for step in 0..AROUND {
            let next = (step + 1) % AROUND;
            indices.extend([first, first + 1 + step, first + 1 + next]);
            for ring in 0..rings.len() as u32 - 2 {
                let base = first + 1 + ring * AROUND;
                let (a, b) = (base + step, base + next);
                indices.extend([a, a + AROUND, b, b, a + AROUND, b + AROUND]);
            }
        }
    };
    let halo = [(0.0, 0.75), (0.25, 0.34), (0.55, 0.10), (1.0, 0.0)];
    disc(Vec3::new(0.0, HEIGHT, 0.0), Vec3::X, Vec3::Y, &halo);
    let ground = [(0.0, 0.42), (0.45, 0.22), (1.1, 0.0)];
    disc(Vec3::new(0.0, 0.14, 0.0), Vec3::X, Vec3::Z, &ground);
    mesh(positions, colors, indices)
}
