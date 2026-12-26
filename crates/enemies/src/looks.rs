//! Shows the enemies: dresses them with their models, moves their bones, lets them flash, glow and dissolve, come out of the ground and hide in
//! a veil, gives the signs of `gleam` and prepares all of it while the game is loading.

use std::collections::BTreeMap;

use bevy::camera::visibility::{DynamicSkinnedMeshBounds, NoFrustumCulling};
use bevy::ecs::system::RunSystemOnce;
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use bevy::tasks::futures::check_ready;
use ts_ai::{Form, LANDS, Mood, species};
use ts_contracts::{
    AppState, Body, Burst, Conditions, Effect, Harm, Hero, Loading, MainCamera, Phase, PlaySound, Realm, Shake, Shine,
    ShowSet,
};
use ts_core::EnemyKind;

use crate::body::{self, Baked, Coming, Refused};
use crate::foes::{self, DISSOLVES, Foe, LIES};
use crate::gleam::{self, Canvas};
use crate::kinds::{self, BODIES, Ready};
use crate::rig::{Model, Motion, Now};
use crate::shape::{self, Hold, Look, Shape};
use crate::shots::{Missile, Trace};
use crate::skin::{Finish, Painting};

/// Name of this part on the loading screen.
const PART: &str = "enemies";
/// Frames in which the specimens are shown, and frames after which nobody waits for a camera any longer.
const SHOWN: u32 = 8;
const PATIENCE: u32 = 600;
/// Seconds without a new body after which the game begins without those that are still missing. They come as soon as they are there.
const QUIET: f32 = 60.0;

/// The veil: share of the surface that is missing, how much darker and duller the rest is, and seconds in which it comes or goes.
const VEIL: f32 = 0.45;
const DARK: f32 = 0.72;
const DULL: f32 = 0.85;
const DRAWN: f32 = 0.25;
/// On the way out of the ground only the soil trembles until this share of the time is over, and at the second one somebody stands there.
const TREMBLES: f32 = 0.22;
const STANDS: f32 = 0.85;
/// Seconds between two puffs of earth where it trembles.
const PUFFS: f32 = 0.13;

/// Models and materials of all kinds.
#[derive(Resource, Default)]
struct Looks {
    /// The families that still need a painted surface, by their eldest kind, and the surfaces that are ready.
    bare: Vec<EnemyKind>,
    coats: BTreeMap<EnemyKind, StandardMaterial>,
    kinds: BTreeMap<EnemyKind, Dress>,
    /// The bodies that are still on their way.
    files: Vec<(EnemyKind, Coming)>,
    /// The signs of light, the same for all.
    lights: Option<Lights>,
    /// What breaks out of the ground, in the surface of the trolls.
    roots: Option<Thing>,
    finish: Option<Finish>,
    /// The surface that is being painted.
    painting: Option<Painting>,
}

/// What is drawn with one mesh and one material.
type Thing = (Handle<Mesh>, Handle<StandardMaterial>);

struct Lights {
    warning: Thing,
    opening: Thing,
    /// Rings and rays, drawn anew in every frame.
    canvas: Thing,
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
    /// The stars of a warning and of an opening.
    warning: Option<Entity>,
    opening: Option<Entity>,
    shown: Shown,
    age: f32,
    /// How far it has faded into its veil, from 0 to 1.
    veil: f32,
    /// How many metres of it are still in the ground.
    deep: f32,
    /// Seconds of its fall in the last picture.
    down: f32,
    /// Seconds until the next puff of earth, and how many there were.
    puffs: (f32, u32),
    /// The blow that comes out of the ground or as a ray has been shown.
    has_struck: bool,
}

/// What the material of an enemy shows at the moment, in steps, so that it changes only now and then.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Shown {
    glow: i32,
    flash: i32,
    veil: i32,
}

impl Shown {
    /// Steps from 0 to 1.
    const STEPS: f32 = 6.0;
    const USUAL: Self = Self {
        glow: Self::STEPS as i32,
        flash: 0,
        veil: 0,
    };

    fn new(glow: f32, flash: f32, veil: f32) -> Self {
        let [glow, flash, veil] = [glow, flash, veil].map(|share| (share * Self::STEPS).round() as i32);
        Self { glow, flash, veil }
    }
}

#[derive(Component)]
struct Joint;

/// The star of a warning or of an opening. Hidden at all other times.
#[derive(Component)]
pub struct Gleam;

/// All rings on the ground and rays in the air. It is there only while there are any.
#[derive(Component)]
pub struct Dangers;

/// Something that is shown only while the game is loading.
#[derive(Component)]
struct Specimen;

pub fn build(app: &mut App) {
    if let Some(mut loading) = app.world_mut().get_resource_mut::<Loading>() {
        loading.report(PART, 0.0);
    }
    let is_moving = || in_state(AppState::InGame).and_then(not(in_state(Phase::Paused)));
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
            (
                dress,
                (animate, fly, sink_back).run_if(is_moving()),
                draw_dangers.run_if(is_moving()),
            )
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
        if self.lights.is_none() {
            let mut light = |mesh, material| (stores.meshes.add(mesh), stores.materials.add(material));
            self.lights = Some(Lights {
                warning: light(gleam::mesh(), gleam::material()),
                opening: light(gleam::open_mesh(), gleam::open_material()),
                canvas: light(gleam::canvas_mesh(), gleam::canvas_material()),
            });
        }
        let mut painted = 0.0;
        if let Some(elder) = self.bare.first() {
            let painting = self.painting.get_or_insert_with(|| Painting::new(kinds::grain(*elder)));
            painted = painting.go_on();
            if painted >= 1.0 {
                let finish = self.finish.get_or_insert_with(|| Finish::new(&mut stores.images));
                let coat = finish.material(&mut stores.images, painting);
                if *elder == EnemyKind::TrollDiFango {
                    self.roots = roots().map(|mesh| (stores.meshes.add(mesh), stores.materials.add(coat.clone())));
                }
                self.coats.insert(*elder, coat);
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

    fn thrown(&self, kind: EnemyKind) -> Option<&Ammunition> {
        self.wears(kind)?.1.thrown.as_ref()
    }
}

fn shining((mesh, material): &Thing) -> impl Bundle {
    (Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), NotShadowCaster)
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
            material: StandardMaterial {
                reflectance: mirror(kind),
                ..coat.clone()
            },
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
            // Through the holes one sees the far side from within. There it must not shine as if the sun lay on it.
            double_sided: true,
            ..self.material(0.0, 0.0)
        }
    }

    /// In a veil it is a dark shape full of holes, and only the eyes are as bright as ever.
    fn showing(&self, shown: Shown) -> StandardMaterial {
        let [glow, flash, veil] = [shown.glow, shown.flash, shown.veil].map(|steps| steps as f32 / Shown::STEPS);
        let usual = self.material(glow, flash);
        if shown.veil <= 0 {
            return usual;
        }
        let color = usual.base_color.to_linear() * (1.0 - DARK * veil);
        StandardMaterial {
            alpha_mode: AlphaMode::Mask(VEIL * veil),
            base_color: color.with_alpha(1.0).into(),
            // A shadow does not shine, and it is dark within, as above.
            reflectance: usual.reflectance * (1.0 - DULL * veil),
            double_sided: true,
            ..usual
        }
    }
}

/// How much a body reflects like a mirror, as in [`StandardMaterial::reflectance`]. The haze of the forest shines from all sides: with the usual
/// value it paints black fur grey, and wet mud silver at its edges.
fn mirror(kind: EnemyKind) -> f32 {
    match kind {
        EnemyKind::GiaguaroDOmbra | EnemyKind::Mapinguari => 0.2,
        EnemyKind::ReDellaFangaia => 0.25,
        _ => StandardMaterial::default().reflectance,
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
    let lights = looks
        .lights
        .iter()
        .flat_map(|lights| [&lights.warning, &lights.opening]);
    for thing in lights.chain(&looks.roots) {
        let on = place(&mut commands);
        commands.entity(on).insert(shining(thing));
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
        let mut star = |light: &Thing| {
            let star = (Gleam, shining(light), Visibility::Hidden, ChildOf(entity));
            commands.spawn(star).id()
        };
        let warning = looks.lights.as_ref().map(|lights| star(&lights.warning));
        let opening = looks.lights.as_ref().map(|lights| star(&lights.opening));
        commands.entity(entity).insert(Rig {
            wears,
            motion: (dress.motion)(),
            joints,
            pose: dress.bind.clone(),
            material,
            warning,
            opening,
            shown: Shown::USUAL,
            age: foe.id as f32 * 3.7,
            veil: 0.0,
            deep: 0.0,
            down: 0.0,
            puffs: (0.0, 0),
            has_struck: false,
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

/// Roots that have broken out of the ground and sink back into it.
#[derive(Component, Default)]
struct Roots {
    seconds: f32,
}

impl Roots {
    const LASTS: f32 = 1.25;

    /// The share of them that is over the ground.
    fn height(&self) -> f32 {
        let out = (self.seconds / 0.07).min(1.0);
        let back = ((self.seconds - 0.5) / (Self::LASTS - 0.5)).clamp(0.0, 1.0);
        out * (1.0 - back * back)
    }
}

/// Bent roots like spears around a middle, for an attack of 1 m in radius. They are longest there.
fn roots() -> Option<Mesh> {
    const COUNT: u32 = 13;
    let mut shape = Shape::default();
    for index in 0..COUNT {
        let share = index as f32 / (COUNT - 1) as f32;
        let turn = Quat::from_rotation_y(index as f32 * 2.399_963);
        let out = turn * Vec3::X * (0.10 + 0.74 * share.sqrt());
        let high = 1.35 - 0.65 * share + 0.12 * (index % 3) as f32;
        let bend = turn * vec3(0.10, 0.0, if index % 2 == 0 { 0.13 } else { -0.13 });
        let look = Look::new([104, 74, 46], 0.9, 0.0).shaded(1.0 - 0.12 * (index % 4) as f32);
        let (from, to) = (out - Vec3::Y * 0.2, out * 1.22 + Vec3::Y * high);
        shape.horn(from, to, 0.105 - 0.035 * share, bend, 6, look, Hold::by(0));
    }
    let mut mesh = shape::mesh(&shape.points, &shape.sides(), 1.15)?;
    // Nothing moves in it.
    mesh.remove_attribute(Mesh::ATTRIBUTE_JOINT_INDEX);
    mesh.remove_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT);
    Some(mesh)
}

fn sink_back(mut commands: Commands, time: Res<Time>, mut all: Query<(Entity, &mut Roots, &mut Transform)>) {
    for (entity, mut roots, mut transform) in &mut all {
        roots.seconds += time.delta_secs();
        transform.scale.y = transform.scale.x * roots.height().max(0.01);
        if roots.seconds > Roots::LASTS {
            commands.entity(entity).despawn();
        }
    }
}

/// How many metres of somebody are still in the ground on his way out, when this share of the way is over.
fn depth(tall: f32, share: f32) -> f32 {
    let out = ((share - TREMBLES) / (STANDS - TREMBLES)).clamp(0.0, 1.0);
    // It pushes itself up quickly and slows down.
    tall * (1.0 - out).powi(2)
}

/// Places around a middle, one after the other, spread evenly over a disc of this radius.
fn scattered(count: u32, radius: f32) -> Vec3 {
    let turn = Quat::from_rotation_y(count as f32 * 2.399_963);
    turn * Vec3::X * radius * ((count % 7) as f32 / 7.0 + 0.1).sqrt()
}

fn animate(
    mut commands: Commands,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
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
    mut shines: MessageWriter<Shine>,
) {
    let delta = time.delta_secs().min(0.1);
    // Seconds that have passed between the last step of the rules and this picture.
    let since = fixed.overstep().as_secs_f32();
    let hero = heroes.iter().next().map(|hero| hero.translation);
    let camera = cameras.iter().next();
    for (foe, body, conditions, place, mut rig) in &mut foes {
        let rig = &mut *rig;
        rig.age += delta;
        // The rules count in steps. A movement compares this with the picture before, so here it goes on with the pictures.
        let down = foe.falls(since, rig.down);
        rig.down = down.unwrap_or(0.0);
        let back = place.rotation.inverse();
        let mood = foe.brain.mood();
        let attack = match mood {
            Mood::Windup(index) | Mood::Strike(index) => Some(index),
            // It stands open because this one has missed. A movement learns that from here, and never from how long the recovery lasts.
            Mood::Recover if conditions.exposed > 0.0 => foe.missed,
            _ => None,
        };
        let attack = attack.map(|index| (index, &species(foe.kind).attacks[usize::from(index)]));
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
            down,
            prey: hero
                .filter(|_| foe.brain.is_alert())
                .map(|hero| back * (hero - place.translation)),
            solids: realm.as_ref().map(|realm| &realm.solids),
        };
        let mut signs = rig.motion.pose(&now, &mut rig.pose);
        let rises = mood == Mood::Rise && !foe.is_down();
        if rises {
            // As tall as its topmost bone and the head around it.
            let tall = rig.pose.iter().map(|bone| bone.translation.y).fold(0.4, f32::max) + 0.6;
            rig.deep = depth(tall, foe.brain.share());
        } else if !foe.is_down() {
            rig.deep = 0.0;
        }
        if rig.deep > 0.0 {
            signs.eyes.y -= rig.deep;
            signs.thud = None;
            for bone in &mut rig.pose {
                bone.translation.y -= rig.deep;
            }
        }
        for (joint, pose) in rig.joints.iter().zip(&rig.pose) {
            if let Ok(mut transform) = joints.get_mut(*joint) {
                *transform = *pose;
            }
        }
        let camera = camera.filter(|_| !foe.is_down());
        let radius = body.mover.shape.radius;
        let warning = camera.and_then(|camera| {
            let share = foe.brain.share();
            gleam::place(signs.eyes, radius, mood, share, place, camera)
        });
        let left = conditions.exposed;
        let opening = camera.filter(|_| left > 0.0).map(|camera| {
            let size = (body.mover.shape.height, radius);
            gleam::over(size, (rig.age, left), place, camera)
        });
        for (star, shines) in [(rig.warning, warning), (rig.opening, opening)] {
            if let Some((mut transform, mut visibility)) = star.and_then(|star| gleams.get_mut(star).ok()) {
                visibility.set_if_neq(if shines.is_some() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
                if let Some(shines) = shines {
                    *transform = shines;
                }
            }
        }
        if opening.is_some() {
            shines.write(Shine {
                at: place.translation + Vec3::Y * (body.mover.shape.height + 0.3),
                color: vec3(0.1, 0.8, 2.6),
                radius: 4.0,
            });
        }

        // Where the ground trembles: somebody comes out of it, or his roots do.
        let form = now.attack.map(|(_, attack)| attack.form);
        let mark = foe.brain.mark().filter(|_| !foe.is_down());
        let trembles = match (form, mark) {
            _ if rises => Some((place.translation, 1.3 * radius, 0.9)),
            (Some(Form::Erupt { radius, .. }), Some(mark)) if matches!(mood, Mood::Windup(_)) => {
                Some((mark, 0.8 * radius, 0.5))
            }
            _ => None,
        };
        if let Some((middle, reach, size)) = trembles {
            rig.puffs.0 -= delta;
            if rig.puffs.0 <= 0.0 {
                rig.puffs = (PUFFS, rig.puffs.1 + 1);
                bursts.write(Burst {
                    effect: Effect::Dust,
                    at: middle + scattered(rig.puffs.1, reach),
                    toward: Vec3::Y * size,
                });
                let near = hero.map_or(0.0, |hero| 1.0 - (hero.distance(middle) / 14.0).min(1.0));
                shakes.write(Shake(0.16 * near));
            }
        }
        // The moment in which it breaks out, or the ray begins to burn.
        let strikes = matches!(mood, Mood::Strike(_)) && foe.brain.share() >= LANDS;
        if strikes
            && !rig.has_struck
            && let (Some(form), Some(mark)) = (form, mark)
        {
            match form {
                Form::Erupt { radius, .. } => {
                    foes::thud((mark, 1.0), hero, &mut bursts, &mut shakes, &mut sounds);
                    let harm = now.attack.map_or(Harm::Blunt, |(_, attack)| foes::harm(attack.harm));
                    if let Some((mesh, material)) = looks.roots.as_ref().filter(|_| harm == Harm::Thorn) {
                        commands.spawn((
                            Roots::default(),
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(material.clone()),
                            Transform::from_translation(mark)
                                .with_rotation(Quat::from_rotation_y(rig.age * 7.0))
                                .with_scale(vec3(radius, 0.01, radius)),
                            DespawnOnExit(AppState::InGame),
                        ));
                    }
                    for count in 0..5 {
                        bursts.write(Burst {
                            effect: Effect::Hit(harm),
                            at: mark + scattered(count, radius) + Vec3::Y * 0.5,
                            toward: Vec3::Y,
                        });
                    }
                }
                Form::Beam { .. } => {
                    bursts.write(Burst {
                        effect: Effect::Hit(Harm::Spark),
                        at: mark,
                        toward: (place.translation - mark).normalize_or(Vec3::Y),
                    });
                }
                _ => {}
            }
        }
        rig.has_struck = strikes;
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
        let step = delta / DRAWN;
        rig.veil += (f32::from(foe.plan.fades) - rig.veil).clamp(-step, step);
        let shown = Shown::new(signs.glow, foe.hurt, rig.veil);
        if shown != rig.shown
            && let Some(mut material) = materials.get_mut(&rig.material)
        {
            rig.shown = shown;
            *material = dress.showing(shown);
        }
    }
}

/// Shows where blows will come: rings on the ground and rays in the air, exactly where the brains have their marks.
fn draw_dangers(
    mut commands: Commands,
    looks: Res<Looks>,
    realm: Option<Res<Realm>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut canvas: Local<Canvas>,
    foes: Query<(&Foe, &Transform), Without<Dangers>>,
    cameras: Query<&Transform, (With<MainCamera>, Without<Dangers>)>,
    mut dangers: Query<(Entity, &mut Transform), With<Dangers>>,
    mut shines: MessageWriter<Shine>,
) {
    let Some(((mesh, material), eye)) = looks
        .lights
        .as_ref()
        .map(|lights| &lights.canvas)
        .zip(cameras.iter().next().map(|camera| camera.translation))
    else {
        return;
    };
    let mut has_begun = false;
    for (foe, place) in &foes {
        let (Some(mark), mood, share) = (foe.brain.mark(), foe.brain.mood(), foe.brain.share()) else {
            continue;
        };
        let (Mood::Windup(index) | Mood::Strike(index)) = mood else {
            continue;
        };
        let species = species(foe.kind);
        let form = species.attacks[usize::from(index)].form;
        if foe.is_down() || !matches!(form, Form::Erupt { .. } | Form::Beam { .. }) {
            continue;
        }
        if !has_begun {
            canvas.begin(mark);
            has_begun = true;
        }
        let burns = matches!(mood, Mood::Strike(_)) && share >= LANDS;
        match form {
            Form::Erupt { radius, .. } => {
                let ground = |x: f32, z: f32| {
                    let ground = realm.as_ref().map_or(mark.y, |realm| realm.solids.ground(x, z));
                    if (ground - mark.y).abs() < 1.5 { ground } else { mark.y }
                };
                canvas.ring(mark, radius, mood, share, ground);
                shines.write(Shine {
                    at: mark + Vec3::Y * 0.4,
                    color: vec3(2.0, 0.35, 0.05) * (0.4 + share.min(1.0)),
                    radius: 2.0 * radius,
                });
            }
            Form::Beam { width } => {
                let muzzle =
                    place.translation + Vec3::Y * (species.eyes + 0.15) + place.forward() * (0.6 * species.radius);
                canvas.ray((muzzle, mark), width, mood, share, eye);
                if burns {
                    shines.write(Shine {
                        at: mark,
                        color: vec3(5.0, 0.8, 0.4),
                        radius: 5.0,
                    });
                }
            }
            _ => {}
        }
    }
    let shown = dangers.iter_mut().next();
    if !has_begun || canvas.is_empty() {
        if let Some((entity, _)) = shown {
            commands.entity(entity).despawn();
        }
        return;
    }
    if let Some(mut mesh) = meshes.get_mut(mesh) {
        canvas.write(&mut mesh, Vec3::Y);
    }
    if let Some((_, mut transform)) = shown {
        transform.translation = canvas.center();
    } else {
        commands.spawn((
            Dangers,
            shining(&(mesh.clone(), material.clone())),
            Transform::from_translation(canvas.center()),
            // Its shape is another one in every frame.
            NoFrustumCulling,
            DespawnOnExit(AppState::InGame),
        ));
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

/// What a test can see of an enemy.
#[cfg(test)]
pub struct Seen {
    /// The stars of a warning and of an opening.
    pub warning: bool,
    pub opening: bool,
    /// Brightness of its eyes: 1 is usual.
    pub glow: f32,
    /// Share of its surface that is missing.
    pub holes: f32,
    /// Its lowest and its highest bone, in metres over its soles.
    pub bones: (f32, f32),
}

#[cfg(test)]
pub fn seen(world: &World, foe: Entity) -> Option<Seen> {
    let rig = world.get::<Rig>(foe)?;
    let is_shown = |star: Option<Entity>| {
        let visibility = star.and_then(|star| world.get::<Visibility>(star));
        visibility.is_some_and(|visibility| *visibility != Visibility::Hidden)
    };
    let material = world.resource::<Assets<StandardMaterial>>().get(&rig.material)?;
    let bones = rig.joints.iter().filter_map(|joint| world.get::<Transform>(*joint));
    let bones = bones.map(|bone| bone.translation.y);
    Some(Seen {
        warning: is_shown(rig.warning),
        opening: is_shown(rig.opening),
        glow: rig.shown.glow as f32 / Shown::STEPS,
        holes: match material.alpha_mode {
            AlphaMode::Mask(share) => share,
            _ => 0.0,
        },
        bones: bones.fold((f32::MAX, f32::MIN), |(low, high), y| (low.min(y), high.max(y))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_fur_stays_black_in_the_haze() {
        let kind = EnemyKind::GiaguaroDOmbra;
        let model = kinds::model(kind).unwrap_or_else(|| panic!("it has no body"));
        let mut tints: Vec<f32> = model
            .shape
            .points
            .iter()
            .map(|point| point.look.tint.element_sum() / 3.0)
            .collect();
        tints.sort_by(f32::total_cmp);
        // Its colour throws back so much of the light, and so much more comes straight from the haze.
        let (own, mirrored) = (tints[tints.len() / 2], 0.16 * mirror(kind).powi(2));
        assert!(
            mirrored < 0.5 * own,
            "{mirrored:.4} of the haze over {own:.4} of its own"
        );
    }
}
