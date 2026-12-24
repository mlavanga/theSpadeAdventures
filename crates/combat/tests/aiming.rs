//! Whom the hero aims at among the trunks of a forest.

#[allow(dead_code, reason = "these tests do not need all of it")]
mod arena;

use arena::Arena;
use bevy::prelude::*;
use ts_collision::{Capsule, Floor, Nearby, Solids};
use ts_combat::CombatPlugin;
use ts_contracts::{Act, Body, Deed, Hero, Intent, Life, MainCamera, Places, Realm, Target};
use ts_core::{Difficulty, EnemyKind, HeroId, Rng};

const SPIDER: EnemyKind = EnemyKind::RagnoTessitore;
const DRONE: EnemyKind = EnemyKind::DroneSegatore;
const STEP: f32 = 1.0 / 60.0;

/// Ambra with the bow (0) or the blades (1).
fn ambra(held: u8) -> Arena {
    let add = |app: &mut App| {
        app.add_plugins(CombatPlugin);
    };
    let mut arena = Arena::new(add, HeroId::Ambra, Difficulty::Medio);
    let hero = arena.hero;
    arena.get_mut::<Hero>(hero).held = held;
    arena
}

/// Level ground with trunks: to the right, ahead of the hero, and how thick.
fn plant(arena: &mut Arena, trunks: &[(f32, f32, f32)]) {
    let trunk = |(x, ahead, radius): &(f32, f32, f32)| {
        let foot = Vec3::new(*x, -2.0, -ahead);
        Capsule::new(foot, foot.with_y(30.0), *radius)
    };
    stand_on(arena, |_, _| 0.0, trunks.iter().map(trunk).collect(), Vec::new());
}

/// Ground of any height, everything that grows there, and platforms.
fn stand_on(arena: &mut Arena, height: impl Fn(f32, f32) -> f32, capsules: Vec<Capsule>, floors: Vec<Floor>) {
    let solids = Solids::new(120.0, 61, height, capsules, floors);
    let places = Places::default();
    arena.app.insert_resource(Realm { solids, places });
}

fn target(arena: &Arena) -> Option<Entity> {
    arena.app.world().resource::<Target>().0
}

/// Whether nothing solid is between the head of the hero and the middle of an enemy. Looked up without the code under test.
fn sees(arena: &Arena, enemy: Entity) -> bool {
    let (from, to) = (
        arena.get::<Body>(arena.hero).mover.head(),
        arena.get::<Body>(enemy).mover.center(),
    );
    let solids = &arena.app.world().resource::<Realm>().solids;
    solids.cast(&mut Nearby::default(), from, to - from, 0.05).is_none()
}

/// Where the player looks from.
const EYE: Vec3 = Vec3::new(0.0, 3.0, 6.0);

fn click(arena: &mut Arena, enemy: Entity) {
    let at = arena.get::<Body>(enemy).mover.center();
    click_at(arena, at);
}

fn click_at(arena: &mut Arena, at: Vec3) {
    arena.press(Intent {
        click: true,
        pointer: Dir3::new(at - EYE).ok().map(|direction| Ray3d::new(EYE, direction)),
        ..default()
    });
    arena.play(0.05);
}

#[test]
fn the_aim_ends_a_second_after_the_only_enemy_has_gone_behind_a_trunk() {
    for held in [0, 1] {
        let mut arena = ambra(held);
        plant(&mut arena, &[]);
        let enemy = arena.enemy(SPIDER, Vec3::NEG_Z * 10.0);
        arena.play(0.3);
        assert_eq!(target(&arena), Some(enemy));
        plant(&mut arena, &[(0.0, 5.0, 0.8)]);
        assert!(!sees(&arena, enemy));
        arena.play(0.9);
        assert_eq!(target(&arena), Some(enemy), "it may come out again at once");
        arena.play(0.15);
        assert_eq!(target(&arena), None);
        for _ in 0..120 {
            arena.play(STEP);
            assert_eq!(target(&arena), None);
        }
        plant(&mut arena, &[]);
        arena.play(0.15);
        assert_eq!(target(&arena), Some(enemy), "there it is again");
    }
}

#[test]
fn nobody_aims_at_an_enemy_who_has_never_been_seen() {
    for held in [0, 1] {
        let mut arena = ambra(held);
        plant(&mut arena, &[(0.0, 5.0, 0.8)]);
        arena.enemy(SPIDER, Vec3::NEG_Z * 10.0);
        for press in 0..120 {
            // Not even when the player strikes.
            if press % 40 == 20 {
                arena.press(Intent {
                    main: true,
                    ..default()
                });
            }
            arena.play(STEP);
            assert_eq!(target(&arena), None);
        }
    }
}

#[test]
fn a_visible_enemy_behind_the_hero_wins_over_a_hidden_one_ahead() {
    // The bow reaches both, the blades look out as far as 14 m.
    for (held, far) in [(0, 20.0), (1, 12.0)] {
        let mut arena = ambra(held);
        plant(&mut arena, &[(0.0, 5.0, 0.8)]);
        let hidden = arena.enemy(SPIDER, Vec3::NEG_Z * far);
        let behind = arena.enemy(SPIDER, Vec3::Z * 8.0);
        arena.play(0.2);
        assert_eq!(target(&arena), Some(behind));
        // Whoever stands ahead in plain view goes before him.
        plant(&mut arena, &[]);
        arena.play(0.2);
        assert_eq!(target(&arena), Some(hidden));
        // And when that one hides, it is his turn again.
        plant(&mut arena, &[(0.0, 5.0, 0.8)]);
        arena.play(1.15);
        assert_eq!(target(&arena), Some(behind));
    }
    // Nobody turns around for somebody who is far behind.
    let mut arena = ambra(0);
    plant(&mut arena, &[]);
    arena.enemy(SPIDER, Vec3::Z * 16.0);
    arena.play(0.3);
    assert_eq!(target(&arena), None);
}

#[test]
fn a_clicked_enemy_stays_the_target_while_it_is_hidden() {
    let mut arena = ambra(0);
    plant(&mut arena, &[]);
    let hidden = arena.enemy(SPIDER, Vec3::NEG_Z * 20.0);
    let beside = arena.enemy(SPIDER, Vec3::new(6.0, 0.0, -9.0));
    arena.play(0.3);
    assert_eq!(target(&arena), Some(beside));
    click(&mut arena, hidden);
    assert_eq!(target(&arena), Some(hidden));
    // Now it goes behind a trunk.
    plant(&mut arena, &[(0.0, 5.0, 0.8)]);
    assert!(!sees(&arena, hidden));
    for _ in 0..300 {
        arena.play(STEP);
        assert_eq!(target(&arena), Some(hidden));
    }
    // It is over when it falls, as always.
    arena.get_mut::<Life>(hidden).now = 0.0;
    arena.play(0.2);
    assert_eq!(target(&arena), Some(beside));
}

#[test]
fn enter_strikes_at_somebody_who_can_be_hit_and_not_at_the_bark() {
    let mut arena = ambra(0);
    plant(&mut arena, &[]);
    let old = arena.enemy(SPIDER, Vec3::NEG_Z * 9.0);
    let other = arena.enemy(SPIDER, Vec3::new(9.0, 0.0, 6.0));
    arena.play(0.3);
    assert_eq!(target(&arena), Some(old));
    plant(&mut arena, &[(0.0, 4.0, 0.8)]);
    // At once, and not only with the next look around
    arena.press(Intent {
        main: true,
        ..default()
    });
    arena.play(0.02);
    assert_eq!(target(&arena), Some(other));
    arena.play(1.0);
    assert!(arena.lost(other) > 0.0 && arena.lost(old) == 0.0);
}

#[test]
fn a_trunk_before_the_camera_hides_an_enemy_too() {
    let mut arena = ambra(0);
    // The camera is behind the hero on the right, and close before it on its left stands a trunk. The hero sees everybody.
    let eye = Vec3::new(1.0, 2.6, 5.0);
    arena
        .app
        .world_mut()
        .spawn((MainCamera, Transform::from_translation(eye)));
    plant(&mut arena, &[(-0.6, -3.0, 0.7)]);
    let aside = arena.enemy(SPIDER, Vec3::new(-5.5, 0.0, -1.0));
    arena.play(0.3);
    assert!(sees(&arena, aside));
    assert_eq!(target(&arena), None, "the player would see the sign on the bark");
    // Somebody right beside the hero counts all the same, until somebody shows up who can be seen.
    arena.get_mut::<Body>(aside).mover.feet = Vec3::new(-3.0, 0.0, 0.0);
    arena.play(0.2);
    assert_eq!(target(&arena), Some(aside));
    let open = arena.enemy(SPIDER, Vec3::new(4.0, 0.0, -4.0));
    arena.play(0.2);
    assert_eq!(target(&arena), Some(open));
    // The blades do not reach that one.
    let hero = arena.hero;
    arena.get_mut::<Hero>(hero).held = 1;
    arena.play(0.2);
    assert_eq!(target(&arena), Some(aside));
}

#[test]
fn a_close_fighter_does_not_turn_away_from_whom_he_can_hit() {
    let mut arena = ambra(1);
    plant(&mut arena, &[]);
    // So near that he does not have to step towards it
    let near = arena.enemy(SPIDER, Vec3::NEG_Z * 2.0);
    let far = arena.enemy(SPIDER, Vec3::Z * 11.0);
    arena.play(0.3);
    assert_eq!(target(&arena), Some(near));
    // A sapling between the two for a moment
    plant(&mut arena, &[(0.0, 0.8, 0.2)]);
    arena.press(Intent {
        main: true,
        ..default()
    });
    arena.play(0.6);
    assert!(!sees(&arena, near));
    assert_eq!(target(&arena), Some(near));
    assert!(arena.lost(near) > 0.0);
    // But not for ever
    arena.play(0.6);
    assert_eq!(target(&arena), Some(far));
}

#[test]
fn a_low_stone_does_not_hide_an_enemy_right_behind_it() {
    // The blades go over it, an arrow from far away does not.
    for (held, away, is_target) in [(1, 2.2, true), (0, 2.2, true), (0, 12.0, false)] {
        let mut arena = ambra(held);
        let enemy = arena.enemy(SPIDER, Vec3::NEG_Z * away);
        let shape = arena.get::<Body>(enemy).mover.shape;
        // As high as three quarters of the enemy, and right before it
        let foot = Vec3::new(0.0, -2.0, shape.radius + 0.25 - away);
        let stone = Capsule::new(foot, foot.with_y(0.75 * shape.height - 0.2), 0.2);
        let solids = Solids::new(120.0, 61, |_, _| 0.0, vec![stone], Vec::new());
        let places = Places::default();
        arena.app.insert_resource(Realm { solids, places });
        arena.play(0.2);
        assert!(!sees(&arena, enemy), "its middle is behind the stone");
        assert_eq!(target(&arena), is_target.then_some(enemy), "weapon {held} at {away} m");
    }
}

#[test]
fn somebody_who_can_be_hit_goes_before_the_old_target_that_is_hidden() {
    let mut arena = ambra(0);
    let eye = Vec3::new(1.0, 2.6, 5.0);
    arena
        .app
        .world_mut()
        .spawn((MainCamera, Transform::from_translation(eye)));
    plant(&mut arena, &[]);
    let old = arena.enemy(SPIDER, Vec3::new(0.0, 0.0, -2.4));
    arena.play(0.2);
    let beside = arena.enemy(SPIDER, Vec3::new(-3.4, 0.0, 0.0));
    arena.play(0.2);
    assert_eq!(target(&arena), Some(old));
    // One trunk before the camera, and one before the old target
    plant(&mut arena, &[(-0.6, -3.0, 0.7), (0.0, 0.9, 0.3)]);
    // Longer than somebody needs who only passes behind it
    arena.play(0.5);
    assert!(sees(&arena, beside) && !sees(&arena, old));
    assert_eq!(target(&arena), Some(beside));
}

#[test]
fn whoever_runs_away_aims_back_only_when_he_strikes() {
    let run = Intent {
        go: Vec3::NEG_Z,
        ..default()
    };
    let mut arena = ambra(0);
    plant(&mut arena, &[]);
    let behind = arena.enemy(SPIDER, Vec3::Z * 5.5);
    arena.play(0.2);
    assert_eq!(target(&arena), Some(behind));
    // As long as the enemy is the target, `ts_player` does not offer the vine to which the hero runs.
    arena.hold(run);
    arena.play(0.15);
    assert_eq!(target(&arena), None);
    // Nor does a roll turn him around.
    let hero = arena.hero;
    arena.get_mut::<Act>(hero).begin(Deed::Dodge, 0.42);
    arena.play(0.3);
    assert_eq!(target(&arena), None);
    arena.play(0.2);
    arena.press(Intent { main: true, ..run });
    arena.play(STEP);
    assert_eq!(target(&arena), None, "ts_player decides now what Enter means");
    arena.play(1.0);
    assert!(
        arena.lost(behind) > 0.0,
        "it was not a vine, so he shoots at whoever is after him"
    );
}

#[test]
fn a_click_on_the_bark_does_not_choose_somebody_far_behind_it() {
    let mut arena = ambra(0);
    plant(&mut arena, &[(0.0, 5.0, 0.8)]);
    let unseen = arena.enemy(SPIDER, Vec3::NEG_Z * 20.0);
    arena.play(0.3);
    assert_eq!(target(&arena), None);
    // The pointer shows the trunk, 15 m before the spider. For `ts_player` that is a click on the place: the hero runs to the trunk.
    click(&mut arena, unseen);
    let chosen = target(&arena);
    // Whoever comes now in plain view gets no arrow, because all of them fly at the bark.
    let seen = arena.enemy(SPIDER, Vec3::new(2.0, 0.0, -4.0));
    arena.play(0.5);
    arena.press(Intent {
        main: true,
        ..default()
    });
    arena.play(1.0);
    assert_eq!(chosen, None, "nobody can mean whom he does not see");
    assert!(arena.lost(seen) > 0.0);
}

#[test]
fn a_click_means_only_whom_the_player_sees() {
    let trunk = |x: f32, z: f32, radius: f32| {
        let foot = Vec3::new(x, -2.0, z);
        Capsule::new(foot, foot.with_y(30.0), radius)
    };
    let platform = |z: f32| Floor {
        center: Vec3::new(0.0, 9.0, z),
        radius: 3.0,
    };
    let level: fn(f32, f32) -> f32 = |_, _| 0.0;
    let ridge: fn(f32, f32) -> f32 = |_, z| if (-14.0..-6.0).contains(&z) { 4.0 } else { 0.0 };
    let far = Vec3::NEG_Z * 20.0;
    let above = Vec3::new(0.0, 9.5, -8.0);
    // The spider is 0.5 m thick, so the pointer still meets it so far beside its middle.
    let aside = Vec3::X * 0.4;
    let table = [
        ("in the open", level, vec![], vec![], far, true),
        (
            "far behind a trunk",
            level,
            vec![trunk(0.0, -5.0, 0.8)],
            vec![],
            far,
            false,
        ),
        // Parts of whoever stands right behind it can be seen.
        (
            "right behind a thin trunk",
            level,
            vec![trunk(0.0, -18.9, 0.2)],
            vec![],
            far,
            true,
        ),
        (
            "in front of a trunk",
            level,
            vec![trunk(0.0, -22.0, 0.8)],
            vec![],
            far,
            true,
        ),
        ("behind a ridge", ridge, vec![], vec![], far, false),
        ("above a platform", level, vec![], vec![platform(-8.0)], above, false),
        (
            "above the ground before a platform",
            level,
            vec![],
            vec![platform(-14.0)],
            above,
            true,
        ),
    ];
    for held in [0, 1] {
        for (name, height, capsules, floors, at, is_meant) in table.clone() {
            let mut arena = ambra(held);
            stand_on(&mut arena, height, capsules, floors);
            let enemy = arena.enemy(SPIDER, at);
            // Somebody else is in reach of the bow and wins if the click means nobody.
            let other = arena.enemy(SPIDER, Vec3::new(5.0, 0.0, -3.0));
            arena.play(0.2);
            assert_eq!(target(&arena), Some(other), "{name}");
            click(&mut arena, enemy);
            let expected = if is_meant { enemy } else { other };
            assert_eq!(target(&arena), Some(expected), "{name}, weapon {held}");
        }
        // A finger beside the bark one sees the spider, and a finger further the pointer rests on the bark.
        for (beside, is_meant) in [(0.01, true), (-0.01, false)] {
            let mut arena = ambra(held);
            let enemy = arena.enemy(SPIDER, far);
            let at = arena.get::<Body>(enemy).mover.center() + aside;
            let share = 0.4;
            let past = EYE.lerp(at, share);
            stand_on(
                &mut arena,
                level,
                vec![trunk(past.x + 0.5 + beside, past.z, 0.5)],
                vec![],
            );
            let other = arena.enemy(SPIDER, Vec3::new(-5.0, 0.0, -3.0));
            arena.play(0.2);
            click_at(&mut arena, at);
            let expected = if is_meant { enemy } else { other };
            assert_eq!(target(&arena), Some(expected), "{beside} m beside the bark");
        }
    }
}

#[test]
fn a_click_on_something_else_turns_to_somebody_in_view_if_the_clicked_enemy_is_out_of_sight() {
    let ground = Vec3::new(-4.0, 0.0, -2.0);
    let enter = Intent {
        main: true,
        ..default()
    };
    // Close before the camera and the hero, or only before the hero: then the player still sees the enemy over it.
    let trunk = Capsule::new(Vec3::new(0.0, -2.0, -5.0), Vec3::new(0.0, 30.0, -5.0), 0.8);
    let stone = Capsule::new(Vec3::new(-1.0, 1.2, -1.2), Vec3::new(1.0, 1.2, -1.2), 0.4);
    for (between, is_seen) in [(trunk, false), (stone, true)] {
        let mut arena = ambra(0);
        arena
            .app
            .world_mut()
            .spawn((MainCamera, Transform::from_translation(EYE)));
        plant(&mut arena, &[]);
        let far = arena.enemy(SPIDER, Vec3::NEG_Z * 20.0);
        arena.play(0.2);
        click(&mut arena, far);
        // Whoever moves with the mouse clicks all the time. By that he does not give up anybody whom he sees,
        let near = arena.enemy(SPIDER, Vec3::new(4.0, 0.0, -1.0));
        click_at(&mut arena, ground);
        arena.play(0.3);
        assert_eq!(target(&arena), Some(far));
        // nor somebody who goes behind something for a moment,
        stand_on(&mut arena, |_, _| 0.0, vec![between], Vec::new());
        assert!(!sees(&arena, far) && sees(&arena, near));
        arena.play(0.5);
        click_at(&mut arena, ground);
        arena.play(0.3);
        assert_eq!(target(&arena), Some(far));
        // and he waits for him, however long it takes.
        arena.play(2.0);
        assert_eq!(target(&arena), Some(far));
        click_at(&mut arena, ground);
        let expected = if is_seen { far } else { near };
        assert_eq!(target(&arena), Some(expected), "the player still sees it: {is_seen}");
        arena.press(enter);
        arena.play(1.0);
        assert_eq!(arena.lost(near) > 0.0, !is_seen, "no arrow for the bark");
    }
}

#[test]
fn whoever_goes_around_a_trunk_for_the_clicked_enemy_does_not_lose_it() {
    let mut arena = ambra(0);
    arena
        .app
        .world_mut()
        .spawn((MainCamera, Transform::from_translation(EYE)));
    plant(&mut arena, &[]);
    let enemy = arena.enemy(SPIDER, Vec3::NEG_Z * 20.0);
    arena.play(0.2);
    click(&mut arena, enemy);
    plant(&mut arena, &[(0.0, 5.0, 0.8)]);
    // With the mouse he steps aside again and again, and looks where he goes. Nobody else is there.
    let hero = arena.hero;
    arena.get_mut::<Body>(hero).yaw = std::f32::consts::FRAC_PI_2;
    for step in 0..10 {
        click_at(&mut arena, Vec3::new(-1.0 - step as f32, 0.0, 0.0));
        arena.play(0.3);
        assert_eq!(target(&arena), Some(enemy));
    }
}

#[test]
fn a_platform_hides_whoever_is_above_it() {
    for (away, is_target) in [(0.0, false), (9.0, true)] {
        let mut arena = ambra(0);
        arena
            .app
            .world_mut()
            .spawn((MainCamera, Transform::from_translation(EYE)));
        // Shots go through it from below, but the player sees only its boards.
        let floor = Floor {
            center: Vec3::new(away, 9.0, -8.0),
            radius: 3.0,
        };
        stand_on(&mut arena, |_, _| 0.0, Vec::new(), vec![floor]);
        let drone = arena.enemy(DRONE, Vec3::new(0.0, 9.5, -8.0));
        arena.play(0.3);
        assert!(sees(&arena, drone), "the hero could hit it");
        assert_eq!(target(&arena), is_target.then_some(drone), "platform {away} m aside");
    }
}

#[test]
fn whoever_runs_away_with_the_mouse_does_not_aim_back_either() {
    let mut arena = ambra(0);
    plant(&mut arena, &[]);
    arena.enemy(SPIDER, Vec3::Z * 5.5);
    // `Intent::go` holds only the keys. A hero who runs to where the player has clicked has a speed, but nothing in there.
    let hero = arena.hero;
    arena.get_mut::<Body>(hero).mover.velocity = Vec3::NEG_Z * 6.0;
    arena.play(0.3);
    assert_eq!(
        target(&arena),
        None,
        "`ts_player` does not offer the vine to which he runs"
    );
}

#[test]
fn a_roll_does_not_change_whether_the_hero_looks_back() {
    for runs in [true, false] {
        let mut arena = ambra(0);
        plant(&mut arena, &[]);
        let behind = arena.enemy(SPIDER, Vec3::Z * 5.5);
        let hero = arena.hero;
        let go = |arena: &mut Arena, speed: f32| arena.get_mut::<Body>(hero).mover.velocity = Vec3::NEG_Z * speed;
        go(&mut arena, if runs { 6.0 } else { 0.0 });
        arena.play(0.3);
        let expected = (!runs).then_some(behind);
        assert_eq!(target(&arena), expected);
        // The mouse gives no direction while he rolls, and after a run he goes on running.
        arena.get_mut::<Act>(hero).begin(Deed::Dodge, 0.42);
        go(&mut arena, 9.5);
        for _ in 0..24 {
            arena.play(STEP);
            assert_eq!(target(&arena), expected, "runs: {runs}");
        }
        // Over a step in the ground he flies for a moment.
        arena.get_mut::<Body>(hero).mover.ground = None;
        go(&mut arena, if runs { 6.0 } else { 0.0 });
        arena.play(0.2);
        assert_eq!(target(&arena), expected, "runs: {runs}");
    }
    // A push from behind is no run for long, and somebody who has come to rest looks back again.
    let mut arena = ambra(0);
    plant(&mut arena, &[]);
    let behind = arena.enemy(SPIDER, Vec3::Z * 5.5);
    let hero = arena.hero;
    arena.get_mut::<Body>(hero).mover.velocity = Vec3::NEG_Z * 6.0;
    arena.play(0.3);
    assert_eq!(target(&arena), None);
    arena.get_mut::<Body>(hero).mover.velocity = Vec3::ZERO;
    arena.play(0.15);
    assert_eq!(target(&arena), Some(behind));
}

/// A drone that circles around the hero as `ts_enemies` lets it, among trunks at random places, for ten seconds.
/// Returns how often the aim has left it, how often it was really hidden for longer than a second, and how often at all.
fn circle(seed: u64, held: u8, has_other: bool) -> [u32; 3] {
    const ROUND: f32 = 5.4;
    const SPEED: f32 = 4.2;
    let mut rng = Rng::new(seed, "drone");
    let trunks: Vec<_> = (0..5)
        .map(|_| {
            let (angle, far) = (rng.range(0.0, std::f32::consts::TAU), rng.range(2.4, 3.9));
            (angle.sin() * far, angle.cos() * far, rng.range(0.25, 1.1))
        })
        .collect();
    let mut arena = ambra(held);
    plant(&mut arena, &trunks);
    let begin = rng.range(0.0, std::f32::consts::TAU);
    let place = |seconds: f32| {
        let angle = begin + SPEED / ROUND * seconds;
        Vec3::new(angle.sin() * ROUND, 1.15, angle.cos() * ROUND)
    };
    let drone = arena.enemy(DRONE, place(0.0));
    if has_other {
        // Farther away, and most of the time in plain view.
        arena.enemy(SPIDER, Vec3::new(rng.range(-9.0, 9.0), 0.0, -9.5));
    }
    let [mut left, mut gone, mut hidden] = [0; 3];
    let mut unseen = 0;
    for step in 0..600 {
        arena.get_mut::<Body>(drone).mover.feet = place(step as f32 * STEP);
        let before = target(&arena);
        unseen = if sees(&arena, drone) { 0 } else { unseen + 1 };
        hidden += u32::from(unseen == 1);
        gone += u32::from(unseen == 61);
        arena.play(STEP);
        left += u32::from(before == Some(drone) && target(&arena) != before);
    }
    [left, gone, hidden]
}

#[test]
fn the_aim_does_not_flicker_when_a_drone_circles_among_trunks() {
    let mut all = [0; 3];
    for seed in 0..12 {
        let sums = circle(seed, (seed % 2) as u8, false);
        assert!(sums[0] <= sums[1], "forest {seed}: {sums:?}");
        all = std::array::from_fn(|i| all[i] + sums[i]);
        // Somebody else in plain view goes before whoever is hidden, but only then.
        let sums = circle(seed, (seed % 2) as u8, true);
        assert!(sums[0] <= sums[2], "forest {seed} with somebody else: {sums:?}");
    }
    assert!(all[1] > 5 && all[2] > 40, "the trunks have to hide it: {all:?}");
}

/// The hero runs to an enemy like after a click, and stands still when he is there.
fn run_to(arena: &mut Arena, enemy: Entity) {
    let hero = arena.hero;
    let way = arena.get::<Body>(enemy).mover.feet - arena.get::<Body>(hero).mover.feet;
    let velocity = if way.length() > 2.0 {
        way.normalize() * 6.0
    } else {
        Vec3::ZERO
    };
    let mover = &mut arena.get_mut::<Body>(hero).mover;
    mover.velocity = velocity;
    mover.feet += velocity * STEP;
    arena.play(STEP);
}

/// Enter struck the air ten metres before the enemy, and the hero ran at a third of his speed meanwhile.
#[test]
fn enter_on_the_way_to_a_clicked_enemy_strikes_him_on_arrival() {
    let add = |app: &mut App| {
        app.add_plugins(CombatPlugin);
    };
    for (id, held) in [
        (HeroId::Toro, 0),
        (HeroId::Toro, 1),
        (HeroId::Ambra, 1),
        (HeroId::Zeno, 0),
    ] {
        for is_main_held in [false, true] {
            let mut arena = Arena::new(add, id, Difficulty::Medio);
            let hero = arena.hero;
            arena.get_mut::<Hero>(hero).held = held;
            plant(&mut arena, &[]);
            let enemy = arena.enemy(SPIDER, Vec3::NEG_Z * 12.0);
            click(&mut arena, enemy);
            for _ in 0..12 {
                run_to(&mut arena, enemy);
            }
            let main = true;
            arena.press(Intent {
                main,
                is_main_held,
                ..default()
            });
            arena.hold(Intent {
                is_main_held,
                ..default()
            });
            let mut first = None;
            for _ in 0..240 {
                run_to(&mut arena, enemy);
                let away = arena
                    .get::<Body>(enemy)
                    .mover
                    .center()
                    .distance(arena.get::<Body>(hero).mover.center());
                let has_begun = arena.diary().deeds.iter().any(|deed| matches!(deed, Deed::Attack(_)));
                first = first.or(has_begun.then_some(away));
            }
            let first = first.expect("he strikes");
            let sight = ts_arsenal::weapon(id.weapons()[usize::from(held)]).sight();
            // To the middle of the enemy and not to its skin, and one step later
            assert!(first < sight + 0.7, "{id:?} {held} strikes {first} m before the enemy");
            assert!(arena.lost(enemy) > 0.0, "{id:?} {held}");
        }
    }
}

/// Whoever does not get nearer does not wait for ever, and whoever has clicked on nobody strikes at once.
#[test]
fn enter_waits_only_on_the_way_to_a_clicked_enemy() {
    for (is_clicked, runs) in [(true, false), (false, true)] {
        let mut arena = ambra(1);
        plant(&mut arena, &[]);
        let enemy = arena.enemy(SPIDER, Vec3::NEG_Z * 12.0);
        arena.play(0.3);
        if is_clicked {
            click(&mut arena, enemy);
        }
        for step in 0..12 {
            if step == 6 {
                arena.press(Intent {
                    main: true,
                    ..default()
                });
            }
            if runs {
                run_to(&mut arena, enemy);
            } else {
                arena.play(STEP);
            }
        }
        assert_eq!(arena.diary().deeds, [Deed::Attack(0)], "{is_clicked} {runs}");
    }
}

/// In a forest with several enemies the arrow over the target jumped to and fro whenever one of them ran behind a trunk.
#[test]
fn an_enemy_who_passes_behind_a_thin_trunk_stays_the_target() {
    for strikes in [false, true] {
        let mut arena = ambra(1);
        plant(&mut arena, &[]);
        let first = arena.enemy(SPIDER, Vec3::NEG_Z * 6.0);
        let other = arena.enemy(SPIDER, Vec3::new(5.0, 0.0, -6.0));
        arena.play(0.3);
        assert_eq!(target(&arena), Some(first));
        plant(&mut arena, &[(0.0, 3.0, 0.3)]);
        assert!(!sees(&arena, first) && sees(&arena, other));
        if strikes {
            // Whoever strikes wants somebody whom he can hit.
            arena.press(Intent {
                main: true,
                ..default()
            });
        }
        arena.play(0.25);
        let expected = if strikes { other } else { first };
        assert_eq!(target(&arena), Some(expected), "he is there again at once");
        arena.play(0.25);
        assert_eq!(target(&arena), Some(other), "he hides");
    }
}
