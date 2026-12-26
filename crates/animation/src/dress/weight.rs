//! Looks whether the bodies have weight: hands and feet hold the rungs of a ladder, one foot carries whoever turns on the spot, and
//! whoever starts to run or stops needs his feet for that.

use std::f32::consts::TAU;

use bevy::prelude::*;
use ts_contracts::Deed;
use ts_core::HeroId;

use super::film::{LANDS, Model, Moment, PLATFORM, deed, ladder, leap, let_go, on_ladder, walk};
use super::held::{Jumps, QUICK, grip};
use super::{Parts, looks};
use crate::looks::Look;
use crate::motion::{Foot, Footing};
use crate::pose::{HIPS, JOINTS, SPINE, Side};

/// As far as this a hand, a foot or its place may be wrong.
const NEARLY: f32 = 0.02;
/// Radius of a rung as `ts_flora` draws it.
const RUNG: f32 = 0.033;
/// Metres per second on a ladder, from hero.ron.
const CLIMBS: f32 = 4.0;

/// A place on the body in the frame of its model, turned and shifted as the body is shown.
fn shown(parts: &Parts, place: Vec3) -> Vec3 {
    let shown = &parts.motion.shown;
    shown.place + shown.turn * place
}

fn joint(parts: &Parts, joint: usize) -> Vec3 {
    shown(parts, parts.rig.place_of(&parts.motion.shown.pose, joint))
}

/// How thick a sole is below the ball of the foot, measured at the model that stands there.
fn sole(model: &Model, look: &Look) -> f32 {
    let rest = model.parts();
    let ball = rest.rig.place_of(&rest.rig.rest, Side::Left.ball());
    let corners = model.corners(&rest);
    let below = corners
        .iter()
        .filter(|corner| (corner.x - ball.x).abs() < 0.05 && (corner.z - ball.z).abs() < 0.04 && corner.y < 0.1);
    let lowest = below.map(|corner| corner.y).fold(f32::MAX, f32::min);
    assert!(lowest.abs() < 0.03, "the sole is {lowest} m high");
    (ball.y - lowest) * look.size
}

#[test]
fn hands_and_feet_hold_the_rungs_of_a_ladder() {
    let (vine, _) = ladder();
    let rungs = vine.rungs.expect("it is a ladder");
    let limbs = ["the left hand", "the right hand", "the left foot", "the right foot"];
    let mut wrong = Vec::new();
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        let look = looks().of(*hero);
        let thick = sole(&model, look);
        for way in [1.0, -1.0] {
            let high = |s: f32| if way > 0.0 { CLIMBS * s } else { PLATFORM - CLIMBS * s };
            let seconds = PLATFORM / CLIMBS;
            let mut since: [Option<(Vec3, f32)>; 4] = [None; 4];
            let (mut frames, mut hands, mut feet, mut slides) = (0, 0, 0, 0.0_f32);
            let mut jumps = Jumps::default();
            let climb = ("on a ladder", seconds, |s| on_ladder(look, high(s), way * CLIMBS));
            model.play(climb, 0, |s, parts, _| {
                let what = |limb: usize| {
                    format!(
                        "{hero:?}, {} {:.2} m above the ground: {}",
                        ["down", "up"][usize::from(way > 0.0)],
                        high(s),
                        limbs[limb]
                    )
                };
                // Out of the frame of the model into one that stands on the ground.
                let there = |place: Vec3| (place + Vec3::Y * look.soles) * look.size + Vec3::Y * high(s);
                let ends = [
                    there(shown(parts, grip(parts, Side::Left).translation.into())),
                    there(shown(parts, grip(parts, Side::Right).translation.into())),
                    there(joint(parts, Side::Left.ball())),
                    there(joint(parts, Side::Right.ball())),
                ];
                let holds = parts.motion.holds;
                for (limb, end) in ends.into_iter().enumerate() {
                    let jump = jumps.see(limbs[limb].to_owned(), end);
                    if jump > QUICK {
                        wrong.push(format!("{} jumps by {jump:.3} m", what(limb)));
                    }
                    if !holds[limb] {
                        since[limb] = None;
                        continue;
                    }
                    let (first, _) = *since[limb].get_or_insert((end, s));
                    slides = slides.max(first.distance(end));
                    if first.distance(end) > NEARLY {
                        wrong.push(format!("{} slides by {:.3} m", what(limb), first.distance(end)));
                    }
                    let is_foot = limb > 1;
                    let up = if is_foot { RUNG + thick } else { 0.0 };
                    let number = ((vine.anchor.y + up - end.y) / rungs.step).round().max(1.0);
                    let off = Vec2::new(end.y - up - (vine.anchor.y - number * rungs.step), end.z - 0.42);
                    let on_planks = is_foot && (end.y - thick - PLATFORM).abs() < NEARLY;
                    if !on_planks && (off.length() > NEARLY || end.x.abs() > rungs.half) {
                        wrong.push(format!(
                            "{} is {off:.3} m beside rung {number}, {:.2} aside",
                            what(limb),
                            end.x
                        ));
                    }
                }
                // Near the ground there are no rungs for the feet, and on the last metre they step onto the planks.
                if holds[..2] == [false; 2] {
                    wrong.push(format!("{} and the other one hold nothing", what(0)));
                }
                if (2.0..PLATFORM - 1.0).contains(&high(s)) {
                    frames += 1;
                    hands += holds[..2].iter().filter(|holds| **holds).count();
                    feet += holds[2..].iter().filter(|holds| **holds).count();
                }
            });
            let share = |count: usize| count as f32 / frames as f32;
            println!(
                "{hero:?} {way:+}: {:.2} hands, {:.2} feet on rungs, slides {slides:.4} m",
                share(hands),
                share(feet)
            );
            assert!(
                share(hands) > 1.0 && share(feet) > 0.6,
                "{hero:?}: {} hands and {} feet",
                share(hands),
                share(feet)
            );
        }
    }
    assert!(
        wrong.is_empty(),
        "{} faults\n{}",
        wrong.len(),
        wrong[..wrong.len().min(40)].join("\n")
    );
}

/// Whoever stops on a ladder brings his step to an end and then holds it with hands and feet.
#[test]
fn whoever_rests_on_a_ladder_holds_it_with_hands_and_feet() {
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        let look = looks().of(*hero);
        for stops in [3.0, 3.3, 3.7, 4.2, 4.6] {
            let climb = ("resting on a ladder", 1.6, |s: f32| {
                let high = (2.0 + CLIMBS * s).min(stops);
                on_ladder(look, high, if high < stops { CLIMBS } else { 0.0 })
            });
            model.play(climb, 0, |seconds, parts, _| {
                assert!(
                    seconds < 1.2 || parts.motion.holds == [true; 4],
                    "{hero:?} holds {:?} at {stops} m after {seconds:.2} s",
                    parts.motion.holds
                );
            });
        }
    }
}

/// Where a body is on the ground while it runs, turns and stands: the test has to add up what the rules would have done.
#[derive(Default)]
struct Trail {
    place: Vec3,
    yaw: f32,
}

impl Trail {
    fn follow(&mut self, moment: &Moment) {
        self.yaw += moment.turning * moment.dt;
        self.place += Quat::from_rotation_y(self.yaw) * moment.moved.with_y(0.0);
    }

    fn there(&self, place: Vec3) -> Vec3 {
        self.place + Quat::from_rotation_y(self.yaw) * place
    }
}

/// Looks at the feet of a body: those that rest stay where they are, and one of them always does.
#[derive(Default)]
struct Steps {
    trail: Trail,
    rests: [Option<Vec3>; 2],
    /// How often a foot was lifted, and the longest way of one that ought to rest.
    count: usize,
    slides: f32,
    jumps: Jumps,
    /// How much quicker than usual his limbs may be.
    haste: f32,
    wrong: Vec<String>,
}

impl Steps {
    fn see(&mut self, what: &str, seconds: f32, parts: &Parts, moment: &Moment) {
        self.rest(what, seconds, parts, moment);
        self.flow(what, seconds, parts);
    }

    fn rest(&mut self, what: &str, seconds: f32, parts: &Parts, moment: &Moment) {
        self.trail.follow(moment);
        let rig = &parts.rig;
        for (side, foot) in Side::BOTH.into_iter().zip(&parts.motion.feet) {
            let ball = self.trail.there(joint(parts, side.ball()));
            let rest = &mut self.rests[side as usize];
            if foot.is_off() {
                self.count += usize::from(rest.take().is_some());
                continue;
            }
            let slid = ball.distance(*rest.get_or_insert(ball));
            self.slides = self.slides.max(slid);
            if slid > NEARLY {
                self.wrong.push(format!(
                    "{what}: the {side:?} foot slides by {slid:.3} m at {seconds:.2} s"
                ));
            }
            let high = ball.y - rig.place_of(&rig.rest, side.ball()).y;
            if high.abs() > NEARLY {
                self.wrong.push(format!(
                    "{what}: the {side:?} foot rests {high:.3} m above the ground at {seconds:.2} s"
                ));
            }
        }
        if self.rests == [None; 2] {
            self.wrong.push(format!("{what}: no foot rests at {seconds:.2} s"));
        }
    }

    /// Nothing below the chest may jump. The hips are heavier than a knee.
    fn flow(&mut self, what: &str, seconds: f32, parts: &Parts) {
        let limbs = Side::BOTH.map(|side| [side.calf(), side.foot()]);
        for place in limbs.into_iter().flatten().chain([HIPS]) {
            let most = (1.0 + self.haste) * if place == HIPS { 0.35 * QUICK } else { QUICK };
            let jump = self
                .jumps
                .see(JOINTS[place].to_owned(), self.trail.there(joint(parts, place)));
            if jump > most {
                self.wrong.push(format!(
                    "{what}: {} jumps by {jump:.3} m at {seconds:.2} s",
                    JOINTS[place]
                ));
            }
        }
    }
}

fn complain(wrong: &[String]) {
    assert!(
        wrong.is_empty(),
        "{} faults\n{}",
        wrong.len(),
        wrong[..wrong.len().min(40)].join("\n")
    );
}

#[test]
fn one_foot_always_rests_in_a_full_turn_on_the_spot() {
    let mut wrong = Vec::new();
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        // As quickly as he turns to an enemy, and slowly.
        for speed in [14.0, -14.0, 7.0, -3.0] {
            let what = format!("{hero:?} with {speed}");
            let takes = TAU / f32::abs(speed);
            let turn = ("turning on the spot", takes + 1.2, |s: f32| Moment {
                turning: if s > 0.0 && s <= takes { speed } else { 0.0 },
                ..walk(0.0, 0.0)
            });
            // At the full speed of the rules a foot has to get round half of the body with one step of 0.15 s. Even on the shortest way it
            // gains 0.09 m per frame with that, and its knee swings round on top of it.
            let haste = if f32::abs(speed) > 10.0 { 0.5 } else { 0.0 };
            let mut steps = Steps { haste, ..default() };
            let mut twist = 0.0_f32;
            let mut last = 0.0;
            model.play(turn, 0, |seconds, parts, moment| {
                steps.see(&what, seconds, parts, moment);
                for foot in &parts.motion.feet {
                    twist = twist.max(foot.away.abs());
                }
                let ahead = parts.motion.shown.turn * Vec3::Z;
                last = ahead.x.atan2(ahead.z);
            });
            println!(
                "{what}: {} steps, slides {:.4} m, a leg twisted by {twist:.2}",
                steps.count, steps.slides
            );
            if !(3..=9).contains(&steps.count) {
                steps.wrong.push(format!("{what}: {} steps", steps.count));
            }
            if twist > 1.2 {
                steps.wrong.push(format!("{what}: a leg is twisted by {twist:.2}"));
            }
            if last.abs() > 0.02 {
                steps.wrong.push(format!("{what}: he still looks {last:.2} aside"));
            }
            wrong.append(&mut steps.wrong);
        }
    }
    complain(&wrong);
}

/// Speed of a hero who runs from the beginning on and brakes after some seconds, with the numbers of hero.ron.
fn run(seconds: f32, brakes: f32) -> f32 {
    let (start, stop, top) = (41.0, 52.0, 6.0);
    if seconds < brakes {
        (start * seconds).min(top)
    } else {
        (top - stop * (seconds - brakes)).max(0.0)
    }
}

/// How far the chest is ahead of the hips, as an angle.
fn lean(parts: &Parts) -> f32 {
    let way = joint(parts, SPINE[2]) - joint(parts, HIPS);
    way.z.atan2(way.y)
}

#[test]
fn whoever_starts_to_run_pushes_himself_off_and_bends_ahead() {
    let mut wrong = Vec::new();
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        let mut steps = Steps::default();
        let mut first: Option<[Vec3; 2]> = None;
        let (mut most, mut before, mut stays, mut step) = (0.0_f32, None, 0.0, 0.0_f32);
        model.play(
            ("starting", 0.6, |s| walk(0.0, run(s, 1.0))),
            0,
            |seconds, parts, moment| {
                steps.trail.follow(moment);
                steps.flow(&format!("{hero:?} at the start"), seconds, parts);
                let balls = Side::BOTH.map(|side| steps.trail.there(joint(parts, side.ball())));
                let first = *first.get_or_insert(balls);
                let rests = |i: usize| balls[i].distance(first[i]) < NEARLY;
                // The foot from which he pushes himself off.
                if rests(0) || rests(1) {
                    stays = seconds;
                }
                let bends = lean(parts);
                let before = *before.get_or_insert(bends);
                if seconds < 0.3 {
                    most = most.max(bends - before);
                }
                step = step.max((balls[0].z - balls[1].z).abs());
            },
        );
        println!("{hero:?} pushes for {stays:.2} s, bends by {most:.2} and steps {step:.2} m");
        if stays < 0.12 {
            wrong.push(format!("{hero:?} leaves both places after {stays:.2} s"));
        }
        if !(0.2..0.6).contains(&most) {
            wrong.push(format!("{hero:?} bends ahead by {most:.2}"));
        }
        if step < 0.75 {
            wrong.push(format!("{hero:?} takes a first step of {step:.2} m"));
        }
        wrong.append(&mut steps.wrong);
    }
    complain(&wrong);
}

#[test]
fn whoever_stops_does_it_with_his_feet() {
    let mut wrong = Vec::new();
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        // Wherever his feet are at that moment: this is more than a double step.
        for brakes in [0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5] {
            let what = format!("{hero:?} braking after {brakes} s");
            // The rules stop him within 0.12 s, and a foot that swings ahead is twice as fast as he is: 0.2 m per frame.
            let mut steps = Steps {
                haste: 0.5,
                ..default()
            };
            // Lean and height of the hips at the end, and the least of both since he brakes.
            let (mut last, mut least) = (Vec2::ZERO, Vec2::MAX);
            let stop = ("stopping", brakes + 1.4, |s| walk(0.0, run(s, brakes)));
            model.play(stop, 0, |seconds, parts, moment| {
                last = Vec2::new(lean(parts), joint(parts, HIPS).y);
                if seconds > brakes {
                    least = least.min(last);
                }
                // He stands still from here on.
                if seconds < brakes + 6.0 / 52.0 + 0.05 {
                    steps.trail.follow(moment);
                    if seconds > brakes - 0.1 {
                        steps.flow(&what, seconds, parts);
                    }
                    return;
                }
                steps.see(&what, seconds, parts, moment);
            });
            let [back, sinks] = (last - least).to_array();
            println!(
                "{what}: {} steps, slides {:.4} m, bends back by {back:.2} and sinks by {sinks:.3} m",
                steps.count, steps.slides
            );
            if steps.count > 4 {
                steps.wrong.push(format!("{what}: {} steps", steps.count));
            }
            if !(0.08..0.5).contains(&back) || !(0.03..0.15).contains(&sinks) {
                steps
                    .wrong
                    .push(format!("{what}: bends back by {back:.2} and sinks by {sinks:.3} m"));
            }
            wrong.append(&mut steps.wrong);
        }
    }
    complain(&wrong);
}

/// Whatever he did before, some time later he stands on both feet and stays there.
fn ends_on_both_feet(what: &str, steps: &mut Steps, parts: &Parts) {
    for (side, foot) in Side::BOTH.into_iter().zip(&parts.motion.feet) {
        if foot.is_off() {
            steps
                .wrong
                .push(format!("{what}: the {side:?} foot is still on its way at the end"));
        }
    }
}

/// A phone shows fewer pictures in a second than a computer, but the same steps.
#[test]
fn feet_rest_with_every_frame_rate() {
    let mut wrong = Vec::new();
    for hero in [HeroId::Toro, HeroId::Iara] {
        let model = Model::load(hero);
        for rate in [20.0, 30.0, 144.0] {
            let takes = TAU / 14.0;
            let turn = ("turning on the spot", takes + 1.2, |s: f32| Moment {
                turning: if s > 0.0 && s <= takes { 14.0 } else { 0.0 },
                ..walk(0.0, 0.0)
            });
            let what = format!("{hero:?} turning at {rate} Hz");
            let mut steps = Steps::default();
            let mut last = 0.0;
            model.play_at(rate, turn, 0, |seconds, parts, moment| {
                steps.rest(&what, seconds, parts, moment);
                last = seconds;
                if seconds > takes + 1.1 {
                    ends_on_both_feet(&what, &mut steps, parts);
                }
            });
            assert!(last > takes + 1.1, "the film ends after {last} s");
            println!("{what}: {} steps, slides {:.4} m", steps.count, steps.slides);
            wrong.append(&mut steps.wrong);
            for brakes in [0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5] {
                let what = format!("{hero:?} braking after {brakes} s at {rate} Hz");
                let mut steps = Steps::default();
                let stop = ("stopping", brakes + 1.4, |s| walk(0.0, run(s, brakes)));
                model.play_at(rate, stop, 0, |seconds, parts, moment| {
                    // The rules stop him within 0.12 s, and he may be in the middle of a frame then.
                    if seconds < brakes + 6.0 / 52.0 + 0.05 + 1.0 / rate {
                        steps.trail.follow(moment);
                        return;
                    }
                    steps.rest(&what, seconds, parts, moment);
                    if seconds > brakes + 1.3 {
                        ends_on_both_feet(&what, &mut steps, parts);
                    }
                });
                println!("{what}: {} steps, slides {:.4} m", steps.count, steps.slides);
                wrong.append(&mut steps.wrong);
            }
        }
    }
    complain(&wrong);
}

/// Whoever comes down stands where he has landed.
#[test]
fn feet_rest_after_a_landing() {
    let mut wrong = Vec::new();
    // On the run, and on his way down from one place and from another.
    let leaps = [6.0, 3.0, 1.5, 0.8, 0.0].map(|speed| {
        let stop = move |s: f32| {
            let mut moment = leap(s);
            moment.velocity.z = (speed - 52.0 * (s - 1.2).max(0.0)).max(0.0);
            moment
        };
        (
            format!("a leap at {speed} m/s"),
            1.2,
            Box::new(stop) as Box<dyn Fn(f32) -> Moment>,
        )
    });
    let falls = [0.4, 1.0, 2.0].map(|high| {
        let fall = move |s: f32| let_go(s, high);
        (
            format!("a fall of {high} m"),
            LANDS,
            Box::new(fall) as Box<dyn Fn(f32) -> Moment>,
        )
    });
    let landings: Vec<_> = leaps.into_iter().chain(falls).collect();
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        for (name, lands, at) in &landings {
            let what = format!("{hero:?} after {name}");
            let mut steps = Steps::default();
            model.play(("landing", lands + 1.15, at), 0, |seconds, parts, moment| {
                if seconds < lands + 0.45 {
                    steps.trail.follow(moment);
                    return;
                }
                steps.rest(&what, seconds, parts, moment);
                if seconds > lands + 1.1 {
                    ends_on_both_feet(&what, &mut steps, parts);
                }
            });
            println!("{what}: {} steps, slides {:.4} m", steps.count, steps.slides);
            wrong.append(&mut steps.wrong);
        }
    }
    complain(&wrong);
}

/// Whoever dodges or dashes away from where he stands does not push himself off when that is over: he runs already.
#[test]
fn nothing_holds_the_feet_of_whoever_runs_on_after_a_dodge() {
    let model = Model::load(HeroId::Ambra);
    let stands = |s: f32| s <= 0.0;
    let dodge = ("after a dodge", 1.2, |s: f32| {
        if stands(s) {
            walk(0.0, 0.0)
        } else {
            deed(Deed::Dodge, s, 9.0)
        }
    });
    let dash = ("after a dash", 1.2, |s: f32| match s {
        _ if stands(s) => walk(0.0, 0.0),
        _ if s < 0.42 => Moment {
            footing: Footing::Dash,
            ..deed(Deed::Cast(1), s, 28.0)
        },
        _ => walk(0.0, 9.0),
    });
    let see = |what: &str, wrong: &mut Vec<String>, seconds: f32, parts: &Parts, moment: &Moment| {
        let runs = seconds > 0.0 && moment.act.deed.is_none() && moment.footing == Footing::Ground;
        if runs && parts.motion.feet.iter().any(Foot::is_held) {
            wrong.push(format!("{what}: the ground holds a foot at {seconds:.2} s"));
        }
    };
    let mut wrong = Vec::new();
    model.play(dodge, 0, |s, parts, moment| see(dodge.0, &mut wrong, s, parts, moment));
    model.play(dash, 0, |s, parts, moment| see(dash.0, &mut wrong, s, parts, moment));
    complain(&wrong);
}

/// A pause stops everybody in the middle of his step, whatever he does.
#[test]
fn nobody_moves_a_foot_in_a_pause() {
    let model = Model::load(HeroId::Toro);
    let look = looks().of(HeroId::Toro);
    let see = |what: &str, wrong: &mut Vec<String>, seconds: f32, parts: &Parts, moment: &Moment| {
        let moved = model.moves_in_a_pause(parts, moment, 0);
        if moved > 1e-3 {
            wrong.push(format!("{what}: a joint moves by {moved:.3} m at {seconds:.2} s"));
        }
    };
    let mut wrong = Vec::new();
    let turn = ("turning on the spot", 0.8, |s: f32| Moment {
        turning: if s > 0.0 && s <= TAU / 14.0 { 14.0 } else { 0.0 },
        ..walk(0.0, 0.0)
    });
    model.play(turn, 0, |s, parts, moment| see(turn.0, &mut wrong, s, parts, moment));
    let run = ("starting and stopping", 1.8, |s| walk(0.0, run(s, 1.0)));
    model.play(run, 0, |s, parts, moment| see(run.0, &mut wrong, s, parts, moment));
    let climb = ("on a ladder", PLATFORM / CLIMBS, |s| {
        on_ladder(look, CLIMBS * s, CLIMBS)
    });
    model.play(climb, 0, |s, parts, moment| see(climb.0, &mut wrong, s, parts, moment));
    complain(&wrong);
}
