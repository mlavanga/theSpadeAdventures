//! Every power does what plan 5.4 says, together with the rules of the fights.
//!
//! An engine crate must not depend on another one, so the source of `ts_combat` is taken in here.

#[path = "../../combat/tests/arena/mod.rs"]
mod arena;
#[allow(dead_code, reason = "the tests of the powers do not need all of it")]
#[path = "../../combat/src/lib.rs"]
mod combat;

use arena::{Arena, blow};
use bevy::prelude::*;
use ts_arsenal::{Spell, power_at, ranks};
use ts_contracts::{
    AppState, Banner, Body, Conditions, Deed, Effect, Energy, Game, Hero, Intent, Life, Recharge, Sound,
};
use ts_core::{Difficulty, EnemyKind, HeroId, PowerId};
use ts_powers::PowersPlugin;

const SPIDER: EnemyKind = EnemyKind::RagnoTessitore;
const DRONE: EnemyKind = EnemyKind::DroneSegatore;

fn arena(id: HeroId) -> Arena {
    arena_at(id, 1)
}

/// Somebody goes on with a game in which the hero has this level.
fn arena_at(id: HeroId, level: u32) -> Arena {
    let add = |app: &mut App| {
        app.add_plugins((combat::CombatPlugin, PowersPlugin))
            .init_resource::<Told>()
            .add_systems(
                FixedPostUpdate,
                |mut banners: MessageReader<Banner>, mut told: ResMut<Told>| {
                    told.0.extend(banners.read().map(|banner| banner.text));
                },
            );
        app.world_mut().resource_mut::<Game>().0.level = level;
    };
    Arena::new(add, id, Difficulty::Medio)
}

/// The banners that the player has seen since the last look.
#[derive(Resource, Default)]
struct Told(Vec<&'static str>);

fn told(arena: &mut Arena) -> Vec<&'static str> {
    std::mem::take(&mut arena.app.world_mut().resource_mut::<Told>().0)
}

fn reach(arena: &mut Arena, level: u32) {
    arena.app.world_mut().resource_mut::<Game>().0.level = level;
}

/// A hero who can cast this power, and the key for it.
fn caster(id: PowerId) -> (Arena, Intent) {
    let mut found = HeroId::ALL
        .iter()
        .filter_map(|hero| Some((*hero, hero.powers().iter().position(|power| *power == id)?)));
    let (hero, slot) = found.next().expect("somebody has it");
    let mut powers = [false; 2];
    powers[slot] = true;
    (arena(hero), Intent { powers, ..default() })
}

fn energy(arena: &Arena) -> f32 {
    arena.get::<Energy>(arena.hero).now
}

/// Seconds from the key to the moment in which the power breaks loose, and a little more.
fn release(id: PowerId) -> f32 {
    ts_arsenal::power(id).seconds * ts_contracts::Act::LANDS + 0.04
}

#[test]
fn every_power_costs_energy_once_and_recharges() {
    for id in PowerId::ALL {
        let (mut arena, key) = caster(*id);
        let (hero, power) = (arena.hero, ts_arsenal::power(*id));
        let slot = usize::from(key.powers[1]);
        let full = energy(&arena);
        arena.press(key);
        arena.play(0.05);
        assert_eq!(arena.diary().deeds, [Deed::Cast(slot as u8)], "{}", id.key());
        assert_eq!(energy(&arena), full, "{} is paid for when it breaks loose", id.key());
        arena.play(release(*id));
        let spent = full - energy(&arena);
        assert!((spent - power.energy).abs() < 1.5, "{} costs {spent}", id.key());
        let recharge = *arena.get::<Recharge>(hero);
        assert!(recharge.left[slot] > power.recharge - 1.0 && recharge.left[1 - slot] == 0.0);
        assert_eq!(recharge.whole[slot], power.recharge);

        // Not again before it has recharged: a sound and nothing else.
        arena.play(1.0);
        arena.diary().sounds.clear();
        arena.diary().deeds.clear();
        let before = energy(&arena);
        arena.press(key);
        arena.play(0.3);
        assert_eq!(arena.diary().sounds, [Sound::CannotCast], "{}", id.key());
        assert!(arena.diary().deeds.is_empty() && energy(&arena) >= before);

        arena.get_mut::<Energy>(hero).now = full;
        arena.diary().sounds.clear();
        arena.get_mut::<Recharge>(hero).left[slot] = 0.05;
        arena.play(0.5);
        assert_eq!(arena.diary().sounds, [Sound::PowerReady], "{} is ready", id.key());
        arena.get_mut::<Energy>(hero).now = power.energy - 1.0;
        arena.diary().sounds.clear();
        arena.press(key);
        arena.play(0.1);
        assert_eq!(
            arena.diary().sounds,
            [Sound::CannotCast],
            "{} without enough energy",
            id.key()
        );
        arena.get_mut::<Energy>(hero).now = full;
        arena.press(key);
        arena.play(0.1);
        assert_eq!(arena.diary().deeds.len(), 1, "{} is ready again", id.key());
    }
}

#[test]
fn the_rain_of_thorns_hurts_and_slows_whoever_is_in_its_circle() {
    let (mut arena, key) = caster(PowerId::PioggiaDiSpine);
    let target = arena.enemy(SPIDER, Vec3::NEG_Z * 10.0);
    let inside = arena.enemy(SPIDER, Vec3::new(4.0, 0.0, -13.0));
    let outside = arena.enemy(SPIDER, Vec3::new(7.5, 0.0, -10.0));
    arena.play(0.2);
    arena.press(key);
    arena.play(1.2);
    assert!(arena.conditions(target).slowed > 0.0 && arena.conditions(target).pace() == 0.5);
    arena.play(2.0);
    for enemy in [target, inside] {
        assert!(arena.lost(enemy) > 25.0, "{} lost", arena.lost(enemy));
    }
    assert_eq!(arena.lost(outside), 0.0);
    assert_eq!(arena.conditions(outside), Conditions::default());
}

#[test]
fn the_leap_of_the_jaguar_goes_far_and_makes_the_next_blow_critical() {
    let (mut arena, key) = caster(PowerId::BalzoDelGiaguaro);
    let hero = arena.hero;
    let enemy = arena.enemy(SPIDER, Vec3::new(13.5, 0.0, 0.0));
    arena.hold(Intent {
        go: Vec3::X,
        ..default()
    });
    arena.press(Intent {
        go: Vec3::X,
        weapon: Some(1),
        ..key
    });
    arena.play(release(PowerId::BalzoDelGiaguaro));
    arena.hold(Intent::default());
    let life = arena.get::<Life>(hero).now;
    let mut before = life;
    for _ in 0..20 {
        arena.write(blow(enemy, hero, 5.0, Vec3::ZERO));
        arena.play(1.0 / 60.0);
        if arena.conditions(hero).untouchable > 0.0 {
            before = arena.get::<Life>(hero).now;
        }
    }
    assert_eq!(before, life, "nobody can hurt the hero on the way");
    arena.play(0.3);
    let feet = arena.get::<Body>(hero).mover.feet;
    assert!(
        (feet.x - 12.0).abs() < 0.1 && feet.z.abs() < 0.1,
        "it leaps the way the player wants: {feet}"
    );
    // The spirit of the jaguar appears once and knows the whole way. No other rush of a hero has one.
    let mut bursts = arena.diary().bursts.clone();
    bursts.retain(|burst| burst.effect == Effect::Leap);
    assert!(
        bursts.len() == 1 && bursts[0].toward.abs_diff_eq(Vec3::X * 12.0, 0.01),
        "{bursts:?}"
    );
    assert!(arena.conditions(hero).is_eager);
    // The hero looks at its enemy. That is up to ts_player.
    arena.get_mut::<Body>(hero).yaw = -std::f32::consts::FRAC_PI_2;
    arena.diary().wounds.clear();
    arena.press(Intent {
        main: true,
        ..default()
    });
    arena.play(0.3);
    arena.press(Intent {
        main: true,
        ..default()
    });
    arena.play(1.0);
    let diary = arena.diary();
    let wounds: Vec<bool> = diary
        .wounds
        .iter()
        .filter(|wound| wound.strike.to == enemy)
        .map(|wound| wound.is_critical)
        .collect();
    assert!(wounds.len() == 2 && wounds[0], "{wounds:?}");
    assert!(!arena.conditions(hero).is_eager, "only the next blow");
}

#[test]
fn the_shock_of_the_earth_stuns_everybody_around() {
    let (mut arena, key) = caster(PowerId::ScossaTellurica);
    let around = [Vec3::X * 3.0, Vec3::Z * 6.5, Vec3::new(-4.0, 0.0, -4.0)].map(|at| arena.enemy(SPIDER, at));
    let far = arena.enemy(SPIDER, Vec3::X * 9.0);
    let above = arena.enemy(SPIDER, Vec3::new(2.0, 10.0, 0.0));
    arena.press(key);
    arena.play(release(PowerId::ScossaTellurica) + 0.4);
    for enemy in around {
        assert!(arena.lost(enemy) > 25.0);
        let stunned = arena.conditions(enemy).stunned;
        assert!((0.9..=1.5).contains(&stunned), "{stunned} s");
    }
    for enemy in [far, above] {
        assert!(arena.lost(enemy) == 0.0 && arena.conditions(enemy).stunned == 0.0);
    }
    let count = arena.diary().wounds.len();
    assert_eq!(count, 3, "everybody is struck once");
    let away = arena
        .diary()
        .wounds
        .iter()
        .all(|wound| wound.strike.push.dot(wound.strike.at.with_y(0.0)) > 0.0);
    assert!(away, "and thrown back");
    arena.play(1.5);
    assert!(around.iter().all(|enemy| arena.conditions(*enemy).stunned == 0.0));
}

#[test]
fn a_skin_of_bark_takes_most_of_the_damage_and_draws_enemies_closer() {
    let (mut arena, key) = caster(PowerId::CortecciaDiFerro);
    let hero = arena.hero;
    let near = arena.enemy(SPIDER, Vec3::NEG_Z * 7.0);
    let far = arena.enemy(SPIDER, Vec3::NEG_Z * 14.0);
    arena.press(key);
    arena.play(release(PowerId::CortecciaDiFerro) + 0.1);
    let pulls: Vec<_> = arena
        .diary()
        .wounds
        .iter()
        .map(|wound| (wound.strike.to, wound.strike.push.z, wound.lost))
        .collect();
    assert!(
        pulls.len() == 1 && pulls[0].0 == near && pulls[0].1 > 2.0 && pulls[0].2 == 0.0,
        "{pulls:?}"
    );
    assert_eq!(arena.lost(far), 0.0);
    let cost = |arena: &mut Arena| {
        let before = arena.get::<Life>(hero).now;
        arena.write(blow(near, hero, 20.0, Vec3::ZERO));
        arena.play(0.05);
        before - arena.get::<Life>(hero).now
    };
    assert!((cost(&mut arena) - 8.0).abs() < 1e-3, "60 % less");
    arena.play(7.2);
    assert!((cost(&mut arena) - 8.0).abs() < 1e-3, "for 8 seconds");
    arena.play(0.8);
    assert!((cost(&mut arena) - 20.0).abs() < 1e-3, "and not longer");
}

#[test]
fn the_healing_tide_gives_life_back_and_ends_harmful_effects() {
    let (mut arena, key) = caster(PowerId::MareaCurativa);
    let hero = arena.hero;
    let full = arena.get::<Life>(hero).full;
    arena.get_mut::<Life>(hero).now = 0.2 * full;
    *arena.get_mut::<Conditions>(hero) = Conditions {
        slowed: 9.0,
        exposed: 9.0,
        ..default()
    };
    arena.press(key);
    arena.play(release(PowerId::MareaCurativa));
    let conditions = arena.conditions(hero);
    assert!(conditions.slowed == 0.0 && conditions.exposed == 0.0 && conditions.healing > 4.5);
    arena.play(2.5);
    let half = arena.get::<Life>(hero).now / full - 0.2;
    assert!((0.13..0.22).contains(&half), "{half} after half of the time");
    arena.play(3.0);
    let gained = arena.get::<Life>(hero).now / full - 0.2;
    assert!((gained - 0.35).abs() < 0.01, "{gained}");
}

#[test]
fn the_spirit_of_the_anaconda_sweeps_along_a_line() {
    let (mut arena, key) = caster(PowerId::SpiritoDellAnaconda);
    let [first, last] = [5.0, 14.0].map(|z| arena.enemy(SPIDER, Vec3::NEG_Z * z));
    let beside = arena.enemy(SPIDER, Vec3::new(4.0, 0.0, -8.0));
    let behind = arena.enemy(SPIDER, Vec3::Z * 4.0);
    let beyond = arena.enemy(SPIDER, Vec3::NEG_Z * 18.0);
    arena.play(0.2);
    arena.press(key);
    arena.play(release(PowerId::SpiritoDellAnaconda) + 0.1);
    assert!(arena.lost(first) == 0.0 || arena.lost(last) == 0.0, "it takes its time");
    arena.play(1.0);
    for enemy in [first, last] {
        assert!(arena.lost(enemy) > 30.0);
    }
    for enemy in [beside, behind, beyond] {
        assert_eq!(arena.lost(enemy), 0.0);
    }
    let diary = arena.diary();
    assert_eq!(diary.wounds.len(), 2);
    assert!(
        diary
            .wounds
            .iter()
            .all(|wound| wound.strike.push.with_y(0.0).length() > 6.0),
        "it throws them away"
    );
}

#[test]
fn the_pulse_stops_robots_and_opens_them() {
    let (mut arena, key) = caster(PowerId::ImpulsoEmp);
    let hero = arena.hero;
    let robot = arena.enemy(DRONE, Vec3::NEG_Z * 5.0);
    let spider = arena.enemy(SPIDER, Vec3::X * 5.0);
    let far = arena.enemy(DRONE, Vec3::Z * 9.5);
    arena.press(key);
    arena.play(release(PowerId::ImpulsoEmp) + 0.5);
    let ratio = arena.lost(robot) / arena.lost(spider);
    assert!(
        arena.lost(spider) > 0.0 && ratio < 1.8,
        "the pulse itself does not count double: {ratio}"
    );
    assert_eq!(arena.lost(far), 0.0);
    let (open, shocked) = (arena.conditions(robot), arena.conditions(spider));
    assert!(open.stunned > 2.0 && open.exposed > 2.0 && shocked.stunned < 0.6 && shocked.exposed == 0.0);
    let cost = |arena: &mut Arena, to: Entity| {
        // Without the chance of a critical hit
        let mut least = f32::INFINITY;
        for _ in 0..4 {
            let before = arena.lost(to);
            arena.write(blow(hero, to, 1.0, Vec3::ZERO));
            arena.play(0.05);
            least = least.min(arena.lost(to) - before);
        }
        least
    };
    let twice = cost(&mut arena, robot) / cost(&mut arena, spider);
    assert!((twice - 2.0).abs() < 1e-2, "{twice} times the damage");
    arena.play(3.0);
    assert!(arena.conditions(robot).stunned == 0.0 && arena.conditions(robot).exposed == 0.0);
}

#[test]
fn the_fireflies_distract_enemies_and_wear_them_down() {
    let (mut arena, key) = caster(PowerId::SciameDiLucciole);
    let enemies = [Vec3::new(-3.0, 0.0, -7.0), Vec3::new(3.0, 0.0, -9.0)].map(|at| arena.enemy(SPIDER, at));
    let far = arena.enemy(SPIDER, Vec3::NEG_Z * 30.0);
    arena.press(key);
    arena.play(2.5);
    for enemy in enemies {
        assert!(arena.conditions(enemy).distracted > 0.0);
    }
    arena.play(6.0);
    for enemy in enemies {
        assert!(
            arena.lost(enemy) > 15.0 && arena.conditions(enemy).distracted > 0.0,
            "{}",
            arena.lost(enemy)
        );
    }
    assert!(arena.lost(far) == 0.0 && arena.conditions(far).distracted == 0.0);
    arena.play(4.0);
    let lost = arena.lost(enemies[0]);
    arena.play(2.0);
    assert!(
        arena.lost(enemies[0]) == lost && arena.conditions(enemies[0]).distracted == 0.0,
        "gone after 10 seconds"
    );
}

/// What has become of the presses: casts that have begun, and how often the player heard that there is none.
fn answers(arena: &mut Arena) -> (Vec<Deed>, usize) {
    let mut diary = arena.diary();
    let refusals = diary.sounds.iter().filter(|sound| **sound == Sound::CannotCast);
    let refusals = refusals.count();
    let casts = diary.deeds.iter().filter(|deed| matches!(deed, Deed::Cast(_)));
    let casts = casts.copied().collect();
    (diary.deeds, diary.sounds) = default();
    (casts, refusals)
}

/// Presses the key of one or both powers.
fn keys(powers: [bool; 2]) -> Intent {
    Intent { powers, ..default() }
}

#[test]
fn both_powers_at_once_follow_each_other() {
    for id in HeroId::ALL {
        let mut arena = arena(*id);
        let before = energy(&arena);
        arena.press(keys([true, true]));
        arena.play(2.5);
        assert_eq!(
            answers(&mut arena),
            (vec![Deed::Cast(0), Deed::Cast(1)], 0),
            "{}",
            id.key()
        );
        let price: f32 = id.powers().iter().map(|power| ts_arsenal::power(*power).energy).sum();
        let spent = before - energy(&arena);
        assert!(spent > price - 10.0 && spent <= price, "{} pays {spent}", id.key());

        // With energy for one of them the player hears that the other one does not come.
        let hero = arena.hero;
        arena.get_mut::<Recharge>(hero).left = [0.0; 2];
        arena.get_mut::<Energy>(hero).now = ts_arsenal::power(id.powers()[0]).energy + 2.0;
        arena.press(keys([true, true]));
        arena.play(2.5);
        assert_eq!(answers(&mut arena), (vec![Deed::Cast(0)], 1), "{}", id.key());
    }
}

#[test]
fn a_power_that_is_pressed_during_any_deed_comes_after_it() {
    for id in HeroId::ALL {
        for (first, second) in [([true, false], 1), ([false, true], 0)] {
            let slot = 1 - usize::from(second);
            let seconds = ts_arsenal::power(id.powers()[slot]).seconds;
            // From the first moment of the other power to its last one, and beyond
            for share in [0.05, 0.2, 0.34, 0.36, 0.41, 0.6, 0.9, 1.2] {
                let mut arena = arena(*id);
                arena.press(keys(first));
                arena.play(share * seconds);
                arena.press(keys([second == 0, second == 1]));
                arena.play(2.0);
                assert_eq!(
                    answers(&mut arena),
                    (vec![Deed::Cast(slot as u8), Deed::Cast(second)], 0),
                    "{} after {share} of the other one",
                    id.key()
                );
            }
        }
        // A blow, a dodge and a stagger. A blow gives way as soon as it has landed.
        for (deed, seconds) in [(Deed::Attack(0), 1.15), (Deed::Dodge, 0.35), (Deed::Stagger, 0.8)] {
            let mut arena = arena(*id);
            let hero = arena.hero;
            arena.get_mut::<ts_contracts::Act>(hero).begin(deed, seconds);
            arena.press(keys([true, false]));
            let waited = arena.play_until(2.0, |arena| arena.diary().deeds.contains(&Deed::Cast(0)));
            let waited = waited.unwrap_or(f32::INFINITY);
            assert!(waited < seconds + 0.05, "{} during {deed:?}: {waited} s", id.key());
            assert_eq!(answers(&mut arena), (vec![Deed::Cast(0)], 0));
        }
    }
}

#[test]
fn a_power_that_waits_in_vain_says_so() {
    let (mut arena, key) = caster(PowerId::ScossaTellurica);
    let hero = arena.hero;
    // Struck down again and again
    arena.get_mut::<ts_contracts::Act>(hero).begin(Deed::Stagger, 0.35);
    arena.press(key);
    for _ in 0..90 {
        if arena.get::<ts_contracts::Act>(hero).share() > 0.5 {
            arena.get_mut::<ts_contracts::Act>(hero).begin(Deed::Stagger, 0.35);
        }
        arena.play(1.0 / 60.0);
    }
    assert_eq!(answers(&mut arena), (vec![], 1), "and only once");
    // Stunned while it waits, and when it is pressed
    arena.play(1.0);
    arena.get_mut::<ts_contracts::Act>(hero).begin(Deed::Dodge, 0.35);
    arena.press(key);
    arena.play(0.1);
    arena.get_mut::<Conditions>(hero).stunned = 2.0;
    arena.play(1.5);
    assert_eq!(answers(&mut arena), (vec![], 1));
    arena.press(key);
    arena.play(0.2);
    assert_eq!(answers(&mut arena), (vec![], 1));
    // The key that has been pressed twice in a hurry means one power.
    arena.play(2.0);
    arena.press(key);
    arena.press(default());
    arena.press(key);
    arena.play(1.0);
    assert_eq!(answers(&mut arena), (vec![Deed::Cast(0)], 0));
}

#[test]
fn a_cast_that_is_interrupted_costs_nothing() {
    let (mut arena, key) = caster(PowerId::ScossaTellurica);
    let hero = arena.hero;
    let enemy = arena.enemy(SPIDER, Vec3::NEG_Z * 2.0);
    let full = energy(&arena);
    arena.press(key);
    arena.play(0.1);
    arena.get_mut::<ts_contracts::Act>(hero).begin(Deed::Dodge, 0.35);
    arena.play(1.0);
    assert_eq!(
        answers(&mut arena),
        (vec![Deed::Cast(0)], 1),
        "the player hears that it is lost"
    );
    assert!(energy(&arena) == full && arena.lost(enemy) == 0.0);
    assert_eq!(arena.get::<Recharge>(hero).left, [0.0; 2]);
}

#[test]
fn energy_comes_back_and_grows_with_the_level() {
    let mut arena = arena(HeroId::Zeno);
    let hero = arena.hero;
    arena.get_mut::<Energy>(hero).now = 10.0;
    arena.play(4.0);
    let gained = energy(&arena) - 10.0;
    assert!((gained - 4.0 * ts_arsenal::energy_per_second()).abs() < 0.2, "{gained}");
    arena.app.world_mut().resource_mut::<Game>().0.level = 4;
    arena.play(0.1);
    let full = ts_rules::full_energy(arena.get::<Hero>(hero).id, 4);
    let energy = *arena.get::<Energy>(hero);
    assert_eq!((energy.now, energy.full), (full, full));
}

/// Many enemies near and far whom nothing defeats, straight ahead and beside the way there. Every other one is a robot.
fn crowd(arena: &mut Arena) -> Vec<Entity> {
    let ahead = (0..24).map(|i| Vec3::NEG_Z * (2.0 + 0.9 * i as f32));
    let beside = (0..6).map(|i| Vec3::new(1.8 + 0.2 * i as f32, 0.0, -6.0 - i as f32));
    let places: Vec<Vec3> = ahead.chain(beside).collect();
    let kinds = [SPIDER, DRONE].into_iter().cycle();
    let enemies = places.into_iter().zip(kinds).map(|(at, kind)| {
        let enemy = arena.enemy(kind, at);
        *arena.get_mut::<Life>(enemy) = Life { now: 1e5, full: 1e5 };
        enemy
    });
    enemies.collect()
}

/// Casts a power in a [`crowd`] and measures what the player feels of it. More is better, everywhere.
fn felt(id: PowerId, level: u32) -> Vec<(&'static str, f32)> {
    let (mut arena, key) = caster(id);
    let (hero, slot) = (arena.hero, usize::from(key.powers[1]));
    let enemies = crowd(&mut arena);
    reach(&mut arena, level);
    arena.play(0.1);
    let full = energy(&arena);
    let life = arena.get::<Life>(hero).full;
    arena.get_mut::<Life>(hero).now = 0.1 * life;
    arena.press(key);
    arena.play(release(id));
    let (spent, wait) = (full - energy(&arena), arena.get::<Recharge>(hero).left[slot]);
    let (mut slowed, mut open, mut distracted) = (0.0_f32, 0.0_f32, 0);
    let mut reached = vec![false; enemies.len()];
    arena.play_until(6.0, |arena| {
        let now: Vec<Conditions> = enemies.iter().map(|enemy| arena.conditions(*enemy)).collect();
        for (is_reached, now) in reached.iter_mut().zip(&now) {
            *is_reached |= *now != Conditions::default();
            slowed = slowed.max(now.slowed);
            open = open.max(now.exposed);
        }
        distracted = distracted.max(now.iter().filter(|now| now.distracted > 0.0).count());
        false
    });
    let healed = arena.get::<Life>(hero).now / life - 0.1;
    let far = arena.get::<Body>(hero).mover.feet.length();
    let diary = arena.diary();
    let strikes: Vec<_> = diary.wounds.iter().map(|wound| wound.strike).collect();
    for (is_reached, enemy) in reached.iter_mut().zip(&enemies) {
        *is_reached |= strikes.iter().any(|strike| strike.to == *enemy);
    }
    let of_one = |to: Entity| {
        strikes
            .iter()
            .filter(|strike| strike.to == to)
            .map(|strike| strike.damage)
            .sum()
    };
    let stunned = |is_robot: bool| {
        let same = strikes.iter().filter(|strike| {
            let index = enemies
                .iter()
                .position(|enemy| *enemy == strike.to)
                .expect("it is one of them");
            (index % 2 == 1) == is_robot
        });
        same.map(|strike| strike.stun).fold(0.0, f32::max)
    };
    vec![
        ("energy", -spent),
        (WAIT, -wait),
        (
            "enemies",
            reached.iter().filter(|is_reached| **is_reached).count() as f32,
        ),
        (
            "damage of one enemy",
            enemies.iter().map(|enemy| of_one(*enemy)).fold(0.0, f32::max),
        ),
        ("damage", strikes.iter().map(|strike| strike.damage).sum()),
        ("stun", stunned(false)),
        ("stun of robots", stunned(true)),
        ("slowed", slowed),
        ("open", open),
        ("distracted", distracted as f32),
        ("healed", healed),
        ("way of the hero", far),
    ]
}

const WAIT: &str = "seconds to wait";

#[test]
fn every_rank_of_every_power_does_more_than_the_one_before() {
    for id in PowerId::ALL {
        let felt: Vec<_> = ranks(*id).iter().map(|rank| felt(*id, rank.from)).collect();
        for (index, pair) in felt.windows(2).enumerate() {
            let name = format!("rank {} of {}: {:?}", index + 2, id.key(), pair);
            let grows = |(old, new): (&(_, f32), &(_, f32))| new.1 - old.1;
            let pairs = || pair[0].iter().zip(&pair[1]);
            assert!(pairs().all(|pair| grows(pair) > -1e-2), "weaker: {name}");
            let is_stronger = pairs().any(|pair| pair.0.0 != WAIT && grows(pair) > 1e-2);
            assert!(is_stronger, "no stronger: {name}");
        }
    }
}

/// What a power does to everybody, step by step after its key, if the hero reaches level ten so many seconds after it.
fn course(id: PowerId, rises: Option<f32>) -> Vec<String> {
    let (mut arena, key) = caster(id);
    let hero = arena.hero;
    let enemies = crowd(&mut arena);
    reach(&mut arena, 4);
    arena.play(0.1);
    arena.press(key);
    let (begin, mut last) = (arena.now(), arena.now());
    let mut steps = Vec::new();
    arena.play_until(4.0, |arena| {
        let now = arena.now();
        if now == last {
            // The world stands still for a moment after a strong blow.
            return false;
        }
        last = now;
        if rises.is_some_and(|rises| now - begin >= rises) {
            reach(arena, 10);
        }
        let everybody = enemies.iter().chain([&hero]);
        let conditions: Vec<Conditions> = everybody.map(|who| arena.conditions(*who)).collect();
        let mut diary = arena.diary();
        let strikes: Vec<_> = diary.wounds.drain(..).map(|wound| wound.strike).collect();
        let bursts: Vec<_> = diary
            .bursts
            .drain(..)
            .filter(|burst| !matches!(burst.effect, Effect::Hit(_)))
            .collect();
        steps.push(format!("{strikes:?} {bursts:?} {conditions:?}"));
        false
    });
    steps
}

#[test]
fn a_power_that_was_cast_at_rank_one_ends_as_rank_one() {
    for id in PowerId::ALL {
        let calm = course(*id, None);
        // Between the key and the moment in which it breaks loose, right after that, and later
        for rises in [0.05, release(*id) + 0.05, 1.2] {
            let course = course(*id, Some(rises));
            assert_eq!(course.len(), calm.len());
            let change = course.iter().zip(&calm).position(|(new, old)| new != old);
            assert_eq!(
                change,
                None,
                "{} changes in this step if the level rises after {rises} s",
                id.key()
            );
        }
    }
}

#[test]
fn the_next_cast_after_a_new_level_has_the_new_rank_and_its_wait_is_no_longer() {
    let id = PowerId::ScossaTellurica;
    let (mut arena, key) = caster(id);
    let hero = arena.hero;
    let enemies = crowd(&mut arena);
    let strongest = |arena: &mut Arena| {
        let wounds = std::mem::take(&mut arena.diary().wounds);
        let damage = wounds
            .iter()
            .filter(|wound| wound.strike.to == enemies[0])
            .map(|wound| wound.strike.damage);
        damage.fold(0.0, f32::max)
    };
    let damage = |level| match power_at(id, level).form {
        Spell::Wave { damage, .. } => damage,
        _ => f32::NAN,
    };
    arena.press(key);
    arena.play(1.0);
    assert_eq!(strongest(&mut arena), damage(1));
    reach(&mut arena, 10);
    arena.get_mut::<Recharge>(hero).left = [0.0; 2];
    arena.play(0.1);
    arena.press(key);
    arena.play(1.0);
    assert_eq!(strongest(&mut arena), damage(10));

    // Whoever waits for a power and reaches a higher rank does not wait longer than for the next one.
    let id = PowerId::CortecciaDiFerro;
    let (mut arena, key) = caster(id);
    let (hero, slot) = (arena.hero, usize::from(key.powers[1]));
    arena.press(key);
    arena.play(release(id));
    let before = *arena.get::<Recharge>(hero);
    reach(&mut arena, 10);
    arena.play(0.05);
    let after = *arena.get::<Recharge>(hero);
    assert_eq!(
        (before.whole[slot], after.whole[slot]),
        (power_at(id, 1).recharge, power_at(id, 10).recharge)
    );
    assert!(before.left[slot] > after.whole[slot] && after.left[slot] <= after.whole[slot]);
}

#[test]
fn the_player_is_told_once_of_every_new_rank() {
    let [two, three] = [2, 3].map(|rank| ts_arsenal::rank_text(rank).expect("it has a text"));
    let mut arena = arena(HeroId::Iara);
    let climb = |arena: &mut Arena, level: u32| {
        reach(arena, level);
        arena.play(0.5);
        told(arena)
    };
    for (level, texts) in [
        (1, vec![]),
        (4, vec![]),
        (5, vec![two]),
        (6, vec![]),
        (9, vec![]),
        (10, vec![three]),
        (12, vec![]),
    ] {
        assert_eq!(climb(&mut arena, level), texts, "at level {level}");
    }
    // Back in the menu, and a new game: from the beginning. Two ranks at once are one text.
    let enter = |arena: &mut Arena, level: u32| {
        for state in [AppState::MainMenu, AppState::InGame] {
            reach(arena, level);
            arena.app.world_mut().resource_mut::<NextState<AppState>>().set(state);
            arena.app.update();
        }
    };
    enter(&mut arena, 1);
    assert_eq!(climb(&mut arena, 1), [""; 0]);
    assert_eq!(climb(&mut arena, 11), [three]);
    // Somebody who goes on with a game knows its rank.
    enter(&mut arena, 7);
    assert_eq!(climb(&mut arena, 7), [""; 0]);
    let mut arena = arena_at(HeroId::Toro, 10);
    arena.play(1.0);
    assert_eq!(told(&mut arena), [""; 0]);
}

/// How often the picture of a power comes, and how big it is.
fn picture(id: PowerId, level: u32) -> (Effect, usize, f32) {
    let (mut arena, key) = caster(id);
    crowd(&mut arena);
    reach(&mut arena, level);
    arena.play(0.1);
    arena.press(key);
    arena.play(2.5);
    let mut bursts = arena.diary().bursts.clone();
    bursts.retain(|burst| !matches!(burst.effect, Effect::Hit(_)));
    let first = *bursts.first().expect("there is something to see");
    assert!(
        bursts.iter().all(|burst| burst.effect == first.effect),
        "{} shows two things",
        id.key()
    );
    let size = match first.effect {
        // These are as big as the hero, whatever it writes.
        Effect::Healing | Effect::Bark | Effect::Fireflies => 1.0,
        _ => first.toward.length(),
    };
    (first.effect, bursts.len(), size)
}

#[test]
fn every_rank_of_every_power_looks_stronger() {
    for id in PowerId::ALL {
        let pictures: Vec<_> = ranks(*id).iter().map(|rank| picture(*id, rank.from)).collect();
        if pictures[0].0 != Effect::Fireflies {
            assert_eq!(
                pictures[0].1,
                1,
                "{} looks at its first rank as it always has",
                id.key()
            );
        }
        for pair in pictures.windows(2) {
            let [(old, count, size), (new, more, bigger)] = [pair[0], pair[1]];
            let is_kept = old == new && more >= count && bigger >= size;
            assert!(is_kept && (more > count || bigger > size), "{}: {pair:?}", id.key());
        }
    }
}

#[test]
fn what_the_hero_wears_goes_along_with_it_and_the_rest_stays() {
    for id in PowerId::ALL {
        let Some(echo) = power_at(*id, 10).echo else { continue };
        let (mut arena, key) = caster(*id);
        let hero = arena.hero;
        reach(&mut arena, 10);
        arena.press(key);
        let begins = |arena: &mut Arena| {
            arena
                .diary()
                .bursts
                .iter()
                .any(|burst| !matches!(burst.effect, Effect::Hit(_)))
        };
        arena.play_until(1.0, begins).expect("it breaks loose");
        arena.get_mut::<Body>(hero).mover.feet = Vec3::X * 50.0;
        arena.play(f32::from(echo.times) * echo.after + 0.1);
        let bursts = arena.diary().bursts.clone();
        let is_worn = matches!(bursts[0].effect, Effect::Bark | Effect::Healing);
        assert_eq!(bursts.len(), 1 + usize::from(echo.times), "{}", id.key());
        for burst in &bursts[1..] {
            assert_eq!(burst.at.x > 40.0, is_worn, "{} at {}", id.key(), burst.at);
        }
        // Nothing is left of it when the hero is gone.
        arena.diary().bursts.clear();
        arena.get_mut::<Recharge>(hero).left = [0.0; 2];
        arena.press(key);
        arena.play_until(1.0, begins).expect("once more");
        arena.app.world_mut().despawn(hero);
        arena.play(1.0);
        assert_eq!(arena.diary().bursts.len(), 1, "{}", id.key());
    }
}
