//! Fights without a window: weapons, lost life and defeat.

mod arena;

use arena::{Arena, Bully, Loose, blow};
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use ts_combat::CombatPlugin;
use ts_contracts::{
    Act, Conditions, Deed, Defeat, Enemy, Figure, Game, Harm, Hero, Intent, Life, MainAction, Phase, SimSet, Sound,
    Strike, Target,
};
use ts_core::{Difficulty, EnemyKind, HeroId, WeaponId};

const SPIDER: EnemyKind = EnemyKind::RagnoTessitore;

fn arena(id: HeroId) -> Arena {
    arena_on(Difficulty::Medio, id)
}

fn arena_on(difficulty: Difficulty, id: HeroId) -> Arena {
    let add = |app: &mut App| {
        app.add_plugins(CombatPlugin);
    };
    Arena::new(add, id, difficulty)
}

/// Every hero with each of its weapons.
fn weapons() -> impl Iterator<Item = (WeaponId, Arena)> {
    HeroId::ALL.iter().flat_map(|id| {
        (0..2u8).map(move |held| {
            let mut arena = arena(*id);
            let hero = arena.hero;
            arena.get_mut::<Hero>(hero).held = held;
            (id.weapons()[usize::from(held)], arena)
        })
    })
}

/// In reach of a blade, or where an archer would stand.
fn place(id: WeaponId) -> Vec3 {
    Vec3::NEG_Z * if ts_arsenal::weapon(id).is_ranged() { 11.0 } else { 1.7 }
}

fn main_key() -> Intent {
    Intent {
        main: true,
        is_main_held: true,
        ..default()
    }
}

/// Enter stays down after the press.
fn held_key() -> Intent {
    Intent {
        is_main_held: true,
        ..default()
    }
}

fn hero_with(id: WeaponId) -> Arena {
    let mut found = weapons().filter(|(other, _)| *other == id);
    found.next().expect("somebody has it").1
}

/// Plays on for some seconds: what the hero begins, and when.
fn begun(arena: &mut Arena, seconds: f32) -> Vec<(Deed, f32)> {
    let (begin, mut deeds) = (arena.now(), Vec::new());
    arena.diary().deeds.clear();
    arena.play_until(seconds, |arena| {
        let now = arena.now() - begin;
        deeds.extend(arena.diary().deeds.drain(..).map(|deed| (deed, now)));
        false
    });
    deeds
}

#[test]
fn every_weapon_defeats_a_standing_enemy_in_a_plausible_time() {
    let mut times = Vec::new();
    for (id, mut arena) in weapons() {
        let enemy = arena.enemy(SPIDER, place(id));
        // Somebody who presses as fast as possible.
        let seconds = arena.play_until(20.0, |arena| {
            arena.press(Intent {
                main: true,
                ..default()
            });
            !arena.diary().defeats.is_empty()
        });
        let seconds = seconds.unwrap_or(f32::INFINITY);
        times.push(format!("{}: {seconds:.1} s", id.key()));
        assert!((3.0..=8.0).contains(&seconds), "{times:?}");
        assert_eq!(arena.get::<Life>(enemy).now, 0.0);
        let defeat = arena.diary().defeats[0];
        assert_eq!((defeat.who, defeat.enemy), (enemy, Some(SPIDER)));
        assert_eq!(arena.app.world().resource::<Game>().0.enemies_defeated, 1);
        let sounds = &arena.diary().sounds;
        for sound in [Sound::Weapon(id), Sound::Struck(SPIDER), Sound::EnemyDown(SPIDER)] {
            assert!(sounds.contains(&sound), "{}: {sound:?} is not heard", id.key());
        }
    }
    println!("{times:#?}");
}

#[test]
fn one_press_gives_one_blow_that_lands_when_the_animation_strikes() {
    for (id, mut arena) in weapons() {
        let enemy = arena.enemy(SPIDER, place(id));
        arena.play(0.1);
        arena.press(main_key());
        let begun = arena.play_until(0.2, |arena| !arena.diary().deeds.is_empty());
        assert!(
            begun.is_some_and(|seconds| seconds < 0.04),
            "{}: the first movement starts at once",
            id.key()
        );
        // The bow shoots when the key is up again.
        let bow = if id == WeaponId::ArcoDiOssidiana { 0.05 } else { 0.0 };
        let lands = Act::LANDS * ts_arsenal::weapon(id).blows[0].seconds + bow;
        let flight = place(id).length() / 25.0;
        let landed = arena
            .play_until(2.0, |arena| !arena.diary().wounds.is_empty())
            .unwrap_or(9.0);
        assert!(
            (lands - 0.03..lands + flight + 0.05).contains(&landed),
            "{}: {landed} s",
            id.key()
        );
        arena.play(3.0);
        let diary = arena.diary();
        // The rope of the hook goes on pulling, but that hurts nobody.
        let hurt = diary.wounds.iter().filter(|wound| wound.lost > 0.0);
        let hurt: Vec<_> = hurt.map(|wound| wound.strike.to).collect();
        assert_eq!(hurt, [enemy], "{}", id.key());
        let blows = diary
            .deeds
            .iter()
            .filter(|deed| matches!(deed, Deed::Attack(_)))
            .count();
        assert_eq!(blows, 1, "{}", id.key());
    }
}

#[test]
fn a_press_during_a_blow_counts_for_the_next_one() {
    let mut arena = arena(HeroId::Ambra);
    arena.press(Intent {
        weapon: Some(1),
        ..default()
    });
    arena.enemy(SPIDER, place(WeaponId::LameGemelle));
    arena.play(0.2);
    for presses in [2, 6] {
        arena.play(2.0);
        arena.diary().deeds.clear();
        for _ in 0..presses {
            arena.press(main_key());
        }
        arena.play(2.0);
        assert_eq!(
            arena.diary().deeds,
            [Deed::Attack(0), Deed::Attack(1)],
            "after {presses} quick presses"
        );
    }
    // Three presses in time make the whole combination, and then it begins again.
    arena.diary().deeds.clear();
    for _ in 0..4 {
        arena.press(main_key());
        arena.play(0.35);
    }
    arena.play(1.0);
    let combination = [0, 1, 2, 0].map(Deed::Attack);
    assert_eq!(arena.diary().deeds, combination);
}

#[test]
fn a_press_that_came_much_too_early_is_forgotten() {
    // The hammer takes 1.15 s for a blow.
    for (early, blows) in [(0.4, 1), (0.7, 1), (0.85, 2), (1.1, 2)] {
        let mut arena = arena(HeroId::Toro);
        arena.press(main_key());
        arena.play(early);
        arena.press(main_key());
        arena.play(2.5);
        assert_eq!(arena.diary().deeds, vec![Deed::Attack(0); blows], "after {early} s");
    }
}

#[test]
fn a_dodge_or_a_power_makes_the_hero_forget_an_old_press() {
    for deed in [Deed::Dodge, Deed::Cast(0), Deed::Cast(1)] {
        for (id, mut arena) in weapons() {
            let hero = arena.hero;
            arena.enemy(SPIDER, place(id));
            arena.press(main_key());
            arena.play(0.5 * ts_arsenal::weapon(id).blows[0].seconds);
            // Once too often, and then away from here
            arena.press(main_key());
            arena.play(0.05);
            arena.get_mut::<Act>(hero).begin(deed, 0.2);
            assert_eq!(begun(&mut arena, 2.0), [], "{} after {deed:?}", id.key());

            // Whoever presses during the roll wants to strike right after it.
            arena.get_mut::<Act>(hero).begin(deed, 0.42);
            arena.play(0.2);
            arena.press(main_key());
            let blows = begun(&mut arena, 2.0);
            let blows = blows.iter().filter(|(deed, _)| matches!(deed, Deed::Attack(_)));
            assert_eq!(blows.count(), 1, "{} during {deed:?}", id.key());
        }
    }
}

#[test]
fn a_held_enter_strikes_like_presses_in_time_and_not_faster() {
    let presses_at_every_moment = |arena: &mut Arena| {
        arena.hold(Intent {
            main: true,
            ..default()
        });
    };
    let holds = |arena: &mut Arena| {
        arena.press(main_key());
        arena.hold(held_key());
    };
    let fight = |id, keys: &dyn Fn(&mut Arena)| {
        let mut arena = hero_with(id);
        let enemy = arena.enemy(SPIDER, place(id));
        *arena.get_mut::<Life>(enemy) = Life { now: 1e4, full: 1e4 };
        keys(&mut arena);
        let blows = begun(&mut arena, 3.0);
        (blows, arena.lost(enemy), arena)
    };
    for id in WeaponId::ALL {
        if ts_arsenal::weapon(*id).charge.is_some() {
            continue;
        }
        let (pressed, by_presses, _) = fight(*id, &presses_at_every_moment);
        let (held, by_holding, mut arena) = fight(*id, &holds);
        assert!(held.len() >= 3, "{}: {held:?}", id.key());
        assert_eq!((held, by_holding), (pressed, by_presses), "{}", id.key());
        // The blow that has begun is the last one when the key is up.
        arena.hold(Intent::default());
        assert_eq!(begun(&mut arena, 2.0), [], "{}", id.key());
    }
    let (blades, ..) = fight(WeaponId::LameGemelle, &holds);
    let blades: Vec<_> = blades.iter().map(|(deed, _)| *deed).collect();
    assert_eq!(blades, [0, 1, 2, 0, 1, 2, 0, 1, 2].map(Deed::Attack));
}

#[test]
fn a_held_enter_only_strikes_if_it_went_down_for_that() {
    let mean = |arena: &mut Arena, action| *arena.app.world_mut().resource_mut::<MainAction>() = action;
    let mut arena = hero_with(WeaponId::LameGemelle);
    mean(&mut arena, MainAction::TakeSeed(0));
    arena.press(main_key());
    arena.hold(held_key());
    arena.play(0.2);
    mean(&mut arena, MainAction::Attack);
    assert_eq!(begun(&mut arena, 1.0), [], "he has taken a seed");

    arena.press(main_key());
    assert!(begun(&mut arena, 1.0).len() > 2);
    // Near the seed the fight goes on, but in the air and on a vine the hands have something else to do.
    mean(&mut arena, MainAction::TakeSeed(0));
    assert!(begun(&mut arena, 1.0).len() > 2);
    for action in [MainAction::Grab(0), MainAction::LetGo] {
        mean(&mut arena, action);
        arena.play(0.5);
        assert_eq!(begun(&mut arena, 1.0), [], "{action:?}");
    }
    mean(&mut arena, MainAction::Attack);
    assert!(
        begun(&mut arena, 1.0).len() > 2,
        "the enemy is back, and the key is still down"
    );
}

#[test]
fn a_held_enter_goes_on_after_whatever_came_in_between() {
    for (id, mut arena) in weapons() {
        let (hero, enemy) = (arena.hero, arena.enemy(SPIDER, place(id)));
        *arena.get_mut::<Life>(enemy) = Life { now: 1e4, full: 1e4 };
        arena.press(main_key());
        arena.hold(held_key());
        for what in ["a roll", "a stun"] {
            arena.play(1.3);
            if what == "a roll" {
                arena.get_mut::<Act>(hero).begin(Deed::Dodge, 0.42);
            } else {
                arena.write(Strike {
                    stun: 0.5,
                    ..blow(enemy, hero, 1.0, Vec3::ZERO)
                });
            }
            let next = begun(&mut arena, 1.5);
            let next = next
                .iter()
                .find(|(deed, _)| matches!(deed, Deed::Attack(_) | Deed::Windup));
            assert!(
                next.is_some_and(|(_, seconds)| (0.3..0.7).contains(seconds)),
                "{} after {what}: {next:?}",
                id.key()
            );
        }
    }
}

#[test]
fn whoever_holds_enter_during_a_shot_draws_the_next_arrow() {
    let mut arena = arena(HeroId::Ambra);
    let hero = arena.hero;
    arena.press(main_key());
    arena.play(0.1);
    assert!(matches!(arena.get::<Act>(hero).deed, Some(Deed::Attack(_))));
    // Longer than a press counts that is up again
    arena.press(main_key());
    arena.hold(held_key());
    let deeds = begun(&mut arena, 2.5);
    assert!(
        matches!(deeds[..], [(Deed::Windup, _)]),
        "it does not shoot by itself: {deeds:?}"
    );
    assert!(arena.get::<Act>(hero).share() > 0.9);
    arena.hold(Intent::default());
    let deeds = begun(&mut arena, 2.0);
    assert!(matches!(deeds[..], [(Deed::Attack(0), _)]), "{deeds:?}");
}

#[test]
fn a_drawn_bow_strikes_harder_and_through_its_target() {
    let mut arena = arena(HeroId::Ambra);
    let first = arena.enemy(SPIDER, Vec3::NEG_Z * 8.0);
    let second = arena.enemy(SPIDER, Vec3::NEG_Z * 12.0);
    arena.press(main_key());
    arena.play(1.5);
    let quick = arena.lost(first);
    assert!(quick > 0.0 && arena.lost(second) == 0.0);

    arena.press(main_key());
    arena.hold(Intent {
        is_main_held: true,
        ..default()
    });
    arena.play(3.0);
    let act = *arena.get::<Act>(arena.hero);
    assert!(
        act.deed == Some(Deed::Windup) && act.share() > 0.9,
        "it waits as long as the key is held: {act:?}"
    );
    assert_eq!(arena.lost(first), quick);
    arena.hold(Intent::default());
    arena.play(1.0);
    assert!(
        arena.lost(first) - quick > 3.0 * quick,
        "{} after {quick}",
        arena.lost(first)
    );
    assert!(arena.lost(second) > 3.0 * quick);
}

#[test]
fn every_weapon_does_what_only_it_can_do() {
    // The hammer and the scythe strike a whole group, the axe throws back.
    let mut toro = arena(HeroId::Toro);
    let group = [-1.4f32, 0.0, 1.4].map(|x| toro.enemy(SPIDER, Vec3::new(x, 0.0, -1.7)));
    toro.press(main_key());
    toro.play(1.5);
    assert!(group.iter().all(|enemy| toro.lost(*enemy) > 0.0));
    assert!(
        toro.diary()
            .wounds
            .iter()
            .all(|wound| wound.strike.push.z < -3.0 && wound.strike.push.y > 0.0)
    );

    // The glove jumps on to a second enemy, but not to one that is far away.
    let mut zeno = arena(HeroId::Zeno);
    let [near, next, far] = [1.6, 5.0, 14.0].map(|z| zeno.enemy(SPIDER, Vec3::NEG_Z * z));
    zeno.press(main_key());
    zeno.play(1.0);
    assert!(zeno.lost(near) > zeno.lost(next) && zeno.lost(next) > 0.0);
    assert_eq!(zeno.lost(far), 0.0);

    // The drops of the staff splash, and turn after somebody who runs.
    let mut iara = arena(HeroId::Iara);
    let runner = iara.enemy(SPIDER, Vec3::new(0.0, 0.0, -12.0));
    let beside = iara.enemy(SPIDER, Vec3::new(1.6, 0.0, -13.0));
    iara.press(main_key());
    iara.play(0.3);
    iara.get_mut::<ts_contracts::Body>(runner).mover.feet.x += 0.8;
    iara.play(1.0);
    assert!(iara.lost(runner) > iara.lost(beside) && iara.lost(beside) > 0.0);
}

#[test]
fn the_hook_brings_somebody_light_in_front_of_the_hero() {
    let shoot = |far: f32, height: f32, weight: f32| {
        let mut zeno = arena(HeroId::Zeno);
        let enemy = zeno.enemy(SPIDER, Vec3::NEG_Z * far);
        zeno.get_mut::<ts_contracts::Body>(enemy).mover.shape.height = height;
        let loose = Loose {
            weight,
            push: Vec3::ZERO,
        };
        zeno.app.world_mut().entity_mut(enemy).insert(loose);
        zeno.press(Intent {
            weapon: Some(1),
            ..default()
        });
        zeno.press(main_key());
        zeno.play_until(2.0, |zeno| zeno.lost(enemy) > 0.0).expect("it hits");
        (zeno, enemy)
    };
    // From the middle of the hero, who does not move
    let place = |zeno: &Arena, enemy| zeno.get::<ts_contracts::Body>(enemy).mover.feet;
    // Whatever a push does to it: that is up to ts_enemies.
    for weight in [0.5, 0.8, 1.0] {
        for far in [2.5, 5.0, 8.0, 12.0, 20.0, 30.0] {
            let (mut zeno, enemy) = shoot(far, 1.4, weight);
            let mut fastest = 0.0f32;
            // In reach of the glove
            let time = zeno.play_until(2.0, |zeno| {
                fastest = fastest.max(zeno.get::<ts_contracts::Body>(enemy).mover.velocity.length());
                place(zeno, enemy).length() < 2.1
            });
            let time = time.unwrap_or_else(|| panic!("from {far} m only to {} m", place(&zeno, enemy).length()));
            assert!(time < 0.35 + 0.05 * far, "{time} s for {far} m");
            assert!(fastest < 26.0, "{fastest} m/s: nobody could follow that");
            assert!(zeno.conditions(enemy).stunned > 0.2, "there is time for a blow");
            zeno.play(1.0);
            let end = place(&zeno, enemy);
            assert!(end.z < -1.1 && end.length() < 2.1, "{end} from {far} m");
            assert_eq!(zeno.conditions(enemy).stunned, 0.0, "and then it is free again");
        }
    }
    // The rope does not hold somebody heavy, and nobody who has fallen.
    let (mut zeno, enemy) = shoot(10.0, 2.8, 0.25);
    zeno.play(1.5);
    assert!(place(&zeno, enemy).length() > 10.0, "{}", place(&zeno, enemy));
    let (mut zeno, enemy) = shoot(10.0, 1.4, 1.0);
    zeno.get_mut::<Life>(enemy).now = 0.0;
    zeno.play(1.5);
    assert!(place(&zeno, enemy).length() > 8.5, "{}", place(&zeno, enemy));
}

#[test]
fn a_blow_steps_closer_to_an_enemy_that_is_nearly_in_reach() {
    let mut arena = arena(HeroId::Toro);
    let enemy = arena.enemy(SPIDER, Vec3::NEG_Z * 4.0);
    arena.press(main_key());
    arena.play(1.5);
    assert!(
        arena.lost(enemy) > 0.0,
        "the hero stands at {}",
        arena.get::<ts_contracts::Body>(arena.hero).mover.feet
    );
}

#[test]
fn a_slow_blow_reaches_an_enemy_who_steps_back() {
    let mut arena = arena(HeroId::Toro);
    let enemy = arena.enemy(SPIDER, Vec3::NEG_Z * 2.6);
    arena.press(main_key());
    let mut stepped_after = None;
    for step in 0..40 {
        // As fast as a spider goes back that waits for its turn
        let back = Vec3::NEG_Z * 4.6;
        let mover = &mut arena.get_mut::<ts_contracts::Body>(enemy).mover;
        mover.velocity = back;
        mover.feet += back / 60.0;
        arena.play(1.0 / 60.0);
        if !arena.diary().dashes.is_empty() {
            stepped_after.get_or_insert(step);
        }
    }
    assert!(arena.lost(enemy) > 0.0, "the hammer came down in front of the enemy");
    let stepped_after = stepped_after.expect("a step");
    assert!(stepped_after > 6, "no time to dodge while the hammer is raised");
}

#[test]
fn nobody_steps_down_from_a_platform_to_reach_an_enemy() {
    // The first platform of the course is 10 m above the ground and reaches 3.2 m around its trunk.
    let cases = [
        (
            "over the edge",
            Vec3::new(0.0, 10.0, -2.9),
            Vec3::new(0.0, 10.2, -5.9),
            false,
        ),
        (
            "along the rim",
            Vec3::new(2.0, 10.0, -1.5),
            Vec3::new(2.0, 10.0, 1.5),
            true,
        ),
        (
            "on the ground",
            Vec3::new(5.0, 0.0, 9.0),
            Vec3::new(5.0, 0.0, 6.0),
            true,
        ),
    ];
    for (what, feet, enemy, steps) in cases {
        let mut arena = arena(HeroId::Ambra);
        let (realm, _) = ts_contracts::course();
        let on_top = |at: Vec3| at.with_y(at.y.max(realm.solids.ground(at.x, at.z)));
        let (feet, enemy) = (on_top(feet), on_top(enemy));
        arena.app.insert_resource(realm);
        let hero = arena.hero;
        arena.get_mut::<ts_contracts::Body>(hero).mover.feet = feet;
        arena.enemy(EnemyKind::DroneSegatore, enemy);
        arena.press(Intent {
            weapon: Some(1),
            ..default()
        });
        arena.press(main_key());
        arena.play(0.5);
        assert_eq!(arena.diary().deeds, [Deed::Attack(0)], "{what}");
        assert_eq!(!arena.diary().dashes.is_empty(), steps, "{what}");
    }
}

#[test]
fn a_blow_that_is_interrupted_does_not_land() {
    let mut arena = arena(HeroId::Toro);
    let enemy = arena.enemy(SPIDER, Vec3::NEG_Z * 1.7);
    arena.press(main_key());
    arena.play(0.2);
    let hero = arena.hero;
    arena.get_mut::<Act>(hero).begin(Deed::Dodge, 0.3);
    arena.play(2.0);
    assert_eq!(arena.lost(enemy), 0.0);
}

#[test]
fn the_hero_aims_at_the_nearest_enemy_ahead_or_at_the_one_that_was_clicked() {
    let mut arena = arena(HeroId::Ambra);
    let target = |arena: &Arena| arena.app.world().resource::<Target>().0;
    // Farther away than anybody looks around: tests/aiming.rs has those who are nearer.
    let behind = arena.enemy(SPIDER, Vec3::Z * 16.0);
    arena.play(0.3);
    assert_eq!(target(&arena), None, "nobody turns around for an enemy far behind");
    let far = arena.enemy(SPIDER, Vec3::new(2.0, 0.0, -20.0));
    let near = arena.enemy(SPIDER, Vec3::new(-1.0, 0.0, -9.0));
    arena.play(0.3);
    assert_eq!(target(&arena), Some(near));
    let eye = Vec3::new(0.0, 3.0, 6.0);
    let to = Vec3::new(2.0, 0.7, -20.0) - eye;
    let pointer = Dir3::new(to).ok().map(|direction| Ray3d::new(eye, direction));
    arena.press(Intent {
        click: true,
        pointer,
        ..default()
    });
    arena.play(0.5);
    assert_eq!(target(&arena), Some(far));
    // It stays the target until it falls.
    arena.get_mut::<Life>(far).now = 0.0;
    arena.play(0.3);
    assert_eq!(target(&arena), Some(near));
    arena.app.world_mut().despawn(near);
    arena.play(0.3);
    assert_ne!(target(&arena), Some(behind));
}

#[test]
fn the_keys_switch_the_weapon_everywhere() {
    let mut arena = arena(HeroId::Iara);
    let hero = arena.hero;
    for held in [1, 0, 0, 1] {
        arena.press(Intent {
            weapon: Some(held),
            ..default()
        });
        arena.play(0.1);
        assert_eq!(arena.get::<Hero>(hero).held, held);
        assert_eq!(arena.get::<Figure>(hero).held, held);
        assert_eq!(arena.app.world().resource::<Game>().0.weapon, held);
    }
    // Nobody lets go of a scythe in the middle of a blow.
    arena.press(main_key());
    arena.press(Intent {
        weapon: Some(0),
        ..default()
    });
    arena.play(0.1);
    assert_eq!(arena.get::<Hero>(hero).held, 1);
    arena.play(1.0);
    assert_eq!(arena.get::<Hero>(hero).held, 0);
}

#[test]
fn a_stunned_enemy_takes_no_turn() {
    let mut arena = arena(HeroId::Toro);
    let enemy = arena.enemy(SPIDER, Vec3::NEG_Z * 1.7);
    let hero = arena.hero;
    arena
        .app
        .world_mut()
        .entity_mut(enemy)
        .insert(Bully { damage: 1.0, turns: 0 });
    let stunning = Strike {
        stun: 1.0,
        ..blow(hero, enemy, 1.0, Vec3::ZERO)
    };
    arena.play(0.5);
    let before = arena.get::<Bully>(enemy).turns;
    assert!(before > 0);
    arena.write(stunning);
    arena.play(0.9);
    let during = arena.get::<Bully>(enemy).turns;
    assert!(during <= before + 1, "it struck {} times", during - before);
    arena.play(1.0);
    assert!(arena.get::<Bully>(enemy).turns > during, "it wakes up again");
}

#[test]
fn a_defeated_hero_ends_the_fight_once() {
    let mut arena = arena(HeroId::Ambra);
    let (hero, enemy) = (arena.hero, arena.enemy(SPIDER, Vec3::NEG_Z * 1.7));
    for _ in 0..3 {
        arena.write(blow(enemy, hero, 80.0, Vec3::Y));
    }
    arena.app.update();
    arena.app.update();
    arena.app.update();
    assert_eq!(*arena.app.world().resource::<State<Phase>>().get(), Phase::Fallen);
    assert_eq!(arena.get::<Life>(hero).now, 0.0);
    assert_eq!(arena.get::<Act>(hero).deed, Some(Deed::Down));
    let diary = arena.diary();
    assert_eq!(diary.defeats.len(), 1);
    assert!(diary.defeats[0].who == hero && diary.defeats[0].enemy.is_none());
    assert_eq!(diary.sounds.iter().filter(|sound| **sound == Sound::Fallen).count(), 1);
    assert_eq!(arena.app.world().resource::<Game>().0.enemies_defeated, 0);
}

#[test]
fn a_heavy_blow_makes_the_hero_stagger_but_not_again_and_again() {
    let mut arena = arena(HeroId::Toro);
    let (hero, enemy) = (arena.hero, arena.enemy(SPIDER, Vec3::NEG_Z * 1.7));
    let staggers = |arena: &mut Arena, damage: f32| {
        arena.write(blow(enemy, hero, damage, Vec3::Y));
        arena.play(0.05);
        arena.get::<Act>(hero).deed == Some(Deed::Stagger)
    };
    assert!(!staggers(&mut arena, 5.0));
    assert!(staggers(&mut arena, 30.0));
    arena.play(0.6);
    assert!(!staggers(&mut arena, 30.0));
    arena.play(1.5);
    assert!(staggers(&mut arena, 30.0));
}

#[test]
fn conditions_change_what_a_blow_costs_and_run_out() {
    let mut arena = arena(HeroId::Toro);
    let (hero, enemy) = (arena.hero, arena.enemy(SPIDER, Vec3::NEG_Z * 1.7));
    let mut cost = |conditions: Conditions| {
        *arena.get_mut::<Conditions>(hero) = conditions;
        let before = arena.get::<Life>(hero).now;
        arena.write(blow(enemy, hero, 10.0, Vec3::Y));
        arena.play(0.05);
        before - arena.get::<Life>(hero).now
    };
    assert_eq!(cost(default()), 10.0);
    assert_eq!(
        cost(Conditions {
            exposed: 1.0,
            ..default()
        }),
        20.0
    );
    assert!(
        (cost(Conditions {
            guarded: 1.0,
            ..default()
        }) - 4.0)
            .abs()
            < 1e-3
    );
    assert_eq!(
        cost(Conditions {
            untouchable: 1.0,
            ..default()
        }),
        0.0
    );
    let heard = &arena.diary().sounds;
    assert_eq!(heard.iter().filter(|sound| **sound == Sound::Evaded).count(), 1);
    // The time is up, and nothing is left of it.
    arena.play(1.1);
    assert_eq!(arena.conditions(hero), Conditions::default());
}

#[test]
fn a_fall_hurts_by_difficulty() {
    for (difficulty, is_hurt) in [(Difficulty::Facile, false), (Difficulty::Difficile, true)] {
        let mut arena = arena_on(difficulty, HeroId::Iara);
        let hero = arena.hero;
        arena.write(Strike {
            by: None,
            harm: Harm::Fall,
            ..blow(hero, hero, 20.0, Vec3::ZERO)
        });
        arena.play(0.1);
        assert_eq!(arena.lost(hero) > 0.0, is_hurt, "{difficulty:?}");
        assert_eq!(!arena.diary().wounds.is_empty(), is_hurt);
    }
}

#[test]
fn life_comes_back_out_of_a_fight_and_with_a_new_level() {
    let mut arena = arena_on(Difficulty::Facile, HeroId::Zeno);
    let (hero, enemy) = (arena.hero, arena.enemy(SPIDER, Vec3::NEG_Z * 30.0));
    arena.write(blow(enemy, hero, 60.0, Vec3::Y));
    arena.play(0.1);
    let hurt = arena.get::<Life>(hero).now;
    assert!(hurt < arena.get::<Life>(hero).full);
    arena.play(ts_rules::peace_after() - 0.5);
    assert_eq!(arena.get::<Life>(hero).now, hurt, "not as long as the fight may go on");
    arena.play(4.0);
    assert!(arena.get::<Life>(hero).now > hurt);

    arena.write(blow(enemy, hero, 40.0, Vec3::Y));
    arena.play(0.1);
    arena.app.world_mut().resource_mut::<Game>().0.level = 3;
    arena.play(0.1);
    let life = *arena.get::<Life>(hero);
    assert_eq!(
        (life.now, life.full),
        (
            ts_rules::full_life(HeroId::Zeno, 3),
            ts_rules::full_life(HeroId::Zeno, 3)
        )
    );
}

#[test]
fn a_new_level_does_not_raise_a_hero_who_has_fallen() {
    // Two steps in one picture: an enemy still falls while the hero does, and that gives a level.
    let mut arena = arena(HeroId::Ambra);
    arena.app.insert_resource(TimeUpdateStrategy::FixedTimesteps(2));
    let learn = |mut defeats: MessageReader<Defeat>, mut game: ResMut<Game>| {
        game.0.level += u32::from(defeats.read().count() > 0);
    };
    arena.app.add_systems(FixedUpdate, learn.in_set(SimSet::Outcome));
    let (hero, enemy) = (arena.hero, arena.enemy(SPIDER, Vec3::NEG_Z * 1.7));
    let [mut last, mut first] = [blow(enemy, hero, 999.0, Vec3::Y), blow(hero, enemy, 999.0, Vec3::Y)];
    (last.harm, first.harm) = (Harm::Venom, Harm::Thorn);
    arena.write(last);
    arena.write(first);
    arena.play(0.2);
    assert_eq!(arena.app.world().resource::<Game>().0.level, 2);
    let life = *arena.get::<Life>(hero);
    assert_eq!((life.now, life.full), (0.0, ts_rules::full_life(HeroId::Ambra, 2)));
    assert_eq!(*arena.app.world().resource::<State<Phase>>().get(), Phase::Fallen);
}

/// Pictures in which the world nearly stands still after a press.
fn stops(arena: &mut Arena) -> u32 {
    let speed = |arena: &Arena| arena.app.world().resource::<Time<Virtual>>().relative_speed();
    arena.press(main_key());
    let mut slow = 0;
    for _ in 0..120 {
        arena.app.update();
        slow += u32::from(speed(arena) < 1.0);
    }
    assert_eq!(speed(arena), 1.0);
    slow
}

#[test]
fn every_blow_that_lands_holds_the_world_for_a_moment() {
    for (id, mut arena) in weapons() {
        assert_eq!(stops(&mut arena), 0, "{} meets nobody", id.key());
        arena.enemy(SPIDER, place(id));
        let slow = stops(&mut arena);
        // 30 to 80 ms at 60 frames a second, and the most for the hammer.
        let least = if id == WeaponId::MartelloSismico { 4 } else { 2 };
        assert!((least..=6).contains(&slow), "{}: {slow} frames", id.key());
    }
}

#[test]
fn nobody_strikes_what_is_defeated() {
    let mut arena = arena(HeroId::Ambra);
    let enemy = arena.enemy(SPIDER, Vec3::NEG_Z * 1.7);
    arena.get_mut::<Life>(enemy).now = 1.0;
    let hero = arena.hero;
    for _ in 0..4 {
        arena.write(blow(hero, enemy, 5.0, Vec3::ZERO));
    }
    arena.play(0.5);
    assert_eq!(arena.diary().defeats.len(), 1);
    assert_eq!(
        arena.get::<Enemy>(enemy).kind,
        SPIDER,
        "removing it is up to ts_enemies"
    );
}
