//! The ancient seeds: kernels that float and shine, and a beam of light that shows them from afar. The same light stands at the foot of
//! the great Ceiba when all seeds have been found, and a lower one in green at every altar. Zeno's little lamps hang on the ladders.
//!
//! Whatever is alike shares its meshes and materials, so all of it costs few draw calls. Only a seed on a platform has a light and a pool of its
//! own: they also reach down to the ground, where somebody at the foot of the tree sees them.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use ts_contracts::{AppState, Game, Loading, MainCamera, Realm, Rungs, ShowSet, Vine, Vines};
use ts_core::SEEDS;

use crate::Course;
use crate::tale::TALE;

/// Metres above the ground at which a seed floats.
pub const HEIGHT: f32 = 1.25;
/// Metres of the beam.
const BEAM: f32 = 26.0;
/// How far away the camera can be and still sees the light of an altar, in metres. The mist hides the forest there. The light would shine
/// through it, and that of a dozen altars costs draw calls for nothing. The last metres before that make it narrower and narrower.
const SEEN: f32 = 120.0;
const LAST: f32 = 30.0;
/// Metres from the rope of a ladder to the lamp beside it, and from there down to the middle of its light.
const ARM: f32 = 0.30;
const BELOW: f32 = 0.17;

/// The name under which this part reports to [`Loading`], and the frames in which it shows itself behind the loading screen.
const PART: &str = "story";
const SHOWN: u32 = 8;

#[derive(Resource)]
struct Looks {
    kernel: (Handle<Mesh>, Handle<StandardMaterial>),
    light: (Handle<Mesh>, Handle<StandardMaterial>),
    /// What the light leaves on the ground
    pool: Handle<Mesh>,
    /// The same light in the colour of the altars
    altar: Handle<StandardMaterial>,
    /// A lamp and its flame, in the material of the kernels, and the glow around it, in that of their light
    lamp: [Handle<Mesh>; 3],
}

/// The seed with this number, waiting at its place.
#[derive(Component)]
pub struct Waiting(u8);

/// Turns around itself.
#[derive(Component)]
struct Kernel;

/// Turns towards the camera.
#[derive(Component)]
struct Light {
    /// How wide it is for somebody who is far away
    wide: f32,
    /// How many metres away nobody sees it any more
    seen: f32,
}

/// The light at an altar.
#[derive(Component)]
struct Altar;

/// The light at the foot of the great Ceiba.
#[derive(Component)]
struct Heart;

/// One of Zeno's lamps.
#[derive(Component)]
pub struct Lamp;

/// Its light, which flickers.
#[derive(Component)]
pub struct Flame;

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
                (vanish, move_lights, light_lamps)
                    .chain()
                    .run_if(in_state(AppState::InGame)),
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
        let [kernel_mesh, light_mesh, pool] = [kernel_mesh(), light_mesh(None), pool_mesh(None)]
            .map(|mesh| world.resource_mut::<Assets<Mesh>>().add(mesh));
        let lamp = [lamp_mesh(), flame_mesh(), halo_mesh()].map(|mesh| world.resource_mut::<Assets<Mesh>>().add(mesh));
        let [kernel, light, altar] =
            [kernel, gold, altar].map(|material| world.resource_mut::<Assets<StandardMaterial>>().add(material));
        Self {
            kernel: (kernel_mesh, kernel),
            light: (light_mesh, light),
            pool,
            altar,
            lamp,
        }
    }
}

/// What lies below a seed on a platform, seen from the seed.
#[derive(Clone, Copy)]
struct Below<'a> {
    /// The platform goes around a tree. This is the middle of both.
    middle: Vec3,
    radius: f32,
    /// The height of the ground of the forest there
    ground: &'a dyn Fn(Vec3) -> f32,
}

/// A seed with its light, standing on this place.
fn seed(looks: &Looks, meshes: &mut Assets<Mesh>, place: Vec3, below: Option<Below>) -> impl Bundle {
    let kernel = Transform::from_translation(Vec3::Y * HEIGHT);
    // Not two more parts, but other ones: they cost as many draw calls as those of every seed.
    let [upright, flat] = if below.is_some() {
        [light_mesh(below), pool_mesh(below)].map(|mesh| meshes.add(mesh))
    } else {
        [looks.light.0.clone(), looks.pool.clone()]
    };
    (
        Transform::from_translation(place),
        Visibility::default(),
        children![
            (
                Kernel,
                kernel,
                Mesh3d(looks.kernel.0.clone()),
                MeshMaterial3d(looks.kernel.1.clone()),
                // It is a light itself. A shadow would also need a program of its own, made in the middle of the game.
                bevy::light::NotShadowCaster,
            ),
            (
                Light {
                    wide: 1.0,
                    seen: f32::INFINITY,
                },
                glow(&upright, &looks.light.1, Vec3::ONE),
            ),
            glow(&flat, &looks.light.1, Vec3::ONE),
        ],
    )
}

fn light(looks: &Looks, material: &Handle<StandardMaterial>, scale: Vec3, seen: f32) -> impl Bundle {
    (Light { wide: scale.x, seen }, glow(&looks.light.0, material, scale))
}

fn pool(looks: &Looks, material: &Handle<StandardMaterial>, scale: Vec3) -> impl Bundle {
    glow(&looks.pool, material, scale)
}

fn glow(mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, scale: Vec3) -> impl Bundle + use<> {
    (
        Transform::from_scale(scale),
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        bevy::light::NotShadowCaster,
        bevy::light::NotShadowReceiver,
    )
}

/// Shows one seed behind the loading screen, so that the game does not stop when the hero sees the first one.
fn rehearse(
    mut commands: Commands,
    looks: Res<Looks>,
    mut meshes: ResMut<Assets<Mesh>>,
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
        let seed = seed(&looks, &mut meshes, place, None);
        commands.spawn((Specimen, seed, DespawnOnExit(AppState::Loading)));
    }
    if *frames == SHOWN {
        loading.report(PART, 1.0);
    }
}

/// A seed at every place where the hero has not found it yet.
fn scatter(
    mut commands: Commands,
    looks: Res<Looks>,
    mut meshes: ResMut<Assets<Mesh>>,
    realm: Option<Res<Realm>>,
    vines: Option<Res<Vines>>,
    game: Option<Res<Game>>,
) {
    let (Some(realm), Some(game)) = (realm, game) else {
        return;
    };
    for (index, place) in (0..SEEDS).zip(realm.places.seeds) {
        if !game.0.has_seed(index) {
            let ground = |side: Vec3| realm.solids.ground(place.x + side.x, place.z + side.z) - place.y;
            let below = realm.solids.floors().iter().find_map(|floor| {
                let middle = floor.center - place;
                (middle.xz().length() < floor.radius && middle.y.abs() < 1.0).then_some(Below {
                    middle,
                    radius: floor.radius,
                    ground: &ground,
                })
            });
            let seed = seed(&looks, &mut meshes, place, below);
            commands.spawn((Waiting(index), seed, DespawnOnExit(AppState::InGame)));
        }
    }
    commands.spawn((
        Heart,
        Transform::from_translation(realm.places.heart),
        Visibility::Hidden,
        DespawnOnExit(AppState::InGame),
        children![
            light(&looks, &looks.light.1, Vec3::splat(1.6), f32::INFINITY),
            pool(&looks, &looks.light.1, Vec3::new(1.6, 1.0, 1.6)),
        ],
    ));
    if let Some(vines) = vines {
        hang_lamps(&mut commands, &looks, &vines);
    }
    // A low light that is seen from the next clearing.
    for altar in &realm.places.altars {
        commands.spawn((
            Altar,
            Transform::from_translation(*altar),
            Visibility::default(),
            DespawnOnExit(AppState::InGame),
            children![
                light(&looks, &looks.altar, Vec3::new(2.4, 0.42, 2.4), SEEN),
                pool(&looks, &looks.altar, Vec3::new(2.4, 0.42, 2.4)),
            ],
        ));
    }
}

/// Where the lamp of a ladder is fixed: at the end of a rung over the heads of those who stand before it.
fn hook(ladder: &Vine, rungs: &Rungs) -> Vec3 {
    let rung = ((ladder.length - TALE.village.lamps.high) / rungs.step)
        .floor()
        .max(1.0);
    ladder.anchor + rungs.aside * rungs.half - Vec3::Y * (rung * rungs.step)
}

/// Nobody sees the lamps before Zeno has lit them.
fn hang_lamps(commands: &mut Commands, looks: &Looks, vines: &Vines) {
    let ladders = vines.0.iter().filter(|vine| vine.is_ladder);
    for (ladder, rungs) in ladders.filter_map(|ladder| Some((ladder, ladder.rungs?))) {
        let turn = Quat::from_rotation_y(f32::atan2(-rungs.aside.z, rungs.aside.x));
        let part = |mesh: &Handle<Mesh>| {
            let material = MeshMaterial3d(looks.kernel.1.clone());
            (Mesh3d(mesh.clone()), material, bevy::light::NotShadowCaster)
        };
        commands.spawn((
            Lamp,
            Transform {
                translation: hook(ladder, &rungs),
                rotation: turn,
                scale: Vec3::splat(TALE.village.lamps.size),
            },
            Visibility::Hidden,
            DespawnOnExit(AppState::InGame),
            part(&looks.lamp[0]),
            children![(
                Flame,
                Transform::from_xyz(ARM, -BELOW, 0.0),
                part(&looks.lamp[1]),
                children![glow(&looks.lamp[2], &looks.light.1, Vec3::ONE)],
            )],
        ));
    }
}

/// Those that are far away would cost draw calls for a light that nobody sees.
fn light_lamps(
    time: Res<Time>,
    game: Option<Res<Game>>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    mut lamps: Query<(&mut Visibility, &Transform), (With<Lamp>, Without<Flame>)>,
    mut flames: Query<(&mut Transform, &InheritedVisibility, &ChildOf), With<Flame>>,
) {
    let (Some(game), Some(camera)) = (game, cameras.iter().next()) else {
        return;
    };
    let tuning = &TALE.village.lamps;
    let is_lit = ts_quests::is_settled(&game.0, &tuning.after);
    for (mut lamp, place) in &mut lamps {
        let is_near = camera.translation().distance_squared(place.translation) < tuning.seen * tuning.seen;
        lamp.set_if_neq(if is_lit && is_near {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (mut flame, is_seen, lamp) in &mut flames {
        if is_seen.get()
            && let Ok((_, lamp)) = lamps.get(lamp.parent())
        {
            let place = lamp.translation;
            flame.scale = Vec3::splat(flicker(time.elapsed_secs() + 0.7 * place.x + 1.3 * place.z));
            // The glow around it is flat.
            let way = camera.translation() - place;
            flame.rotation = lamp.rotation.inverse() * Quat::from_rotation_y(f32::atan2(way.x, way.z));
        }
    }
}

/// How large the light of a lamp is. It trembles, and now and then it nearly goes out.
fn flicker(seconds: f32) -> f32 {
    let trembles = 0.93 + 0.07 * (seconds * 9.0).sin() * (seconds * 5.3).sin();
    let is_faint = (seconds * 0.9).sin() > 0.985 && (seconds * 14.0).sin() > 0.0;
    if is_faint { 0.45 * trembles } else { trembles }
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
    game: Option<Res<Game>>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    mut kernels: Query<&mut Transform, (With<Kernel>, Without<Light>, Without<Heart>)>,
    mut lights: Query<(&Light, &mut Transform, &GlobalTransform), Without<Heart>>,
    mut altars: Query<(&mut Visibility, &GlobalTransform), With<Altar>>,
    mut hearts: Query<&mut Transform, With<Heart>>,
) {
    let seconds = time.elapsed_secs();
    for (index, mut kernel) in kernels.iter_mut().enumerate() {
        let beat = seconds * 1.7 + index as f32;
        kernel.translation.y = HEIGHT + 0.10 * beat.sin();
        kernel.rotation = Quat::from_rotation_y(seconds * 1.1) * Quat::from_rotation_z(0.22);
    }
    if let Some(camera) = cameras.iter().next() {
        for (Light { wide, seen }, mut light, place) in &mut lights {
            let way = camera.translation() - place.translation();
            light.rotation = Quat::from_rotation_y(f32::atan2(way.x, way.z));
            light.scale.x = wide * width(way.with_y(0.0).length(), *seen);
        }
        for (mut altar, place) in &mut altars {
            let far = (camera.translation() - place.translation()).with_y(0.0).length();
            altar.set_if_neq(if far < SEEN {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
    let scale = match (course.ending, game) {
        (Some(seconds), _) => awakened(seconds),
        // It stays as wide as it has become.
        (None, Some(game)) if game.0.is_won => awakened(TALE.ending.seconds),
        _ => Vec3::ONE,
    };
    for mut heart in &mut hearts {
        if heart.scale != scale {
            heart.scale = scale;
        }
    }
}

/// The share of its width that a light shows from so many metres away, if it is `seen` from so far. Whoever stands in front of an altar wants
/// to see the forest and his hero, not a curtain of light.
fn width(far: f32, seen: f32) -> f32 {
    let share = ((far - 2.0) / 10.0).clamp(0.0, 1.0);
    // Right beside it, it would still be a flat curtain at the edge of the picture.
    let near = (0.25 + 0.75 * share * share * (3.0 - 2.0 * share)) * (far / 1.5).clamp(0.05, 1.0);
    near * ((seen - far) / LAST).clamp(0.0, 1.0)
}

/// How large the light at the great Ceiba is so many seconds after the seeds have been planted. It gets wider and never higher: its glow has
/// to stay on the ground.
fn awakened(seconds: f32) -> Vec3 {
    let share = (seconds / TALE.ending.seconds).clamp(0.0, 1.0);
    let wide = 1.0 + 0.6 * share * share * (3.0 - 2.0 * share);
    Vec3::new(wide, 1.0, wide)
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

/// Rings around the vertical axis, from above, each with its height, its radius and its colour. Eight corners are enough for something so small.
fn turned(
    center: Vec3,
    rings: &[(f32, f32, [f32; 4])],
    positions: &mut Vec<Vec3>,
    colors: &mut Vec<[f32; 4]>,
    indices: &mut Vec<u32>,
) {
    const AROUND: u32 = 8;
    let first = positions.len() as u32;
    for (height, radius, color) in rings {
        for step in 0..AROUND {
            let angle = TAU * step as f32 / AROUND as f32;
            positions.push(center + Vec3::new(radius * angle.cos(), *height, radius * angle.sin()));
            colors.push(*color);
        }
    }
    for ring in 0..rings.len() as u32 - 1 {
        for step in 0..AROUND {
            let next = (step + 1) % AROUND;
            let [a, b, c, d] = [(ring, step), (ring, next), (ring + 1, step), (ring + 1, next)]
                .map(|(ring, step)| first + ring * AROUND + step);
            indices.extend([a, b, c, b, d, c]);
        }
    }
}

/// A cap of copper on a thin arm. The arm begins at the origin and goes along +X.
fn lamp_mesh() -> Mesh {
    const COPPER: [f32; 4] = [0.075, 0.055, 0.075, 1.0];
    const EDGE: [f32; 4] = [0.16, 0.12, 0.14, 1.0];
    const THIN: f32 = 0.013;
    let (mut positions, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    let ends = [Vec3::ZERO, Vec3::new(ARM + THIN, 0.0, 0.0)];
    let corners = [
        Vec2::new(-1.0, -1.0),
        Vec2::new(1.0, -1.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(-1.0, 1.0),
    ];
    for end in ends {
        for corner in corners {
            positions.push(end + Vec3::new(0.0, corner.y, corner.x) * THIN);
            colors.push(if corner.y > 0.0 { EDGE } else { COPPER });
        }
    }
    for side in 0..4 {
        let next = (side + 1) % 4;
        indices.extend([side, side + 4, next, next, side + 4, next + 4]);
    }
    indices.extend([4, 7, 6, 4, 6, 5]);
    let cap = [
        (0.0, 0.006, COPPER),
        (-0.055, 0.008, COPPER),
        (-0.065, 0.040, EDGE),
        (-0.105, 0.085, COPPER),
        (-0.112, 0.085, EDGE),
        (-0.100, 0.0, COPPER),
    ];
    turned(Vec3::X * ARM, &cap, &mut positions, &mut colors, &mut indices);
    mesh(positions, colors, indices).with_computed_smooth_normals()
}

/// A drop of light, brightest in its middle.
fn flame_mesh() -> Mesh {
    let (mut positions, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    let light = |share: f32| [0.9 * share, share, 1.5 * share, 1.0];
    let rings = [
        (0.080, 0.0, light(0.7)),
        (0.055, 0.036, light(0.8)),
        (0.010, 0.058, light(1.0)),
        (-0.035, 0.046, light(1.0)),
        (-0.070, 0.018, light(0.8)),
        (-0.080, 0.0, light(0.7)),
    ];
    turned(Vec3::ZERO, &rings, &mut positions, &mut colors, &mut indices);
    mesh(positions, colors, indices).with_computed_smooth_normals()
}

/// The glow around it, for somebody who looks along -Z. It is wide enough to be seen from the middle of the village.
fn halo_mesh() -> Mesh {
    let (mut positions, mut colors, mut indices) = default();
    let rings = [(0.0, 0.55), (0.07, 0.42), (0.16, 0.20), (0.30, 0.06), (0.50, 0.0)];
    disc(&mut positions, &mut colors, &mut indices, Vec3::ZERO, Vec3::Y, &rings);
    mesh(positions, colors, indices)
}

fn paint(strength: f32) -> [f32; 4] {
    [1.0, 1.0, 1.0, strength]
}

/// What stands upright: a beam, and a halo around the kernel. It looks along +Z. From a seed on a platform light also falls down to the ground.
fn light_mesh(below: Option<Below>) -> Mesh {
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();

    // The beam: bright in the middle, clear at both sides and at the top. It gets dark slowly at first and slowly at last, because the eye
    // sees an edge where a light suddenly begins to fall.
    const UP: [(f32, f32); 5] = [(0.0, 0.0), (0.05, 0.34), (0.25, 0.36), (0.6, 0.18), (1.0, 0.0)];
    beam(&mut positions, &mut colors, &mut indices, &UP, |share| {
        Vec2::new(0.24 + 0.84 * share, BEAM * share)
    });
    if let Some(below) = below {
        // Its upper end is hidden by the planks.
        const DOWN: [(f32, f32); 4] = [(0.0, 0.40), (0.5, 0.38), (0.88, 0.30), (1.0, 0.0)];
        beam(&mut positions, &mut colors, &mut indices, &DOWN, |share| {
            Vec2::new(0.24 + 0.56 * share, (below.ground)(Vec3::ZERO) * share)
        });
    }

    let halo = [(0.0, 0.75), (0.25, 0.34), (0.55, 0.10), (1.0, 0.0)];
    disc(
        &mut positions,
        &mut colors,
        &mut indices,
        Vec3::Y * HEIGHT,
        Vec3::Y,
        &halo,
    );
    mesh(positions, colors, indices)
}

/// Adds a flat beam. The rings give the share of the way along it and the strength there, `edge` how far it reaches to both sides and up.
fn beam(
    positions: &mut Vec<Vec3>,
    colors: &mut Vec<[f32; 4]>,
    indices: &mut Vec<u32>,
    rings: &[(f32, f32)],
    edge: impl Fn(f32) -> Vec2,
) {
    const COLUMNS: u32 = 8;
    let first = positions.len() as u32;
    for (share, strength) in rings {
        let edge = edge(*share);
        for column in 0..=COLUMNS {
            let side = 2.0 * column as f32 / COLUMNS as f32 - 1.0;
            let bright = (1.0 - side * side) * (1.0 - side * side);
            positions.push(Vec3::new(side * edge.x, edge.y, 0.0));
            colors.push(paint(strength * bright));
        }
    }
    for ring in 0..rings.len() as u32 - 1 {
        for column in 0..COLUMNS {
            let a = first + ring * (COLUMNS + 1) + column;
            let next = a + COLUMNS + 1;
            indices.extend([a, a + 1, next, next, a + 1, next + 1]);
        }
    }
}

/// The glow around the foot of the beam, and for a seed on a platform another one on the ground.
fn pool_mesh(below: Option<Below>) -> Mesh {
    /// Metres above the ground, so that no hummock covers it
    const RISES: f32 = 0.14;
    let (mut positions, mut colors, mut indices) = default();
    let near = [(0.0, 0.42), (0.3, 0.29), (0.6, 0.12), (0.85, 0.03), (1.1, 0.0)];
    let place = Vec3::Y * RISES;
    disc(&mut positions, &mut colors, &mut indices, place, Vec3::Z, &near);
    if let Some(below) = below {
        // All around the foot of the tree, or it would hide the light from one side. It lies on every hummock instead of being cut off by it.
        // It begins outside of the bark, or the trunk would end in a dark edge above it.
        let share = [
            (0.0, 0.0),
            (0.45, 0.04),
            (0.75, 0.28),
            (0.95, 0.14),
            (1.15, 0.04),
            (1.4, 0.0),
        ];
        let far = share.map(|(share, strength)| (share * below.radius, strength));
        let first = positions.len();
        let place = below.middle.with_y(RISES);
        disc(&mut positions, &mut colors, &mut indices, place, Vec3::Z, &far);
        for point in &mut positions[first..] {
            point.y += (below.ground)(*point);
        }
    }
    mesh(positions, colors, indices)
}

/// Adds a disc between +X and `up`. The rings give the radius and the strength from the middle to the rim.
fn disc(
    positions: &mut Vec<Vec3>,
    colors: &mut Vec<[f32; 4]>,
    indices: &mut Vec<u32>,
    center: Vec3,
    up: Vec3,
    rings: &[(f32, f32)],
) {
    const AROUND: u32 = 20;
    let first = positions.len() as u32;
    positions.push(center);
    colors.push(paint(rings[0].1));
    for (radius, strength) in &rings[1..] {
        for step in 0..AROUND {
            let angle = TAU * step as f32 / AROUND as f32;
            positions.push(center + (Vec3::X * angle.cos() + up * angle.sin()) * *radius);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The clock of the ending counts seconds. Taken for a share it made a sheet of light twenty metres wide that cut the hero at the knees.
    #[test]
    fn the_light_of_the_ending_stays_on_the_ground() {
        assert_eq!(awakened(0.0), Vec3::ONE, "it does not jump when the ending begins");
        for tenth in 0..200 {
            let scale = awakened(0.1 * tenth as f32);
            assert_eq!(scale.y, 1.0);
            assert!((1.0..=1.6).contains(&scale.x) && scale.x == scale.z, "{scale}");
        }
    }

    #[test]
    fn a_light_steps_back_when_the_camera_comes_close() {
        let widths: Vec<f32> = (0..30).map(|meters| width(meters as f32, SEEN)).collect();
        assert!(widths.is_sorted(), "{widths:?}");
        assert!(widths[3] < 0.4, "in front of an altar the hero is seen: {widths:?}");
        assert_eq!(widths[15], 1.0, "from afar it shows the way");
    }

    #[test]
    fn the_light_of_an_altar_fades_away_and_that_of_a_seed_does_not() {
        let widths: Vec<f32> = (90..=125).map(|meters| width(meters as f32, SEEN)).collect();
        assert!(widths[0] == 1.0 && widths.iter().rev().is_sorted(), "{widths:?}");
        assert!(widths[29] < 0.04, "it vanishes without a jump: {widths:?}");
        assert_eq!(widths[30], 0.0);
        assert_eq!(width(400.0, f32::INFINITY), 1.0);
    }

    #[test]
    fn a_lamp_trembles_and_never_goes_out() {
        let sizes: Vec<f32> = (0..60 * 60).map(|frame| flicker(frame as f32 / 60.0)).collect();
        assert!(sizes.iter().all(|size| (0.3..=1.0).contains(size)));
        let faint = sizes.iter().filter(|size| **size < 0.6).count() as f32 / sizes.len() as f32;
        assert!((0.005..0.08).contains(&faint), "{faint} of the time it is faint");
    }

    /// Everything is seen from outside: the material hides whatever turns its back.
    #[test]
    fn the_sides_of_a_lamp_look_outwards() {
        for (mesh, middle) in [
            (lamp_mesh(), Vec3::X * ARM),
            (flame_mesh(), Vec3::ZERO),
            (kernel_mesh(), Vec3::ZERO),
        ] {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("a lamp has corners");
            };
            let at = |index: usize| Vec3::from(positions[index]);
            let indices: Vec<usize> = mesh.indices().expect("it has sides").iter().collect();
            let sides = indices.chunks(3).map(|side| [at(side[0]), at(side[1]), at(side[2])]);
            let (mut out, mut all) = (0, 0);
            for [a, b, c] in sides {
                let (way, center) = ((b - a).cross(c - a), (a + b + c) / 3.0 - middle);
                if way.length() > 1e-8 && center.with_y(0.0).length() > 0.02 && (center.x.abs() < 0.12) {
                    all += 1;
                    out += usize::from(way.with_y(0.0).dot(center) > -1e-7 || way.y.abs() > way.with_y(0.0).length());
                }
            }
            assert!(all > 20 && out * 10 >= all * 9, "{out} of {all} sides look outwards");
        }
    }

    #[test]
    fn a_beam_has_no_visible_edge() {
        let mesh = light_mesh(None);
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else {
            panic!("a light has colours");
        };
        // The second ring of the beam, from one side to the middle: it begins from nothing, and no step is as large as an even fall would be.
        let ring: Vec<f32> = colors[9..=13].iter().map(|color| color[3]).collect();
        assert_eq!(ring[0], 0.0);
        assert!(ring.is_sorted(), "{ring:?}");
        assert!(ring[1] < 0.6 * ring[4] / 4.0 * 1.5, "{ring:?}");
    }
}
