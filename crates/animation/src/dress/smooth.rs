//! Looks whether anything jerks. The rules move a body in 60 steps a second, and a picture shows it somewhere between two of them: here
//! both go on as in the game, with as many pictures a second as screens show.

use std::collections::BTreeMap;

use bevy::prelude::*;
use ts_collision::{Ground, STEP_SECONDS, Shape};
use ts_contracts::{Act, Body, Deed, Figure, Way};
use ts_core::HeroId;

use super::film::{Model, PLATFORM, ladder};
use super::{Parts, Sight, TURNED, looks};
use crate::pose::{HEAD, HIPS, SPINE, Side};

/// What the player wants at a moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wish {
    /// To run with this velocity, as a place on the map.
    run: Vec2,
    /// To turn around where he stands, in radians per second.
    turn: f32,
    leap: Option<Vec3>,
    /// To roll that way.
    dodge: Option<Vec2>,
    /// Up or down the ladder, in metres per second.
    climb: Option<f32>,
    deed: Option<(Deed, f32)>,
}

/// The hero as `ts_player` moves him over level ground, with the numbers of hero.ron.
struct Rules {
    body: Body,
    act: Act,
    way: Way,
    /// The way of a roll or a dash, and the seconds that are left of it.
    rush: (Vec3, f32),
    /// Where he was before the last step.
    feet: Vec3,
    yaw: f32,
}

/// Seconds of a roll.
const ROLLS: f32 = 0.42;

impl Rules {
    fn new(at: Vec3) -> Self {
        let mut body = Body::new(Shape::HERO, at, 0.0);
        body.mover.ground = LEVEL;
        Self {
            body,
            act: Act::default(),
            way: Way::Free,
            rush: (Vec3::ZERO, 0.0),
            feet: at,
            yaw: 0.0,
        }
    }

    fn step(&mut self, wish: &Wish) {
        const GRAVITY: f32 = 14.0;
        let (body, act) = (&mut self.body, &mut self.act);
        (self.feet, self.yaw) = (body.mover.feet, body.yaw);
        if act.deed.is_some() {
            act.seconds += STEP_SECONDS;
            if act.seconds >= act.lasts {
                act.deed = None;
            }
        }
        if let Some((deed, lasts)) = wish.deed {
            act.begin(deed, lasts);
        }
        if let Some(way) = wish.dodge {
            act.begin(Deed::Dodge, ROLLS);
            self.rush = (Vec3::new(way.x, 0.0, way.y) * 4.0 / ROLLS, ROLLS);
        }
        self.way = Way::Free;
        let mover = &mut body.mover;
        if let Some(speed) = wish.climb {
            // Up to the end, and down to the ground.
            let floor = if speed > 0.0 { PLATFORM } else { 0.0 };
            let left = (floor - mover.feet.y).abs();
            if left > speed.abs() * STEP_SECONDS || speed == 0.0 {
                self.way = Way::Climb(0, speed);
                (mover.velocity, mover.ground) = (Vec3::Y * speed, None);
                mover.feet.y += speed * STEP_SECONDS;
                return;
            }
            (mover.feet.y, mover.velocity, mover.ground) = (floor, Vec3::ZERO, LEVEL);
        }
        if self.rush.1 > 0.5 * STEP_SECONDS {
            let (way, left) = self.rush;
            mover.velocity = way * (0.6 + 0.8 * left / ROLLS);
            mover.feet += mover.velocity * STEP_SECONDS;
            self.rush.1 -= STEP_SECONDS;
            body.turn_to(way, 0.5);
            return;
        }
        if let Some(velocity) = wish.leap {
            (mover.velocity, mover.ground) = (velocity, None);
        }
        if mover.ground.is_none() {
            mover.velocity.y -= GRAVITY * STEP_SECONDS;
            mover.feet += mover.velocity * STEP_SECONDS;
            if mover.feet.y <= 0.0 {
                (mover.feet.y, mover.ground) = (0.0, LEVEL);
                mover.velocity = mover.velocity.with_y(0.0).clamp_length_max(6.0);
            }
            return;
        }
        let run = Vec3::new(wish.run.x, 0.0, wish.run.y);
        let change = if run == Vec3::ZERO { 52.0 } else { 41.0 };
        mover.velocity += (run - mover.velocity).clamp_length_max(change * STEP_SECONDS);
        mover.feet += mover.velocity * STEP_SECONDS;
        body.turn_to(run, 14.0 * STEP_SECONDS);
        body.yaw += wish.turn * STEP_SECONDS;
    }
}

const LEVEL: Option<Ground> = Some(Ground {
    normal: Vec3::Y,
    capsule: None,
});

/// One picture of a hero.
pub struct Picture<'a> {
    pub seconds: f32,
    pub parts: &'a Parts,
    pub at: Transform,
    pub size: f32,
    pub soles: f32,
}

impl Picture<'_> {
    /// Where a place of the body is in the world.
    fn there(&self, place: Vec3) -> Vec3 {
        let shown = &self.parts.motion.shown;
        let place = TURNED * (shown.place + shown.turn * place);
        self.at.translation + self.at.rotation * place * self.size + Vec3::Y * self.soles * self.size
    }

    fn joint(&self, joint: usize) -> Vec3 {
        self.there(self.parts.rig.place_of(&self.parts.motion.shown.pose, joint))
    }

    fn hand(&self, side: Side) -> Vec3 {
        self.there(
            self.parts
                .rig
                .grip_of(&self.parts.motion.shown.pose, side)
                .translation
                .into(),
        )
    }
}

/// Plays what the player wants with so many pictures a second. `look` sees every one of them.
pub fn play(
    model: &Model,
    held: u8,
    rate: f32,
    seconds: f32,
    start: Vec3,
    wish: impl Fn(f32) -> Wish,
    mut look: impl FnMut(&Picture),
) {
    let size = looks().of(model.hero).size;
    let soles = looks().of(model.hero).soles;
    let figure = Figure { hero: model.hero, held };
    let (vine, floor) = ladder();
    let mut parts = model.parts();
    let mut rules = Rules::new(start);
    let (vines, floors) = ([vine], [floor]);
    // The first picture is not taken at the same moment as a step.
    let dt = 1.0 / rate;
    let (mut since, mut steps) = (0.37 * STEP_SECONDS, 0_u32);
    for picture in 0..(seconds * rate) as u32 {
        since += dt;
        while since >= STEP_SECONDS {
            since -= STEP_SECONDS;
            parts.before = rules.body.mover.velocity;
            rules.step(&wish(steps as f32 * STEP_SECONDS));
            steps += 1;
        }
        let share = since / STEP_SECONDS;
        let turned = crate::motion::wrap(rules.body.yaw - rules.yaw);
        let at = Transform::from_translation(rules.feet.lerp(rules.body.mover.feet, share))
            .with_rotation(Quat::from_rotation_y(rules.yaw + turned * share));
        let sight = Sight {
            dt,
            share,
            figure: &figure,
            at: &at,
            body: Some((&rules.body, &rules.act)),
            way: rules.way,
            aim: 0.0,
            vines: &vines,
            floors: &floors,
        };
        let now = parts.now(model.who, &sight);
        model.go_on(&mut parts, &now);
        look(&Picture {
            seconds: picture as f32 * dt,
            parts: &parts,
            at,
            size,
            soles,
        });
    }
}

fn run(x: f32, z: f32) -> Wish {
    Wish {
        run: Vec2::new(x, z),
        ..default()
    }
}

/// Whether a moment is the first step after another one.
fn once(seconds: f32, at: f32) -> bool {
    (at..at + 0.99 * STEP_SECONDS).contains(&seconds)
}

type Script = fn(f32) -> Wish;

/// Runs to the north from 0.5 s on, until something else happens at 1.5 s.
fn runs(seconds: f32) -> Wish {
    if seconds > 0.5 { run(0.0, -6.0) } else { Wish::default() }
}

/// Runs, and stops in another phase of his steps each time: the pictures of one step are 0.06 s apart.
fn stops<const PHASE: u8>(seconds: f32) -> Wish {
    if seconds > 1.5 + 0.06 * f32::from(PHASE) {
        Wish::default()
    } else {
        runs(seconds)
    }
}

const SCRIPTS: [(&str, f32, Script); 20] = [
    ("a stop in phase 1", 2.4, stops::<1>),
    ("a stop in phase 2", 2.4, stops::<2>),
    ("a stop in phase 3", 2.4, stops::<3>),
    ("a stop in phase 4", 2.4, stops::<4>),
    ("a stop in phase 5", 2.4, stops::<5>),
    (
        "start and stop",
        3.0,
        |s| if s < 1.5 { runs(s) } else { Wish::default() },
    ),
    ("start and stop a little later", 3.0, |s| {
        if s < 1.7 { runs(s) } else { Wish::default() }
    }),
    ("a short step", 2.0, |s| if s < 0.6 { runs(s) } else { Wish::default() }),
    ("a quarter turn on the run", 2.5, |s| {
        if s < 1.5 { runs(s) } else { run(6.0, 0.0) }
    }),
    (
        "back on the run",
        2.5,
        |s| if s < 1.5 { runs(s) } else { run(0.0, 6.0) },
    ),
    ("start to the back", 2.0, |s| {
        if s > 0.5 { run(1.0, 5.9) } else { Wish::default() }
    }),
    ("a full turn", 2.5, |s| Wish {
        turn: if (0.5..0.5 + std::f32::consts::TAU / 14.0).contains(&s) {
            14.0
        } else {
            0.0
        },
        ..default()
    }),
    ("a slow turn", 3.5, |s| Wish {
        turn: if (0.5..2.0).contains(&s) { 3.0 } else { 0.0 },
        ..default()
    }),
    ("a roll from standing", 2.5, |s| Wish {
        dodge: once(s, 0.5).then_some(Vec2::NEG_Y),
        ..default()
    }),
    ("a roll to the side and on", 2.5, |s| Wish {
        dodge: once(s, 1.0).then_some(Vec2::X),
        ..if s > 1.0 { run(6.0, 0.0) } else { runs(s) }
    }),
    ("a leap and on", 3.0, |s| Wish {
        leap: once(s, 1.0).then_some(Vec3::new(0.0, 6.0, -7.0)),
        ..runs(s)
    }),
    ("a leap and a stop", 3.0, |s| Wish {
        leap: once(s, 1.0).then_some(Vec3::new(0.0, 6.0, -7.0)),
        ..if s < 1.0 { runs(s) } else { Wish::default() }
    }),
    ("up a ladder", 4.0, |s| Wish {
        climb: Some(if s < 0.5 { 0.0 } else { 4.0 }),
        ..default()
    }),
    ("down a ladder", 4.0, |s| Wish {
        climb: Some(if s < 0.5 { 0.0 } else { -4.0 }),
        ..default()
    }),
    ("blows on the run", 3.0, |s| Wish {
        deed: if once(s, 1.0) {
            Some((Deed::Attack(0), 0.5))
        } else if once(s, 1.5) {
            Some((Deed::Attack(1), 0.5))
        } else {
            None
        },
        ..runs(s)
    }),
];

fn begins(name: &str) -> Vec3 {
    match name {
        "up a ladder" => Vec3::Y * 1.0,
        "down a ladder" => Vec3::Y * (PLATFORM - 0.05),
        _ => Vec3::ZERO,
    }
}

/// Changes of the speed from one picture to the next, in metres per second.
#[derive(Default)]
struct Jerks {
    places: BTreeMap<&'static str, [Vec3; 2]>,
    seen: BTreeMap<&'static str, Vec<(f32, f32)>>,
}

impl Jerks {
    fn see(&mut self, what: &'static str, seconds: f32, place: Vec3, rate: f32) {
        if let Some([a, b]) = self.places.get(what).copied() {
            let jerk = (place - 2.0 * b + a).length() * rate;
            self.seen.entry(what).or_default().push((jerk, seconds));
            self.places.insert(what, [b, place]);
        } else {
            self.places.insert(what, [place; 2]);
        }
    }
}

fn watch(jerks: &mut Jerks, picture: &Picture, rate: f32) {
    let places = [
        ("hips", picture.joint(HIPS)),
        ("chest", picture.joint(SPINE[2])),
        ("head", picture.joint(HEAD)),
        ("left hand", picture.hand(Side::Left)),
        ("right hand", picture.hand(Side::Right)),
        ("left elbow", picture.joint(Side::Left.elbow())),
        ("right elbow", picture.joint(Side::Right.elbow())),
        ("left knee", picture.joint(Side::Left.calf())),
        ("right knee", picture.joint(Side::Right.calf())),
        ("left foot", picture.joint(Side::Left.foot())),
        ("right foot", picture.joint(Side::Right.foot())),
    ];
    for (what, place) in places {
        jerks.see(what, picture.seconds, place, rate);
    }
}

/// Blows are sudden, and `held` looks at them.
fn calm() -> impl Iterator<Item = (&'static str, f32, Script)> {
    SCRIPTS.into_iter().filter(|(name, ..)| !name.starts_with("blows"))
}

#[test]
fn nothing_jerks() {
    /// Metres per second by which the speed of a joint may change from one picture to the next with so many pictures a second.
    /// Whoever jumps by a hand's breadth is far beyond that.
    const MOST: f32 = 20.0;
    const RATE: f32 = 240.0;
    let mut wrong = Vec::new();
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        for (name, seconds, script) in calm() {
            let mut jerks = Jerks::default();
            play(&model, 0, RATE, seconds, begins(name), script, |picture| {
                watch(&mut jerks, picture, RATE)
            });
            for (what, seen) in jerks.seen {
                // First of all he comes down from the pose of the file.
                let seen = seen.into_iter().filter(|(_, at)| *at > 0.3);
                let (jerk, at) = seen.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or_default();
                if jerk > MOST {
                    wrong.push(format!("{hero:?}, {name}: the {what} by {jerk:.0} m/s at {at:.3} s"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Which foot goes first may differ, but not how he leans into a start, a bend or a stop.
#[test]
fn everybody_leans_in_the_same_way_however_many_pictures_he_gets() {
    /// Pictures a second that hold a picture for every moment of the others.
    const FINEST: usize = 720;
    let joints = [HIPS, SPINE[2], HEAD];
    let mut wrong = Vec::new();
    for hero in [HeroId::Ambra, HeroId::Toro] {
        let model = Model::load(hero);
        // A body that turns over or has just taken hold of a rung is quick, and a picture that comes later shows it farther on.
        for (name, seconds, script) in calm().filter(|(name, ..)| !name.contains("roll")) {
            let mut finest = Vec::new();
            play(&model, 0, FINEST as f32, seconds, begins(name), script, |picture| {
                finest.push(joints.map(|joint| picture.joint(joint)))
            });
            for rate in [30, 45, 60, 90, 120, 144] {
                let (mut most, mut at, mut what) = (0.0, 0.0, 0);
                let mut number = 0;
                play(&model, 0, rate as f32, seconds, begins(name), script, |picture| {
                    number += FINEST / rate;
                    let Some(places) = finest.get(number - 1).filter(|_| picture.seconds > 0.3) else {
                        return;
                    };
                    for (i, joint) in joints.into_iter().enumerate() {
                        let apart = picture.joint(joint).distance(places[i]);
                        if apart > most {
                            (most, at, what) = (apart, picture.seconds, i);
                        }
                    }
                });
                println!("{hero:?}, {name}, {rate} pictures: {most:.3} m at {at:.2} s for joint {what}");
                // With few pictures everything is seen up to a picture later, and a head goes at 8 m/s compared to the body.
                if most > 0.02 + 8.0 / rate as f32 {
                    wrong.push(format!(
                        "{hero:?}, {name}: {most:.3} m with {rate} pictures at {at:.2} s"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Whoever runs, lands and turns does not stop in between for the length of a picture.
#[test]
fn nobody_hesitates_between_standing_and_running() {
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        for (name, seconds, script) in calm().filter(|(name, ..)| !name.contains("short") && !name.contains("ladder")) {
            for rate in [30.0, 60.0, 144.0] {
                let mut last = (true, 0.0);
                play(&model, 0, rate, seconds, begins(name), script, |picture| {
                    let stands = picture.parts.motion.stands();
                    if stands != last.0 {
                        let lasted = picture.seconds - last.1;
                        assert!(
                            lasted > 0.06,
                            "{hero:?}, {name}, {rate} pictures: stands {} for {lasted:.3} s until {:.2} s",
                            last.0,
                            picture.seconds
                        );
                        last = (stands, picture.seconds);
                    }
                });
            }
        }
    }
}

/// Prints the worst moments. To look for faults.
#[test]
#[ignore = "prints a table"]
fn table() {
    let only = std::env::var("ONLY").unwrap_or_default();
    let rates: Vec<f32> = std::env::var("RATES").map_or(vec![60.0, 240.0], |rates| {
        rates.split(',').filter_map(|rate| rate.parse().ok()).collect()
    });
    let hero = std::env::var("HERO")
        .ok()
        .and_then(|key| HeroId::ALL.iter().copied().find(|hero| hero.key() == key));
    let model = Model::load(hero.unwrap_or(HeroId::Ambra));
    for (name, seconds, script) in SCRIPTS {
        if !name.contains(&only) {
            continue;
        }
        println!("{name}");
        let mut rows: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for rate in &rates {
            let mut jerks = Jerks::default();
            play(&model, 0, *rate, seconds, begins(name), script, |picture| {
                watch(&mut jerks, picture, *rate)
            });
            for (what, mut seen) in jerks.seen {
                seen.retain(|(_, at)| *at > 0.3);
                seen.sort_by(|a, b| b.0.total_cmp(&a.0));
                let mut worst: Vec<(f32, f32)> = Vec::new();
                for (jerk, at) in seen {
                    if worst.len() < 4 && worst.iter().all(|(_, other)| (other - at).abs() > 0.05) {
                        worst.push((jerk, at));
                    }
                }
                let worst: Vec<_> = worst
                    .iter()
                    .map(|(jerk, at)| format!("{jerk:5.2} at {at:.3}"))
                    .collect();
                rows.entry(what)
                    .or_default()
                    .push(format!("{rate:>4}: {}", worst.join(", ")));
            }
        }
        for (what, rows) in rows {
            println!("   {what:<12} {}", rows.join("  |  "));
        }
    }
}

mod game;
