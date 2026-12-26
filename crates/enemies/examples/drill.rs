//! Pictures of the Sentinella Trivella as its code makes it now, baked or not: `cargo run -p ts_enemies --example drill -- [part of a name ...]`.
//!
//! Without a name it takes all of them. They go to `artifacts/drill`, or where `PICTURES` says. First come poses on a treadmill, each from
//! several sides, then real charges into a trunk behind a hero whom nothing touches.

use std::sync::Mutex;
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use ts_ai::{Mood, species};
use ts_collision::{Nearby, STEP_SECONDS, Solids};
use ts_contracts::{Act, Deed, Hero, SimSet};
use ts_contracts::{AppState, Body, Conditions, Course, Game, MainCamera, Realm, Stage};
use ts_core::{Difficulty, EnemyKind, HeroId};
use ts_enemies::EnemiesPlugin;
use ts_enemies::rig::{Motion, Now, Signs};

#[path = "../src/kinds/drill.rs"]
mod drill;
#[path = "../src/stand_in.rs"]
mod stand_in;

const KIND: EnemyKind = EnemyKind::SentinellaTrivella;

/// What the machine on the treadmill does, by the seconds since it began: mood, share of it, and velocity in its own space.
type Script = fn(f32) -> (Mood, f32, Vec3);
static SCRIPT: Mutex<(Script, f32)> = Mutex::new((|_| (Mood::Guard, 0.0, Vec3::ZERO), 0.0));

/// The real movements, but it does what the script says.
#[derive(Default)]
struct Puppet {
    drill: drill::Drill,
    place: Vec3,
    /// It has missed: the recovery knows of the charge.
    has_charged: bool,
}

impl Motion for Puppet {
    fn bones(&self) -> usize {
        self.drill.bones()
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
        self.place += velocity * now.delta;
        self.has_charged |= mood == Mood::Strike(0);
        let index = match mood {
            Mood::Windup(index) | Mood::Strike(index) => Some(index),
            Mood::Recover if self.has_charged => Some(0),
            _ => None,
        };
        let is_down = mood == Mood::Rise;
        let now = Now {
            place: Transform::from_translation(self.place),
            velocity,
            is_grounded: true,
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
        self.drill.pose(&now, bones)
    }
}

fn folder() -> String {
    std::env::var("PICTURES").unwrap_or_else(|_| "artifacts/drill".to_owned())
}

/// Seconds after the start for the poses before a blow.
const READY: f32 = 0.5;

fn charge(seconds: f32) -> (Mood, f32, Vec3) {
    let after = seconds - READY;
    let speed = |since: f32| (since / 0.15).min(1.0) * if since > 1.144 { 6.0 } else { 11.0 };
    if after < 0.0 {
        (Mood::Chase, 0.0, vec3(0.0, 0.0, -4.2))
    } else if after < 0.9 {
        (Mood::Windup(0), after / 0.9, Vec3::ZERO)
    } else if after < 2.2 {
        let since = after - 0.9;
        (Mood::Strike(0), since / 1.3, vec3(0.0, 0.0, -speed(since)))
    } else {
        (Mood::Recover, ((after - 2.2) / 0.8).min(1.0), Vec3::ZERO)
    }
}

fn thrust(seconds: f32) -> (Mood, f32, Vec3) {
    let after = seconds - READY;
    if after < 0.0 {
        (Mood::Chase, 0.0, vec3(0.0, 0.0, -2.0))
    } else if after < 0.6 {
        (Mood::Windup(1), after / 0.6, Vec3::ZERO)
    } else if after < 1.2 {
        (Mood::Strike(1), (after - 0.6) / 0.6, Vec3::ZERO)
    } else {
        (Mood::Recover, ((after - 1.2) / 0.6).min(1.0), Vec3::ZERO)
    }
}

/// Name, what it does, when the pictures are taken, and from which sides: angle from the front, metres, metres above the ground.
type Sheet = (&'static str, Script, &'static [f32], &'static [(f32, f32, f32)]);

const AROUND: &[(f32, f32, f32)] = &[(0.55, 4.0, 1.6), (-0.75, 4.0, 1.6), (1.57, 4.0, 1.5), (2.7, 4.0, 2.0)];
/// From its left and from its right side.
const ASIDE: &[(f32, f32, f32)] = &[(1.45, 4.0, 1.4)];
const RIGHT: &[(f32, f32, f32)] = &[(-1.35, 4.0, 1.4)];
const FAR: &[(f32, f32, f32)] = &[
    (0.55, 12.0, 2.4),
    (-0.75, 12.0, 2.4),
    (1.57, 12.0, 2.4),
    (2.7, 12.0, 2.4),
];
const SHEETS: &[Sheet] = &[
    ("stands", |_| (Mood::Guard, 0.0, Vec3::ZERO), &[1.0], AROUND),
    ("far", |_| (Mood::Chase, 0.0, vec3(0.0, 0.0, -4.2)), &[1.6], FAR),
    (
        "face",
        |_| (Mood::Guard, 0.0, Vec3::ZERO),
        &[1.0],
        &[(0.0, 2.2, 1.7), (-0.6, 2.2, 1.6), (-1.5, 2.4, 1.2), (3.1, 2.4, 2.1)],
    ),
    (
        "strolls",
        |_| (Mood::Return, 0.0, vec3(0.0, 0.0, -1.9)),
        &[1.5, 1.65, 1.8, 1.95, 2.1, 2.25],
        ASIDE,
    ),
    (
        "walks",
        |_| (Mood::Chase, 0.0, vec3(0.0, 0.0, -4.2)),
        &[1.5, 1.57, 1.64, 1.71, 1.78, 1.85, 1.92, 1.99],
        ASIDE,
    ),
    (
        "charges",
        charge,
        &[0.75, 1.0, 1.35, 1.45, 1.8, 1.86, 1.92, 1.98, 2.04, 2.1, 2.85, 3.3],
        RIGHT,
    ),
    ("readies", charge, &[1.35], AROUND),
    ("runs", charge, &[2.0], AROUND),
    ("runs-far", charge, &[2.0], FAR),
    ("thrusts", thrust, &[0.8, 1.05, 1.2, 1.32, 1.45, 1.6, 1.8], RIGHT),
    ("hits", thrust, &[1.33], AROUND),
    (
        "reels",
        |seconds| {
            if seconds < 0.5 {
                (Mood::Chase, 0.0, Vec3::ZERO)
            } else {
                (Mood::Reel, (seconds - 0.5) / 0.45, Vec3::ZERO)
            }
        },
        &[0.68],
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
        &[0.6, 0.75, 0.9, 1.0, 1.2, 2.3],
        &[(0.5, 4.5, 1.8)],
    ),
    ("lies", |seconds| (Mood::Rise, seconds, Vec3::ZERO), &[1.8], AROUND),
];

fn main() {
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    let is_wanted = |name: &str| wanted.is_empty() || wanted.iter().any(|part| name.contains(part.as_str()));
    let model = drill::model();
    println!(
        "{} triangles, {} points",
        model.shape.triangles.len(),
        model.shape.points.len()
    );
    if SHEETS.iter().any(|sheet| is_wanted(sheet.0)) {
        treadmill(&is_wanted);
    }
    for (rate, turn, far) in [(60, -1.5, 4.0), (60, -1.9, 12.0), (144, -2.2, 4.0)] {
        let name = format!("crash-{rate}-{far}m");
        if is_wanted(&name) {
            crash(rate, (turn, far), &name);
        }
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
    ts_enemies::try_on(stage.world(), KIND, &drill::model(), motion).unwrap_or_else(|why| panic!("{why}"));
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
    let mut stage = set();
    let center = ground(&mut stage, vec3(6.0, 0.0, 20.0));
    let hero = ground(&mut stage, vec3(6.0, 0.0, 50.0));
    stage.world().spawn(stand_in::hero(hero, 10_000.0));
    wear(&mut stage, || Box::new(Puppet::default()));
    let foe = ts_enemies::summon(stage.world(), KIND, center, Vec3::Z);
    // The brain sleeps. What the machine does comes from the script.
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
                let height = if far < &3.0 { 1.55 } else { 1.1 };
                let middle = place.translation + Vec3::Y * height + place.rotation * vec3(0.0, 0.0, -0.25);
                look(&mut stage, middle + out * *far + Vec3::Y * (high - height), middle);
                picture(&mut stage, &format!("{name}-{step}-{side}"));
            }
        }
    }
}

/// A trunk with a free way of 13 m to it, and the direction of this way: of all there are the one on which the sun shines best on the side
/// from which the pictures are taken, with nothing in between.
fn target(solids: &Solids, (turn, far): (f32, f32), sun: Vec3) -> (Vec3, f32, Vec3) {
    let mut nearby = Nearby::default();
    let mut best = (f32::MIN, (Vec3::ZERO, 0.0, Vec3::X));
    for trunk in solids.capsules().iter().filter(|trunk| trunk.radius > 0.5) {
        let foot = trunk.segment.a;
        for i in 0..24 {
            let way = Quat::from_rotation_y(i as f32 / 24.0 * std::f32::consts::TAU) * Vec3::X;
            let from = (foot + way * (trunk.radius + 2.0)).with_y(1.9);
            let is_inside = (foot + way * 16.0).abs().max_element() < 70.0;
            if is_inside && solids.cast(&mut nearby, from, way * 12.0, 1.0).is_none() {
                let out = Quat::from_rotation_y(turn) * -way;
                let light = -sun.dot(out);
                let place = foot + way * (trunk.radius + 0.65) + Vec3::Y * 2.0;
                let is_dark = solids.cast(&mut nearby, place, -sun * 40.0, 0.3).is_some();
                let is_hidden = solids.cast(&mut nearby, place, out * far, 0.3).is_some();
                let light = light - f32::from(is_dark) - 4.0 * f32::from(is_hidden);
                if light > best.0 {
                    best = (light, (foot, trunk.radius, way));
                }
            }
        }
    }
    assert!(best.0 > f32::MIN, "no free way to a trunk");
    best.1
}

/// A charge at a hero whom nothing touches, into the trunk behind him, on a screen that shows so many pictures a second.
fn crash(rate: u32, (turn, far): (f32, f32), name: &str) {
    let mut stage = set();
    let world = stage.world();
    let mut suns = world.query_filtered::<&GlobalTransform, With<DirectionalLight>>();
    let sun = suns
        .iter(world)
        .next()
        .map_or(Vec3::NEG_Y, |sun| Vec3::from(sun.forward()));
    let (foot, radius, way) = target(&world.resource::<Realm>().solids, (turn, far), sun);
    let hero = ground(&mut stage, foot + way * (radius + 1.9));
    let start = ground(&mut stage, foot + way * (radius + 11.5));
    stage.world().spawn(stand_in::hero(hero, 10_000.0));
    wear(&mut stage, || Box::new(drill::Drill::default()));
    let foe = ts_enemies::summon(stage.world(), KIND, start + Vec3::Y * 0.05, -way);
    let world = stage.world();
    let mut heroes = world.query_filtered::<&mut Conditions, With<Hero>>();
    heroes.iter_mut(world).for_each(|mut now| now.untouchable = 1e9);
    world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / rate));
    let mut shot = 0;
    let mut take = |stage: &mut Stage, what: &str| {
        let place = stage.world().get::<Transform>(foe).copied().unwrap_or_default();
        let out = place.rotation * Quat::from_rotation_y(turn) * Vec3::NEG_Z;
        let middle = place.translation + Vec3::Y * 1.1 + place.rotation * vec3(0.0, 0.0, -0.4);
        look(stage, middle + out * far + Vec3::Y * (0.1 * far), middle);
        picture(stage, &format!("{name}-{shot:02}-{what}"));
        shot += 1;
    };
    // One frame of the stage is one picture of this screen.
    let frame = |stage: &mut Stage| play(stage, 1.0 / 60.0);
    let state = |stage: &mut Stage| {
        let world = stage.world();
        let deed = world.get::<Act>(foe).and_then(|act| act.deed);
        let open = world.get::<Conditions>(foe).map_or(0.0, |now| now.exposed);
        let body = world.get::<Body>(foe);
        let speed = body.map_or(0.0, |body| body.mover.velocity.with_y(0.0).length());
        (deed, open, speed)
    };
    let mut warned = 0;
    for _ in 0..rate * 40 {
        frame(&mut stage);
        let (deed, open, speed) = state(&mut stage);
        if open > 1.0 {
            // Every 0.3 seconds until it is free, and a little longer.
            for _ in 0..9 {
                let (_, open, _) = state(&mut stage);
                take(&mut stage, &format!("open-{open:.1}"));
                for _ in 0..(0.25 * rate as f32) as u32 {
                    frame(&mut stage);
                }
            }
            return;
        }
        if deed == Some(Deed::Windup) {
            warned += 1;
            if warned == rate * 6 / 10 {
                take(&mut stage, "warns");
            }
        } else {
            warned = 0;
        }
        if matches!(deed, Some(Deed::Attack(_))) && speed > 9.0 {
            take(&mut stage, "runs");
        }
    }
    println!("{name}: it has not hit the trunk");
}
