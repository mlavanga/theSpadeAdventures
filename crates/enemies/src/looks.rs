//! Shows the enemies: dresses them with their models, moves their bones, lets them flash, glow and dissolve, and prepares all of
//! it while the game is loading.

use std::collections::BTreeMap;

use bevy::camera::visibility::DynamicSkinnedMeshBounds;
use bevy::ecs::system::RunSystemOnce;
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use bevy::tasks::futures::check_ready;
use ts_ai::{Mood, species};
use ts_contracts::{
    AppState, Body, Burst, Conditions, Effect, Harm, Hero, Loading, MainCamera, Phase, PlaySound, Realm, Shake, ShowSet,
};
use ts_core::EnemyKind;

use crate::body::{self, Baked, Coming, Refused};
use crate::foes::{self, DISSOLVES, Foe, LIES};
use crate::gleam;
use crate::kinds::{self, BODIES, Ready};
use crate::rig::{Model, Motion, Now};
use crate::shots::{Missile, Trace};
use crate::skin::{Finish, Painting};

/// Name of this part on the loading screen.
const PART: &str = "enemies";
/// Frames in which the specimens are shown, and frames after which nobody waits for a camera any longer.
const SHOWN: u32 = 8;
const PATIENCE: u32 = 600;
/// Seconds without a new body after which the game begins without those that are still missing. They come as soon as they are there.
const QUIET: f32 = 60.0;

/// Models and materials of all kinds.
#[derive(Resource, Default)]
struct Looks {
    /// The families that still need a painted surface, by their eldest kind, and the surfaces that are ready.
    bare: Vec<EnemyKind>,
    coats: BTreeMap<EnemyKind, StandardMaterial>,
    kinds: BTreeMap<EnemyKind, Dress>,
    /// The bodies that are still on their way.
    files: Vec<(EnemyKind, Coming)>,
    /// The light of a warning, the same for all.
    gleam: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    finish: Option<Finish>,
    /// The surface that is being painted.
    painting: Option<Painting>,
}

struct Dress {
    /// How one more of them moves.
    motion: NewMotion,
    mesh: Handle<Mesh>,
    bind: Vec<Transform>,
    inverse: Handle<SkinnedMeshInverseBindposes>,
    material: StandardMaterial,
    eyes: LinearRgba,
    thrown: Option<Ammunition>,
}

type NewMotion = Box<dyn Fn() -> Box<dyn Motion> + Send + Sync>;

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
    /// Whose body it wears.
    wears: EnemyKind,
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
    let files = app.world().resource::<AssetServer>();
    let files = BODIES.map(|kind| (kind, body::fetch(files, kind))).into();
    let mut bare = BODIES.map(EnemyKind::elder).to_vec();
    bare.sort();
    bare.dedup();
    let looks = Looks {
        bare,
        files,
        ..default()
    };
    app.insert_resource(looks)
        .insert_resource(Ready(Vec::new()))
        .add_systems(
            Update,
            (
                unpack.run_if(|looks: Res<Looks>| !looks.files.is_empty()),
                prepare.run_if(in_state(AppState::Loading)),
            )
                .chain()
                .before(dress),
        )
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
    /// Paints the next strip of a surface that is missing. Returns the share that is done.
    fn paint(&mut self, stores: &mut Stores) -> f32 {
        if self.gleam.is_none() {
            let (mesh, material) = (gleam::mesh(), gleam::material());
            self.gleam = Some((stores.meshes.add(mesh), stores.materials.add(material)));
        }
        let mut painted = 0.0;
        if let Some(elder) = self.bare.first() {
            let painting = self.painting.get_or_insert_with(|| Painting::new(kinds::grain(*elder)));
            painted = painting.go_on();
            if painted >= 1.0 {
                let finish = self.finish.get_or_insert_with(|| Finish::new(&mut stores.images));
                self.coats.insert(*elder, finish.material(&mut stores.images, painting));
                self.bare.remove(0);
                self.painting = None;
                painted = 0.0;
            }
        }
        (self.coats.len() as f32 + painted) / (self.coats.len() + self.bare.len()) as f32
    }

    /// What somebody of this kind wears, and whose it is: its own body, or that of its elder.
    fn wears(&self, kind: EnemyKind) -> Option<(EnemyKind, &Dress)> {
        [kind, kind.elder()]
            .into_iter()
            .find_map(|whose| Some((whose, self.kinds.get(&whose)?)))
    }

    fn gleam(&self) -> Option<impl Bundle> {
        let (mesh, material) = self.gleam.as_ref()?;
        Some((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), NotShadowCaster))
    }

    fn thrown(&self, kind: EnemyKind) -> Option<&Ammunition> {
        self.wears(kind)?.1.thrown.as_ref()
    }
}

impl Dress {
    /// Takes a body out of its file. `coat` is the surface of the family.
    fn new(
        kind: EnemyKind,
        body: Baked,
        motion: NewMotion,
        coat: &StandardMaterial,
        stores: &mut Stores,
    ) -> Result<Self, Refused> {
        if motion().bones() != body.bind.len() {
            return Err(Refused("the body does not have the bones that its movements need"));
        }
        let inverse: Vec<Mat4> = body.bind.iter().map(|bone| bone.to_matrix().inverse()).collect();
        let looks = kinds::thrown(kind);
        let mut color = |material: Option<StandardMaterial>| {
            let material = material.unwrap_or_else(|| coat.clone());
            stores.materials.add(material)
        };
        let thrown = body.missile.map(|missile| {
            let (mesh, material) = (stores.meshes.add(missile), color(looks.material));
            Ammunition {
                splash: (
                    body.splash
                        .map_or_else(|| mesh.clone(), |splash| stores.meshes.add(splash)),
                    looks
                        .splash
                        .map_or_else(|| material.clone(), |splash| color(Some(splash))),
                ),
                mesh,
                material,
                size: looks.size,
                trace: looks.trace,
            }
        });
        Ok(Self {
            motion,
            mesh: stores.meshes.add(body.mesh),
            bind: body.bind,
            inverse: stores.inverses.add(SkinnedMeshInverseBindposes::from(inverse)),
            material: coat.clone(),
            eyes: kinds::eyes(kind),
            thrown,
        })
    }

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

/// Dresses the kinds whose body has come, one per frame. From then on they are sent. Whoever has none stays away.
fn unpack(mut looks: ResMut<Looks>, mut ready: ResMut<Ready>, mut stores: Stores) {
    let looks = &mut *looks;
    let arrived = looks.files.iter_mut().enumerate().find_map(|(index, (kind, file))| {
        // The surface of its family comes first.
        let coat = looks.coats.get(&kind.elder())?;
        Some((index, coat, check_ready(file)?))
    });
    let Some((index, coat, body)) = arrived else {
        return;
    };
    let (kind, _) = looks.files.swap_remove(index);
    let motion = Box::new(move || kinds::motion(kind));
    match body.and_then(|body| Ok(Dress::new(kind, body, motion, coat, &mut stores)?)) {
        Ok(dress) => {
            looks.kinds.insert(kind, dress);
            ready.0.push(kind);
        }
        Err(why) => error!("no {kind:?} in this game, {}: {why}", kinds::file(kind)),
    }
}

/// For whoever makes a body: from now on `kind` wears it in this program and moves like this, exactly as the game would show it from its file. The
/// crate need not know the code yet, so an example can take it in by `#[path]`.
pub fn try_on(
    world: &mut World,
    kind: EnemyKind,
    model: &Model,
    motion: impl Fn() -> Box<dyn Motion> + Send + Sync + 'static,
) -> Result<(), Refused> {
    let body = Baked::read(&body::write(model)?)?;
    let motion: NewMotion = Box::new(motion);
    world
        .run_system_once_with(put_on, (kind, body, motion))
        .unwrap_or(Err(Refused("this program does not show any enemies")))
}

fn put_on(
    In((kind, body, motion)): In<(EnemyKind, Baked, NewMotion)>,
    mut looks: ResMut<Looks>,
    mut ready: ResMut<Ready>,
    mut stores: Stores,
) -> Result<(), Refused> {
    while looks.paint(&mut stores) < 1.0 {}
    let coat = looks
        .coats
        .get(&kind.elder())
        .ok_or(Refused("its family has no surface"))?;
    let dress = Dress::new(kind, body, motion, coat, &mut stores)?;
    looks.files.retain(|(other, _)| *other != kind);
    looks.kinds.insert(kind, dress);
    if !ready.0.contains(&kind) {
        ready.0.push(kind);
    }
    Ok(())
}

/// While loading: one strip of a surface per frame, then one specimen of each kind in front of the camera for some frames.
fn prepare(
    mut commands: Commands,
    time: Res<Time>,
    mut looks: ResMut<Looks>,
    mut stores: Stores,
    mut loading: ResMut<Loading>,
    cameras: Query<&Transform, With<MainCamera>>,
    specimens: Query<(), With<Specimen>>,
    mut quiet: Local<(usize, f32)>,
    mut frames: Local<u32>,
    mut shown: Local<u32>,
) {
    let share = looks.paint(&mut stores);
    let missing = looks.files.len();
    *quiet = if quiet.0 == missing {
        (missing, quiet.1 + time.delta_secs())
    } else {
        (missing, 0.0)
    };
    if share < 1.0 || (missing > 0 && quiet.1 < QUIET && specimens.is_empty()) {
        let here = 1.0 - missing as f32 / BODIES.len() as f32;
        loading.report(PART, 0.8 * share + 0.1 * here);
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
    // Side by side, so near to each other that a narrow window shows all of them as well.
    let ahead = camera.translation + camera.forward() * 7.0 - camera.up() * 1.2;
    let mut places = (0..).map(|i| camera.right() * (0.5 * (i % 7) as f32 - 1.5));
    let mut place = |commands: &mut Commands| {
        let at = ahead + places.next().unwrap_or_default();
        let at = Transform::from_translation(at).with_rotation(camera.rotation);
        commands.spawn((Specimen, at, Visibility::default())).id()
    };
    for dress in looks.kinds.values() {
        for material in [dress.material(1.0, 0.0), dress.dissolving(0.4)] {
            let on = place(&mut commands);
            let material = stores.materials.add(material);
            dress.put_on(&mut commands, on, material);
        }
        for (mesh, material) in dress
            .thrown
            .iter()
            .flat_map(|thrown| [(&thrown.mesh, &thrown.material), (&thrown.splash.0, &thrown.splash.1)])
        {
            let on = place(&mut commands);
            commands
                .entity(on)
                .insert((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), NotShadowCaster));
        }
    }
    if let Some(gleam) = looks.gleam() {
        let on = place(&mut commands);
        commands.entity(on).insert(gleam);
    }
}

fn put_away(mut commands: Commands, specimens: Query<Entity, With<Specimen>>) {
    for specimen in &specimens {
        commands.entity(specimen).despawn();
    }
}

fn finish(mut looks: ResMut<Looks>, mut stores: Stores) {
    while looks.paint(&mut stores) < 1.0 {}
}

/// Dresses everything that has just appeared, or whose body has just come.
fn dress(
    mut commands: Commands,
    looks: Res<Looks>,
    mut stores: Stores,
    foes: Query<(Entity, &Foe), Without<Rig>>,
    missiles: Query<(Entity, &Missile), Without<Mesh3d>>,
    traces: Query<(Entity, &Trace), Without<Mesh3d>>,
) {
    for (entity, foe) in &foes {
        let Some((wears, dress)) = looks.wears(foe.kind) else {
            continue;
        };
        let material = stores.materials.add(dress.material(1.0, 0.0));
        let joints = dress.put_on(&mut commands, entity, material.clone());
        let gleam = looks.gleam();
        let gleam = gleam.map(|gleam| commands.spawn((Gleam, gleam, Visibility::Hidden, ChildOf(entity))).id());
        commands.entity(entity).insert(Rig {
            wears,
            motion: (dress.motion)(),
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

        let Some(dress) = looks.kinds.get(&rig.wears) else {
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
