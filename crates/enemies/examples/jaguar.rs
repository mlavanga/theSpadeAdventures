//! Pictures of the Giaguaro d'Ombra as its code makes it now, baked or not: `cargo run -p ts_enemies --example jaguar -- [part of a name ...]`.
//!
//! Without a name it takes all of them. They go to `artifacts/jaguar`, or where `PICTURES` says. First come poses on a treadmill, each from
//! several sides, then a real hunt, and leaps that miss on screens that show 60 and 120 pictures a second.

use std::sync::Mutex;
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use ts_ai::{Mood, species};
use ts_collision::STEP_SECONDS;
use ts_contracts::{Act, Deed, Hero, SimSet};
use ts_contracts::{AppState, Body, Conditions, Course, Game, MainCamera, Realm, Stage};
use ts_core::{Difficulty, EnemyKind, HeroId};
use ts_enemies::EnemiesPlugin;
use ts_enemies::rig::{Motion, Now, Signs};

#[path = "../src/kinds/jaguar.rs"]
mod jaguar;
#[path = "../src/stand_in.rs"]
mod stand_in;

const KIND: EnemyKind = EnemyKind::GiaguaroDOmbra;

/// What the cat on the treadmill does, by the seconds since it began: mood, share of it, and velocity in its own space.
type Script = fn(f32) -> (Mood, f32, Vec3);
static SCRIPT: Mutex<(Script, f32)> = Mutex::new((|_| (Mood::Guard, 0.0, Vec3::ZERO), 0.0));

/// The real movements, but it does what the script says.
#[derive(Default)]
struct Puppet {
    cat: jaguar::Jaguar,
    place: Vec3,
    high: f32,
    has_leapt: bool,
}

impl Motion for Puppet {
    fn bones(&self) -> usize {
        self.cat.bones()
    }

    fn pose(&mut self, now: &Now, bones: &mut [Transform]) -> Signs {
        let Ok(mut script) = SCRIPT.lock() else {
            return Signs::default();
        };
        let (mood, share, velocity) = (script.0)(script.1);
        if script.1 == 0.0 {
            *self = Self::default();
        }
        script.1 += now.delta;
        self.place += velocity.with_y(0.0) * now.delta;
        self.high = (self.high + velocity.y * now.delta).max(0.0);
        let index = match mood {
            Mood::Windup(index) | Mood::Strike(index) => Some(index),
            // The leaps of the scripts meet nobody.
            Mood::Recover if self.has_leapt => Some(0),
            _ => None,
        };
        self.has_leapt = index == Some(0);
        let is_down = mood == Mood::Rise;
        let now = Now {
            place: Transform::from_translation(self.place),
            velocity,
            is_grounded: self.high <= 0.0,
            mood,
            share,
            attack: index.map(|index| (index, &species(KIND).attacks[usize::from(index)])),
            hurt: if mood == Mood::Reel {
                (1.0 - 3.5 * share).max(0.0)
            } else {
                0.0
            },
            blow: vec3(0.8, 0.0, 0.6),
            is_stunned: mood == Mood::Roar(0),
            down: is_down.then_some(share),
            prey: Some(vec3(0.6, 0.0, -5.0)),
            solids: None,
            ..*now
        };
        let signs = self.cat.pose(&now, bones);
        for bone in bones.iter_mut() {
            bone.translation.y += self.high;
        }
        signs
    }
}

fn folder() -> String {
    std::env::var("PICTURES").unwrap_or_else(|_| "artifacts/jaguar".to_owned())
}

/// Seconds after the start for the poses before the leap.
const READY: f32 = 0.5;

fn leap(seconds: f32) -> (Mood, f32, Vec3) {
    const RISE: f32 = 4.4;
    let after = seconds - READY;
    let flight = 2.0 * RISE / 9.81;
    if after < 0.0 {
        (Mood::Chase, 0.0, vec3(0.0, 0.0, -2.0))
    } else if after < 0.6 {
        (Mood::Windup(0), after / 0.6, Vec3::ZERO)
    } else if after < 0.6 + flight {
        let since = after - 0.6;
        (
            Mood::Strike(0),
            (since / 0.7).min(0.98),
            vec3(0.0, RISE - 9.81 * since, -9.5),
        )
    } else {
        let since = after - 0.6 - flight;
        (
            Mood::Recover,
            (since / 0.9).min(1.0),
            vec3(0.0, 0.0, -(9.5 - 28.0 * since).max(0.0)),
        )
    }
}

fn swipe(seconds: f32) -> (Mood, f32, Vec3) {
    let after = seconds - READY;
    if after < 0.0 {
        (Mood::Chase, 0.0, vec3(0.0, 0.0, -2.0))
    } else if after < 0.45 {
        (Mood::Windup(1), after / 0.45, Vec3::ZERO)
    } else if after < 0.85 {
        (Mood::Strike(1), (after - 0.45) / 0.4, Vec3::ZERO)
    } else {
        (Mood::Recover, ((after - 0.85) / 0.4).min(1.0), Vec3::ZERO)
    }
}

/// Name, what it does, when the pictures are taken, and from which sides: angle from the front, metres, metres above the ground.
type Sheet = (&'static str, Script, &'static [f32], &'static [(f32, f32, f32)]);

const AROUND: &[(f32, f32, f32)] = &[(0.55, 4.0, 1.3), (1.57, 4.0, 1.1), (2.6, 4.0, 1.6)];
const ASIDE: &[(f32, f32, f32)] = &[(1.45, 4.0, 1.0)];
/// From three sides, near and far.
const EVERYWHERE: &[(f32, f32, f32)] = &[
    (0.55, 4.0, 1.3),
    (1.57, 4.0, 1.1),
    (2.6, 4.0, 1.6),
    (0.55, 12.0, 2.4),
    (1.57, 12.0, 2.4),
    (2.6, 12.0, 2.4),
];
const SHEETS: &[Sheet] = &[
    ("stands", |_| (Mood::Guard, 0.0, Vec3::ZERO), &[1.0], AROUND),
    (
        "face",
        |_| (Mood::Guard, 0.0, Vec3::ZERO),
        &[1.0],
        &[(0.0, 1.9, 1.15), (0.8, 1.9, 1.15), (1.57, 1.9, 1.1), (3.1, 2.6, 1.9)],
    ),
    (
        "walks",
        |_| (Mood::Return, 0.0, vec3(0.0, 0.0, -1.3)),
        &[1.5, 1.7, 1.9, 2.1, 2.3],
        ASIDE,
    ),
    (
        "prowls",
        |_| (Mood::Chase, 0.0, vec3(0.0, 0.0, -3.0)),
        &[1.5, 1.6, 1.7, 1.8, 1.9, 2.0],
        ASIDE,
    ),
    ("around", |_| (Mood::Chase, 0.0, vec3(0.0, 0.0, -3.0)), &[1.6], AROUND),
    (
        "runs",
        |_| (Mood::Chase, 0.0, vec3(0.0, 0.0, -8.5)),
        &[1.5, 1.55, 1.6, 1.65, 1.7, 1.75, 1.8, 1.85],
        ASIDE,
    ),
    (
        "leaps",
        leap,
        &[0.85, 1.05, 1.15, 1.3, 1.55, 1.8, 1.95, 2.2, 2.6],
        ASIDE,
    ),
    ("coils", leap, &[1.02], AROUND),
    ("flies", leap, &[1.3, 1.6], AROUND),
    ("sprawls", leap, &[2.4], AROUND),
    (
        "strikes",
        swipe,
        &[0.75, 0.93, 1.02, 1.09, 1.18, 1.3],
        &[(0.5, 4.0, 1.2), (1.45, 4.0, 1.0)],
    ),
    ("hisses", |_| (Mood::Retreat, 0.3, vec3(0.0, 0.0, 3.0)), &[1.4], AROUND),
    (
        "reels",
        |seconds| {
            if seconds < 0.5 {
                (Mood::Chase, 0.0, Vec3::ZERO)
            } else {
                (Mood::Reel, (seconds - 0.5) / 0.45, Vec3::ZERO)
            }
        },
        &[0.62],
        AROUND,
    ),
    ("dazed", |_| (Mood::Roar(0), 0.0, Vec3::ZERO), &[1.0], AROUND),
    // `Rise` stands for its fall here: the share of it are the seconds since then.
    (
        "falls",
        |seconds| {
            if seconds < 0.5 {
                (Mood::Chase, 0.0, vec3(0.0, 0.0, -2.0))
            } else {
                (Mood::Rise, seconds - 0.5, Vec3::ZERO)
            }
        },
        &[0.65, 0.8, 0.95, 1.1, 2.2],
        &[(0.7, 4.0, 1.5)],
    ),
    ("lies", |seconds| (Mood::Rise, seconds, Vec3::ZERO), &[1.8], AROUND),
    (
        "far",
        |_| (Mood::Chase, 0.0, vec3(0.0, 0.0, -3.0)),
        &[1.6],
        &[(0.55, 12.0, 2.4), (1.57, 12.0, 2.4), (2.6, 12.0, 2.4)],
    ),
    (
        "everywhere-walk",
        |_| (Mood::Return, 0.0, vec3(0.0, 0.0, -1.3)),
        &[1.9],
        EVERYWHERE,
    ),
    (
        "everywhere-gallop",
        |_| (Mood::Chase, 0.0, vec3(0.0, 0.0, -8.5)),
        &[1.6, 1.75],
        EVERYWHERE,
    ),
    ("everywhere-leap", leap, &[1.4], EVERYWHERE),
];

/// How high the script has carried it after so many seconds.
fn height_after(script: Script, seconds: f32) -> f32 {
    let steps = (seconds * 60.0) as u32;
    (0..steps).fold(0.0, |high: f32, step| {
        let up = script(step as f32 / 60.0).2.y;
        (high + up / 60.0).max(0.0)
    })
}

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let is_wanted = |name: &str| wanted.is_empty() || wanted.iter().any(|part| name.contains(part.as_str()));
    let model = jaguar::model();
    println!(
        "{} triangles, {} points",
        model.shape.triangles.len(),
        model.shape.points.len()
    );
    if SHEETS.iter().any(|sheet| is_wanted(sheet.0)) {
        treadmill(&is_wanted);
    }
    for far in [4.0, 12.0] {
        let name = format!("hunt-{far}m");
        if is_wanted(&name) {
            hunt(far, &name);
        }
    }
    for rate in [60, 120] {
        let name = format!("misses-{rate}");
        if is_wanted(&name) {
            misses(rate, &name);
        }
    }
}

struct Set {
    stage: Stage,
    center: Vec3,
}

/// The stand-in lets only what it knows run out.
fn run_out(mut all: Query<&mut Conditions>) {
    for mut conditions in &mut all {
        conditions.exposed = (conditions.exposed - STEP_SECONDS).max(0.0);
    }
}

/// A clearing with sun, a camera and a hero who can take a lot.
fn set(far: f32) -> Set {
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
    let ground =
        |stage: &mut Stage, x: f32, z: f32| Vec3::new(x, stage.world().resource::<Realm>().solids.ground(x, z), z);
    let center = ground(&mut stage, 6.0, 20.0);
    let hero = ground(&mut stage, 6.0, 20.0 + far);
    stage.world().spawn(stand_in::hero(hero, 10_000.0));
    stage.world().resource_mut::<Game>().0.difficulty = Difficulty::Medio;
    Set { stage, center }
}

fn wear(stage: &mut Stage, motion: impl Fn() -> Box<dyn Motion> + Send + Sync + 'static) {
    ts_enemies::try_on(stage.world(), KIND, &jaguar::model(), motion).unwrap_or_else(|why| panic!("{why}"));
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

/// Every pose from every side. The script stands still while a picture is taken.
fn treadmill(is_wanted: &dyn Fn(&str) -> bool) {
    let Set { mut stage, center } = set(30.0);
    wear(&mut stage, || Box::new(Puppet::default()));
    let foe = ts_enemies::summon(stage.world(), KIND, center, Vec3::Z);
    // The brain sleeps. What the cat does comes from the script.
    if let Some(mut conditions) = stage.world().get_mut::<Conditions>(foe) {
        conditions.stunned = 1e9;
    }
    play(&mut stage, 0.5);
    for (name, script, moments, sides) in SHEETS.iter().filter(|sheet| is_wanted(sheet.0)) {
        for (step, moment) in moments.iter().enumerate() {
            for (side, (turn, far, high)) in sides.iter().enumerate() {
                if let Ok(mut now) = SCRIPT.lock() {
                    *now = (*script, 0.0);
                }
                // A picture needs some frames of its own: about three.
                play(&mut stage, moment - 0.05);
                let place = stage.world().get::<Transform>(foe).copied().unwrap_or_default();
                let out = place.rotation * Quat::from_rotation_y(*turn) * Vec3::NEG_Z;
                let height = if far < &3.0 { 0.85 } else { 0.55 };
                // The camera goes with it into the air.
                let middle = place.translation + Vec3::Y * (height + height_after(*script, *moment));
                let middle = if *far < 3.0 {
                    middle + place.rotation * vec3(0.0, 0.0, -0.7)
                } else {
                    middle
                };
                look(&mut stage, middle + out * *far + Vec3::Y * (high - height), middle);
                picture(&mut stage, &format!("{name}-{step}-{side}"));
            }
        }
    }
}

/// How it hunts by itself, from the side and from the place of the hero.
fn hunt(far: f32, name: &str) {
    let Set { mut stage, center } = set(14.0);
    wear(&mut stage, || Box::new(jaguar::Jaguar::default()));
    let foe = ts_enemies::summon(stage.world(), KIND, center + Vec3::Y * 0.05, Vec3::Z);
    let mut before = None;
    let mut shot = 0;
    for _ in 0..60 * 30 {
        play(&mut stage, 1.0 / 12.0);
        let world = stage.world();
        let (Some(body), Some(act)) = (world.get::<Body>(foe), world.get::<Act>(foe)) else {
            break;
        };
        let (at, forward, deed) = (body.mover.center(), body.forward(), act.deed);
        let is_moment = matches!(deed, Some(Deed::Windup | Deed::Attack(_))) || deed != before || shot % 6 == 0;
        before = deed;
        shot += 1;
        if is_moment {
            let aside = forward.cross(Vec3::Y);
            look(&mut stage, at + aside * far + Vec3::Y * (0.12 * far), at);
            picture(&mut stage, &format!("{name}-{shot:03}"));
        }
        if shot > 110 {
            break;
        }
    }
}

/// How it stands open after a leap through a hero who rolls, on a screen that shows so many pictures a second: from the side and as he sees it.
fn misses(rate: u32, name: &str) {
    let Set { mut stage, center } = set(7.0);
    wear(&mut stage, || Box::new(jaguar::Jaguar::default()));
    let foe = ts_enemies::summon(stage.world(), KIND, center + Vec3::Y * 0.05, Vec3::Z);
    let world = stage.world();
    let mut heroes = world.query_filtered::<&mut Conditions, With<Hero>>();
    heroes.iter_mut(world).for_each(|mut now| now.untouchable = 1e9);
    world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / rate));
    // Picture by picture, by the seconds for which it still stands open.
    let until = |stage: &mut Stage, is_time: fn(f32) -> bool| {
        for _ in 0..rate * 60 {
            let left = stage.world().get::<Conditions>(foe).map_or(0.0, |now| now.exposed);
            if is_time(left) {
                return;
            }
            play(stage, 1.0 / 60.0);
        }
        panic!("it never misses");
    };
    for (side, turn) in [("side", 1.45), ("front", 0.5)] {
        until(&mut stage, |left| left <= 0.0);
        until(&mut stage, |left| left > 0.0);
        until(&mut stage, |left| left <= 0.45);
        let place = stage.world().get::<Transform>(foe).copied().unwrap_or_default();
        let out = place.rotation * Quat::from_rotation_y(turn) * Vec3::NEG_Z;
        let middle = place.translation + Vec3::Y * 0.55;
        look(&mut stage, middle + out * 4.0 + Vec3::Y * 0.6, middle);
        picture(&mut stage, &format!("{name}-{side}"));
    }
}
