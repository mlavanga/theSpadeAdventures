//! Two rings that answer the player at once: one on the ground where a click leads, one at the vine that Enter would catch.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use ts_contracts::{AppState, Loading, MainAction, MainCamera, Realm, ShowSet, Vines};

use crate::motion::Motion;

pub struct MarksPlugin;

impl Plugin for MarksPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, create).add_systems(
            Update,
            (
                show_specimens.run_if(in_state(AppState::Loading)),
                show.run_if(not(in_state(AppState::Loading))),
            )
                .in_set(ShowSet::Effects),
        );
        app.world_mut().get_resource_or_init::<Loading>().report(PART, 0.0);
    }
}

/// Name in [`Loading`].
const PART: &str = "hero";
/// Frames in which the specimens are drawn.
const FRAMES: f32 = 8.0;
const GOLD: Color = Color::srgba(1.0, 0.86, 0.45, 0.85);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Goal,
    Grip,
}

fn create(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    // One mesh and one material for both. The ring lies in the plane of X and Y.
    let ring = meshes.add(Annulus::new(0.36, 0.45));
    let gold = materials.add(StandardMaterial {
        base_color: GOLD,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    for mark in [Mark::Goal, Mark::Grip] {
        commands.spawn((
            mark,
            Mesh3d(ring.clone()),
            MeshMaterial3d(gold.clone()),
            Visibility::Hidden,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

/// While the loading screen covers them, so that the first click does not make the browser stop.
fn show_specimens(
    cameras: Query<&Transform, (With<MainCamera>, Without<Mark>)>,
    mut marks: Query<(&Mark, &mut Transform, &mut Visibility)>,
    mut loading: ResMut<Loading>,
    mut frames: Local<f32>,
) {
    let eye = cameras.single().copied().unwrap_or_default();
    for (mark, mut place, mut visibility) in &mut marks {
        let aside = if *mark == Mark::Goal { -0.5 } else { 0.5 };
        *place = eye.with_translation(eye.translation + eye.forward() * 4.0 + eye.right() * aside);
        *visibility = Visibility::Visible;
    }
    *frames += 1.0;
    loading.report(PART, *frames / FRAMES);
}

fn show(
    time: Res<Time>,
    action: Res<MainAction>,
    vines: Res<Vines>,
    realm: Option<Res<Realm>>,
    heroes: Query<&Motion>,
    cameras: Query<&Transform, (With<MainCamera>, Without<Mark>)>,
    mut marks: Query<(&Mark, &mut Transform, &mut Visibility)>,
    // Where each mark is, and for how many seconds it has been there
    mut shown: Local<[(Vec3, f32); 2]>,
) {
    let hero = heroes.single().ok();
    let eye = cameras.single().copied().unwrap_or_default();
    for (mark, mut place, mut visibility) in &mut marks {
        let at = match (*mark, *action) {
            (Mark::Goal, _) => hero.and_then(Motion::destination),
            (Mark::Grip, MainAction::Grab(vine)) => vines.0.get(vine).filter(|vine| !vine.is_ladder).map(|v| v.shown()),
            (Mark::Grip, _) => None,
        };
        let Some(at) = at.filter(|_| hero.is_some()) else {
            visibility.set_if_neq(Visibility::Hidden);
            shown[*mark as usize].1 = 0.0;
            continue;
        };
        let (last, age) = &mut shown[*mark as usize];
        // A new goal, not a vine that swings
        if last.distance_squared(at) > 1.0 {
            *age = 0.0;
        }
        *last = at;
        *age += time.delta_secs();
        // It closes in quickly and then breathes.
        let size = 1.0 + 0.8 * (-*age * 14.0).exp() + 0.06 * (*age * 5.0).sin();
        *place = match *mark {
            Mark::Goal => lying_on_ground(at, realm.as_deref()),
            // Turned to the player, and as large in the picture as if it were near
            Mark::Grip => {
                let size = (eye.translation.distance(at) / 9.0).clamp(0.6, 1.6);
                eye.with_translation(at).with_scale(Vec3::splat(size))
            }
        };
        place.scale *= size;
        visibility.set_if_neq(Visibility::Visible);
    }
}

fn lying_on_ground(at: Vec3, realm: Option<&Realm>) -> Transform {
    const APART: f32 = 0.4;
    let ground = |x: f32, z: f32| realm.map_or(at.y, |realm| realm.solids.ground(at.x + x, at.z + z));
    // On a platform it lies level.
    let is_on_ground = (ground(0.0, 0.0) - at.y).abs() < 0.3;
    let slope = |x: f32, z: f32| (ground(x, z) - ground(-x, -z)) / (2.0 * APART);
    let up = if is_on_ground {
        Vec3::new(-slope(APART, 0.0), 1.0, -slope(0.0, APART)).normalize()
    } else {
        Vec3::Y
    };
    Transform::from_translation(at + up * 0.06).with_rotation(Quat::from_rotation_arc(Vec3::Z, up))
}
