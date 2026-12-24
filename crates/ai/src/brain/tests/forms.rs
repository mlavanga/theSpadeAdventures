//! The forms of attack that came with the full game, and what a miss costs: a charge, an eruption, a ray, an opening.

use std::f32::consts::FRAC_PI_2;

use ts_collision::{Floor, Shape};

use super::*;

/// A roll of the hero in metres and seconds, from `assets/data/hero.ron`.
const ROLL: (f32, f32) = (4.0, 0.42);

/// Every attack of some forms with its owner, the lords included.
fn attacks(is_one: impl Fn(&Form) -> bool) -> Vec<(EnemyKind, u8)> {
    let of = |kind: &EnemyKind| {
        let attacks = species(*kind).attacks.iter().enumerate();
        let found = attacks.filter(|(_, attack)| is_one(&attack.form));
        found.map(|(index, _)| (*kind, index as u8)).collect::<Vec<_>>()
    };
    let found: Vec<_> = EnemyKind::ALL.iter().flat_map(of).collect();
    assert!(!found.is_empty(), "nobody attacks like that");
    found
}

fn charges() -> Vec<(EnemyKind, u8)> {
    attacks(|form| matches!(form, Form::Charge { .. }))
}

fn eruptions() -> Vec<(EnemyKind, u8)> {
    attacks(|form| matches!(form, Form::Erupt { .. }))
}

fn rays() -> Vec<(EnemyKind, u8)> {
    attacks(|form| matches!(form, Form::Beam { .. }))
}

fn data((kind, index): (EnemyKind, u8)) -> &'static Attack {
    &species(kind).attacks[usize::from(index)]
}

/// Somebody stands so far away from the hero in the middle, on his side of +X, and begins to announce this attack.
fn duel((kind, index): (EnemyKind, u8), apart: f32, solids: Solids, difficulty: Difficulty) -> Arena {
    let mut arena = Arena::new(solids, Vec3::ZERO);
    arena.difficulty = difficulty;
    let height = arena.solids.ground(apart, 0.0);
    let foe = arena.add(kind, vec3(apart, height, 0.0), None);
    foe.yaw = FRAC_PI_2;
    foe.brain.alarm(Vec3::ZERO);
    (foe.brain.sees, foe.brain.look) = (true, 0.0);
    foe.brain.enter(Mood::Close(index), 0.0);
    assert!(arena.turns.take(0, trial(difficulty)));
    while arena.foes[0].brain.mood != Mood::Windup(index) {
        arena.step();
        assert!(arena.steps < 60, "{kind:?} does not begin with attack {index}");
    }
    arena
}

/// Until this share of the warning is over.
fn warn(arena: &mut Arena, share: f32) {
    while matches!(arena.foes[0].brain.mood, Mood::Windup(_)) && arena.foes[0].brain.share() < share {
        arena.step();
    }
}

/// Until the strike is over.
fn finish(arena: &mut Arena) {
    while matches!(arena.foes[0].brain.mood, Mood::Windup(_) | Mood::Strike(_)) {
        arena.step();
        assert!(arena.steps < 60 * 20, "it never ends");
    }
}

/// The hero rolls this way. The enemies go on meanwhile.
fn roll(arena: &mut Arena, way: Vec3) {
    arena.run_to = way * (ROLL.0 / ROLL.1);
    arena.run(ROLL.1);
    arena.run_to = Vec3::ZERO;
}

/// For how long somebody has said that he stands open, every time.
fn openings(arena: &Arena) -> Vec<f32> {
    arena.opened.iter().map(|(.., seconds)| *seconds).collect()
}

#[test]
fn it_hits_whoever_stands_still() {
    for attack in attacks(|form| matches!(form, Form::Charge { .. } | Form::Erupt { .. } | Form::Beam { .. })) {
        let (near, far) = data(attack).reach;
        for difficulty in Difficulty::ALL {
            for apart in [near + 0.1, 0.5 * (near + far), far - 0.1] {
                let mut arena = duel(attack, apart, open(), *difficulty);
                finish(&mut arena);
                arena.run(0.2);
                let blows: Vec<f32> = arena.blows.iter().map(|blow| blow.2).collect();
                assert_eq!(
                    blows,
                    [data(attack).damage],
                    "{attack:?} on {difficulty:?} from {apart} m"
                );
                assert!(arena.opened.is_empty(), "{attack:?} has hit and stands open");
            }
        }
    }
}

#[test]
fn it_misses_whoever_rolls_aside_at_the_end_of_the_warning_and_then_stands_open() {
    for attack in attacks(|form| matches!(form, Form::Charge { .. } | Form::Erupt { .. } | Form::Beam { .. })) {
        let exposes = data(attack).exposes;
        let (near, far) = data(attack).reach;
        for difficulty in Difficulty::ALL {
            for apart in [near + 0.1, 0.5 * (near + far), far - 0.1] {
                for side in [Vec3::Z, Vec3::NEG_Z] {
                    let what = format!("{attack:?} on {difficulty:?} from {apart} m");
                    let mut arena = duel(attack, apart, open(), *difficulty);
                    warn(&mut arena, 0.9);
                    roll(&mut arena, side);
                    finish(&mut arena);
                    assert!(arena.blows.is_empty(), "{what} hits whoever rolls aside");
                    let wanted: &[f32] = if exposes > 0.0 { &[exposes] } else { &[] };
                    assert_eq!(openings(&arena), wanted, "{what}");
                    let Some((begun, ..)) = arena.opened.first().copied() else {
                        continue;
                    };
                    // It stays where it is and does not follow him with its eyes until the time is over.
                    let end = begun + (exposes / STEP_SECONDS) as u32;
                    let (mut place, mut yaw) = (arena.foes[0].body.feet, arena.foes[0].yaw);
                    while arena.steps + 2 < end {
                        arena.step();
                        let foe = &arena.foes[0];
                        assert_eq!(foe.brain.mood, Mood::Recover, "{what} does not wait");
                        if arena.steps < begun + 40 {
                            // Whoever has run slides a little.
                            (place, yaw) = (foe.body.feet, foe.yaw);
                        }
                        let moved = foe.body.feet.distance(place);
                        assert!(moved < 0.1 && (foe.yaw - yaw).abs() < 0.05, "{what} moves by {moved}");
                    }
                    arena.run(0.1);
                    assert_ne!(arena.foes[0].brain.mood, Mood::Recover, "{what} never gets up");
                }
            }
        }
    }
}

#[test]
fn a_charge_ends_at_a_trunk_and_leaves_it_open_for_longer() {
    for attack in charges() {
        let Form::Charge { crash, .. } = data(attack).form else {
            unreachable!()
        };
        let radius = species(attack.0).radius;
        assert!(crash > data(attack).exposes);
        for rolls in [true, false] {
            // Right behind the hero.
            let solids = plain(vec![trunk(-2.0, 0.1, 0.8)]);
            let mut arena = duel(attack, data(attack).reach.0 + 2.0, solids, Difficulty::Medio);
            warn(&mut arena, 0.9);
            if rolls {
                roll(&mut arena, Vec3::Z);
            }
            finish(&mut arena);
            assert_eq!(arena.blows.len(), usize::from(!rolls), "{attack:?}: {:?}", arena.blows);
            assert_eq!(openings(&arena), [crash], "{attack:?}");
            let place = arena.foes[0].body.feet;
            let gap = flat(place - vec3(-2.0, 0.0, 0.1)).length() - 0.8 - radius;
            assert!((0.0..0.25).contains(&gap), "{attack:?} stops {gap} m before the trunk");
            let end = arena.steps + (crash / STEP_SECONDS) as u32;
            while arena.steps + 3 < end {
                arena.step();
                let foe = &arena.foes[0];
                assert_eq!(foe.brain.mood, Mood::Recover, "{attack:?}");
                assert!(foe.body.feet.distance(place) < 0.05, "{attack:?} comes free");
            }
            arena.run(0.2);
            assert_ne!(arena.foes[0].brain.mood, Mood::Recover, "{attack:?} never comes free");
        }
    }
}

#[test]
fn a_charge_goes_on_past_a_trunk_that_it_only_brushes_and_over_a_slope() {
    for attack in charges() {
        let radius = species(attack.0).radius;
        let apart = data(attack).reach.0 + 2.0;
        let hill = |x: f32, _: f32| 0.36 * (-x).max(0.0);
        let steps = |x: f32, _: f32| 0.3 * ((-x).clamp(0.0, 3.0)).floor();
        for (what, solids) in [
            ("a trunk aside", plain(vec![trunk(-2.0, 0.93 * (0.8 + radius), 0.8)])),
            ("a slope", Solids::new(120.0, 121, hill, Vec::new(), Vec::new())),
            ("low steps", Solids::new(120.0, 241, steps, Vec::new(), Vec::new())),
        ] {
            let mut arena = duel(attack, apart, solids, Difficulty::Medio);
            warn(&mut arena, 0.9);
            roll(&mut arena, Vec3::NEG_Z);
            finish(&mut arena);
            assert_eq!(openings(&arena), [data(attack).exposes], "{attack:?} stops at {what}");
            let x = arena.foes[0].body.feet.x;
            assert!(x < -4.0, "{attack:?} gets to {x} past {what}");
        }
        // But a wall of earth is as hard as a trunk.
        let wall = |x: f32, _: f32| if x < -3.0 { 4.0 } else { 0.0 };
        let mut arena = duel(
            attack,
            apart,
            Solids::new(120.0, 241, wall, Vec::new(), Vec::new()),
            Difficulty::Medio,
        );
        warn(&mut arena, 0.9);
        roll(&mut arena, Vec3::NEG_Z);
        finish(&mut arena);
        assert!(
            openings(&arena)[0] > data(attack).exposes,
            "{attack:?} runs through a wall"
        );
    }
}

#[test]
fn blows_and_shocks_do_not_look_like_a_trunk() {
    for attack in charges() {
        for (what, push, pace) in [
            ("a hammer", vec3(4.0, 0.0, 0.0), 1.0),
            ("a net", Vec3::ZERO, 0.5),
            ("a shock", Vec3::ZERO, 0.0),
        ] {
            let mut arena = duel(attack, data(attack).reach.0 + 2.0, open(), Difficulty::Medio);
            warn(&mut arena, 0.9);
            roll(&mut arena, Vec3::Z);
            (arena.foes[0].push, arena.foes[0].pace) = (push, pace);
            arena.run(0.15);
            (arena.foes[0].push, arena.foes[0].pace) = (Vec3::ZERO, 1.0);
            finish(&mut arena);
            assert_eq!(
                openings(&arena),
                [data(attack).exposes],
                "{attack:?} stops because of {what}"
            );
        }
    }
}

/// In how many of thirty fights this is its first attack against a hero who stands still in the middle.
fn begins_with((kind, index): (EnemyKind, u8), trunks: &[Capsule]) -> usize {
    let is_first = |seed: &u64| {
        let mut arena = Arena::new(plain(trunks.to_vec()), Vec3::ZERO);
        let foe = arena.add(kind, vec3(9.0, 0.0, 0.0), None);
        foe.brain = Brain::new(kind, 0, *seed, None);
        foe.brain.alarm(Vec3::ZERO);
        while arena.told.is_empty() && arena.steps < 60 * 20 {
            arena.step();
        }
        arena
            .told
            .first()
            .is_some_and(|(.., mood)| *mood == Mood::Windup(index))
    };
    (0..30).filter(is_first).count()
}

#[test]
fn it_runs_at_a_hero_before_a_trunk_but_not_into_a_trunk_before_him() {
    let drill = EnemyKind::SentinellaTrivella;
    let charge = charges().into_iter().find(|attack| attack.0 == drill);
    let charge = charge.expect("the drill runs through people");
    let usual = begins_with(charge, &[]);
    assert!(usual >= 12, "{usual} of 30 fights begin with a charge");
    // With his back to a trunk, as anybody would try it.
    let back = begins_with(charge, &[trunk(-1.0, 0.0, 0.6)]);
    assert_eq!(back, usual, "a trunk behind the hero keeps it from its charge");
    // With one before him it would run into it, or brush against it.
    for aside in [0.0, 0.4, 0.75, -0.75] {
        let begun = begins_with(charge, &[trunk(2.5, aside, 0.3)]);
        assert_eq!(begun, 0, "it runs into a trunk {aside} m beside the middle of its way");
    }
    // One beside its way hardly ever matters: it has taken some steps before it begins.
    for aside in [1.2, -1.2] {
        let begun = begins_with(charge, &[trunk(2.5, aside, 0.3)]);
        assert!(begun as f32 > 0.8 * usual as f32, "{begun} instead of {usual} times");
    }
    // A ring of posts through which it sees him, but through which it does not fit.
    let post = |i: i32| {
        let turn = i as f32 * std::f32::consts::TAU / 12.0;
        trunk(2.6 * libm::cosf(turn), 2.6 * libm::sinf(turn), 0.12)
    };
    let mut arena = Arena::new(plain((0..12).map(post).collect()), Vec3::ZERO);
    arena.add(drill, vec3(9.0, 0.0, 0.0), None).brain.alarm(Vec3::ZERO);
    arena.run(60.0);
    let sees = arena.foes[0].brain.sees;
    let begun = arena.told.iter().filter(|(.., mood)| *mood == Mood::Windup(charge.1));
    assert!(sees && begun.count() == 0, "it runs into the posts");
}

#[test]
fn a_charge_slides_past_others() {
    for attack in charges() {
        let mut arena = duel(attack, 9.0, open(), Difficulty::Medio);
        // Somebody has walked into its way.
        for (i, at) in [vec3(4.0, 0.0, 0.5), vec3(-2.0, 0.0, -0.4)].into_iter().enumerate() {
            let foe = arena.add(EnemyKind::TrollDiFango, at, None);
            foe.brain.alarm(Vec3::ZERO);
            foe.brain.pause = 60.0 + i as f32;
        }
        let mut deepest = 0.0_f32;
        while matches!(arena.foes[0].brain.mood, Mood::Windup(_) | Mood::Strike(_)) {
            arena.step();
            for other in &arena.foes[1..] {
                deepest = deepest.max(overlap(&arena.foes[0].body, &other.body));
            }
        }
        assert!(deepest < 0.25, "{attack:?} runs {deepest:.2} m deep into another");
        assert!(arena.foes[0].body.feet.x < 2.0, "{attack:?} is held up");
    }
}

#[test]
fn roots_spare_a_hero_on_a_platform() {
    for attack in eruptions() {
        for height in [2.2, 4.0, 10.0] {
            let top = vec3(0.0, height, 5.0);
            let floor = Floor {
                center: top,
                radius: 3.0,
            };
            let solids = || Solids::new(120.0, 121, |_, _| 0.0, Vec::new(), vec![floor]);
            // He gets up there while it warns.
            let mut arena = duel(attack, 9.0, solids(), Difficulty::Medio);
            warn(&mut arena, 0.4);
            arena.hero = Mover::at(Shape::HERO, top + Vec3::Y * 0.02);
            warn(&mut arena, 1.0);
            let mark = arena.foes[0].brain.mark().expect("it strikes");
            assert!(
                mark.distance(top.with_y(0.0)) < 0.01,
                "{attack:?}: the ring lies on the ground below him, not at {mark}"
            );
            finish(&mut arena);
            assert!(arena.blows.is_empty(), "{attack:?} reaches a platform {height} m up");
            assert!((arena.hero.feet.y - height).abs() < 0.05, "he stands there");
            // And it does not try as long as he is there.
            let mut arena = Arena::new(solids(), top + Vec3::Y * 0.02);
            arena.add(attack.0, vec3(9.0, 0.0, 0.0), None).brain.alarm(top);
            arena.run(20.0);
            let tries = arena
                .told
                .iter()
                .filter(|(.., mood)| *mood == Mood::Windup(attack.1))
                .count();
            assert_eq!(tries, 0, "{attack:?} at a platform {height} m up");
        }
        // The stump of a tree is no platform.
        let stump = Capsule::new(vec3(0.0, -2.0, 5.0), vec3(0.0, 0.2, 5.0), 1.0);
        let mut arena = duel(attack, 9.0, plain(vec![stump]), Difficulty::Medio);
        warn(&mut arena, 0.4);
        arena.hero = Mover::at(Shape::HERO, vec3(0.0, 1.22, 5.0));
        finish(&mut arena);
        assert_eq!(arena.blows.len(), 1, "{attack:?} does not reach a stump");
    }
}

#[test]
fn a_slope_between_them_does_not_matter_to_what_goes_over_the_ground() {
    for attack in attacks(|form| matches!(form, Form::Charge { .. } | Form::Erupt { .. })) {
        for slope in [0.3, -0.3] {
            // The hero stands 3 m higher or lower.
            let hill = Solids::new(120.0, 121, |x, _| slope * x, Vec::new(), Vec::new());
            let mut arena = duel(attack, 10.0, hill, Difficulty::Medio);
            finish(&mut arena);
            assert_eq!(arena.blows.len(), 1, "{attack:?} on a slope of {slope}");
        }
    }
}

#[test]
fn the_ring_goes_with_the_hero_until_it_is_fixed_and_lies_where_it_lands() {
    for attack in eruptions() {
        let Form::Erupt { radius, .. } = data(attack).form else {
            unreachable!()
        };
        for (turns, difficulty) in [
            (false, Difficulty::Medio),
            (false, Difficulty::Difficile),
            (true, Difficulty::Difficile),
        ] {
            let mut arena = duel(attack, 14.0, open(), difficulty);
            arena.run_to = Vec3::Z * 5.0;
            arena.run(0.1);
            // It lies ahead of him, and its place does not jump.
            let mut last = arena.foes[0].brain.mark().expect("it warns");
            while arena.foes[0].brain.share() < 0.78 {
                arena.step();
                let mark = arena.foes[0].brain.mark().expect("it warns");
                let ahead = mark - arena.hero.feet;
                assert!(ahead.z > 0.5 && ahead.x.abs() < 0.1, "{attack:?}: {ahead} ahead of him");
                assert!(mark.distance(last) < 0.15, "{attack:?}: the ring jumps");
                last = mark;
            }
            warn(&mut arena, 0.85);
            let fixed = arena.foes[0].brain.mark().expect("it warns");
            if turns {
                arena.run_to = Vec3::Z * -8.0;
            }
            while let Some(mark) = arena.foes[0].brain.mark() {
                assert_eq!(mark, fixed, "{attack:?}: the ring has been fixed");
                let blows = arena.blows.len();
                arena.step();
                if arena.blows.len() > blows {
                    assert!(flat(arena.hero.feet - fixed).length() <= radius + 0.1);
                }
            }
            assert_eq!(
                arena.blows.len(),
                usize::from(!turns),
                "{attack:?} on {difficulty:?}, he turns: {turns}"
            );
        }
    }
}

#[test]
fn a_ray_is_stopped_by_a_trunk_and_by_nothing_else() {
    for attack in rays() {
        // The trunk stands beside the line at first. Then the hero steps behind it.
        let at = vec3(4.0, 0.0, 2.2);
        let mut arena = duel(attack, 12.0, plain(vec![trunk(at.x, at.z, 0.7)]), Difficulty::Medio);
        warn(&mut arena, 0.2);
        arena.hero = Mover::at(Shape::HERO, vec3(0.0, 0.02, 3.3));
        warn(&mut arena, 0.95);
        let end = arena.foes[0].brain.mark().expect("it warns");
        let gap = flat(end - at).length() - 0.7;
        assert!(
            (-0.01..0.1).contains(&gap),
            "{attack:?}: the ray ends {gap} m before the trunk"
        );
        finish(&mut arena);
        assert!(arena.blows.is_empty(), "{attack:?} goes through a trunk");

        // It aims past a trunk, and then somebody pushes it, so that the trunk stands between them.
        for (pushed, hits) in [(0.0, 1), (0.5, 0)] {
            let beside = trunk(6.0, 0.95, 0.7);
            let mut arena = duel(attack, 12.0, plain(vec![beside]), Difficulty::Medio);
            warn(&mut arena, 0.85);
            let body = &mut arena.foes[0].body;
            *body = Mover::at(body.shape, body.feet + Vec3::Z * pushed);
            finish(&mut arena);
            assert_eq!(arena.blows.len(), hits, "{attack:?}, pushed by {pushed} m");
        }

        // Nothing stops it behind the place at which it aims: going straight back does not help.
        let mut arena = duel(attack, 12.0, open(), Difficulty::Medio);
        warn(&mut arena, 0.9);
        let end = arena.foes[0].brain.mark().expect("it warns");
        assert!(
            end.x < -1.0,
            "{attack:?}: it goes on behind the hero, but it ends at {end}"
        );
        arena.run_to = vec3(-4.0, 0.0, 0.0);
        finish(&mut arena);
        assert_eq!(arena.blows.len(), 1, "{attack:?} ends in front of whoever steps back");
    }
}

#[test]
fn whoever_is_rooted_stays_where_it_is_and_turns_with_the_hero() {
    let rooted: Vec<EnemyKind> = EnemyKind::ALL
        .iter()
        .copied()
        .filter(|kind| species(*kind).is_rooted())
        .collect();
    assert_eq!(rooted.len(), 2);
    for kind in rooted {
        let mut arena = Arena::new(open(), vec3(9.0, 0.0, 0.0));
        arena.add(kind, Vec3::ZERO, None).brain.alarm(vec3(9.0, 0.0, 0.0));
        // Others push and shove around it.
        for i in 0..3 {
            arena
                .add(EnemyKind::RagnoTessitore, vec3(1.5, 0.0, i as f32 - 1.0), None)
                .brain
                .alarm(vec3(9.0, 0.0, 0.0));
        }
        // Before its first attack it has time to look at him, and he runs around it, up to it and away again.
        arena.foes[0].brain.pause = 12.0;
        let (mut looks, mut attacks) = (0, 0);
        for step in 0..60 * 40 {
            let out = arena.hero.feet.normalize_or(Vec3::X);
            let wanted = [9.0, 5.0][step / 300 % 2];
            let nearer = (wanted - flat(arena.hero.feet).length()).clamp(-3.0, 3.0);
            arena.run_to = out.cross(Vec3::Y) * 5.0 + flat(out) * nearer;
            let told = arena.told.len();
            arena.step();
            let foe = &arena.foes[0];
            assert!(
                flat(foe.body.feet).length() < 0.01,
                "{kind:?} walks to {}",
                foe.body.feet
            );
            let is_ahead = flat(arena.hero.feet).normalize_or(Vec3::X).dot(heading(foe.yaw)) > 0.8;
            if (120..720).contains(&step) {
                looks += u32::from(is_ahead);
            }
            for (_, id, mood) in &arena.told[told..] {
                if *id == 0 && matches!(mood, Mood::Windup(_)) {
                    attacks += 1;
                    assert!(is_ahead, "{kind:?} attacks what is behind it");
                }
            }
        }
        assert!(looks > 570, "{kind:?} looks at him in {looks} of 600 steps");
        assert!(attacks >= 5, "{kind:?} attacks {attacks} times");
    }
}

/// Runs into a trunk, and then something happens to it.
fn stuck(kind: EnemyKind) -> (Arena, f32) {
    let charge = charges()
        .into_iter()
        .find(|attack| attack.0 == kind)
        .expect("it charges");
    let Form::Charge { crash, .. } = data(charge).form else {
        unreachable!()
    };
    let solids = plain(vec![trunk(-2.0, 0.0, 0.8)]);
    let mut arena = duel(charge, 8.0, solids, Difficulty::Medio);
    warn(&mut arena, 0.9);
    roll(&mut arena, Vec3::Z);
    finish(&mut arena);
    (arena, crash)
}

#[test]
fn a_blow_or_a_stun_does_not_help_whoever_stands_open() {
    let kind = EnemyKind::SentinellaTrivella;
    type Happens = fn(&mut Arena);
    let cases: [(&str, Happens); 4] = [
        ("nothing", |_| {}),
        ("a hard blow", |arena| {
            let Arena { foes, turns, .. } = arena;
            foes[0].brain.stagger(0.45, turns);
        }),
        ("a stun", |arena| {
            arena.foes[0].pace = 0.0;
            arena.run(0.7);
            arena.foes[0].pace = 1.0;
        }),
        ("a swarm", |arena| {
            arena.foes[0].is_distracted = true;
            arena.run(0.7);
            arena.foes[0].is_distracted = false;
        }),
    ];
    for (what, happens) in cases {
        let (mut arena, crash) = stuck(kind);
        let end = arena.steps + (crash / STEP_SECONDS) as u32;
        let (place, yaw) = (arena.foes[0].body.feet, arena.foes[0].yaw);
        arena.run(0.4);
        happens(&mut arena);
        while arena.steps + 3 < end {
            arena.step();
            let foe = &arena.foes[0];
            assert_eq!(foe.brain.mood, Mood::Recover, "{what} sets it free");
            assert!(foe.body.feet.distance(place) < 0.05, "after {what} it walks away");
            assert!((foe.yaw - yaw).abs() < 0.1, "after {what} it turns");
        }
        arena.run(0.3);
        assert_ne!(arena.foes[0].brain.mood, Mood::Recover, "{what} holds it for ever");
        arena.run(15.0);
        assert!(!arena.told.is_empty(), "after {what} it does not go on");
    }
}

#[test]
fn a_roll_through_a_blow_counts_as_a_miss() {
    for (kind, index) in attacks(|form| matches!(form, Form::Swipe { .. } | Form::Leap { .. })) {
        let attack = &species(kind).attacks[usize::from(index)];
        if attack.exposes == 0.0 {
            continue;
        }
        let apart = if attack.reach.0 > 0.0 {
            attack.reach.0 + 0.5
        } else {
            0.5 * attack.reach.1
        };
        for (rolls, is_open) in [(true, true), (false, false)] {
            let mut arena = duel((kind, index), apart, open(), Difficulty::Medio);
            // He stays where he is, but nothing hurts him.
            arena.untouchable = if rolls { 9.0 } else { 0.0 };
            finish(&mut arena);
            arena.run(0.1);
            assert_eq!(arena.blows.is_empty(), rolls, "{kind:?}, attack {index}");
            let wanted: &[f32] = if is_open { &[attack.exposes] } else { &[] };
            assert_eq!(openings(&arena), wanted, "{kind:?}, attack {index}, he rolls: {rolls}");
            // Nobody hangs open in the air.
            assert!(arena.foes[0].body.ground.is_some(), "{kind:?}");
        }
    }
}

#[test]
fn armour_shrugs_off_blows_except_in_an_opening() {
    let kind = EnemyKind::TrollDiPietra;
    assert!(species(kind).armour);
    let slam = species(kind).attacks.iter().position(|attack| attack.exposes > 0.0);
    let slam = slam.expect("it has a weakness") as u8;
    let seconds = |strikes: bool| {
        let mut arena = duel((kind, slam), 1.8, open(), Difficulty::Medio);
        while matches!(arena.foes[0].brain.mood, Mood::Windup(_)) {
            if strikes && arena.steps.is_multiple_of(12) {
                arena.foes[0].brain.flinch();
            }
            arena.step();
            assert!(arena.steps < 60 * 10, "blows hold it up for ever");
        }
        arena.steps
    };
    assert_eq!(seconds(true), seconds(false), "blows hold it up");
    let mut arena = duel((kind, slam), 1.8, open(), Difficulty::Medio);
    assert!(arena.foes[0].brain.is_guarded());
    warn(&mut arena, 0.9);
    roll(&mut arena, vec3(-0.6, 0.0, 0.8));
    finish(&mut arena);
    assert_eq!(openings(&arena), [species(kind).attacks[usize::from(slam)].exposes]);
    assert!(!arena.foes[0].brain.is_guarded(), "its cracks do not glow");
    arena.run(3.0);
    assert!(arena.foes[0].brain.is_guarded());
    // Everybody else has none.
    assert!(!Brain::new(EnemyKind::TrollDiFango, 0, 1, None).is_guarded());
}
