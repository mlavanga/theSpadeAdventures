//! A plain stand-in for the forest in the same measures: gentle hills, trunks, platforms and vines. For examples and tests,
//! so that nobody has to wait for `ts_world`.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use ts_collision::{Capsule, Floor, Solids};
use ts_core::{Difficulty, HeroId, Progress, Rng};

use crate::{AppState, Game, Landmark, Places, Realm, Vine, Vines};

/// Side of the course in metres, with one height per metre.
const SIZE: f32 = 160.0;
/// Platforms along −Z. A vine hangs in the middle between two of them.
const PLATFORMS: usize = 5;
const APART: f32 = 18.0;
const LEVEL: f32 = 10.0;
const RADIUS: f32 = 3.2;
const TRUNK: f32 = 1.1;

/// Builds the course and starts a new game with a hero as soon as the app runs.
#[derive(Debug, Clone, Copy)]
pub struct Course(pub HeroId);

#[derive(Component)]
struct Rope(usize);

impl Plugin for Course {
    fn build(&self, app: &mut App) {
        let (realm, vines) = course();
        app.insert_resource(Game(Progress::new(self.0, Difficulty::Facile, 1)))
            .insert_resource(realm)
            .insert_resource(vines)
            .add_systems(
                Startup,
                (draw, |mut next: ResMut<NextState<AppState>>| next.set(AppState::InGame)),
            )
            .add_systems(Update, hang);
    }
}

fn height(x: f32, z: f32) -> f32 {
    0.8 * libm::sinf(0.11 * x) * libm::cosf(0.09 * z)
}

fn on_ground(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, height(x, z), z)
}

/// The rules of the course without anything to see. The hero can run to the end on the ground, or climb up beside the first
/// trunk and swing from platform to platform.
pub fn course() -> (Realm, Vines) {
    let trunk =
        |x: f32, z: f32, radius: f32| Capsule::new(on_ground(x, z) - Vec3::Y * 2.0, Vec3::new(x, 40.0, z), radius);
    let row: Vec<Vec3> = (0..PLATFORMS)
        .map(|i| Vec3::new([0.0, 3.0, -2.0][i % 3], LEVEL, -APART * i as f32))
        .collect();
    let mut capsules: Vec<Capsule> = row.iter().map(|place| trunk(place.x, place.z, TRUNK)).collect();
    // Scattered trunks to run around, away from the row.
    let mut rng = Rng::new(1, "course");
    while capsules.len() < 40 {
        let (x, z) = (rng.range(-60.0, 60.0), rng.range(-75.0, 40.0));
        if x.abs() > 9.0 {
            capsules.push(trunk(x, z, rng.range(0.3, 1.4)));
        }
    }
    let floors = row
        .iter()
        .map(|center| Floor {
            center: *center,
            radius: RADIUS,
        })
        .collect();
    let mut vines: Vec<Vine> = row
        .windows(2)
        .map(|pair| Vine::new(pair[0].midpoint(pair[1]) + Vec3::Y * 13.0, 12.0))
        .collect();
    let foot = on_ground(0.0, 1.7);
    vines.push(Vine::ladder(Vec3::new(0.0, LEVEL + 2.0, 1.7), LEVEL + 1.6 - foot.y));
    let places = Places {
        start: on_ground(0.0, 8.0),
        start_yaw: 0.0,
        seeds: [
            row[PLATFORMS - 1] + Vec3::Z * 2.2,
            on_ground(35.0, -35.0),
            on_ground(-35.0, -35.0),
        ],
        heart: on_ground(5.0, -90.0 + APART),
        altars: vec![on_ground(4.0, 8.0)],
        landmarks: vec![Landmark {
            name: "luogo-villaggio",
            center: on_ground(0.0, 8.0),
            radius: 15.0,
        }],
    };
    let solids = Solids::new(SIZE, SIZE as usize + 1, height, capsules, floors);
    (Realm { solids, places }, Vines(vines))
}

fn draw(
    mut commands: Commands,
    realm: Res<Realm>,
    vines: Res<Vines>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paint = |color: Color| {
        materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 0.95,
            ..default()
        })
    };
    let [grass, bark, planks, rope] = [
        Color::srgb(0.22, 0.32, 0.12),
        Color::srgb(0.30, 0.21, 0.14),
        Color::srgb(0.52, 0.38, 0.22),
        Color::srgb(0.35, 0.50, 0.18),
    ]
    .map(&mut paint);
    commands.spawn((Mesh3d(meshes.add(terrain())), MeshMaterial3d(grass)));
    for capsule in realm.solids.capsules() {
        let (a, b) = (capsule.segment.a, capsule.segment.b);
        let turn = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize());
        let mesh = meshes.add(Capsule3d::new(capsule.radius, a.distance(b)));
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(bark.clone()),
            Transform::from_translation(a.midpoint(b)).with_rotation(turn),
        ));
    }
    for floor in realm.solids.floors() {
        let mesh = meshes.add(Cylinder::new(floor.radius, 0.2));
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(planks.clone()),
            Transform::from_translation(floor.center - Vec3::Y * 0.1),
        ));
    }
    for (index, vine) in vines.0.iter().enumerate() {
        let mesh = meshes.add(Cylinder::new(0.05, vine.length));
        commands.spawn((
            Rope(index),
            Mesh3d(mesh),
            MeshMaterial3d(rope.clone()),
            Transform::default(),
        ));
    }
    let sun = DirectionalLight {
        illuminance: 9_000.0,
        shadow_maps_enabled: true,
        ..default()
    };
    commands.spawn((sun, Transform::from_xyz(-4.0, 8.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y)));
    commands.insert_resource(GlobalAmbientLight {
        brightness: 500.0,
        ..default()
    });
    commands.insert_resource(ClearColor(Color::srgb(0.55, 0.68, 0.72)));
}

/// Hangs every rope from its anchor to its tip.
fn hang(vines: Res<Vines>, mut ropes: Query<(&Rope, &mut Transform)>) {
    for (rope, mut transform) in &mut ropes {
        let (anchor, tip) = (vines.0[rope.0].anchor, vines.0[rope.0].shown());
        let down = (tip - anchor).normalize_or(Vec3::NEG_Y);
        *transform =
            Transform::from_translation(anchor.midpoint(tip)).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, down));
    }
}

fn terrain() -> Mesh {
    let side = SIZE as u32 + 1;
    let place = |i: u32| i as f32 - 0.5 * SIZE;
    let positions: Vec<Vec3> = (0..side * side)
        .map(|i| on_ground(place(i % side), place(i / side)))
        .collect();
    let cells = (0..side * side).filter(|i| i % side < side - 1 && i / side < side - 1);
    let indices: Vec<u32> = cells
        .flat_map(|i| [i, i + side, i + 1, i + 1, i + side, i + side + 1])
        .collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_indices(Indices::U32(indices))
        .with_computed_smooth_normals()
}

#[cfg(test)]
mod tests {
    use ts_collision::{Mover, Nearby, Shape};

    use super::*;

    #[test]
    fn the_start_is_free_and_a_runner_reaches_the_seeds_on_the_ground() {
        let (Realm { solids, places }, _) = course();
        let mut nearby = Nearby::default();
        for seed in &places.seeds[1..] {
            let mut mover = Mover::at(Shape::HERO, places.start + Vec3::Y * 0.1);
            let mut steps = 0;
            while (mover.feet - seed).with_y(0.0).length() > 2.0 {
                mover.walk(&solids, &mut nearby, (seed - mover.feet).with_y(0.0).normalize() * 6.0);
                steps += 1;
                assert!(steps < 3000, "stuck at {} on the way to {seed}", mover.feet);
            }
        }
    }

    #[test]
    fn a_vine_hangs_where_a_leap_from_a_platform_reaches_it() {
        let (Realm { solids, .. }, Vines(vines)) = course();
        for (pair, vine) in solids.floors().windows(2).zip(&vines) {
            for floor in pair {
                let gap = (vine.tip - floor.center).with_y(0.0).length() - floor.radius;
                assert!(
                    (5.0..7.0).contains(&gap) && (0.5..1.5).contains(&(vine.tip.y - floor.center.y)),
                    "{gap} m to {vine:?}"
                );
            }
        }
        assert!(vines.last().is_some_and(|vine| vine.is_ladder && vine.tip.y < 1.5));
    }
}
