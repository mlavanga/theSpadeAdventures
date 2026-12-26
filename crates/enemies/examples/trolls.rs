//! Pictures of the Troll delle Radici as its code makes it now, baked or not: `cargo run -p ts_enemies --example trolls -- [part of a name ...]`.
//!
//! Without a name it takes all of them. They go to `artifacts/trolls`, or where `PICTURES` says. First come poses on a treadmill, each from
//! several sides, next to the Troll di Fango as well. Then he comes out of the ground and fights a hero whom nothing touches.

use std::sync::Mutex;

use bevy::prelude::*;
use ts_ai::{Form, Mood, species};
use ts_collision::STEP_SECONDS;
use ts_contracts::{Act, Deed, Hero, SimSet};
use ts_contracts::{AppState, Conditions, Course, Game, MainCamera, Realm, Stage};
use ts_core::{Difficulty, EnemyKind, HeroId};
use ts_enemies::rig::{Motion, Now, Signs};
use ts_enemies::{EnemiesPlugin, kinds};

#[path = "../src/kinds/roots.rs"]
mod roots;
#[path = "../src/stand_in.rs"]
mod stand_in;
#[path = "../src/kinds/troll_frame.rs"]
mod troll_frame;

const KIND: EnemyKind = EnemyKind::TrollDelleRadici;
/// The eruption and the sweep.
const ERUPTS: u8 = 0;
const SWEEPS: u8 = 1;

/// What a troll on the treadmill does, by the seconds since it began: mood, share of it, and its speed ahead.
type Script = fn(f32) -> (Mood, f32, f32);
static SCRIPT: Mutex<(Script, f32)> = Mutex::new((|_| (Mood::Guard, 0.0, 0.0), 0.0));

/// The real movements, but it does what the script says.
struct Puppet {
    kind: EnemyKind,
    motion: Box<dyn Motion>,
    place: Vec3,
    seconds: f32,
    /// The last attack, for a recovery after a blow that has met nobody.
    last: Option<u8>,
}

fn movements(kind: EnemyKind) -> Box<dyn Motion> {
    if kind == KIND {
        Box::new(roots::Roots::default())
    } else {
        kinds::motion(kind)
    }
}

impl Puppet {
    fn new(kind: EnemyKind) -> Self {
        Self {
            kind,
            motion: movements(kind),
            place: Vec3::ZERO,
            seconds: 0.0,
            last: None,
        }
    }
}

impl Motion for Puppet {
    fn bones(&self) -> usize {
        self.motion.bones()
    }

    fn pose(&mut self, now: &Now, bones: &mut [Transform]) -> Signs {
        let Ok(mut script) = SCRIPT.lock() else {
            return Signs::default();
        };
        if script.1 < self.seconds {
            *self = Self::new(self.kind);
        }
        // Two of them share one script, and only one winds it on.
        if self.kind == KIND {
            script.1 += now.delta;
        }
        self.seconds = script.1;
        let (mood, share, speed) = (script.0)(script.1);
        // `Roar(2)` stands for a shock while his arms are stuck.
        let (mood, is_stunned) = match mood {
            Mood::Roar(2) => (Mood::Recover, true),
            mood => (mood, mood == Mood::Roar(0)),
        };
        let velocity = Vec3::NEG_Z * speed;
        self.place += velocity * now.delta;
        let index = match mood {
            Mood::Windup(index) | Mood::Strike(index) => Some(index),
            Mood::Recover => self.last,
            _ => None,
        };
        self.last = index;
        let is_down = matches!(mood, Mood::Roar(1));
        let now = Now {
            place: Transform::from_translation(self.place),
            velocity,
            is_grounded: true,
            mood,
            share,
            attack: index.map(|index| (index, &species(self.kind).attacks[usize::from(index)])),
            hurt: if mood == Mood::Reel {
                (1.0 - 3.5 * share).max(0.0)
            } else {
                0.0
            },
            blow: vec3(0.8, 0.0, 0.6),
            is_stunned,
            down: is_down.then_some(share),
            prey: Some(vec3(0.6, 0.0, -5.0)),
            solids: None,
            ..*now
        };
        self.motion.pose(&now, bones)
    }
}

fn folder() -> String {
    std::env::var("PICTURES").unwrap_or_else(|_| "artifacts/trolls".to_owned())
}

/// Seconds after the start for the poses before a blow.
const READY: f32 = 0.5;

/// An attack from its warning to the end of the recovery, as if it had met nobody.
fn blow(index: u8, seconds: f32) -> (Mood, f32, f32) {
    let attack = &species(KIND).attacks[usize::from(index)];
    let after = seconds - READY;
    if after < 0.0 {
        (Mood::Chase, 0.0, 1.5)
    } else if after < attack.warning {
        (Mood::Windup(index), after / attack.warning, 0.0)
    } else if after < attack.warning + attack.lasts {
        (Mood::Strike(index), (after - attack.warning) / attack.lasts, 0.0)
    } else {
        let open = attack.recovery.max(attack.exposes);
        let share = (after - attack.warning - attack.lasts) / open;
        if share < 1.0 {
            (Mood::Recover, share, 0.0)
        } else {
            (Mood::Guard, 0.0, 0.0)
        }
    }
}

/// An eruption that has met nobody, and while he pulls for the second time a blow stuns him for 0.4 s.
fn shocked(seconds: f32) -> (Mood, f32, f32) {
    match blow(ERUPTS, seconds) {
        (Mood::Recover, share, speed) if (2.80..3.20).contains(&seconds) => (Mood::Roar(2), share, speed),
        now => now,
    }
}

/// Name, what it does, when the pictures are taken, and from which sides: angle from the front, metres, metres above the ground.
type Sheet = (&'static str, Script, &'static [f32], &'static [(f32, f32, f32)]);

const AROUND: &[(f32, f32, f32)] = &[(0.55, 4.0, 1.7), (-1.45, 4.0, 1.6), (2.7, 4.0, 2.1)];
const ASIDE: &[(f32, f32, f32)] = &[(-1.2, 4.6, 1.6)];
const FAR: &[(f32, f32, f32)] = &[(0.55, 12.0, 2.4), (-1.45, 12.0, 2.4), (2.7, 12.0, 2.4)];
const SHEETS: &[Sheet] = &[
    ("stands", |_| (Mood::Guard, 0.0, 0.0), &[1.0], AROUND),
    ("far", |_| (Mood::Chase, 0.0, 3.4), &[1.6], FAR),
    (
        "face",
        |_| (Mood::Guard, 0.0, 0.0),
        &[1.0],
        &[(0.0, 1.7, 2.0), (-0.7, 1.7, 2.0), (-1.5, 1.9, 2.0), (3.1, 2.4, 2.3)],
    ),
    (
        "claws",
        |_| (Mood::Guard, 0.0, 0.0),
        &[1.0],
        &[(-0.6, 2.1, 1.0), (-0.3, 2.1, 0.4)],
    ),
    (
        "walks",
        |_| (Mood::Chase, 0.0, 3.4),
        &[1.5, 1.6, 1.7, 1.8, 1.9, 2.0],
        ASIDE,
    ),
    (
        "erupts",
        |seconds| blow(ERUPTS, seconds),
        &[0.75, 1.0, 1.25, 1.40, 1.47, 1.54, 1.65, 2.0],
        ASIDE,
    ),
    (
        "stuck",
        |seconds| blow(ERUPTS, seconds),
        &[2.35, 2.5, 2.85, 3.2, 3.42, 3.6],
        ASIDE,
    ),
    ("shocked", shocked, &[2.77, 2.84, 2.92, 3.10, 3.24, 3.60], ASIDE),
    ("shocked-around", shocked, &[2.86, 3.15], AROUND),
    ("shocked-far", shocked, &[3.15], FAR),
    ("raised", |seconds| blow(ERUPTS, seconds), &[1.2], AROUND),
    ("rammed", |seconds| blow(ERUPTS, seconds), &[1.9], AROUND),
    ("rammed-far", |seconds| blow(ERUPTS, seconds), &[1.9], FAR),
    (
        "sweeps",
        |seconds| blow(SWEEPS, seconds),
        &[0.8, 1.2, 1.36, 1.43, 1.50, 1.55, 1.62, 1.72, 1.85, 2.0],
        &[(-1.0, 6.0, 2.2)],
    ),
    (
        "swept",
        |seconds| blow(SWEEPS, seconds),
        &[1.55],
        &[(0.55, 6.0, 1.9), (-1.45, 5.0, 1.8), (2.7, 5.0, 2.4)],
    ),
    (
        "reels",
        |seconds| {
            if seconds < 0.5 {
                (Mood::Chase, 0.0, 0.0)
            } else {
                (Mood::Reel, (seconds - 0.5) / 0.45, 0.0)
            }
        },
        &[0.68],
        ASIDE,
    ),
    ("dazed", |_| (Mood::Roar(0), 0.0, 0.0), &[1.0], ASIDE),
    // `Roar(1)` stands for its fall here: the share of it are the seconds since then.
    (
        "falls",
        |seconds| {
            if seconds < 0.5 {
                (Mood::Chase, 0.0, 2.0)
            } else {
                (Mood::Roar(1), seconds - 0.5, 0.0)
            }
        },
        &[0.8, 1.1, 1.3, 1.6],
        &[(-1.2, 5.0, 1.8)],
    ),
    ("lies", |seconds| (Mood::Roar(1), seconds, 0.0), &[1.8], AROUND),
    ("lies-far", |seconds| (Mood::Roar(1), seconds, 0.0), &[1.8], FAR),
];

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let is_wanted = |name: &str| wanted.is_empty() || wanted.iter().any(|part| name.contains(part.as_str()));
    let model = roots::model();
    println!(
        "{} triangles, {} points",
        model.shape.triangles.len(),
        model.shape.points.len()
    );
    if SHEETS.iter().any(|sheet| is_wanted(sheet.0)) {
        treadmill(&is_wanted);
    }
    if is_wanted("family") {
        family();
    }
    for (far, turn) in [(4.5, -1.1), (12.0, -0.8)] {
        let name = format!("fight-{far:.0}m");
        if is_wanted(&name) {
            fight(&name, far, turn, None);
        }
    }
    if is_wanted("rise-shocked") {
        fight("rise-shocked", 4.5, -1.1, Some(0.4));
    }
}

/// The stand-in lets only what it knows run out.
fn run_out(mut all: Query<&mut Conditions>) {
    for mut conditions in &mut all {
        conditions.exposed = (conditions.exposed - STEP_SECONDS).max(0.0);
    }
}

/// The course with sun and a camera.
fn set() -> Stage {
    let mut stage = Stage::new(|app| {
        app.add_plugins((Course(HeroId::Ambra), EnemiesPlugin, stand_in::build))
            .add_systems(FixedUpdate, run_out.in_set(SimSet::Damage))
            .add_systems(OnEnter(AppState::InGame), |mut commands: Commands| {
                commands.spawn((Camera3d::default(), MainCamera, Transform::default()));
            });
    });
    stage.play(0.1);
    if std::env::var_os("SHADE").is_some() {
        // About as dark as below the crowns.
        let world = stage.world();
        for mut sun in world.query::<&mut DirectionalLight>().iter_mut(world) {
            sun.illuminance *= 0.12;
        }
    }
    stage.world().resource_mut::<Game>().0.difficulty = Difficulty::Medio;
    stage
}

fn ground(stage: &mut Stage, at: Vec3) -> Vec3 {
    at.with_y(stage.world().resource::<Realm>().solids.ground(at.x, at.z))
}

fn wear(stage: &mut Stage, motion: impl Fn() -> Box<dyn Motion> + Send + Sync + 'static) {
    ts_enemies::try_on(stage.world(), KIND, &roots::model(), motion).unwrap_or_else(|why| panic!("{why}"));
}

fn look(stage: &mut Stage, from: Vec3, to: Vec3) {
    let world = stage.world();
    for mut camera in world
        .query_filtered::<&mut Transform, With<MainCamera>>()
        .iter_mut(world)
    {
        *camera = Transform::from_translation(from).looking_at(to, Vec3::Y);
    }
}

fn picture(stage: &mut Stage, name: &str) {
    let path = format!("{}/{name}.png", folder());
    stage.picture(&path);
    println!("{path}");
}

/// Goes on without drawing, which is much faster.
fn play(stage: &mut Stage, seconds: f32) {
    let draw = |stage: &mut Stage, is_active: bool| {
        let world = stage.world();
        world
            .query::<&mut Camera>()
            .iter_mut(world)
            .for_each(|mut camera| camera.is_active = is_active);
    };
    draw(stage, false);
    stage.play(seconds);
    draw(stage, true);
}

/// One that does what the script says. Its brain sleeps as soon as it is out of the ground.
fn puppet(stage: &mut Stage, kind: EnemyKind, at: Vec3) -> Entity {
    let foe = ts_enemies::summon(stage.world(), kind, at, Vec3::Z);
    if kind == KIND {
        play(stage, 1.3);
    }
    if let Some(mut conditions) = stage.world().get_mut::<Conditions>(foe) {
        conditions.stunned = 1e9;
    }
    foe
}

fn begin(script: Script) {
    if let Ok(mut now) = SCRIPT.lock() {
        *now = (script, 0.0);
    }
}

/// Every pose from every side. The script stands still while a picture is taken.
fn treadmill(is_wanted: &dyn Fn(&str) -> bool) {
    let mut stage = set();
    let center = ground(&mut stage, vec3(6.0, 0.0, 20.0));
    let hero = ground(&mut stage, vec3(6.0, 0.0, 50.0));
    stage.world().spawn(stand_in::hero(hero, 10_000.0));
    wear(&mut stage, || Box::new(Puppet::new(KIND)));
    let foe = puppet(&mut stage, KIND, center);
    play(&mut stage, 1.5);
    for (name, script, moments, sides) in SHEETS.iter().filter(|sheet| is_wanted(sheet.0)) {
        for (step, moment) in moments.iter().enumerate() {
            for (side, (turn, far, high)) in sides.iter().enumerate() {
                begin(*script);
                // A picture needs some frames of its own: about three.
                play(&mut stage, moment - 0.05);
                let place = stage.world().get::<Transform>(foe).copied().unwrap_or_default();
                let out = place.rotation * Quat::from_rotation_y(*turn) * Vec3::NEG_Z;
                let height = match *far {
                    far if far < 2.0 => 2.05,
                    far if far < 2.5 => 0.9,
                    _ => 1.3,
                };
                // Whoever falls lies behind the place where he stood.
                let lies = match script(*moment) {
                    (Mood::Roar(1), share, _) => share.min(1.0),
                    _ => 0.0,
                };
                let height = height.lerp(0.4, lies);
                let middle = place.translation + Vec3::Y * height + place.rotation * vec3(0.0, 0.0, -0.25 + 1.5 * lies);
                look(&mut stage, middle + out * *far + Vec3::Y * (high - height), middle);
                picture(&mut stage, &format!("{name}-{step}-{side}"));
            }
        }
    }
}

/// Both trolls next to each other, standing and walking.
fn family() {
    let mut stage = set();
    let hero = ground(&mut stage, vec3(6.0, 0.0, 50.0));
    stage.world().spawn(stand_in::hero(hero, 10_000.0));
    wear(&mut stage, || Box::new(Puppet::new(KIND)));
    let elder = kinds::model(EnemyKind::TrollDiFango).unwrap_or_else(|| panic!("no model"));
    let motion = || Box::new(Puppet::new(EnemyKind::TrollDiFango)) as Box<dyn Motion>;
    ts_enemies::try_on(stage.world(), EnemyKind::TrollDiFango, &elder, motion).unwrap_or_else(|why| panic!("{why}"));
    let middle = ground(&mut stage, vec3(6.0, 0.0, 20.0));
    for (kind, x) in [(KIND, -1.3), (EnemyKind::TrollDiFango, 1.3)] {
        let at = ground(&mut stage, middle + Vec3::X * x);
        puppet(&mut stage, kind, at);
    }
    play(&mut stage, 1.5);
    let scripts: [(&str, Script, f32); 2] = [
        ("stand", |_| (Mood::Guard, 0.0, 0.0), 1.0),
        ("walk", |_| (Mood::Chase, 0.0, 3.4), 1.7),
    ];
    for (what, script, moment) in scripts {
        for (side, (turn, far)) in [(0.3, 6.5), (2.8, 6.5), (0.3, 12.0)].into_iter().enumerate() {
            begin(script);
            play(&mut stage, moment);
            let to = middle + Vec3::Y * 1.3;
            let from = to + Quat::from_rotation_y(turn) * Vec3::Z * far + Vec3::Y * 0.6;
            look(&mut stage, from, to);
            picture(&mut stage, &format!("family-{what}-{side}"));
        }
    }
}

/// How he comes, and one of each attack, against a hero whom nothing touches. Or only how he comes when a blow stuns him on his way out of the
/// ground for so many seconds.
fn fight(name: &str, far: f32, turn: f32, shock: Option<f32>) {
    let mut stage = set();
    let start = ground(&mut stage, vec3(6.0, 0.0, 20.0));
    let at = ground(&mut stage, start + Vec3::Z * 7.5);
    let hero = stage.world().spawn(stand_in::hero(at, 10_000.0)).id();
    wear(&mut stage, || Box::new(roots::Roots::default()));
    let foe = ts_enemies::summon(stage.world(), KIND, start, Vec3::Z);
    let world = stage.world();
    let mut heroes = world.query_filtered::<&mut Conditions, With<Hero>>();
    heroes.iter_mut(world).for_each(|mut now| now.untouchable = 1e9);
    let mut shot = 0;
    let mut take = |stage: &mut Stage, what: &str| {
        let world = stage.world();
        let place = world.get::<Transform>(foe).copied().unwrap_or_default();
        let hero = world.get::<Transform>(hero).map_or(at, |hero| hero.translation);
        // From the side, so that both can be seen.
        let ahead = (hero - place.translation).with_y(0.0).clamp_length_max(5.0);
        let out = Quat::from_rotation_y(turn) * ahead.normalize_or(Vec3::Z);
        let middle = place.translation + 0.35 * ahead + Vec3::Y * 1.1;
        look(stage, middle + out * far + Vec3::Y * (0.4 + 0.1 * far), middle);
        picture(stage, &format!("{name}-{shot:02}-{what}"));
        shot += 1;
    };
    let mut since = 0.0;
    for moment in [0.2, 0.45, 0.6, 0.75, 0.9, 1.1, 1.3] {
        play(&mut stage, moment - since);
        // A picture takes about three frames.
        since = moment + 0.05;
        take(&mut stage, "rises");
        if let Some(mut conditions) = stage.world().get_mut::<Conditions>(foe).filter(|_| moment == 0.45) {
            conditions.stunned = shock.unwrap_or(0.0);
        }
    }
    if shock.is_some() {
        return;
    }
    let mut seen = [false; 2];
    let mut last = None;
    let mut left = 0_u32;
    for _ in 0..60 * 45 {
        play(&mut stage, 1.0 / 60.0);
        let world = stage.world();
        let deed = world.get::<Act>(foe).and_then(|act| act.deed);
        let attack = ts_enemies::attack_of(world, foe);
        let open = world.get::<Conditions>(foe).map_or(0.0, |now| now.exposed);
        let index = attack.map(usize::from).filter(|_| deed.is_some());
        if let Some(index) = index.filter(|index| deed == Some(Deed::Windup) && !seen[*index]) {
            seen[index] = true;
            let form = species(KIND).attacks[index].form;
            let what = if matches!(form, Form::Erupt { .. }) {
                "erupts"
            } else {
                "sweeps"
            };
            last = Some(what);
            left = 200;
            if what == "sweeps" {
                // Within the reach of his arm.
                left = 130;
            }
        }
        if let Some(what) = last {
            if left.is_multiple_of(12) {
                take(&mut stage, &format!("{what}-{}", if open > 0.0 { "open" } else { "" }));
            }
            left = left.saturating_sub(1);
            if left == 0 {
                last = None;
                // After the first attack the hero comes near.
                let near = world_near(&mut stage, foe);
                stage.world().entity_mut(hero).insert(stand_in::hero(near, 10_000.0));
                let world = stage.world();
                let mut heroes = world.query_filtered::<&mut Conditions, With<Hero>>();
                heroes.iter_mut(world).for_each(|mut now| now.untouchable = 1e9);
            }
        }
        if seen == [true; 2] && last.is_none() {
            return;
        }
    }
    println!("{name}: he has not used both attacks: {seen:?}");
}

/// A place 2.6 m in front of him.
fn world_near(stage: &mut Stage, foe: Entity) -> Vec3 {
    let place = stage.world().get::<Transform>(foe).copied().unwrap_or_default();
    ground(stage, place.translation + place.rotation * vec3(0.0, 0.0, -2.6))
}
