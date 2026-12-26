//! The lords of the zones: they wait, roar, get worse and go home.

use super::*;

fn lords() -> impl Iterator<Item = EnemyKind> {
    EnemyKind::ALL.iter().copied().filter(|kind| kind.is_boss())
}

/// A lord at its post in the middle, and a hero so far away from it on the side of +X.
fn court(kind: EnemyKind, apart: f32) -> Arena {
    let mut arena = Arena::new(open(), vec3(apart, 0.0, 0.0));
    arena.add(kind, Vec3::ZERO, Some(Vec3::ZERO));
    arena
}

fn wake(arena: &mut Arena) {
    let place = arena.hero.feet;
    arena.foes[0].brain.alarm(place);
}

fn phases(arena: &Arena) -> Vec<u8> {
    arena.roars.iter().map(|(.., phase)| *phase).collect()
}

/// Every strike with its number and the phase in which it began.
fn strikes(arena: &Arena) -> Vec<(u8, u8)> {
    let begun = |step: u32| {
        arena
            .roars
            .iter()
            .filter(|roar| roar.0 <= step)
            .map(|roar| roar.2)
            .max()
    };
    let strikes = arena.told.iter().filter_map(|(step, _, mood)| match mood {
        Mood::Strike(index) => Some((*index, begun(*step).unwrap_or(0))),
        _ => None,
    });
    strikes.collect()
}

#[test]
fn a_lord_waits_until_somebody_wakes_it_up_and_turns_to_whoever_is_near() {
    for kind in lords() {
        let mut arena = court(kind, 30.0);
        for second in 0..20 {
            // He runs around it, before its eyes and ears.
            arena.run_to = arena.hero.feet.normalize().cross(Vec3::Y) * [5.0, -5.0][second / 5 % 2];
            arena.run(1.0);
        }
        let foe = &arena.foes[0];
        assert!(
            !foe.brain.is_alert() && foe.brain.mood == Mood::Guard,
            "{kind:?}: {:?}",
            foe.brain.mood
        );
        assert!(
            foe.body.feet.length() < 0.1 && arena.roars.is_empty() && arena.told.is_empty(),
            "{kind:?}"
        );
        let looks = flat(arena.hero.feet).normalize().dot(heading(foe.yaw));
        assert!(looks > 0.95, "{kind:?} looks past him: {looks}");
        (arena.hero, arena.run_to) = (Mover::at(ts_collision::Shape::HERO, vec3(12.0, 0.02, 0.0)), Vec3::ZERO);
        wake(&mut arena);
        arena.step();
        assert_eq!(phases(&arena), [0], "{kind:?}");
        let roars = species(kind).roars;
        assert_eq!(arena.told.last().map(|told| told.2), Some(Mood::Roar(0)));
        arena.run(roars - 0.1);
        assert_eq!(arena.foes[0].brain.mood, Mood::Roar(0));
        assert!(arena.foes[0].body.feet.length() < 0.1, "{kind:?} walks while it roars");
        arena.run(0.2);
        assert_ne!(arena.foes[0].brain.mood, Mood::Roar(0), "{kind:?} roars for ever");
        arena.run(40.0);
        assert_eq!(phases(&arena), [0], "{kind:?} is unhurt and roars again");
        assert!(strikes(&arena).len() > 3, "{kind:?} does not fight");
    }
}

#[test]
fn it_goes_through_every_phase_once_and_keeps_its_later_attacks_for_them() {
    for kind in lords() {
        let data = species(kind);
        for seed in 0..3 {
            let mut arena = court(kind, 9.0);
            arena.foes[0].brain = Brain::new(kind, 0, seed, Some(Vec3::ZERO));
            wake(&mut arena);
            let mut paces = [(0.0_f32, 0); 3];
            // It loses its life in four minutes, now and then with a setback, and he is here and there.
            for second in 0..240 {
                let share = second as f32 / 240.0;
                arena.foes[0].life = 1.0 - share + if second % 20 < 5 { 0.02 } else { 0.0 };
                if second % 6 == 0 {
                    let place = heading(second as f32) * [4.0, 9.0, 14.0, 17.0][second / 6 % 4];
                    arena.hero = Mover::at(ts_collision::Shape::HERO, place + Vec3::Y * 0.02);
                }
                arena.run(1.0);
                let phase = arena.roars.last().map_or(0, |roar| roar.2);
                let slot = &mut paces[usize::from(phase)];
                slot.0 = slot.0.max(flat(arena.foes[0].body.velocity).length());
                slot.1 += 1;
            }
            assert_eq!(phases(&arena), [0, 1, 2], "{kind:?}");
            for (roar, below) in arena.roars[1..].iter().zip(data.phases.iter().map(|phase| phase.below)) {
                // Right after its life has fallen below the mark, or after the strike that was under way and what came of it.
                let due = (1.0 - below) * 240.0 * 60.0;
                let late = roar.0 as f32 - due;
                assert!(
                    (-60.0..60.0 * 9.0).contains(&late),
                    "{kind:?}: phase {} {late} steps late",
                    roar.2
                );
            }
            let strikes = strikes(&arena);
            for (index, attack) in data.attacks.iter().enumerate() {
                let mut own = strikes.iter().filter(|(own, _)| usize::from(*own) == index);
                assert!(own.clone().count() > 0, "{kind:?} never uses attack {index}");
                assert!(
                    own.all(|(_, phase)| *phase >= attack.phase),
                    "{kind:?} uses attack {index} too early"
                );
            }
            // Nothing that it announces is cut off by a strike, and it does not strike while it roars.
            for pair in arena.told.windows(2) {
                if let (.., Mood::Strike(index)) = pair[1] {
                    assert_eq!(pair[0].2, Mood::Windup(index), "{kind:?}");
                }
                if let (step, _, Mood::Roar(_)) = pair[0] {
                    let quiet = (pair[1].0 - step) as f32 * STEP_SECONDS;
                    assert!(quiet >= data.roars - 0.02, "{kind:?} is quiet for {quiet} s");
                }
            }
        }
    }
}

#[test]
fn a_lord_that_falls_deep_at_once_goes_through_the_phases_one_after_the_other() {
    for kind in lords() {
        let mut arena = court(kind, 8.0);
        wake(&mut arena);
        arena.run(6.0);
        arena.foes[0].life = 0.1;
        // Its roar is held up by a stun, but it does not begin again.
        while arena.roars.len() < 2 {
            arena.step();
            assert!(arena.steps < 60 * 30, "{kind:?} takes it lightly");
        }
        arena.foes[0].pace = 0.0;
        arena.run(0.5);
        assert_eq!(arena.foes[0].brain.mood, Mood::Roar(1), "{kind:?}");
        arena.foes[0].pace = 1.0;
        arena.foes[0].is_distracted = true;
        arena.run(0.5);
        assert_eq!(arena.foes[0].brain.mood, Mood::Roar(1), "{kind:?}");
        arena.foes[0].is_distracted = false;
        arena.run(30.0);
        assert_eq!(phases(&arena), [0, 1, 2], "{kind:?}");
        // The last one is as good as the first attack of a new life.
        assert!(arena.told.iter().any(|told| matches!(told.2, Mood::Strike(_))));
    }
}

#[test]
fn an_opening_is_not_cut_short_by_a_roar() {
    for (kind, index) in [(EnemyKind::Mapinguari, 1), (EnemyKind::ReDellaFangaia, 1)] {
        let attack = &species(kind).attacks[usize::from(index)];
        assert!(attack.exposes > 1.0);
        let mut arena = Arena::new(open(), Vec3::ZERO);
        let foe = arena.add(kind, vec3(attack.reach.1 - 1.0, 0.0, 0.0), None);
        foe.yaw = std::f32::consts::FRAC_PI_2;
        foe.brain.alarm(Vec3::ZERO);
        (foe.brain.sees, foe.brain.look) = (true, 0.0);
        foe.brain.enter(Mood::Close(index), 0.0);
        while arena.opened.is_empty() {
            // He gets out of its way.
            if matches!(arena.foes[0].brain.mood, Mood::Strike(_)) {
                arena.hero = Mover::at(ts_collision::Shape::HERO, vec3(-20.0, 0.02, 0.0));
            }
            arena.step();
            assert!(arena.steps < 60 * 10, "{kind:?} does not miss");
        }
        arena.foes[0].life = 0.5;
        let begun = arena.steps;
        while arena.roars.is_empty() {
            arena.step();
        }
        let waited = (arena.steps - begun) as f32 * STEP_SECONDS;
        assert!((waited - attack.exposes).abs() < 0.1, "{kind:?} roars after {waited} s");
    }
}

#[test]
fn a_lord_needs_no_turn() {
    for kind in lords() {
        let mut arena = court(kind, 8.0);
        arena.difficulty = Difficulty::Facile;
        // The one turn that there is belongs to somebody else.
        assert!(arena.turns.take(99, trial(Difficulty::Facile)));
        wake(&mut arena);
        arena.run(30.0);
        assert!(strikes(&arena).len() > 2, "{kind:?} waits for its turn");
        assert!(arena.turns.is_held_by(99));
    }
}

#[test]
fn a_lord_goes_home_when_he_leaves_and_begins_anew_once_it_is_whole() {
    for kind in lords() {
        let mut arena = court(kind, 9.0);
        wake(&mut arena);
        arena.run(8.0);
        arena.foes[0].life = 0.6;
        arena.run(12.0);
        assert_eq!(phases(&arena), [0, 1], "{kind:?}");
        // He runs away, and it stays within its leash.
        let leash = species(kind).leash;
        let mut farthest = 0.0_f32;
        arena.hero = Mover::at(ts_collision::Shape::HERO, vec3(16.0, 0.02, 0.0));
        while flat(arena.hero.feet).length() < 45.0 {
            arena.run_to = Vec3::X * 6.0;
            arena.step();
        }
        arena.run_to = Vec3::ZERO;
        for _ in 0..60 * 40 {
            arena.step();
            if matches!(arena.foes[0].brain.mood, Mood::Chase | Mood::Return) {
                farthest = farthest.max(flat(arena.foes[0].body.feet).length());
            }
        }
        let foe = &arena.foes[0];
        assert!(
            foe.brain.mood == Mood::Guard && flat(foe.body.feet).length() < 2.0 && !foe.brain.is_alert(),
            "{kind:?} is at {} and does {:?}",
            foe.body.feet,
            foe.brain.mood
        );
        assert!(farthest < leash + 21.0, "{kind:?} gets {farthest} m away");
        // He comes back before it is whole: the fight goes on.
        arena.hero = Mover::at(ts_collision::Shape::HERO, vec3(12.0, 0.02, 0.0));
        wake(&mut arena);
        arena.run(10.0);
        assert_eq!(phases(&arena), [0, 1], "{kind:?}");
        assert!(arena.foes[0].brain.is_alert());
        // He leaves again, and this time it has all the time that it needs.
        arena.hero = Mover::at(ts_collision::Shape::HERO, vec3(50.0, 0.02, 0.0));
        arena.run(40.0);
        assert_eq!(arena.foes[0].brain.mood, Mood::Guard, "{kind:?}");
        arena.foes[0].life = 1.0;
        arena.run(1.0);
        arena.hero = Mover::at(ts_collision::Shape::HERO, vec3(12.0, 0.02, 0.0));
        wake(&mut arena);
        arena.run(1.0);
        arena.foes[0].life = 0.2;
        arena.run(30.0);
        assert_eq!(phases(&arena), [0, 1, 0, 1, 2], "{kind:?} begins anew");
    }
}

#[test]
fn a_charge_beyond_the_leash_does_not_end_the_fight() {
    for kind in EnemyKind::ALL {
        let leash = species(*kind).leash;
        if species(*kind).is_rooted() {
            continue;
        }
        // It has got out there, and the hero is still near its post.
        for (hero, goes_on) in [(0.6 * leash, true), (leash + 4.0, false)] {
            let mut arena = Arena::new(open(), vec3(hero, 0.0, 0.0));
            arena.add(*kind, vec3(leash + 6.0, 0.0, 3.0), Some(Vec3::ZERO)).yaw = std::f32::consts::FRAC_PI_2;
            let foe = &mut arena.foes[0];
            foe.brain.enter(Mood::Chase, 0.0);
            foe.brain.pause = 9.0;
            foe.brain.alarm(vec3(hero, 0.0, 0.0));
            arena.step();
            let is_on = arena.foes[0].brain.mood == Mood::Chase;
            assert_eq!(is_on, goes_on, "{kind:?}, the hero is {hero} m away from its post");
        }
    }
}

/// It gets its life back on the way home and at its post. Whoever comes back when it is whole has a new fight before him, wherever it is
/// and also if he is there in that very step. Whoever comes sooner goes on with the old one.
#[test]
fn a_lord_that_is_whole_again_when_he_comes_back_begins_anew_wherever_it_is() {
    for kind in lords() {
        for (place, is_whole) in [
            (Mood::Return, true),
            (Mood::Guard, true),
            (Mood::Return, false),
            (Mood::Guard, false),
        ] {
            let story = format!("{kind:?} is whole: {is_whole}, {place:?}");
            let mut arena = court(kind, 9.0);
            wake(&mut arena);
            arena.run(6.0);
            arena.foes[0].life = 0.6;
            arena.run(9.0);
            assert_eq!(phases(&arena), [0, 1], "{story}");
            // He is gone, and it turns back.
            arena.hero = Mover::at(ts_collision::Shape::HERO, vec3(50.0, 0.02, 0.0));
            while arena.foes[0].brain.mood != place {
                arena.step();
                assert!(arena.steps < 60 * 120, "{story}");
            }
            if place == Mood::Return {
                // A shot from afar does not hold it up.
                arena.foes[0].life = if is_whole { 1.0 } else { 0.9 };
                wake(&mut arena);
                arena.run(0.5);
                assert_eq!(arena.foes[0].brain.mood, place, "{story}");
                assert_eq!(phases(&arena), [0, 1], "{story}: it roars at somebody far away");
            }
            arena.hero = Mover::at(ts_collision::Shape::HERO, vec3(12.0, 0.02, 0.0));
            arena.foes[0].life = if is_whole { 1.0 } else { 0.9 };
            wake(&mut arena);
            arena.step();
            let begins = if is_whole { Mood::Roar(0) } else { Mood::Chase };
            assert_eq!(arena.foes[0].brain.mood, begins, "{story}");
            let haste = arena.foes[0].brain.haste();
            assert_eq!(haste, 1.0, "{story}");
            arena.run(3.0);
            for life in [0.5, 0.2] {
                arena.foes[0].life = life;
                arena.run(15.0);
            }
            let wanted = if is_whole { &[0, 1, 2][..] } else { &[2] };
            assert_eq!(&phases(&arena)[2..], wanted, "{story}");
        }
    }
}
