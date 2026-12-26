//! What the harness above leaves out: he runs with the speeds of the game itself, looks where he runs already instead of where he wants to
//! go, and strikes on the way.

use std::f32::consts::TAU;

use super::*;

/// Seconds after which he strikes or turns back, at six moments of a round of his steps.
const BEGINS: [f32; 6] = [1.5, 1.56, 1.62, 1.68, 1.74, 1.8];
const RATE: f32 = 240.0;

/// One step on foot with the numbers of hero.ron, as `Step::run` of `ts_player` has it. Whoever strikes is slower and looks to `foe`.
fn runs_on(rules: &mut Rules, way: Vec2, foe: Vec3, blow: Option<(u8, f32)>) {
    let (body, act) = (&mut rules.body, &mut rules.act);
    (rules.feet, rules.yaw, rules.way) = (body.mover.feet, body.yaw, Way::Free);
    if act.deed.is_some() {
        act.seconds += STEP_SECONDS;
        if act.seconds >= act.lasts {
            act.deed = None;
        }
    }
    if let Some((number, lasts)) = blow {
        act.begin(Deed::Attack(number), lasts);
    }
    let is_busy = act.deed.is_some();
    let mover = &mut body.mover;
    let wish = Vec3::new(way.x, 0.0, way.y).normalize_or_zero() * if is_busy { 0.35 * 6.0 } else { 6.0 };
    let is_slower = wish.length_squared() < mover.velocity.length_squared();
    let most = STEP_SECONDS * if is_slower { 52.0 } else { 41.0 };
    mover.velocity += (wish - mover.velocity).clamp_length_max(most);
    mover.feet += mover.velocity * STEP_SECONDS;
    let course = mover.velocity;
    if is_busy || course.length() > 0.3 {
        body.turn_to(if is_busy { foe } else { course }, 14.0 * STEP_SECONDS);
    }
}

/// Plays `step`, which gets the seconds, and shows every picture until `ends`.
fn plays(model: &Model, held: u8, ends: f32, mut step: impl FnMut(f32, &mut Rules), mut see: impl FnMut(&Picture)) {
    let (vine, floor) = ladder();
    let (vines, floors) = ([vine], [floor]);
    let figure = Figure { hero: model.hero, held };
    let look = looks().of(model.hero);
    let mut parts = model.parts();
    let mut rules = Rules::new(Vec3::ZERO);
    let (mut since, mut steps) = (0.37 * STEP_SECONDS, 0_u32);
    for picture in 0..(ends * RATE) as u32 {
        since += 1.0 / RATE;
        while since >= STEP_SECONDS {
            since -= STEP_SECONDS;
            parts.before = rules.body.mover.velocity;
            step(steps as f32 * STEP_SECONDS, &mut rules);
            steps += 1;
        }
        let share = since / STEP_SECONDS;
        let turned = crate::motion::wrap(rules.body.yaw - rules.yaw);
        let at = Transform::from_translation(rules.feet.lerp(rules.body.mover.feet, share))
            .with_rotation(Quat::from_rotation_y(rules.yaw + turned * share));
        let sight = Sight {
            dt: 1.0 / RATE,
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
        see(&Picture {
            seconds: picture as f32 / RATE,
            parts: &parts,
            at,
            size: look.size,
            soles: look.soles,
        });
    }
}

/// Plays `step`, and returns what hops farthest from one picture to the next after `begins`, if that is farther than `most` metres.
fn hops(
    model: &Model,
    held: u8,
    (begins, ends): (f32, f32),
    most: impl Fn(&str) -> f32,
    step: impl FnMut(f32, &mut Rules),
) -> Option<(f32, String)> {
    let mut jerks = Jerks::default();
    plays(model, held, ends, step, |shown| watch(&mut jerks, shown, RATE));
    let all = jerks.seen.into_iter().flat_map(|(what, seen)| {
        let most = most(what);
        let seen = seen.into_iter().map(|(jerk, at)| (jerk / RATE, at));
        seen.filter(move |(far, at)| *at > begins && *far > most)
            .map(move |(far, at)| {
                (
                    far,
                    format!(
                        "{what} by {:.0} cm in one picture, {:.2} s after {begins}",
                        100.0 * far,
                        at - begins
                    ),
                )
            })
    });
    all.max_by(|a, b| a.0.total_cmp(&b.0))
}

/// The worst of all plays that begin at six moments of a round of his steps.
fn worst(plays: impl Iterator<Item = Option<(f32, String)>>) -> Option<String> {
    plays.flatten().max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, what)| what)
}

/// The ground lets go of feet that are on their way: they must not be somewhere else in the next picture.
#[test]
fn legs_do_not_hop_when_he_strikes_on_the_run_or_turns_back() {
    // As far as in `nothing_jerks`.
    let most = |what: &str| {
        if what.contains("foot") || what.contains("knee") {
            20.0 / RATE
        } else {
            f32::MAX
        }
    };
    let (ahead, back) = (Vec2::new(0.3, -6.0), Vec2::new(1.0, 5.9));
    let mut wrong = Vec::new();
    for &hero in HeroId::ALL {
        let model = Model::load(hero);
        for (does, before, after, strikes) in [
            ("strikes on the run", ahead, ahead, true),
            ("turns back on the run", ahead, back, false),
            ("strikes and steps back", back, back, true),
        ] {
            let plays = BEGINS.into_iter().map(|begins| {
                hops(&model, 0, (begins, begins + 0.5), most, |s, rules| {
                    let way = way_at(s, begins, before, after);
                    runs_on(
                        rules,
                        way,
                        Vec3::NEG_Z,
                        (strikes && once(s, begins)).then_some((0, 0.6)),
                    );
                })
            });
            wrong.extend(worst(plays).map(|worst| format!("{hero:?} {does}: {worst}")));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// No arm is quick enough for half a metre in 4 ms, however hard the blow is.
#[test]
fn hands_do_not_flip_when_he_steps_back_and_strikes() {
    let most = |what: &str| if what.contains("hand") { 0.5 } else { f32::MAX };
    let mut wrong = Vec::new();
    // The weapons and the length of their first blow in weapons.ron.
    for (hero, held, lasts) in [
        (HeroId::Toro, 1, 0.72),
        (HeroId::Iara, 0, 0.62),
        (HeroId::Iara, 1, 0.58),
        (HeroId::Zeno, 0, 0.36),
        (HeroId::Zeno, 1, 0.95),
    ] {
        let model = Model::load(hero);
        // He turns to the enemy to the left or to the right.
        for (side, x) in [("left", -1.0), ("right", 1.0)] {
            let plays = BEGINS.into_iter().map(|begins| {
                hops(&model, held, (begins, begins + lasts + 0.3), most, |s, rules| {
                    let way = if s < 0.5 { Vec2::ZERO } else { Vec2::new(x, 5.9) };
                    runs_on(rules, way, Vec3::NEG_Z, once(s, begins).then_some((0, lasts)));
                })
            });
            wrong.extend(worst(plays).map(|worst| format!("{hero:?} with weapon {held}, {side}: {worst}")));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Every weapon with the lengths of its blows in weapons.ron. Whoever has only one repeats it.
const BLOWS: [(HeroId, u8, &[f32]); 8] = [
    (HeroId::Ambra, 0, &[0.48, 0.48]),
    (HeroId::Ambra, 1, &[0.30, 0.30, 0.50]),
    (HeroId::Toro, 0, &[1.15, 1.15]),
    (HeroId::Toro, 1, &[0.72, 0.88]),
    (HeroId::Iara, 0, &[0.62, 0.62]),
    (HeroId::Iara, 1, &[0.58, 0.58, 0.80]),
    (HeroId::Zeno, 0, &[0.36, 0.44]),
    (HeroId::Zeno, 1, &[0.95, 0.95]),
];

/// He stands or goes these ways before and during his blows, seen from an enemy in the north.
const WAYS: [(&str, Vec2, Vec2); 8] = [
    ("standing", Vec2::ZERO, Vec2::ZERO),
    ("ahead", Vec2::new(0.3, -6.0), Vec2::new(0.3, -6.0)),
    ("to the left", Vec2::new(-6.0, 0.0), Vec2::new(-6.0, 0.0)),
    ("to the right", Vec2::new(6.0, 0.0), Vec2::new(6.0, 0.0)),
    ("back", Vec2::new(0.0, 6.0), Vec2::new(0.0, 6.0)),
    ("back and aside", Vec2::new(-3.0, 5.0), Vec2::new(-3.0, 5.0)),
    ("ahead, then back", Vec2::new(0.3, -6.0), Vec2::new(0.0, 6.0)),
    ("back, then to the right", Vec2::new(0.0, 6.0), Vec2::new(6.0, 0.0)),
];

/// Where he goes at this second.
fn way_at(seconds: f32, begins: f32, before: Vec2, after: Vec2) -> Vec2 {
    match seconds {
        s if s < 0.5 => Vec2::ZERO,
        s if s < begins => before,
        _ => after,
    }
}

/// The blow that begins at this second, if they follow each other from `begins` on.
fn next_blow(blows: &[f32], begins: f32, seconds: f32) -> Option<(u8, f32)> {
    let mut at = begins;
    blows.iter().enumerate().find_map(|(number, lasts)| {
        let is_next = once(seconds, at);
        // The next step of the rules after the one with which it ends.
        at += ((lasts / STEP_SECONDS).ceil() + 1.0) * STEP_SECONDS;
        is_next.then_some((number as u8, *lasts))
    })
}

/// The same for every weapon, for blows that follow each other, and whichever way he walks.
#[test]
fn hands_do_not_flip_whichever_way_he_walks_and_however_often_he_strikes() {
    let most = |what: &str| if what.contains("hand") { 0.5 } else { f32::MAX };
    let mut wrong = Vec::new();
    for (hero, held, blows) in BLOWS {
        let model = Model::load(hero);
        let lasts: f32 = blows.iter().sum();
        for (walks, before, after) in WAYS {
            let plays = [BEGINS[0], BEGINS[3]].into_iter().map(|begins| {
                hops(&model, held, (begins, begins + lasts + 0.4), most, |s, rules| {
                    let way = way_at(s, begins, before, after);
                    runs_on(rules, way, Vec3::NEG_Z, next_blow(blows, begins, s));
                })
            });
            wrong.extend(worst(plays).map(|worst| format!("{hero:?} with weapon {held}, {walks}: {worst}")));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Whoever steps back from an enemy turns his hips past the front from one side to the other, and not once around.
#[test]
fn nobody_wrings_his_waist() {
    /// Degrees by which one of the three joints of the back may be turned at most. The hardest blow of Toro alone needs 70.
    const MOST: f32 = 100.0;
    let mut wrong = Vec::new();
    for (hero, held, blows) in BLOWS {
        let model = Model::load(hero);
        for (walks, before, after) in WAYS {
            let mut worst = (0.0_f32, 0.0);
            let step = |s: f32, rules: &mut Rules| {
                let way = way_at(s, BEGINS[0], before, after);
                runs_on(rules, way, Vec3::NEG_Z, next_blow(blows, BEGINS[0], s));
            };
            plays(&model, held, 4.0, step, |shown| {
                let (rig, pose) = (&shown.parts.rig, &shown.parts.motion.shown.pose);
                for joint in SPINE {
                    let turned = pose.turns[joint].angle_between(rig.rest.turns[joint]).to_degrees();
                    if turned > worst.0 {
                        worst = (turned, shown.seconds);
                    }
                }
            });
            if worst.0 > MOST {
                wrong.push(format!(
                    "{hero:?} with weapon {held}, {walks}: {:.0} degrees after {:.2} s",
                    worst.0, worst.1
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Feet that are being set down go on when a blow or a shot begins and ends, and those of whoever leaps off leave the ground from where
/// they are.
#[test]
fn legs_do_not_hop_when_he_strikes_or_leaps_in_mid_step() {
    let most = |what: &str| {
        if what.contains("foot") || what.contains("knee") {
            20.0 / RATE
        } else {
            f32::MAX
        }
    };
    let ahead = Vec2::new(0.3, -6.0);
    let mut wrong = Vec::new();
    for (hero, held, lasts) in [
        (HeroId::Ambra, 0, 0.48),
        (HeroId::Zeno, 1, 0.95),
        (HeroId::Toro, 1, 0.72),
    ] {
        let model = Model::load(hero);
        for after in [0.05, 0.1, 0.2, 0.3] {
            for (does, before, then) in [("stops", ahead, Vec2::ZERO), ("sets out", Vec2::ZERO, ahead)] {
                let strikes = BEGINS.into_iter().map(|begins| {
                    hops(&model, held, (begins, begins + lasts + 0.6), most, |s, rules| {
                        let blow = once(s, begins + after);
                        runs_on(
                            rules,
                            way_at(s, begins, before, then),
                            Vec3::NEG_Z,
                            blow.then_some((0, lasts)),
                        );
                    })
                });
                wrong.extend(
                    worst(strikes).map(|worst| format!("{hero:?} {does} and strikes after {after} s: {worst}")),
                );
                let leaps = BEGINS.into_iter().map(|begins| {
                    hops(&model, held, (begins, begins + after + 0.3), most, |s, rules| {
                        let way = way_at(s, begins, before, then);
                        if s < begins + after {
                            runs_on(rules, way, Vec3::NEG_Z, None);
                        } else {
                            let leap = once(s, begins + after).then_some(Vec3::new(way.x, 5.0, way.y));
                            rules.step(&Wish {
                                leap,
                                run: way,
                                ..default()
                            });
                        }
                    })
                });
                wrong.extend(worst(leaps).map(|worst| format!("{hero:?} {does} and leaps after {after} s: {worst}")));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// A roll breaks off whatever he does, in any direction, and goes on from there. Its clip turns the hips once around, so the short way from
/// the pose before is on the other side a moment later.
#[test]
fn whoever_rolls_out_of_a_blow_does_not_flip_over() {
    /// Metres from one picture to the next. The clip of the roll itself needs 0.12 for a hand.
    const MOST: f32 = 0.2;
    const BEGINS: f32 = 0.7;
    let mut wrong = Vec::new();
    for (hero, held, blows) in BLOWS {
        let model = Model::load(hero);
        for (does, deed, lasts) in [
            ("a blow", Deed::Attack(0), blows[0]),
            ("the first power", Deed::Cast(0), 0.6),
            ("the second power", Deed::Cast(1), 0.6),
        ] {
            let plays = (0..48).map(|i| {
                let after = BEGINS + lasts * [0.2, 0.45, 0.7][i / 16];
                let way = Vec2::from_angle(i as f32 * TAU / 8.0);
                // Towards the enemy, or away from him, so that the hips look elsewhere than the chest.
                let runs = Vec2::new(0.3, if i / 8 % 2 == 0 { -6.0 } else { 5.9 });
                let worst = hops(
                    &model,
                    held,
                    (after, after + ROLLS + 0.3),
                    |_| MOST,
                    |s, rules| {
                        if s < after {
                            runs_on(rules, runs, Vec3::NEG_Z, None);
                            if once(s, BEGINS) {
                                rules.act.begin(deed, lasts);
                            }
                        } else {
                            rules.step(&Wish {
                                dodge: once(s, after).then_some(way),
                                run: 6.0 * way,
                                ..default()
                            });
                        }
                    },
                );
                worst.map(|(far, what)| {
                    (
                        far,
                        format!(
                            "{what}, {:.2} s into it, runs {runs:.1}, rolls {way:.1}",
                            after - BEGINS
                        ),
                    )
                })
            });
            wrong.extend(worst(plays).map(|worst| format!("{hero:?} with weapon {held}, {does}: {worst}")));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Whoever holds a weapon with both hands bends his elbows in a blow, and they do not change sides from one picture to the next.
#[test]
fn elbows_do_not_snap_in_a_blow() {
    /// Metres from one picture to the next.
    const MOST: f32 = 0.2;
    let most = |what: &str| if what.contains("elbow") { MOST } else { f32::MAX };
    let mut wrong = Vec::new();
    for (hero, held, blows) in BLOWS {
        let model = Model::load(hero);
        let lasts: f32 = blows.iter().sum();
        for (walks, before, after) in WAYS {
            let plays = [BEGINS[0], BEGINS[3]].into_iter().map(|begins| {
                hops(&model, held, (begins, begins + lasts + 0.4), most, |s, rules| {
                    let way = way_at(s, begins, before, after);
                    runs_on(rules, way, Vec3::NEG_Z, next_blow(blows, begins, s));
                })
            });
            wrong.extend(worst(plays).map(|worst| format!("{hero:?} with weapon {held}, {walks}: {worst}")));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
