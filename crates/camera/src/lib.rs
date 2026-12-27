//! `ts_camera` (engine): the eye of the player. It creates the [`MainCamera`] and moves it, nothing else does.
//!
//! [`rig`] follows the hero, [`crowd`] knows how to look over the enemies around him, [`fight`] whom of them he fights, [`scenes`] holds the
//! views of the title and of the choice of a hero, [`talk`] the one of a conversation. The next view, for example of a boss or a place, is one
//! more function there and one more line in [`look`].
//! All numbers are in `assets/data/camera.ron`.

use bevy::prelude::*;
use bevy::state::state::StateTransitionSystems;
use serde::Deserialize;
use ts_contracts::{
    Act, AppState, Body, BossFight, Deed, Enemy, FrameInput, Hero, Hunted, Intent, Journey, Loading, MainCamera,
    Options, Person, Phase, Realm, Shake, ShowSet, Talk, Target, Vines, Way,
};

mod crowd;
mod fight;
mod rig;
mod scenes;
mod talk;

use crowd::{Crowd, Foe};
use fight::{Fight, Quarrel, Rival};
use rig::{Calm, Duel, Follow, Rig, Seen, Swing};
use scenes::Scenes;
use talk::{TalkTuning, over_the_shoulder};

/// Registers everything this crate contributes to the game.
#[derive(Debug, Default, Clone, Copy)]
pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        let tuning = Tuning::read();
        app.insert_resource(tuning)
            .init_resource::<Shaken>()
            .init_resource::<Rush>()
            .add_systems(PreStartup, create)
            // Whoever enters the choice of a hero finds the camera where it will stay.
            .add_systems(
                StateTransition,
                stand_still
                    .after(StateTransitionSystems::ExitSchedules)
                    .before(StateTransitionSystems::EnterSchedules),
            )
            .add_systems(
                Update,
                (
                    prepare.run_if(resource_added::<Realm>),
                    look.run_if(resource_exists::<Scenes>),
                    (shake, fit_lens),
                )
                    .chain()
                    .in_set(ShowSet::Camera),
            );
        app.world_mut().get_resource_or_init::<Loading>().report(PART, 0.0);
    }
}

/// Name in [`Loading`].
const PART: &str = "camera";

#[derive(Resource, Deserialize, Clone, Debug)]
struct Tuning {
    lens: Lens,
    follow: Follow,
    crowd: Crowd,
    lord: Duel,
    fight: Fight,
    swing: Swing,
    calm: Calm,
    talk: TalkTuning,
    shake: Shaking,
    flight: scenes::FlightTuning,
    stand: scenes::StandTuning,
}

impl Tuning {
    fn read() -> Self {
        ron::from_str(include_str!("../../../assets/data/camera.ron")).expect("a test reads assets/data/camera.ron")
    }
}

#[derive(Deserialize, Clone, Copy, Debug)]
struct Lens {
    fov: f32,
    narrowest: f32,
    wider: f32,
    near: f32,
    far: f32,
}

#[derive(Deserialize, Clone, Copy, Debug)]
struct Shaking {
    turn: f32,
    rate: f32,
    fade: f32,
}

fn create(mut commands: Commands, tuning: Res<Tuning>) {
    let lens = PerspectiveProjection {
        fov: tuning.lens.fov.to_radians(),
        near: tuning.lens.near,
        far: tuning.lens.far,
        ..default()
    };
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::Perspective(lens),
        Transform::from_xyz(0.0, 8.0, 16.0),
    ));
}

/// As soon as the forest is known, the camera takes its place at the beginning of the flight. So everything that is loaded for
/// what it sees is loaded for the title.
fn prepare(
    mut commands: Commands,
    realm: Res<Realm>,
    vines: Res<Vines>,
    tuning: Res<Tuning>,
    mut loading: ResMut<Loading>,
) {
    commands.insert_resource(Scenes::new(&realm, &tuning.flight, &tuning.stand));
    commands.insert_resource(Beams::of(&vines));
    loading.report(PART, 1.0);
}

/// From the trunk of a platform a beam leads over the upper end of its ladder and holds it. It is thin and stops nobody, so the solids do
/// not know it. But a camera close above the hero has to look past it.
#[derive(Resource)]
struct Beams(Vec<[Vec3; 2]>);

impl Beams {
    fn of(vines: &Vines) -> Self {
        Self(vines.0.iter().filter_map(|vine| vine.beam).collect())
    }

    fn near(&self, soles: Vec3) -> Option<[Vec3; 2]> {
        let is_near = |beam: &&[Vec3; 2]| beam[0].distance_squared(soles) < 16.0;
        self.0.iter().find(is_near).copied()
    }
}

fn stand_still(
    state: Res<State<AppState>>,
    scenes: Option<Res<Scenes>>,
    mut cameras: Query<(&mut Transform, &mut GlobalTransform), With<MainCamera>>,
) {
    if let Some(scenes) = scenes.filter(|_| *state.get() == AppState::CharacterSelect) {
        for (mut place, mut shown) in &mut cameras {
            *place = scenes.stand;
            *shown = scenes.stand.into();
        }
    }
}

/// How fast the hero flies, from 0 to 1.
#[derive(Resource, Default)]
struct Rush(f32);

type ShownHero = (Entity, &'static Transform, &'static Body, &'static Way, &'static Act);
/// Whoever is defeated is no `Enemy` any longer: it lies on the ground and hides nobody.
type IsEnemy = (With<Enemy>, Without<Hero>, Without<MainCamera>);
type IsPerson = (Without<Hero>, Without<MainCamera>);
/// Whom the hero fights.
type Fights<'w> = (Res<'w, BossFight>, Res<'w, Target>, Res<'w, Hunted>);

fn look(
    time: Res<Time>,
    state: Res<State<AppState>>,
    phase: Option<Res<State<Phase>>>,
    (scenes, beams, talk): (Res<Scenes>, Res<Beams>, Res<Talk>),
    realm: Res<Realm>,
    (tuning, options): (Res<Tuning>, Res<Options>),
    (input, intent, journey): (Res<FrameInput>, Res<Intent>, Res<Journey>),
    (fight, target, hunted): Fights,
    mut rush: ResMut<Rush>,
    heroes: Query<ShownHero, (With<Hero>, Without<MainCamera>)>,
    enemies: Query<(&Transform, &Body), IsEnemy>,
    people: Query<(Entity, &Person, &Transform), IsPerson>,
    mut cameras: Query<&mut Transform, With<MainCamera>>,
    (mut rig, mut quarrel): (Local<Option<(Entity, Rig)>>, Local<Quarrel>),
    mut heard: Local<Option<(Entity, Transform)>>,
    mut flown: Local<f32>,
) {
    let seconds = time.delta_secs();
    let is_calm = options.0.is_calm;
    let place = match state.get() {
        AppState::Loading => scenes.flight.at(0.0),
        AppState::Title | AppState::MainMenu => {
            let share = if is_calm { tuning.calm.flight } else { 1.0 };
            *flown += seconds * tuning.flight.speed * share;
            scenes.flight.at(*flown)
        }
        AppState::CharacterSelect => scenes.stand,
        AppState::InGame => {
            let Ok((entity, shown, body, way, act)) = heroes.single() else {
                return;
            };
            let lord = fight.0.and_then(|lord| enemies.get(lord).ok());
            // The lord goes before everybody else, and whoever travels by himself looks where he goes.
            let is_running = phase.as_ref().is_some_and(|phase| *phase.get() == Phase::Running);
            let target = target
                .0
                .filter(|_| fight.0.is_none() && journey.to.is_none() && is_running);
            let foe = target.and_then(|target| Some((target, enemies.get(target).ok()?)));
            let far = foe.map(|(target, (_, enemy))| (target, enemy.mover.feet.distance(body.mover.feet)));
            let strikes = matches!(act.deed, Some(Deed::Windup | Deed::Attack(_) | Deed::Cast(_)));
            let quarrel = quarrel.step(far, hunted.0, strikes, seconds, &tuning.fight);
            let seen = Seen {
                soles: shown.translation,
                yaw: body.yaw,
                velocity: body.mover.velocity,
                wish: intent.go,
                is_on_ground: body.mover.ground.is_some(),
                way: *way,
                // Somebody who has nothing left to do sees the forest around the hero.
                is_over: phase
                    .as_ref()
                    .is_some_and(|phase| matches!(phase.get(), Phase::Fallen | Phase::Won)),
                lord: lord.map(|(shown, body)| (shown.translation, body.mover.velocity)),
                rival: quarrel.zip(foe).map(|((since, idle), (_, (shown, enemy)))| Rival {
                    place: shown.translation,
                    velocity: enemy.mover.velocity,
                    since,
                    idle,
                }),
            };
            let (known, rig) = rig.get_or_insert_with(|| (entity, Rig::behind(&realm.solids, &seen, &tuning.follow)));
            // A new hero, or one that has been put somewhere else
            if *known != entity || rig.is_lost(&seen) {
                (*known, *rig) = (entity, Rig::behind(&realm.solids, &seen, &tuning.follow));
            }
            rig.beam = beams.near(seen.soles);
            rig.foes.clear();
            rig.foes.extend(enemies.iter().map(|(shown, enemy)| {
                let shift = shown.translation - enemy.mover.feet;
                Foe {
                    core: enemy.mover.core().map(|end| end + shift),
                    radius: enemy.mover.shape.radius,
                    velocity: (enemy.mover.velocity - seen.velocity).with_y(0.0),
                }
            }));
            let place = rig.step(&realm.solids, &seen, &input, seconds, &tuning, is_calm);
            rush.0 = rig.rush;
            // Behind his back it would not see who talks to him. It cuts there and back, as films do: a way around the two could lead through a
            // trunk.
            let speech = talk
                .0
                .as_ref()
                .filter(|_| phase.is_some_and(|phase| *phase.get() == Phase::Talking));
            let speaker = speech.and_then(|speech| people.iter().find(|(_, person, _)| person.id == speech.who));
            *heard = speaker.map(|(person, _, stands)| {
                heard.filter(|(known, _)| *known == person).unwrap_or_else(|| {
                    let (hero, person_at) = (seen.soles, stands.translation);
                    let view = over_the_shoulder(&realm.solids, hero, person_at, place.translation, &tuning.talk);
                    (person, view)
                })
            });
            heard.map_or(place, |(_, view)| view)
        }
    };
    if *state.get() != AppState::InGame {
        *rig = None;
        rush.0 = 0.0;
    }
    for mut camera in &mut cameras {
        camera.set_if_neq(place);
    }
}

/// How much the camera still trembles, from 0 to 1, and for how long it has done so.
#[derive(Resource, Default)]
struct Shaken {
    left: f32,
    seconds: f32,
}

fn shake(
    time: Res<Time>,
    options: Res<Options>,
    tuning: Res<Tuning>,
    state: Res<State<AppState>>,
    mut messages: MessageReader<Shake>,
    mut shaken: ResMut<Shaken>,
    mut cameras: Query<&mut Transform, With<MainCamera>>,
) {
    let hits = messages.read().map(|shake| shake.0.clamp(0.0, 1.0)).fold(0.0, f32::max);
    shaken.left = (shaken.left - tuning.shake.fade * time.delta_secs()).max(hits);
    if shaken.left <= 0.0 || *state.get() != AppState::InGame {
        shaken.left = 0.0;
        return;
    }
    shaken.seconds += time.delta_secs();
    let share = options.0.camera_shake * if options.0.is_calm { tuning.calm.shake } else { 1.0 };
    let most = tuning.shake.turn.to_radians() * shaken.left * shaken.left * share;
    if most == 0.0 {
        return;
    }
    let at = shaken.seconds * tuning.shake.rate * std::f32::consts::TAU;
    // Three waves that never meet at the same place again feel like chance.
    let wave = |rate: f32, phase: f32| (at * rate + phase).sin() * 0.6 + (at * rate * 1.73 + phase * 2.0).sin() * 0.4;
    // It turns only. So it never gets into a trunk.
    let turn = Quat::from_euler(
        EulerRot::YXZ,
        wave(1.0, 0.3) * most,
        wave(1.13, 1.9) * most,
        wave(0.81, 4.1) * most * 0.7,
    );
    for mut camera in &mut cameras {
        camera.rotation *= turn;
    }
}

/// A window that is high and narrow shows more above and below, so that the forest beside the hero stays in the picture. At high
/// speed on the vines everybody sees more.
fn fit_lens(
    tuning: Res<Tuning>,
    options: Res<Options>,
    rush: Res<Rush>,
    mut known: Local<Option<f32>>,
    mut cameras: Query<(&Camera, &mut Projection), With<MainCamera>>,
) {
    for (camera, mut projection) in &mut cameras {
        // For a moment the size may be unknown, and in tests it always is.
        let size = camera.logical_viewport_size().filter(|size| size.min_element() > 0.0);
        *known = size.map(|size| size.x / size.y).or(*known);
        let aspect = known.unwrap_or(16.0 / 9.0);
        let wider = tuning.lens.wider.to_radians() * rush.0 * if options.0.is_calm { tuning.calm.wider } else { 1.0 };
        let fov = (angle_of_view(&tuning.lens, aspect) + wider).min(WIDEST);
        // So small a change nobody sees, and the forest need not be sorted anew for it.
        let is_new = matches!(&*projection, Projection::Perspective(lens) if (lens.fov - fov).abs() > 2e-3);
        if let (true, Projection::Perspective(lens)) = (is_new, &mut *projection) {
            lens.fov = fov;
        }
    }
}

/// Largest angle from top to bottom.
const WIDEST: f32 = 1.9;

/// From top to bottom in radians, for a picture that is `aspect` times as wide as high.
fn angle_of_view(lens: &Lens, aspect: f32) -> f32 {
    let half = (lens.narrowest.to_radians() * 0.5).tan() / aspect;
    (lens.fov.to_radians()).max(2.0 * half.atan()).min(WIDEST)
}

#[cfg(test)]
mod tests;
