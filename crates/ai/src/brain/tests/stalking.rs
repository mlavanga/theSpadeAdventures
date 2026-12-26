//! Whoever stalks the hero, and whoever comes out of the ground right before him.

use std::f32::consts::FRAC_PI_2;

use super::*;

const JAGUAR: EnemyKind = EnemyKind::GiaguaroDOmbra;

/// A hero in the middle who looks along +X, and one of these who has found him and comes from this side.
fn hunt(kind: EnemyKind, seed: u64, solids: Solids) -> Arena {
    let mut arena = Arena::new(solids, Vec3::ZERO);
    let from = 20.0 * heading(seed as f32);
    let foe = arena.add(kind, from, None);
    foe.brain = Brain::new(kind, 0, seed, None);
    foe.brain.alarm(Vec3::ZERO);
    arena
}

/// Cosine of the angle between where the hero looks and where the first enemy is: below 0 it is behind him.
fn seen(arena: &Arena) -> f32 {
    let way = flat(arena.foes[0].body.feet - arena.hero.feet);
    way.normalize_or_zero().dot(arena.gaze)
}

/// Turns the eyes of a hero who stands, as fast as this.
fn look(arena: &mut Arena, way: Vec3, speed: f32) {
    let wanted = libm::atan2f(arena.gaze.cross(way).y, arena.gaze.dot(way));
    let turn = wanted.clamp(-speed * STEP_SECONDS, speed * STEP_SECONDS);
    let yaw = libm::atan2f(-arena.gaze.x, -arena.gaze.z) + turn;
    arena.gaze = heading(yaw);
}

/// What a hero does in every step while it is around him.
type Does = fn(&mut Arena);

/// What the first enemy does to a hero in two minutes.
#[derive(Default)]
struct Hunt {
    strikes: f32,
    /// Those that it announced behind his back, and those that it carried out there.
    begun_behind: f32,
    struck_behind: f32,
    /// Seconds in which he could have seen it before it announced anything.
    shown: f32,
}

fn count(sum: &mut Hunt, does: Does, difficulty: Difficulty, seed: u64, solids: Solids) {
    let mut arena = hunt(JAGUAR, seed, solids);
    arena.difficulty = difficulty;
    // Somebody else whom he fights with, if this hero does.
    arena
        .add(EnemyKind::TrollDiFango, vec3(7.0, 0.0, 3.0), None)
        .brain
        .alarm(Vec3::ZERO);
    let mut was_behind = false;
    for _ in 0..120 * 60 {
        does(&mut arena);
        let told = arena.told.len();
        arena.step();
        let is_behind = seen(&arena) < 0.0;
        let one = |is: bool| f32::from(u8::from(is));
        for (_, id, mood) in arena.told[told..].iter().copied() {
            match mood {
                Mood::Windup(_) if id == 0 => was_behind = is_behind,
                Mood::Strike(_) if id == 0 => {
                    sum.strikes += 1.0;
                    sum.begun_behind += one(was_behind);
                    sum.struck_behind += one(is_behind);
                }
                _ => {}
            }
        }
        let is_hidden = matches!(arena.foes[0].brain.mood, Mood::Chase | Mood::Close(_));
        sum.shown += STEP_SECONDS * one(is_hidden && seen(&arena) > 0.5 && arena.steps > 60 * 5);
    }
}

/// Trunks all around, none right beside the hero.
fn forest(seed: u64) -> Solids {
    let mut rng = Rng::new(seed, "trunks");
    let trunks = (0..60).map(|_| {
        let at = rng.heading() * rng.range(3.0, 40.0);
        trunk(at.x, at.z, rng.range(0.4, 1.0))
    });
    plain(trunks.collect())
}

#[test]
fn it_strikes_from_behind_in_most_of_its_attacks() {
    let heroes: [(&str, Does); 4] = [
        ("stands", |arena| arena.run_to = Vec3::ZERO),
        ("runs here and there", |arena| {
            let turn = arena.steps / 150;
            arena.run_to = heading(2.4 * turn as f32) * [6.0, 6.0, 0.0][turn as usize % 3];
        }),
        ("fights somebody else", |arena| {
            let way = flat(arena.foes[1].body.feet - arena.hero.feet).normalize_or(Vec3::X);
            look(arena, way, 6.0);
        }),
        ("looks around", |arena| {
            let way = heading(1.9 * (arena.steps / 200) as f32);
            look(arena, way, 3.0);
        }),
    ];
    for (what, does) in heroes {
        for difficulty in Difficulty::ALL {
            let mut sum = Hunt::default();
            for seed in 0..4 {
                let solids = if seed % 2 == 0 { open() } else { forest(seed) };
                count(&mut sum, does, *difficulty, seed, solids);
            }
            let (begun, struck) = (sum.begun_behind / sum.strikes, sum.struck_behind / sum.strikes);
            let story = format!(
                "{what}, {difficulty:?}: {} strikes in 8 minutes, {begun:.2} begun and {struck:.2} carried out behind him, for {:.0} s \
                 before his eyes",
                sum.strikes, sum.shown
            );
            println!("{story}");
            assert!(sum.strikes >= 48.0 && begun > 0.8 && sum.shown < 45.0, "{story}");
            // Whoever turns round in time meets it.
            assert!(struck > 0.6, "{story}");
        }
    }
}

/// An ambush also hides behind the trunks before the hero. He looks along +X and does nothing, so there is time enough to get around him.
/// The first attack counts most: many a jaguar does not live to see its second one.
#[test]
fn its_first_attack_comes_from_behind_although_it_has_hidden_before_him() {
    let (mut hunts, mut behind) = (0, 0);
    for seed in 0..60 {
        let aside = 0.03 * seed as f32 - 0.9;
        let from = 22.0 * vec3(libm::cosf(aside), 0.0, libm::sinf(aside));
        let mut arena = hunt(JAGUAR, seed, forest(seed));
        if !arena.field.is_free(&arena.solids, from, species(JAGUAR).radius + 0.2) {
            continue;
        }
        arena.foes[0].body = Mover::at(species(JAGUAR).shape(), from);
        while !arena.told.iter().any(|told| matches!(told.2, Mood::Windup(_))) {
            arena.step();
            assert!(arena.steps < 60 * 30, "seed {seed}: it does not attack");
        }
        hunts += 1;
        behind += u32::from(seen(&arena) < 0.0);
    }
    println!("{behind} of {hunts} first attacks begin behind him");
    assert!(hunts > 40);
    assert!(
        10 * behind > 9 * hunts,
        "only {behind} of {hunts} first attacks begin behind him"
    );
}

/// Its patience is for the time in which it could attack him, not for the way there.
#[test]
fn whoever_sees_it_come_and_looks_at_it_has_time_until_it_is_within_reach_and_then_some() {
    let data = species(JAGUAR);
    for seed in 0..12 {
        let mut arena = hunt(JAGUAR, seed, open());
        arena.foes[0].body = Mover::at(data.shape(), 30.0 * heading(seed as f32));
        let mut near = 0;
        while !arena.told.iter().any(|told| matches!(told.2, Mood::Windup(_))) {
            let way = flat(arena.foes[0].body.feet - arena.hero.feet);
            look(&mut arena, way.normalize_or(Vec3::X), 8.0);
            arena.step();
            near += u32::from(way.length() < data.attacks[0].reach.1);
            assert!(arena.steps < 60 * 30, "seed {seed}: it does not attack");
        }
        let waited = near as f32 * STEP_SECONDS;
        assert!(
            waited > data.patience - 0.1,
            "seed {seed}: it attacks {waited:.1} s after it is within reach"
        );
    }
}

/// He looks out of a hollow of trunks, so nobody gets behind him. That is no safe place: it stops looking for a way there.
#[test]
fn a_hero_whose_back_is_covered_is_attacked_as_well() {
    let hollow = || {
        let back = (-3..=3).map(|i| trunk(-2.0, i as f32, 0.6));
        let sides = (-2..=3).flat_map(|i| [-3.0, 3.0].map(|z| trunk(i as f32, z, 0.6)));
        plain(back.chain(sides).collect())
    };
    for seed in 0..12 {
        let mut arena = hunt(JAGUAR, seed, hollow());
        arena.run(60.0);
        let strikes = arena.told.iter().filter(|told| matches!(told.2, Mood::Strike(_)));
        let steps: Vec<u32> = strikes.map(|told| told.0).collect();
        let first = steps.first().map_or(60.0, |step| *step as f32 * STEP_SECONDS);
        println!("{} strikes in a minute, the first after {first:.1} s", steps.len());
        assert!(steps.len() >= 4, "seed {seed}: {} strikes in a minute", steps.len());
        assert!(first < 14.0, "seed {seed}: he has peace for {first:.1} s");
    }
}

/// The others stand between it and him, and take every turn as soon as it is free.
#[test]
fn whoever_waits_behind_him_gets_its_turn_in_a_crowd() {
    let kinds = [
        JAGUAR,
        EnemyKind::SentinellaTrivella,
        EnemyKind::TrollDelleRadici,
        EnemyKind::TrollDiPietra,
        JAGUAR,
        EnemyKind::SentinellaTrivella,
    ];
    let (mut fewest, mut sums) = (u32::MAX, [0; 6]);
    for seed in 0..12 {
        let mut arena = Arena::new(open(), Vec3::ZERO);
        for (i, kind) in kinds.into_iter().enumerate() {
            let at = vec3(12.0 + i as f32, 0.0, 3.0 * i as f32 - 8.0);
            let foe = arena.add(kind, at, None);
            foe.brain = Brain::new(kind, i as u32, seed, None);
            foe.brain.alarm(Vec3::ZERO);
        }
        arena.run(60.0);
        let mut strikes = [0; 6];
        for (_, id, mood) in &arena.told {
            strikes[*id as usize] += u32::from(matches!(mood, Mood::Strike(_)));
        }
        fewest = strikes.into_iter().fold(fewest, u32::min);
        for (sum, own) in sums.iter_mut().zip(strikes) {
            *sum += own;
        }
    }
    println!("strikes in 12 minutes {sums:?}, at least {fewest} in each of them");
    assert!(fewest > 0, "somebody has no turn in a whole minute: {sums:?} in twelve");
    for jaguar in [0, 4] {
        assert!(sums[jaguar] > 12 * 4, "{sums:?} strikes in twelve minutes");
    }
}

#[test]
fn whoever_keeps_his_eyes_on_it_is_attacked_later_but_not_never() {
    let strikes = |speed: f32| {
        let mut arena = hunt(JAGUAR, 3, open());
        for _ in 0..60 * 60 {
            let way = flat(arena.foes[0].body.feet - arena.hero.feet).normalize_or(Vec3::X);
            look(&mut arena, way, speed);
            arena.step();
        }
        let strikes = arena.told.iter().filter(|(.., mood)| matches!(mood, Mood::Strike(_)));
        strikes.count()
    };
    let (careless, careful) = (strikes(0.0), strikes(8.0));
    println!("{careless} strikes in a minute at a hero who looks away, {careful} at one who does not");
    assert!(careful >= 6, "{careful} strikes: it is enough to look at it");
    assert!(
        (careful as f32) < 0.8 * careless as f32,
        "{careful} instead of {careless}: looking does not help"
    );
}

#[test]
fn a_hero_who_runs_up_to_it_gets_his_fight() {
    for seed in 0..6 {
        let mut arena = hunt(JAGUAR, seed, open());
        let mut close = 0;
        for _ in 0..60 * 60 {
            let way = flat(arena.foes[0].body.feet - arena.hero.feet);
            arena.run_to = way.normalize_or_zero() * if way.length() > 1.6 { 6.0 } else { 0.0 };
            arena.step();
            close += u32::from(way.length() < 2.8);
        }
        let strikes = arena.told.iter().filter(|(.., mood)| matches!(mood, Mood::Strike(_)));
        let strikes = strikes.count();
        println!(
            "{strikes} strikes, {:.0} s within reach of his blades",
            close as f32 / 60.0
        );
        assert!(strikes >= 8, "seed {seed}: {strikes} strikes in a minute");
        assert!(
            close > 60 * 12,
            "seed {seed}: he gets at it for {} s of a minute",
            close / 60
        );
    }
}

#[test]
fn its_veil_falls_with_the_warning() {
    for kind in &TRIED {
        let mut arena = hunt(*kind, 5, open());
        for _ in 0..60 * 30 {
            arena.step();
            let foe = &arena.foes[0];
            let hides = matches!(foe.brain.mood, Mood::Chase | Mood::Close(_) | Mood::Retreat);
            assert_eq!(foe.fades, hides && *kind == JAGUAR, "{kind:?}: {:?}", foe.brain.mood);
        }
        assert!(!arena.told.is_empty());
        // Whoever stuns it sees it.
        arena.foes[0].pace = 0.0;
        arena.run(1.0);
        assert!(!arena.foes[0].fades, "{kind:?}");
    }
}

#[test]
fn two_of_them_do_not_stand_in_each_other() {
    let mut arena = hunt(JAGUAR, 1, open());
    arena.add(JAGUAR, vec3(-14.0, 0.0, 3.0), None).brain.alarm(Vec3::ZERO);
    for _ in 0..60 * 60 {
        arena.step();
        let gap = arena.foes[0].body.feet.distance(arena.foes[1].body.feet);
        assert!(gap > 0.75, "{gap} m between the two");
    }
    let strikes = |id| {
        let own = arena
            .told
            .iter()
            .filter(|told| told.1 == id && matches!(told.2, Mood::Strike(_)));
        own.count()
    };
    assert!(strikes(0) >= 6 && strikes(1) >= 6, "{} and {}", strikes(0), strikes(1));
}

/// Those who come out of the ground, with the time that it takes.
fn risers() -> Vec<(EnemyKind, f32)> {
    let rises = |kind: &EnemyKind| match species(*kind).comes {
        Comes::Rises { lasts, .. } => Some((*kind, lasts)),
        Comes::Runs => None,
    };
    let all: Vec<_> = EnemyKind::ALL.iter().filter_map(rises).collect();
    assert_eq!(all.len(), 3);
    all
}

#[test]
fn whoever_comes_out_of_the_ground_does_nothing_else_until_it_is_there() {
    type Happens = fn(&mut Arena);
    let cases: [(&str, f32, Happens); 4] = [
        ("nothing", 0.0, |_| {}),
        ("a hard blow", 0.0, |arena| {
            let Arena { foes, turns, .. } = arena;
            foes[0].brain.flinch();
            foes[0].brain.stagger(0.45, turns);
        }),
        ("a stun", 0.5, |arena| {
            arena.foes[0].pace = 0.0;
            arena.run(0.5);
            arena.foes[0].pace = 1.0;
        }),
        ("a swarm", 0.0, |arena| arena.foes[0].is_distracted = true),
    ];
    for (kind, lasts) in risers() {
        for (what, longer, happens) in cases {
            let mut arena = Arena::new(open(), Vec3::ZERO);
            let at = vec3(6.0, 0.0, 0.0);
            arena.add(kind, at, None).brain.alarm(Vec3::ZERO);
            // Somebody else walks over the place.
            arena
                .add(EnemyKind::RagnoTessitore, vec3(6.5, 0.0, 0.5), None)
                .brain
                .alarm(Vec3::ZERO);
            arena.run(0.3);
            assert_eq!(
                arena.told[0],
                (1, 0, Mood::Rise),
                "{kind:?}: whoever draws it has to know"
            );
            happens(&mut arena);
            let mut last = 0.0;
            while arena.foes[0].brain.mood == Mood::Rise {
                arena.step();
                let share = arena.foes[0].brain.share();
                assert!(
                    share >= last || arena.foes[0].brain.mood != Mood::Rise,
                    "{kind:?} sinks in again"
                );
                last = share;
                let moved = flat(arena.foes[0].body.feet - at).length();
                assert!(moved < 0.02, "{kind:?} slides by {moved} m after {what}");
            }
            let took = arena.steps as f32 * STEP_SECONDS;
            assert!((took - lasts - longer).abs() < 0.05, "{kind:?}: {took} s after {what}");
            let own = arena.told.iter().filter(|told| told.1 == 0);
            assert_eq!(own.count(), 1, "{kind:?} does something else meanwhile");
            // Then it looks at him and fights.
            arena.foes[0].is_distracted = false;
            let way = flat(arena.hero.feet - at).normalize();
            assert!(
                way.dot(heading(arena.foes[0].yaw)) > 0.8 || lasts * species(kind).turn < 2.0,
                "{kind:?}"
            );
            arena.run(12.0);
            assert!(
                arena
                    .told
                    .iter()
                    .any(|told| told.1 == 0 && matches!(told.2, Mood::Strike(_))),
                "{kind:?}"
            );
        }
        // A guard stands there already.
        let mut arena = Arena::new(open(), vec3(60.0, 0.0, 0.0));
        arena.add(kind, Vec3::ZERO, Some(Vec3::ZERO));
        arena.run(2.0);
        assert!(
            arena.told.is_empty() && arena.foes[0].brain.mood == Mood::Guard,
            "{kind:?}"
        );
    }
    // Everybody else is there at once.
    let mut arena = Arena::new(open(), Vec3::ZERO);
    arena.add(JAGUAR, vec3(9.0, 0.0, 0.0), None).yaw = FRAC_PI_2;
    assert_eq!(arena.foes[0].brain.mood, Mood::Chase);
}
