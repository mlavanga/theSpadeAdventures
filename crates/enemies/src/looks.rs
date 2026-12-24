//! Shows the enemies: dresses them with their models, moves their bones, lets them flash, glow and dissolve, and prepares all of
//! it while the game is loading.

use std::collections::BTreeMap;

use bevy::camera::visibility::DynamicSkinnedMeshBounds;
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use ts_ai::{Mood, species};
use ts_contracts::{
    AppState, Body, Burst, Conditions, Effect, Harm, Hero, Loading, MainCamera, Phase, PlaySound, Realm, Shake, ShowSet,
};
use ts_core::EnemyKind;

use crate::foes::{self, DISSOLVES, Foe, LIES};
use crate::rig::{Motion, Now};
use crate::shape::Shape;
use crate::shots::{Missile, Trace};
use crate::skin::{Finish, Painting};
use crate::{gleam, kinds};

/// Name of this part on the loading screen.
const PART: &str = "enemies";
/// Frames in which the specimens are shown, and frames after which nobody waits for a camera any longer.
const SHOWN: u32 = 8;
const PATIENCE: u32 = 600;

/// Models and materials of all kinds.
#[derive(Resource, Default)]
struct Looks {
    kinds: BTreeMap<EnemyKind, Dress>,
    /// The light of a warning, the same for all.
    gleam: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    finish: Option<Finish>,
    /// The surface that is being painted, and the material of the kind whose model comes next.
    painting: Option<Painting>,
    material: Option<StandardMaterial>,
}

struct Dress {
    mesh: Handle<Mesh>,
    bind: Vec<Transform>,
    inverse: Handle<SkinnedMeshInverseBindposes>,
    material: StandardMaterial,
    eyes: LinearRgba,
    thrown: Option<Ammunition>,
}

/// What a kind throws.
struct Ammunition {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    size: f32,
    /// What stays on the ground, and its radius.
    splash: (Handle<Mesh>, Handle<StandardMaterial>),
    trace: f32,
}

/// The model of an enemy.
#[derive(Component)]
struct Rig {
    motion: Box<dyn Motion>,
    joints: Vec<Entity>,
    pose: Vec<Transform>,
    material: Handle<StandardMaterial>,
    gleam: Option<Entity>,
    /// Brightness and flash that the material shows at the moment, in steps, so that it changes only now and then.
    shown: (i32, i32),
    age: f32,
}

#[derive(Component)]
struct Joint;

/// The light of a warning. Hidden at all other times.
#[derive(Component)]
struct Gleam;

/// Something that is shown only while the game is loading.
#[derive(Component)]
struct Specimen;

pub fn build(app: &mut App) {
    if let Some(mut loading) = app.world_mut().get_resource_mut::<Loading>() {
        loading.report(PART, 0.0);
    }
    let is_moving = in_state(AppState::InGame).and_then(not(in_state(Phase::Paused)));
    app.init_resource::<Looks>()
        .add_systems(Update, prepare.run_if(in_state(AppState::Loading)))
        .add_systems(OnExit(AppState::Loading), put_away)
        // For tests and examples that go straight into the game.
        .add_systems(OnEnter(AppState::InGame), finish)
        .add_systems(
            Update,
            (dress, (animate, fly).run_if(is_moving))
                .chain()
                .in_set(ShowSet::Animation),
        );
}

/// Everything that a model needs from the engine.
#[derive(bevy::ecs::system::SystemParam)]
struct Stores<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    inverses: ResMut<'w, Assets<SkinnedMeshInverseBindposes>>,
}

impl Looks {
    /// Makes the next piece that is missing: a strip of a surface, a material or a model. Returns the share that is done.
    fn next(&mut self, stores: &mut Stores) -> f32 {
        if self.gleam.is_none() {
            let (mesh, material) = (gleam::mesh(), gleam::material());
            self.gleam = Some((stores.meshes.add(mesh), stores.materials.add(material)));
        }
        let done = self.kinds.len() as f32;
        let all = kinds::BODIES.len() as f32;
        if let Some(kind) = kinds::BODIES.iter().find(|kind| !self.kinds.contains_key(kind)) {
            let Some(material) = self.material.take() else {
                let painting = self.painting.get_or_insert_with(|| Painting::new(kinds::grain(*kind)));
                let painted = painting.go_on();
                if painted >= 1.0 {
                    let finish = self.finish.get_or_insert_with(|| Finish::new(&mut stores.images));
                    self.material = Some(finish.material(&mut stores.images, painting));
                    self.painting = None;
                }
                return (done + 0.9 * painted) / all;
            };
            let model = kinds::model(*kind);
            let inverse: Vec<Mat4> = model.bind.iter().map(|bone| bone.to_matrix().inverse()).collect();
            // Bones move the points far away from where the mesh was made.
            let mesh = model.mesh.with_generated_skinned_mesh_bounds();
            let mesh = mesh.unwrap_or_else(|error| panic!("the model of {kind:?}: {error}"));
            let thrown = kinds::thrown(*kind).map(|thrown| {
                let mut store = |shape: Shape, material: StandardMaterial| {
                    (
                        stores.meshes.add(shape.into_stiff_mesh(0.4)),
                        stores.materials.add(material),
                    )
                };
                let (mesh, coat) = store(thrown.shape, thrown.material.unwrap_or_else(|| material.clone()));
                let splash = thrown.splash.map(|(shape, material)| store(shape, material));
                Ammunition {
                    splash: splash.unwrap_or_else(|| (mesh.clone(), coat.clone())),
                    mesh,
                    material: coat,
                    size: thrown.size,
                    trace: thrown.trace,
                }
            });
            self.kinds.insert(
                *kind,
                Dress {
                    mesh: stores.meshes.add(mesh),
                    bind: model.bind,
                    inverse: stores.inverses.add(SkinnedMeshInverseBindposes::from(inverse)),
                    material,
                    eyes: kinds::eyes(*kind),
                    thrown,
                },
            );
        }
        self.kinds.len() as f32 / all
    }

    fn dress(&self, kind: EnemyKind) -> Option<&Dress> {
        self.kinds.get(&kinds::body_of(kind))
    }

    fn gleam(&self) -> Option<impl Bundle> {
        let (mesh, material) = self.gleam.as_ref()?;
        Some((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), NotShadowCaster))
    }

    fn thrown(&self, kind: EnemyKind) -> Option<&Ammunition> {
        self.dress(kind)?.thrown.as_ref()
    }
}

impl Dress {
    /// Hangs mesh and bones on an entity.
    fn put_on(&self, commands: &mut Commands, on: Entity, material: Handle<StandardMaterial>) -> Vec<Entity> {
        let joints: Vec<Entity> = self
            .bind
            .iter()
            .map(|bone| commands.spawn((Joint, *bone, ChildOf(on))).id())
            .collect();
        commands.spawn((
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(material),
            SkinnedMesh {
                inverse_bindposes: self.inverse.clone(),
                joints: joints.clone(),
            },
            DynamicSkinnedMeshBounds,
            ChildOf(on),
        ));
        joints
    }

    fn material(&self, glow: f32, flash: f32) -> StandardMaterial {
        StandardMaterial {
            emissive: self.eyes * glow,
            // A blow makes the whole body light up for a moment.
            base_color: Color::linear_rgb(1.0 + 4.5 * flash, 1.0 + 1.7 * flash, 1.0 + 1.3 * flash),
            ..self.material.clone()
        }
    }

    fn dissolving(&self, share: f32) -> StandardMaterial {
        StandardMaterial {
            alpha_mode: AlphaMode::Mask(share.clamp(0.01, 0.99)),
            ..self.material(0.0, 0.0)
        }
    }
}

/// While loading: one thing per frame, then one specimen of each in front of the camera for some frames.
fn prepare(
    mut commands: Commands,
    mut looks: ResMut<Looks>,
    mut stores: Stores,
    mut loading: ResMut<Loading>,
    cameras: Query<&Transform, With<MainCamera>>,
    specimens: Query<(), With<Specimen>>,
    mut frames: Local<u32>,
    mut shown: Local<u32>,
) {
    let share = looks.next(&mut stores);
    if share < 1.0 {
        loading.report(PART, 0.9 * share);
        return;
    }
    *frames += 1;
    if !specimens.is_empty() {
        *shown += 1;
        if *shown >= SHOWN {
            loading.report(PART, 1.0);
        }
        return;
    }
    let Some(camera) = cameras.iter().next() else {
        // Without a camera there is nothing to show, and nobody waits for ever.
        loading.report(PART, if *frames > PATIENCE { 1.0 } else { 0.9 });
        return;
    };
    let ahead = camera.translation + camera.forward() * 7.0 - camera.up() * 1.2;
    let place = |x: f32, commands: &mut Commands| {
        let at = Transform::from_translation(ahead + camera.right() * x).with_rotation(camera.rotation);
        commands.spawn((Specimen, at, Visibility::default())).id()
    };
    for (i, dress) in looks.kinds.values().enumerate() {
        for (row, material) in [dress.material(1.0, 0.0), dress.dissolving(0.4)]
            .into_iter()
            .enumerate()
        {
            let on = place(2.4 * i as f32 - 3.0 + row as f32, &mut commands);
            let material = stores.materials.add(material);
            dress.put_on(&mut commands, on, material);
        }
    }
    let ammunition = looks.kinds.values().filter_map(|dress| dress.thrown.as_ref());
    let flying = ammunition.clone().map(|thrown| (&thrown.mesh, &thrown.material));
    let lying = ammunition.map(|thrown| (&thrown.splash.0, &thrown.splash.1));
    for (i, (mesh, material)) in flying.chain(lying).enumerate() {
        let on = place(3.5 + i as f32, &mut commands);
        commands
            .entity(on)
            .insert((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), NotShadowCaster));
    }
    if let Some(gleam) = looks.gleam() {
        let on = place(3.0, &mut commands);
        commands.entity(on).insert(gleam);
    }
}

fn put_away(mut commands: Commands, specimens: Query<Entity, With<Specimen>>) {
    for specimen in &specimens {
        commands.entity(specimen).despawn();
    }
}

fn finish(mut looks: ResMut<Looks>, mut stores: Stores) {
    while looks.next(&mut stores) < 1.0 {}
}

/// Dresses everything that has just appeared.
fn dress(
    mut commands: Commands,
    looks: Res<Looks>,
    mut stores: Stores,
    foes: Query<(Entity, &Foe), Added<Foe>>,
    missiles: Query<(Entity, &Missile), Added<Missile>>,
    traces: Query<(Entity, &Trace), Added<Trace>>,
) {
    for (entity, foe) in &foes {
        let Some(dress) = looks.dress(foe.kind) else {
            continue;
        };
        let material = stores.materials.add(dress.material(1.0, 0.0));
        let joints = dress.put_on(&mut commands, entity, material.clone());
        let gleam = looks.gleam();
        let gleam = gleam.map(|gleam| commands.spawn((Gleam, gleam, Visibility::Hidden, ChildOf(entity))).id());
        commands.entity(entity).insert(Rig {
            motion: kinds::motion(foe.kind),
            joints,
            pose: dress.bind.clone(),
            material,
            gleam,
            shown: (STEPS as i32, 0),
            age: foe.id as f32 * 3.7,
        });
    }
    let flying = missiles
        .iter()
        .filter_map(|(entity, missile)| Some((entity, looks.thrown(missile.kind)?)))
        .map(|(entity, thrown)| (entity, &thrown.mesh, &thrown.material));
    let lying = traces
        .iter()
        .filter_map(|(entity, trace)| Some((entity, looks.thrown(trace.kind)?)))
        .map(|(entity, thrown)| (entity, &thrown.splash.0, &thrown.splash.1));
    for (entity, mesh, material) in flying.chain(lying) {
        commands
            .entity(entity)
            .insert((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), NotShadowCaster));
    }
}

/// Steps in which the brightness of the eyes changes.
const STEPS: f32 = 6.0;

fn animate(
    time: Res<Time>,
    looks: Res<Looks>,
    realm: Option<Res<Realm>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut foes: Query<(&Foe, &Body, &Conditions, &Transform, &mut Rig), Without<Joint>>,
    heroes: Query<&Transform, (With<Hero>, Without<Joint>, Without<Foe>)>,
    cameras: Query<&Transform, (With<MainCamera>, Without<Joint>, Without<Foe>)>,
    mut joints: Query<&mut Transform, (With<Joint>, Without<Foe>)>,
    mut gleams: Query<
        (&mut Transform, &mut Visibility),
        (
            With<Gleam>,
            Without<Joint>,
            Without<Foe>,
            Without<Hero>,
            Without<MainCamera>,
        ),
    >,
    mut bursts: MessageWriter<Burst>,
    mut shakes: MessageWriter<Shake>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let delta = time.delta_secs().min(0.1);
    let hero = heroes.iter().next().map(|hero| hero.translation);
    let camera = cameras.iter().next();
    for (foe, body, conditions, place, mut rig) in &mut foes {
        let rig = &mut *rig;
        rig.age += delta;
        let back = place.rotation.inverse();
        let mood = foe.brain.mood();
        let attack = match mood {
            Mood::Windup(index) | Mood::Strike(index) => Some((index, &species(foe.kind).attacks[usize::from(index)])),
            _ => None,
        };
        let now = Now {
            delta,
            age: rig.age,
            place: *place,
            velocity: body.mover.velocity,
            is_grounded: body.mover.ground.is_some(),
            mood: if foe.is_down() { Mood::Reel } else { mood },
            share: foe.brain.share(),
            attack: attack.filter(|_| !foe.is_down()),
            hurt: foe.hurt,
            blow: back * foe.blow,
            is_stunned: foe.is_dazed(conditions),
            down: foe.down,
            prey: hero
                .filter(|_| foe.brain.is_alert())
                .map(|hero| back * (hero - place.translation)),
            solids: realm.as_ref().map(|realm| &realm.solids),
        };
        let signs = rig.motion.pose(&now, &mut rig.pose);
        for (joint, pose) in rig.joints.iter().zip(&rig.pose) {
            if let Ok(mut transform) = joints.get_mut(*joint) {
                *transform = *pose;
            }
        }
        if let Some((mut transform, mut visibility)) = rig.gleam.and_then(|gleam| gleams.get_mut(gleam).ok()) {
            let shines = camera.filter(|_| !foe.is_down()).and_then(|camera| {
                let share = foe.brain.share();
                gleam::place(signs.eyes, body.mover.shape.radius, mood, share, place, camera)
            });
            visibility.set_if_neq(if shines.is_some() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
            if let Some(shines) = shines {
                *transform = shines;
            }
        }
        if let Some(thud) = signs.thud {
            foes::thud(thud, hero, &mut bursts, &mut shakes, &mut sounds);
        }
        if let Some(at) = signs.spark {
            bursts.write(Burst {
                effect: Effect::Hit(Harm::Spark),
                at,
                toward: Vec3::Y,
            });
        }

        let Some(dress) = looks.dress(foe.kind) else {
            continue;
        };
        let gone = foe.down.map_or(0.0, |down| ((down - LIES) / DISSOLVES).clamp(0.0, 1.0));
        if gone > 0.0 {
            if let Some(mut material) = materials.get_mut(&rig.material) {
                *material = dress.dissolving(gone);
            }
            continue;
        }
        let shown = ((signs.glow * STEPS).round() as i32, (foe.hurt * STEPS).round() as i32);
        if shown != rig.shown
            && let Some(mut material) = materials.get_mut(&rig.material)
        {
            rig.shown = shown;
            *material = dress.material(shown.0 as f32 / STEPS, shown.1 as f32 / STEPS);
        }
    }
}

/// Shows shots between two steps, and lets their traces shrink away.
fn fly(
    mut commands: Commands,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    looks: Res<Looks>,
    mut missiles: Query<(&Missile, &mut Transform)>,
    mut traces: Query<(Entity, &mut Trace, &mut Transform), Without<Missile>>,
) {
    let share = fixed.overstep_fraction();
    for (missile, mut transform) in &mut missiles {
        transform.translation = missile.before.lerp(missile.shot.at, share);
        // It tumbles, and a web unfolds on its way.
        let spin = 7.0 * time.delta_secs();
        transform.rotation = Quat::from_scaled_axis(vec3(0.8, 0.3, 0.5) * spin) * transform.rotation;
        transform.scale =
            Vec3::splat(missile.shot.radius * looks.thrown(missile.kind).map_or(1.0, |thrown| thrown.size));
    }
    for (entity, mut trace, mut transform) in &mut traces {
        trace.seconds += time.delta_secs();
        let grow = (trace.seconds / 0.12).min(1.0);
        let fade = ((Trace::LASTS - trace.seconds) / 0.8).clamp(0.0, 1.0);
        let wide = looks.thrown(trace.kind).map_or(1.0, |thrown| thrown.trace) * grow;
        transform.scale = vec3(wide, 0.10 + 0.10 * (1.0 - grow), wide) * fade.max(0.001);
        if trace.seconds > Trace::LASTS {
            commands.entity(entity).despawn();
        }
    }
}
