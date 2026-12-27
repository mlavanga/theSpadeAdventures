//! Test hooks (plan 6.8), only in builds with the feature `testhooks`. With them a script plays the game like a person and sees what happens.
//!
//! - In the browser: `window.__thespade.state()` and `window.__thespade.command(json)`. Keys and pointer are real events of the browser.
//! - The desktop program reads one command per line from its standard input and answers each with one line on its standard output. Keys,
//!   pointer and fingers are commands there.
//! - The app for Android speaks the same language with whoever connects to the socket [`SOCKET`], one after another or several at once. From a
//!   computer: `adb forward tcp:0 localabstract:thespade`, which answers with a port of the computer.
//! - The app for iPhone and iPad does so at the port that the variable [`PORT`] names. In the simulator the app is a program of the Mac, so this
//!   is a port of the Mac: `SIMCTL_CHILD_THESPADE_PORT=4711 xcrun simctl launch booted thespade.adventures`. It has no `exit`.
//!
//! [`State`] says what `state()` contains. It is taken a few times per second, so wait until something is true instead of looking once.
//!
//! Every command is an object with one entry. The answer is `{"ok":true, ...}` or `{"ok":false,"error":"..."}`.
//!
//! | Command | Effect |
//! |---|---|
//! | `{"project":[x,y,z]}` | `"at":[x,y]` is where this point of the forest is on the canvas, in pixels as pointer events count them, or `null` if it is not in the picture |
//! | `{"teleport":[x,y,z]}` | The hero stands there (soles) |
//! | `{"strike":30}` | The nearest enemy takes this damage |
//! | `{"hurt":30}` | The hero takes this damage |
//! | `{"level":3}` | The hero has this level (1 to 20), as if he had just reached it. Who comes in an ambush depends on it |
//! | `{"summon":["troll_di_fango",8]}` | This enemy appears so many metres before the hero, on the ground of the forest, and hunts him |
//! | `{"slow":3}` | No frame moves the game on by more than so many milliseconds, for pictures of a quick moment. `0`: as always |
//! | `{"measure":15}` | Measures the frames of the next 15 seconds; then `state().measured` has the result. `0` ends it with the next frame |
//! | `{"frames":true}` | `"frames":[...]` are the times between the frames since the last such command, in milliseconds. `false` stops counting |
//! | `{"holes":[[0,360,52,412]]}` | The screen has holes there, as phones have for the camera: left, top, right and bottom in pixels as pointer events count them. `[]`: none |
//! | `{"state":true}` | Desktop: `"state"` is what `state()` returns in the browser |
//! | `{"key":["Enter",true]}` | Desktop: presses (`true`) or releases a key, by the names of `KeyboardEvent.code` |
//! | `{"pointer":[x,y]}` | Desktop: moves the pointer |
//! | `{"button":["left",true]}` | Desktop: presses or releases a button (`left`, `right`) |
//! | `{"wheel":1.0}` | Desktop: turns the wheel; positive is away from the player |
//! | `{"touch":[1,"start",x,y]}` | Desktop: finger 1 touches the screen there. Then `move`, and at last `end` or `cancel` |
//! | `{"picture":"file.png"}` | Desktop: saves what the window shows |
//! | `{"exit":true}` | Desktop: ends the program |

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bevy::prelude::*;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy::window::PrimaryWindow;
use serde::{Deserialize, Serialize};
use ts_contracts::{
    Act, AppState, Body, Detail, Enemy, Energy, Game, Harm, Hero, ImageSize, Journey, LONGEST_FRAME, Life, Loading,
    MainAction, MainCamera, Options, Pad, Person, Phase, Realm, Recharge, SavedGame, Saving, Strike, Target, Vines,
    Way,
};
use ts_core::{EnemyKind, Progress, Settings};

use crate::clock::{self, Spent};
use crate::hole::{Hidden, Holes};

/// Frames between two looks at the game.
const LOOK_EVERY: u32 = 3;
/// The last level of `ts_rules`.
const HIGHEST: u32 = 20;
/// Only the vines around the hero are listed.
const VINES: usize = 12;

#[derive(Serialize, Clone, Debug, Default)]
pub struct State {
    /// The first complete picture has been shown.
    pub is_ready: bool,
    /// Why the game cannot go on.
    pub failure: Option<String>,
    pub frame: u64,
    /// `Loading`, `Title`, `MainMenu`, `CharacterSelect` or `InGame`.
    pub screen: String,
    /// `Running`, `Paused`, `Talking`, `Fallen` or `Won`, only in the game.
    pub phase: Option<String>,
    /// From 0 to 1.
    pub loading: f32,
    /// Size of the canvas in pixels as pointer events count them.
    pub size: [f32; 2],
    pub hero: Option<HeroState>,
    /// What Enter does: `Attack`, `Grab(3)`, `LetGo`, `TakeSeed(1)`, `Rekindle` or `Talk(Mirta)`.
    pub action: String,
    /// Index in `enemies`.
    pub target: Option<usize>,
    pub enemies: Vec<EnemyState>,
    /// Who is in the village.
    pub people: Vec<PersonState>,
    /// The nearest ones.
    pub vines: Vec<VineState>,
    pub places: Option<PlacesState>,
    /// The running game, up to date after each save.
    pub game: Option<Progress>,
    /// What *Continua* would load.
    pub saved: Option<Progress>,
    /// `Idle`, `Busy`, `Failed(Server)` or another cause, or `Conflict`.
    pub saving: String,
    pub settings: Settings,
    /// Factor of the distances at which the forest becomes simpler.
    pub reach: f32,
    /// Pixels of the 3D image, or nothing before there is one.
    pub pixels: Option<[u32; 2]>,
    /// Every text that can be seen, with its middle and its size on the canvas: click there to press a button.
    pub texts: Vec<TextState>,
    /// The buttons for fingers that can be seen.
    pub pads: Vec<PadState>,
    /// Metres that are left of the way that the hero goes by himself, or nothing if the player leads him.
    pub journey: Option<f32>,
    /// The holes of the screen: left, top, right and bottom, as `size` counts.
    pub holes: Vec<[f32; 4]>,
    /// What the player should read or press and lies under one of them.
    pub hidden: Vec<String>,
    pub measured: Option<Measured>,
}

#[derive(Serialize, Clone, Debug)]
pub struct HeroState {
    pub id: String,
    pub weapon: u8,
    /// The soles.
    pub at: [f32; 3],
    /// Metres from the ground of the forest up to the soles.
    pub height: f32,
    pub yaw: f32,
    /// Metres per second.
    pub velocity: [f32; 3],
    pub is_on_ground: bool,
    /// `Free`, `Vine(3)`, `Climb(7, 1.5)` or `Dash`.
    pub way: String,
    /// `Attack(0)`, `Cast(1)`, `Dodge` ... or `None`.
    pub deed: String,
    /// Now and full.
    pub life: [f32; 2],
    pub energy: [f32; 2],
    /// Seconds until each power can be cast.
    pub recharge: [f32; 2],
}

#[derive(Serialize, Clone, Debug)]
pub struct EnemyState {
    pub kind: String,
    pub at: [f32; 3],
    pub life: [f32; 2],
    pub deed: String,
    /// Metres from the hero.
    pub distance: f32,
}

#[derive(Serialize, Clone, Debug)]
pub struct PersonState {
    pub id: String,
    pub at: [f32; 3],
}

#[derive(Serialize, Clone, Debug)]
pub struct VineState {
    pub index: usize,
    pub anchor: [f32; 3],
    pub tip: [f32; 3],
    pub is_ladder: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct PlacesState {
    pub start: [f32; 3],
    pub seeds: Vec<[f32; 3]>,
    pub heart: [f32; 3],
    pub altars: Vec<[f32; 3]>,
}

#[derive(Serialize, Clone, Debug)]
pub struct TextState {
    pub text: String,
    pub at: [f32; 2],
    pub size: [f32; 2],
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PadState {
    /// The key that does the same, by its name in `KeyboardEvent.code`.
    pub key: String,
    /// Its middle.
    pub at: [f32; 2],
    /// How wide it is.
    pub size: f32,
}

/// Times between frames, in milliseconds, and where they were spent.
#[derive(Serialize, Clone, Copy, Debug)]
pub struct Measured {
    pub frames: usize,
    pub mean: f32,
    pub p95: f32,
    pub p99: f32,
    pub longest: f32,
    pub spent: Spent,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Command {
    Project([f32; 3]),
    Teleport([f32; 3]),
    Strike(f32),
    Hurt(f32),
    Level(u32),
    Summon(EnemyKind, f32),
    Slow(f32),
    Measure(f32),
    Frames(bool),
    Holes(Vec<[f32; 4]>),
    State(bool),
    Key(String, bool),
    Pointer([f32; 2]),
    Button(String, bool),
    Wheel(f32),
    Touch(u64, Finger, f32, f32),
    Picture(String),
    Exit(bool),
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Finger {
    Start,
    Move,
    End,
    Cancel,
}

/// What the outside and the game leave for each other.
struct Exchange {
    state: Option<State>,
    is_ready: bool,
    failure: Option<String>,
    orders: Vec<Command>,
    /// Milliseconds between the frames, as long as somebody wants to know them.
    frames: Option<Vec<f32>>,
    /// Clip space from world space, and the size of the canvas.
    view: Option<(Mat4, Vec2)>,
}

static EXCHANGE: Mutex<Exchange> = Mutex::new(Exchange {
    state: None,
    is_ready: false,
    failure: None,
    orders: Vec::new(),
    frames: None,
    view: None,
});

fn exchange() -> MutexGuard<'static, Exchange> {
    EXCHANGE.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(target_arch = "wasm32")]
pub fn state() -> String {
    serde_json::to_string(&current()).unwrap_or_default()
}

fn current() -> State {
    let exchange = exchange();
    let mut state = exchange.state.clone().unwrap_or_default();
    state.is_ready = exchange.is_ready;
    state.failure.clone_from(&exchange.failure);
    state
}

#[cfg(not(target_arch = "wasm32"))]
pub fn set_ready() {
    exchange().is_ready = true;
}

#[cfg(not(target_arch = "wasm32"))]
pub fn set_failure(message: &str) {
    exchange().failure.get_or_insert_with(|| message.to_owned());
}

pub fn command(json: &str) -> String {
    let answer = match serde_json::from_str(json) {
        Ok(Command::Project(point)) => {
            let at = exchange()
                .view
                .and_then(|(clip_from_world, size)| project(clip_from_world, size, point.into()));
            serde_json::json!({ "ok": true, "at": at.map(|at| at.to_array()) })
        }
        Ok(Command::Frames(goes_on)) => {
            let next = goes_on.then(|| Vec::with_capacity(20_000));
            let frames = std::mem::replace(&mut exchange().frames, next).unwrap_or_default();
            serde_json::json!({ "ok": true, "frames": frames })
        }
        Ok(Command::State(_)) => serde_json::json!({ "ok": true, "state": current() }),
        Ok(order) => {
            exchange().orders.push(order);
            serde_json::json!({ "ok": true })
        }
        Err(error) => serde_json::json!({ "ok": false, "error": error.to_string() }),
    };
    answer.to_string()
}

/// Place of a point on the canvas, from its top left corner.
fn project(clip_from_world: Mat4, size: Vec2, point: Vec3) -> Option<Vec2> {
    let clip = clip_from_world * point.extend(1.0);
    let ndc = clip.truncate() / clip.w;
    let is_visible = clip.w > 0.0 && ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0;
    is_visible.then(|| Vec2::new(ndc.x + 1.0, 1.0 - ndc.y) * 0.5 * size)
}

pub struct HooksPlugin;

/// Lets an enemy appear with its soles there. It looks along the last vector and hunts the hero. This crate knows none of the parts of the
/// game, so `thespade` hands it over.
#[derive(Resource, Clone, Copy)]
pub struct Summon(pub fn(&mut World, EnemyKind, Vec3, Vec3) -> Entity);

#[derive(Resource, Default)]
struct Measurement {
    seconds_left: f32,
    times: Vec<f32>,
    result: Option<Measured>,
}

impl Plugin for HooksPlugin {
    fn build(&self, app: &mut App) {
        clock::build(app);
        app.init_resource::<Measurement>()
            .add_systems(First, (measure, obey).chain())
            .add_systems(Last, look);
    }
}

fn measure(time: Res<Time<Real>>, mut measurement: ResMut<Measurement>) {
    if let Some(frames) = &mut exchange().frames {
        frames.push((time.delta_secs() * 1e5).round() / 100.0);
    }
    if measurement.seconds_left <= 0.0 {
        return;
    }
    measurement.seconds_left -= time.delta_secs();
    measurement.times.push(time.delta_secs() * 1000.0);
    if measurement.seconds_left <= 0.0 {
        let mut times = std::mem::take(&mut measurement.times);
        times.sort_unstable_by(f32::total_cmp);
        measurement.result = summary(&times, clock::result());
    }
}

/// `times` are sorted.
fn summary(times: &[f32], spent: Spent) -> Option<Measured> {
    let share = |share: f32| times[((times.len() - 1) as f32 * share).round() as usize];
    Some(Measured {
        frames: times.len(),
        mean: times.iter().sum::<f32>() / times.len() as f32,
        p95: share(0.95),
        p99: share(0.99),
        longest: *times.last()?,
        spent,
    })
}

fn obey(world: &mut World) {
    let orders = std::mem::take(&mut exchange().orders);
    for order in orders {
        carry_out(world, order);
    }
}

fn carry_out(world: &mut World, order: Command) {
    match order {
        Command::Teleport(at) => {
            let mut heroes = world.query_filtered::<&mut Body, With<Hero>>();
            for mut body in heroes.iter_mut(world) {
                let yaw = body.yaw;
                body.teleport(at.into(), yaw);
            }
        }
        Command::Strike(damage) => {
            let hero = place_of_hero(world).unwrap_or_default();
            let mut enemies = world.query_filtered::<(Entity, &Body), (With<Enemy>, With<Life>)>();
            let distance = |body: &Body| body.mover.feet.distance_squared(hero);
            let nearest = enemies
                .iter(world)
                .min_by(|a, b| distance(a.1).total_cmp(&distance(b.1)));
            let nearest = nearest.map(|(enemy, body)| (enemy, body.mover.feet));
            strike(world, nearest, damage);
        }
        Command::Hurt(damage) => {
            let mut heroes = world.query_filtered::<(Entity, &Body), With<Hero>>();
            let hero = heroes.iter(world).next().map(|(hero, body)| (hero, body.mover.feet));
            strike(world, hero, damage);
        }
        Command::Level(level) => match world.get_resource_mut::<Game>() {
            Some(mut game) => (game.0.level, game.0.experience) = (level.clamp(1, HIGHEST), 0),
            None => warn!("no game is running"),
        },
        Command::Summon(kind, far) => summon(world, kind, far),
        Command::Slow(milliseconds) => {
            let longest = match milliseconds {
                0.0 => LONGEST_FRAME,
                longest => Duration::from_secs_f32(longest.max(0.1) / 1000.0),
            };
            world.resource_mut::<Time<Virtual>>().set_max_delta(longest);
        }
        // A result only comes from frames that have been counted.
        Command::Measure(seconds) if seconds <= 0.0 => {
            let mut measurement = world.resource_mut::<Measurement>();
            if measurement.seconds_left > 0.0 {
                measurement.seconds_left = f32::MIN_POSITIVE;
            }
        }
        Command::Measure(seconds) => {
            clock::restart();
            world.insert_resource(Measurement {
                seconds_left: seconds,
                times: Vec::with_capacity(20_000),
                result: None,
            });
        }
        Command::Holes(holes) => {
            let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
            let scale = windows.iter(world).next().map_or(1.0, Window::scale_factor);
            let hole = |hole: [f32; 4]| {
                let [left, top, right, bottom] = hole.map(|at| at * scale);
                Rect::new(left, top, right, bottom)
            };
            world.insert_resource(Holes(holes.into_iter().map(hole).collect()));
        }
        #[cfg(not(target_arch = "wasm32"))]
        order => desktop::obey(world, order),
        #[cfg(target_arch = "wasm32")]
        order => warn!("only for the desktop program: {order:?}"),
    }
}

fn place_of_hero(world: &mut World) -> Option<Vec3> {
    world
        .query_filtered::<&Body, With<Hero>>()
        .iter(world)
        .next()
        .map(|body| body.mover.feet)
}

fn summon(world: &mut World, kind: EnemyKind, far: f32) {
    let mut heroes = world.query_filtered::<&Body, With<Hero>>();
    let hero = heroes.iter(world).next().map(|body| (body.mover.feet, body.forward()));
    let (Some((feet, forward)), Some(realm), Some(&Summon(summon))) =
        (hero, world.get_resource::<Realm>(), world.get_resource::<Summon>())
    else {
        return warn!("no game is running");
    };
    let at = feet + forward * far;
    let at = at.with_y(realm.solids.ground(at.x, at.z));
    summon(world, kind, at, -forward);
}

fn strike(world: &mut World, to: Option<(Entity, Vec3)>, damage: f32) {
    let Some((to, at)) = to else {
        return warn!("nobody to strike");
    };
    world.write_message(Strike {
        to,
        by: None,
        damage,
        harm: Harm::Blunt,
        at: at + Vec3::Y,
        push: Vec3::ZERO,
        stun: 0.0,
    });
}

/// Everything that is looked at. All of it may be missing, because the parts of the game come and go.
#[derive(bevy::ecs::system::SystemParam)]
struct Sight<'w, 's> {
    screen: Res<'w, State_<AppState>>,
    phase: Option<Res<'w, State_<Phase>>>,
    loading: Res<'w, Loading>,
    action: Res<'w, MainAction>,
    target: Res<'w, Target>,
    vines: Res<'w, Vines>,
    detail: Res<'w, Detail>,
    image: Option<Res<'w, ImageSize>>,
    realm: Option<Res<'w, Realm>>,
    game: Option<Res<'w, Game>>,
    saved: Res<'w, SavedGame>,
    saving: Res<'w, Saving>,
    options: Res<'w, Options>,
    journey: Res<'w, Journey>,
    measurement: Res<'w, Measurement>,
    window: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    camera: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<MainCamera>>,
    heroes: Query<
        'w,
        's,
        (
            &'static Hero,
            &'static Body,
            Option<&'static Way>,
            &'static Act,
            Option<&'static Life>,
            Option<&'static Energy>,
            Option<&'static Recharge>,
        ),
    >,
    enemies: Query<'w, 's, (Entity, &'static Enemy, &'static Body, &'static Act, &'static Life)>,
    people: Query<'w, 's, (&'static Person, &'static Transform)>,
    texts: Query<
        'w,
        's,
        (
            &'static Text,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static InheritedVisibility,
        ),
    >,
    pads: Query<
        'w,
        's,
        (
            &'static Pad,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static InheritedVisibility,
        ),
    >,
    hidden: Hidden<'w, 's>,
}

type State_<S> = bevy::state::state::State<S>;

fn look(mut frame: Local<u64>, mut wait: Local<u32>, sight: Sight) {
    *frame += 1;
    *wait += 1;
    if *wait < LOOK_EVERY {
        return;
    }
    *wait = 0;
    let size = sight
        .window
        .iter()
        .next()
        .map_or(Vec2::ZERO, |window| Vec2::new(window.width(), window.height()));
    let view = sight
        .camera
        .iter()
        .next()
        .map(|(camera, place)| (camera.clip_from_view() * place.affine().inverse(), size));
    let mut state = describe(&sight);
    state.frame = *frame;
    state.size = size.to_array();
    let mut exchange = exchange();
    exchange.state = Some(state);
    exchange.view = view;
}

fn describe(sight: &Sight) -> State {
    // Of the window alone: the factor of a node also holds the scale of the interface.
    let window = sight.window.iter().next();
    let per_pixel = window.map_or(1.0, |window| window.scale_factor().recip());
    let hero = sight.heroes.iter().next();
    let feet = hero.map(|(_, body, ..)| body.mover.feet);
    let mut enemies: Vec<(Entity, EnemyState)> = Vec::new();
    for (entity, enemy, body, act, life) in &sight.enemies {
        let at = body.mover.feet;
        let distance = feet.map_or(0.0, |feet| feet.distance(at));
        let life = [life.now, life.full];
        enemies.push((
            entity,
            EnemyState {
                kind: enemy.kind.key().into(),
                at: at.to_array(),
                life,
                deed: deed(act),
                distance,
            },
        ));
    }
    enemies.sort_by(|a, b| a.1.distance.total_cmp(&b.1.distance));
    let mut vines: Vec<(f32, VineState)> = Vec::new();
    for (index, vine) in sight.vines.0.iter().enumerate() {
        let distance = feet.map_or(0.0, |feet| feet.distance_squared(vine.tip));
        let state = VineState {
            index,
            anchor: vine.anchor.to_array(),
            tip: vine.tip.to_array(),
            is_ladder: vine.is_ladder,
        };
        vines.push((distance, state));
    }
    vines.sort_by(|a, b| a.0.total_cmp(&b.0));
    vines.truncate(VINES);
    State {
        screen: format!("{:?}", sight.screen.get()),
        phase: sight.phase.as_ref().map(|phase| format!("{:?}", phase.get())),
        loading: sight.loading.share(),
        hero: hero.map(|(hero, body, way, act, life, energy, recharge)| HeroState {
            id: hero.id.key().into(),
            weapon: hero.held,
            at: body.mover.feet.to_array(),
            height: sight.realm.as_ref().map_or(0.0, |realm| {
                let feet = body.mover.feet;
                feet.y - realm.solids.ground(feet.x, feet.z)
            }),
            yaw: body.yaw,
            velocity: body.mover.velocity.to_array(),
            is_on_ground: body.mover.ground.is_some(),
            way: way.map_or("Free".into(), |way| format!("{way:?}")),
            deed: deed(act),
            life: life.map_or([0.0; 2], |life| [life.now, life.full]),
            energy: energy.map_or([0.0; 2], |energy| [energy.now, energy.full]),
            recharge: recharge.map_or([0.0; 2], |recharge| recharge.left),
        }),
        action: format!("{:?}", *sight.action),
        target: sight
            .target
            .0
            .and_then(|target| enemies.iter().position(|(entity, _)| *entity == target)),
        enemies: enemies.into_iter().map(|(_, enemy)| enemy).collect(),
        people: sight
            .people
            .iter()
            .map(|(person, place)| PersonState {
                id: person.id.key().into(),
                at: place.translation.to_array(),
            })
            .collect(),
        vines: vines.into_iter().map(|(_, vine)| vine).collect(),
        places: sight.realm.as_ref().map(|realm| PlacesState {
            start: realm.places.start.to_array(),
            seeds: realm.places.seeds.iter().map(|seed| seed.to_array()).collect(),
            heart: realm.places.heart.to_array(),
            altars: realm.places.altars.iter().map(|altar| altar.to_array()).collect(),
        }),
        game: sight.game.as_ref().map(|game| game.0.clone()),
        saved: sight.saved.0.clone(),
        saving: format!("{:?}", *sight.saving),
        settings: sight.options.0.clone(),
        reach: sight.detail.reach,
        pixels: sight.image.as_ref().map(|image| image.0.to_array()),
        texts: sight
            .texts
            .iter()
            .filter_map(|text| visible_text(text, per_pixel))
            .collect(),
        pads: sight
            .pads
            .iter()
            .filter_map(|pad| visible_pad(pad, &sight.options.0, per_pixel))
            .collect(),
        journey: sight.journey.to.map(|_| sight.journey.metres),
        holes: window.map(|window| sight.hidden.holes(window)).unwrap_or_default(),
        hidden: window.map(|window| sight.hidden.names(window)).unwrap_or_default(),
        measured: sight.measurement.result,
        ..State::default()
    }
}

fn deed(act: &Act) -> String {
    act.deed.map_or("None".into(), |deed| format!("{deed:?}"))
}

fn visible_text(
    (text, node, place, visibility): (&Text, &ComputedNode, &UiGlobalTransform, &InheritedVisibility),
    per_pixel: f32,
) -> Option<TextState> {
    let size = node.size() * per_pixel;
    let is_shown = visibility.get() && size.min_element() > 0.0 && !text.0.trim().is_empty();
    is_shown.then(|| TextState {
        text: text.0.clone(),
        at: (place.translation * per_pixel).to_array(),
        size: size.to_array(),
    })
}

fn visible_pad(
    (pad, node, place, visibility): (&Pad, &ComputedNode, &UiGlobalTransform, &InheritedVisibility),
    settings: &Settings,
    per_pixel: f32,
) -> Option<PadState> {
    let size = node.size().x * per_pixel;
    (visibility.get() && size > 0.0).then(|| PadState {
        key: settings.code_of(pad.0).into(),
        at: (place.translation * per_pixel).to_array(),
        size,
    })
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
pub use desktop::listen_to_stdin;

#[cfg(target_os = "android")]
pub fn listen_to_socket() {
    if let Err(error) = desktop::listen_to(SOCKET) {
        error!("no script can play: {error}");
    }
}

/// Name of the socket on Android. It lies in no folder, so nobody needs a permission for it.
#[cfg(target_os = "android")]
const SOCKET: &str = "thespade";

/// Without the variable a person plays.
#[cfg(target_os = "ios")]
pub fn listen_to_port() {
    let port = std::env::var(PORT).ok().and_then(|port| port.parse().ok());
    if let Some(Err(error)) = port.map(desktop::listen_at) {
        error!("no script can play: {error}");
    }
}

/// The variable with the port for the app on iPhone and iPad. Only programs on the same device reach it.
#[cfg(target_os = "ios")]
const PORT: &str = "THESPADE_PORT";

/// Keys, pointer and fingers as the operating system would send them, for the desktop program and the apps.
#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::io::{BufRead, Write};

    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};
    use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
    use bevy::input::touch::{TouchInput, TouchPhase};
    use bevy::prelude::*;
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    use bevy::window::{CursorMoved, PrimaryWindow, WindowEvent};

    use super::{Command, Finger};

    /// Answers every line until whoever writes them is gone.
    fn talk(questions: impl BufRead, mut answers: impl Write) {
        for line in questions.lines().map_while(Result::ok) {
            let answer = writeln!(answers, "{}", super::command(&line));
            if answer.and_then(|()| answers.flush()).is_err() {
                break;
            }
        }
    }

    /// A socket without a file, which only Linux and Android have.
    #[cfg(any(target_os = "android", all(test, target_os = "linux")))]
    pub fn listen_to(name: &str) -> std::io::Result<()> {
        #[cfg(target_os = "android")]
        use std::os::android::net::SocketAddrExt;
        #[cfg(target_os = "linux")]
        use std::os::linux::net::SocketAddrExt;
        use std::os::unix::net::{SocketAddr, UnixListener};

        let listener = UnixListener::bind_addr(&SocketAddr::from_abstract_name(name)?)?;
        std::thread::spawn(move || {
            for guest in listener.incoming().flatten() {
                receive(guest.try_clone(), guest);
            }
        });
        Ok(())
    }

    /// A port of this device that nobody reaches from outside. The answer is its number: with 0 the system chooses one.
    #[cfg(any(target_os = "ios", test))]
    pub fn listen_at(port: u16) -> std::io::Result<u16> {
        use std::net::{Ipv4Addr, TcpListener};

        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let port = listener.local_addr()?.port();
        std::thread::spawn(move || {
            for guest in listener.incoming().flatten() {
                receive(guest.try_clone(), guest);
            }
        });
        Ok(port)
    }

    /// Every guest gets a thread, so several scripts may talk at once. Both ends belong to the same connection.
    #[cfg(any(target_os = "android", target_os = "ios", test))]
    fn receive(answers: std::io::Result<impl Write + Send + 'static>, questions: impl std::io::Read + Send + 'static) {
        if let Ok(answers) = answers {
            std::thread::spawn(|| talk(std::io::BufReader::new(questions), answers));
        }
    }

    /// Nothing is read unless the program was started with `--remote`: a terminal is no script.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub fn listen_to_stdin(_: &mut App) {
        if !std::env::args().any(|argument| argument == "--remote") {
            return;
        }
        std::thread::spawn(|| {
            talk(std::io::stdin().lock(), std::io::stdout());
            super::exchange().orders.push(Command::Exit(true));
        });
    }

    pub fn obey(world: &mut World, order: Command) {
        let mut windows = world.query_filtered::<Entity, With<PrimaryWindow>>();
        let Some(window) = windows.iter(world).next() else {
            return;
        };
        let state = |is_down| {
            if is_down {
                ButtonState::Pressed
            } else {
                ButtonState::Released
            }
        };
        match order {
            Command::Key(name, is_down) => match key(&name) {
                Some((key_code, logical_key)) => {
                    send(
                        world,
                        KeyboardInput {
                            key_code,
                            logical_key,
                            state: state(is_down),
                            text: None,
                            repeat: false,
                            window,
                        },
                    );
                }
                None => warn!("no such key: {name}"),
            },
            Command::Pointer([x, y]) => {
                let position = Vec2::new(x, y);
                if let Some(mut window) = world.get_mut::<Window>(window) {
                    window.set_cursor_position(Some(position));
                }
                send(
                    world,
                    CursorMoved {
                        window,
                        position,
                        delta: None,
                    },
                );
            }
            Command::Button(name, is_down) => {
                let button = if name == "right" {
                    MouseButton::Right
                } else {
                    MouseButton::Left
                };
                send(
                    world,
                    MouseButtonInput {
                        button,
                        state: state(is_down),
                        window,
                    },
                );
            }
            Command::Wheel(y) => {
                send(
                    world,
                    MouseWheel {
                        unit: MouseScrollUnit::Line,
                        x: 0.0,
                        y,
                        window,
                        phase: TouchPhase::Moved,
                    },
                );
            }
            Command::Touch(id, finger, x, y) => {
                let phase = match finger {
                    Finger::Start => TouchPhase::Started,
                    Finger::Move => TouchPhase::Moved,
                    Finger::End => TouchPhase::Ended,
                    Finger::Cancel => TouchPhase::Canceled,
                };
                send(
                    world,
                    TouchInput {
                        phase,
                        position: Vec2::new(x, y),
                        window,
                        force: None,
                        id,
                    },
                );
            }
            Command::Picture(path) => {
                world.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            }
            Command::Exit(_) => {
                world.write_message(AppExit::Success);
            }
            other => warn!("not an order: {other:?}"),
        }
    }

    /// The engine tells everything twice: by itself, and in the order in which it happened.
    fn send<M: Message + Clone + Into<WindowEvent>>(world: &mut World, message: M) {
        world.write_message::<WindowEvent>(message.clone().into());
        world.write_message(message);
    }

    fn key(name: &str) -> Option<(KeyCode, Key)> {
        let letter = |code, text: &str| (code, Key::Character(text.into()));
        Some(match name {
            "Enter" => (KeyCode::Enter, Key::Enter),
            "Tab" => (KeyCode::Tab, Key::Tab),
            "ShiftLeft" => (KeyCode::ShiftLeft, Key::Shift),
            "Space" => (KeyCode::Space, Key::Space),
            "Escape" => (KeyCode::Escape, Key::Escape),
            "ArrowUp" => (KeyCode::ArrowUp, Key::ArrowUp),
            "ArrowDown" => (KeyCode::ArrowDown, Key::ArrowDown),
            "ArrowLeft" => (KeyCode::ArrowLeft, Key::ArrowLeft),
            "ArrowRight" => (KeyCode::ArrowRight, Key::ArrowRight),
            // Those of the usual scheme, two that are free, and one that belongs to the browser.
            "KeyW" => letter(KeyCode::KeyW, "w"),
            "KeyA" => letter(KeyCode::KeyA, "a"),
            "KeyS" => letter(KeyCode::KeyS, "s"),
            "KeyD" => letter(KeyCode::KeyD, "d"),
            "KeyQ" => letter(KeyCode::KeyQ, "q"),
            "KeyE" => letter(KeyCode::KeyE, "e"),
            "KeyF" => letter(KeyCode::KeyF, "f"),
            "KeyG" => letter(KeyCode::KeyG, "g"),
            "KeyH" => letter(KeyCode::KeyH, "h"),
            "KeyM" => letter(KeyCode::KeyM, "m"),
            "KeyC" => letter(KeyCode::KeyC, "c"),
            "KeyP" => letter(KeyCode::KeyP, "p"),
            "KeyJ" => letter(KeyCode::KeyJ, "j"),
            "KeyL" => letter(KeyCode::KeyL, "l"),
            "Digit1" => letter(KeyCode::Digit1, "1"),
            "Digit2" => letter(KeyCode::Digit2, "2"),
            "F5" => (KeyCode::F5, Key::F5),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_read_as_documented() {
        let read = |json: &str| serde_json::from_str::<Command>(json).ok();
        assert_eq!(read(r#"{"project":[1,2,3]}"#), Some(Command::Project([1.0, 2.0, 3.0])));
        assert_eq!(
            read(r#"{"key":["Enter",true]}"#),
            Some(Command::Key("Enter".into(), true))
        );
        assert_eq!(read(r#"{"strike":30}"#), Some(Command::Strike(30.0)));
        for (word, finger) in [
            ("start", Finger::Start),
            ("move", Finger::Move),
            ("end", Finger::End),
            ("cancel", Finger::Cancel),
        ] {
            assert_eq!(
                read(&format!(r#"{{"touch":[1,"{word}",120.5,40]}}"#)),
                Some(Command::Touch(1, finger, 120.5, 40.0))
            );
        }
        assert_eq!(read(r#"{"exit":true}"#), Some(Command::Exit(true)));
        let holes = Command::Holes(vec![[0.0, 360.0, 52.0, 412.0]]);
        assert_eq!(read(r#"{"holes":[[0,360,52,412]]}"#), Some(holes));
        let troll = Command::Summon(EnemyKind::TrollDiFango, 8.0);
        assert_eq!(read(r#"{"summon":["troll_di_fango",8]}"#), Some(troll));
        assert!(command(r#"{"summon":["drago",8]}"#).contains("\"ok\":false"));
        assert!(command(r#"{"fly":1}"#).contains("\"ok\":false"));
    }

    #[test]
    fn a_script_gives_the_hero_a_level() {
        let mut world = World::new();
        let mut progress = Progress::new(ts_core::HeroId::Toro, ts_core::Difficulty::Medio, 1);
        progress.experience = 7;
        world.insert_resource(Game(progress));
        for (asked, level) in [(3, 3), (0, 1), (99, HIGHEST)] {
            carry_out(&mut world, Command::Level(asked));
            let game = &world.resource::<Game>().0;
            assert_eq!((game.level, game.experience), (level, 0));
        }
    }

    #[test]
    fn a_script_hears_where_the_buttons_are_and_which_key_does_the_same() {
        use ts_core::{Bound, Control};

        let mut settings = Settings::default();
        let key = Bound {
            code: "KeyK".into(),
            label: "K".into(),
        };
        settings.bind(Control::Cura, key);
        // Three pixels of the screen are one of the window.
        let node = ComputedNode {
            size: Vec2::splat(180.0),
            ..default()
        };
        let place = UiGlobalTransform::from_translation(Vec2::new(2400.0, 900.0));
        let look = |control, visibility: &InheritedVisibility| {
            visible_pad((&Pad(control), &node, &place, visibility), &settings, 1.0 / 3.0)
        };
        for (control, key) in [(Control::Cura, "KeyK"), (Control::Azione, "Enter")] {
            let pad = look(control, &InheritedVisibility::VISIBLE).expect("a button");
            assert_eq!(pad.key, key);
            assert!(
                (Vec2::from(pad.at) - Vec2::new(800.0, 300.0)).length() < 0.01,
                "{pad:?}"
            );
            assert!((pad.size - 60.0).abs() < 0.01, "{pad:?}");
        }
        assert_eq!(look(Control::Cura, &InheritedVisibility::HIDDEN), None);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_finger_of_a_script_is_one_for_the_engine() {
        use bevy::input::touch::{TouchInput, TouchPhase};
        use bevy::window::WindowEvent;

        let mut world = World::new();
        world.init_resource::<Messages<TouchInput>>();
        world.init_resource::<Messages<WindowEvent>>();
        let window = world.spawn((Window::default(), PrimaryWindow)).id();
        desktop::obey(&mut world, Command::Touch(3, Finger::Start, 12.0, 34.0));
        desktop::obey(&mut world, Command::Touch(3, Finger::End, 56.0, 78.0));
        let touch = |phase, x, y| TouchInput {
            phase,
            position: Vec2::new(x, y),
            window,
            force: None,
            id: 3,
        };
        let expected = [
            touch(TouchPhase::Started, 12.0, 34.0),
            touch(TouchPhase::Ended, 56.0, 78.0),
        ];
        let told: Vec<_> = world.resource_mut::<Messages<TouchInput>>().drain().collect();
        assert_eq!(told, expected);
        // `ts_input` reads everything in the order in which it has happened.
        let told: Vec<_> = world.resource_mut::<Messages<WindowEvent>>().drain().collect();
        assert_eq!(told, expected.map(WindowEvent::from));
    }

    /// As in the simulator for iPhone and iPad: a second script comes while the first one is still there.
    #[test]
    fn several_scripts_talk_at_one_port() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::{Ipv4Addr, TcpStream};

        let port = desktop::listen_at(0).expect("some port is free");
        let guests = [(), ()].map(|()| TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("somebody listens"));
        for mut script in guests {
            script.write_all(b"{\"state\":true}\n{\"fly\":1}\n").expect("it hears");
            let mut answers = BufReader::new(script).lines().map_while(Result::ok);
            assert!(answers.next().is_some_and(|answer| answer.contains("\"is_ready\"")));
            assert!(answers.next().is_some_and(|answer| answer.contains("\"ok\":false")));
        }
        assert!(desktop::listen_at(port).is_err(), "nobody else gets this port");
    }

    /// As on Android, where a script comes and goes and the app stays.
    #[cfg(target_os = "linux")]
    #[test]
    fn scripts_come_and_go_at_the_socket() {
        use std::io::{BufRead, BufReader, Write};
        use std::os::linux::net::SocketAddrExt;
        use std::os::unix::net::{SocketAddr, UnixStream};

        let name = format!("thespade-test-{}", std::process::id());
        desktop::listen_to(&name).expect("nobody else has this name");
        for _ in 0..2 {
            let address = SocketAddr::from_abstract_name(&name).expect("a short name");
            let mut script = UnixStream::connect_addr(&address).expect("somebody listens");
            script.write_all(b"{\"state\":true}\n{\"fly\":1}\n").expect("it hears");
            let mut answers = BufReader::new(script).lines().map_while(Result::ok);
            assert!(answers.next().is_some_and(|answer| answer.contains("\"is_ready\"")));
            assert!(answers.next().is_some_and(|answer| answer.contains("\"ok\":false")));
        }
    }

    #[test]
    fn points_are_projected_from_the_top_left() {
        let view = bevy::math::proj::perspective_infinite_reverse(1.0, 2.0, 0.1);
        let size = Vec2::new(200.0, 100.0);
        assert_eq!(
            project(view, size, Vec3::new(0.0, 0.0, -5.0)),
            Some(Vec2::new(100.0, 50.0))
        );
        let above = project(view, size, Vec3::new(1.0, 1.0, -5.0));
        assert!(above.is_some_and(|at| at.x > 100.0 && at.y < 50.0), "{above:?}");
        assert_eq!(project(view, size, Vec3::new(0.0, 0.0, 5.0)), None, "behind the camera");
    }

    #[test]
    fn a_measurement_is_summed_up() {
        let times: Vec<f32> = (1..=101).map(|time| time as f32).collect();
        let summary = summary(&times, Spent::default()).expect("there are frames");
        assert_eq!(
            (summary.frames, summary.mean, summary.p95, summary.longest),
            (101, 51.0, 96.0, 101.0)
        );
    }
}
