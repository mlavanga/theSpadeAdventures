//! A click on an enemy: whoever fights hand to hand runs to him, whoever shoots only aims at him.

use ts_collision::{STEP_SECONDS, Shape};

use super::*;

pub(super) const TROLL: Shape = Shape {
    radius: 0.75,
    height: 2.8,
    ..Shape::HERO
};
const DRONE: Shape = Shape {
    radius: 0.5,
    height: 1.0,
    ..Shape::HERO
};

/// Flat ground with these trunks and platforms, and a hero in its middle with one of his two weapons. The camera never turns, so a
/// pointer that rests in the picture is a direction that stays the same.
pub(super) fn field(hero: HeroId, held: u8, trunks: Vec<Capsule>, floors: Vec<Floor>) -> Play {
    let realm = Realm {
        solids: Solids::new(120.0, 121, |_, _| 0.0, trunks, floors),
        places: Places {
            seeds: [Vec3::new(50.0, 0.0, 50.0); 3],
            ..default()
        },
    };
    let mut play = Play::go_on(realm, Vines::default(), Progress::new(hero, Difficulty::Medio, 1));
    play.0.world_mut().spawn((MainCamera, Transform::default()));
    hold(&mut play, held);
    play
}

fn hold(play: &mut Play, held: u8) {
    let world = play.0.world_mut();
    world.query::<&mut Hero>().single_mut(world).unwrap().held = held;
}

pub(super) fn stand(play: &mut Play, feet: Vec3) {
    let world = play.0.world_mut();
    let mut bodies = world.query_filtered::<&mut Body, With<Hero>>();
    bodies.single_mut(world).unwrap().teleport(feet + Vec3::Y * 0.05, 0.0);
    play.steps(20);
}

pub(super) fn enemy(play: &mut Play, shape: Shape, feet: Vec3) -> Entity {
    let kind = EnemyKind::TrollDiFango;
    let life = Life { now: 50.0, full: 50.0 };
    let enemy = (Enemy { kind }, Body::new(shape, feet, 0.0), life);
    play.0.world_mut().spawn(enemy).id()
}

fn place(play: &Play, enemy: Entity) -> Vec3 {
    play.0.world().get::<Body>(enemy).unwrap().mover.feet
}

fn walk(play: &mut Play, enemy: Entity, velocity: Vec3) {
    let mut body = play.0.world_mut().get_mut::<Body>(enemy).unwrap();
    body.mover.feet += velocity * STEP_SECONDS;
}

/// What the pointer shows from high above, where no trunk hides anybody.
pub(super) fn over(play: &mut Play, at: Vec3) -> Ray3d {
    let eye = play.feet() + Vec3::new(0.0, 14.0, 9.0);
    Ray3d::new(eye, Dir3::new(at - eye).unwrap())
}

/// One step with the button down on this place.
pub(super) fn press(play: &mut Play, at: Vec3, click: bool) {
    let pointer = Some(over(play, at));
    play.step(Intent {
        pointer,
        click,
        is_held: true,
        ..default()
    });
}

fn click_on(play: &mut Play, enemy: Entity) {
    let at = place(play, enemy) + Vec3::Y * 0.5;
    press(play, at, true);
}

/// Metres over the ground between the middle of the hero and the skin of an enemy, as the blows count them.
fn gap(play: &mut Play, enemy: Entity) -> f32 {
    let radius = play.0.world().get::<Body>(enemy).unwrap().mover.shape.radius;
    flat(place(play, enemy) - play.feet()).length() - radius
}

pub(super) fn speed(play: &mut Play) -> f32 {
    play.hero::<Body>().mover.velocity.length()
}

/// The hero strikes or casts at an enemy, as `ts_combat` and `ts_powers` tell it. It takes 0.6 seconds.
pub(super) fn strike_at(play: &mut Play, enemy: Entity, deed: Deed) {
    play.0.insert_resource(Target(Some(enemy)));
    let world = play.0.world_mut();
    let mut acts = world.query_filtered::<&mut Act, With<Hero>>();
    acts.single_mut(world).unwrap().begin(deed, 0.6);
}

/// Degrees between where the hero looks and a place.
pub(super) fn looks_past(play: &mut Play, place: Vec3) -> f32 {
    let body = play.hero::<Body>();
    body.forward().angle_between(flat(place - body.mover.feet)).to_degrees()
}

/// The enemy that was clicked last.
fn foe(play: &mut Play) -> Option<Entity> {
    let world = play.0.world_mut();
    world.query::<&crate::motion::Motion>().single(world).unwrap().foe
}

/// Whether a way was looked for in this step, and how many corners fit into the memory of the way.
fn effort(play: &mut Play) -> (bool, usize) {
    let world = play.0.world_mut();
    world.query::<&crate::motion::Motion>().single(world).unwrap().effort()
}

/// The shortest reach of all blows with this weapon, or nothing for one that shoots.
fn reach(hero: HeroId, held: u8) -> Option<f32> {
    let hero = Hero { id: hero, held };
    let weapon = ts_arsenal::weapon(hero.weapon());
    let reaches = weapon.blows.iter().map(|blow| match blow.form {
        ts_arsenal::Form::Swing { reach, .. } | ts_arsenal::Form::Chain { reach, .. } => reach,
        ts_arsenal::Form::Shot { .. } => 0.0,
    });
    Some(reaches.fold(f32::MAX, f32::min)).filter(|reach| *reach > 0.0)
}

/// `PX-05`: one click on a troll ten metres away, and Toro stands before him where his hammer strikes.
#[test]
fn toro_runs_to_the_troll_that_was_clicked() {
    let reach = reach(HeroId::Toro, 0).unwrap();
    for (velocity, longest) in [
        (Vec3::ZERO, 1.8),
        // It strolls, and it hurries, in all directions.
        (Vec3::X * 1.6, 2.2),
        (Vec3::Z * 1.6, 1.8),
        (Vec3::NEG_Z * 1.6, 2.2),
        (Vec3::new(-2.5, 0.0, 2.5), 1.8),
        (Vec3::X * 3.6, 2.6),
        (Vec3::NEG_Z * 3.6, 3.6),
    ] {
        let mut play = field(HeroId::Toro, 0, vec![], vec![]);
        let troll = enemy(&mut play, TROLL, Vec3::NEG_Z * 10.0);
        click_on(&mut play, troll);
        let mut seconds = 0.0;
        while gap(&mut play, troll) > 0.8 * reach || speed(&mut play) > 0.01 {
            walk(&mut play, troll, velocity);
            play.steps(1);
            seconds += STEP_SECONDS;
            assert!(
                seconds < longest,
                "still {} m before a troll that walks with {velocity} m/s",
                gap(&mut play, troll)
            );
            assert!(gap(&mut play, troll) > 0.9 * Shape::HERO.radius, "runs into him");
            if gap(&mut play, troll) <= 0.8 * reach {
                // From here on it stands and strikes.
                let at = place(&play, troll);
                play.steps(30);
                assert_eq!(at, place(&play, troll));
                seconds += 0.2;
            }
        }
        println!("{seconds:.1} s to a troll that walks with {velocity} m/s");
        let feet = play.feet();
        play.steps(60);
        assert_eq!(play.feet(), feet, "he does not tremble there");
        let ahead = flat(place(&play, troll) - feet).normalize();
        assert!(play.hero::<Body>().forward().dot(ahead) > 0.9, "looks at him");
    }
}

/// Every weapon for close combat leads near enough for each of its blows, and none of the others leads anywhere.
#[test]
fn the_weapon_in_his_hands_decides_whether_he_runs_and_how_far() {
    for hero in HeroId::ALL {
        for held in [0, 1] {
            let mut play = field(*hero, held, vec![], vec![]);
            let troll = enemy(&mut play, TROLL, Vec3::NEG_Z * 10.0);
            click_on(&mut play, troll);
            play.steps(60 * 3);
            let (gap, feet) = (gap(&mut play, troll), play.feet());
            match reach(*hero, held) {
                Some(reach) => assert!(
                    (0.4..=0.81 * reach).contains(&gap),
                    "{hero:?} with weapon {held}: {gap} m of {reach} m"
                ),
                None => assert!(flat(feet).length() < 0.05, "{hero:?} with weapon {held} at {feet}"),
            }
        }
    }
}

/// Whoever shoots only aims with a click, also with a slow one. A held button leads after the pointer, as over the ground, and he
/// stops where it is let go.
#[test]
fn ambra_with_the_bow_runs_only_while_the_button_is_held() {
    let mut play = field(HeroId::Ambra, 0, vec![], vec![]);
    let troll = enemy(&mut play, TROLL, Vec3::NEG_Z * 12.0);
    for steps in [1, 8, 20, 29] {
        for step in 0..steps {
            let at = place(&play, troll) + Vec3::Y;
            press(&mut play, at, step == 0);
        }
        play.steps(60);
        let feet = play.feet();
        assert!(flat(feet).length() < 0.05, "at {feet} after a click of {steps} steps");
    }
    for step in 0..90 {
        let at = place(&play, troll) + Vec3::Y;
        press(&mut play, at, step == 0);
    }
    let feet = play.feet();
    assert!(feet.z < -4.0, "runs while the button is held, at {feet}");
    play.steps(60);
    let end = play.feet();
    assert!(
        end.distance(feet) < 0.5,
        "stops where it is let go: from {feet} to {end}"
    );
}

/// What the player does next counts, and nothing brings the hero back to the enemy.
#[test]
fn keys_a_dodge_and_a_click_on_the_ground_end_the_pursuit() {
    let after = |what: &str, intent: &mut dyn FnMut(&mut Play)| {
        let mut play = field(HeroId::Toro, 0, vec![], vec![]);
        let troll = enemy(&mut play, TROLL, Vec3::NEG_Z * 20.0);
        click_on(&mut play, troll);
        play.steps(30);
        assert!(play.feet().z < -1.0, "is on his way before {what}, at {}", play.feet());
        intent(&mut play);
        play.steps(60 * 2);
        let feet = play.feet();
        play.steps(60);
        assert!(play.feet().distance(feet) < 0.01, "runs on after {what}");
        feet
    };
    let feet = after("a key", &mut |play| {
        for _ in 0..10 {
            play.step(Intent {
                go: Vec3::X,
                ..default()
            });
        }
    });
    assert!(feet.x > 0.3 && feet.z > -5.0, "{feet}");
    let feet = after("a dodge", &mut |play| {
        play.step(Intent {
            dodge: true,
            ..default()
        });
    });
    assert!(feet.z > -8.5, "{feet}");
    let ground = Vec3::new(5.0, 0.0, 2.0);
    let feet = after("a click on the ground", &mut |play| press(play, ground, true));
    assert!(feet.distance(ground) < 0.1, "{feet}");
}

/// Nobody runs after somebody who is not there any longer.
#[test]
fn an_enemy_that_falls_or_vanishes_ends_the_pursuit() {
    type Change = fn(&mut World, Entity);
    let changes: [(&str, Change); 4] = [
        ("has lost its life", |world, troll| {
            world.get_mut::<Life>(troll).unwrap().now = 0.0;
        }),
        ("is defeated", |world, troll| {
            world.entity_mut(troll).remove::<Enemy>();
        }),
        ("is gone", |world, troll| {
            world.despawn(troll);
        }),
        // With the bow in his hands he need not go there.
        ("is a target now", |world, _| {
            world.query::<&mut Hero>().single_mut(world).unwrap().held = 0;
        }),
    ];
    for (what, change) in changes {
        let mut play = field(HeroId::Ambra, 1, vec![], vec![]);
        let troll = enemy(&mut play, TROLL, Vec3::NEG_Z * 20.0);
        click_on(&mut play, troll);
        play.steps(60);
        let before = play.feet();
        assert!(before.z < -3.0, "runs to him, at {before}");
        change(play.0.world_mut(), troll);
        play.steps(60);
        let feet = play.feet();
        assert!(
            feet.distance(before) < 0.5,
            "an enemy that {what}: from {before} to {feet}"
        );
    }
}

/// From a platform no way leads down to an enemy. He runs to the rim at most, whether it was a click or the button is held.
#[test]
fn nobody_falls_off_a_platform_for_an_enemy() {
    for (hero, held) in [(HeroId::Toro, 0), (HeroId::Ambra, 0)] {
        for (seconds, pace) in [(0, 0.0), (4, 0.0), (4, 1.6)] {
            let floor = Floor {
                center: Vec3::Y * 10.0,
                radius: 5.0,
            };
            let mut play = field(hero, held, vec![], vec![floor]);
            stand(&mut play, floor.center);
            // So far out that the planks do not hide him
            let troll = enemy(&mut play, TROLL, Vec3::NEG_Z * 20.0);
            let mut searches = 0;
            for step in 0..60 * seconds + 1 {
                let at = place(&play, troll) + Vec3::Y;
                press(&mut play, at, step == 0);
                walk(&mut play, troll, Vec3::X * if step % 120 < 60 { pace } else { -pace });
                searches += u32::from(effort(&mut play).0);
                assert_eq!(foe(&mut play), Some(troll), "the pointer misses him");
            }
            println!("{hero:?}: {searches} searches in {seconds} s at the rim");
            // Whoever follows the pointer looks for a way eight times a second at most, as ever.
            let most = if held == 0 && hero == HeroId::Ambra { 9 } else { 1 };
            assert!(
                searches <= most * seconds + 1,
                "{hero:?}: {searches} searches in {seconds} s"
            );
            play.steps(60 * 3);
            let feet = play.feet();
            assert!(feet.y > 9.9, "{hero:?} fell to {feet} after {seconds} s");
            let has_run = feet.z < -4.0;
            assert_eq!(
                has_run,
                held == 0 && hero == HeroId::Toro || seconds > 0,
                "{hero:?} at {feet}"
            );
            play.steps(60);
            assert!(play.feet().distance(feet) < 0.01, "{hero:?} still runs at the rim");
        }
    }
}

/// Nor does it if something holds her up right before the rim: elsewhere that means that she waits to get down.
#[test]
fn ambra_does_not_leap_off_a_platform_after_a_stun_at_its_rim() {
    let floor = Floor {
        center: Vec3::Y * 10.0,
        radius: 5.0,
    };
    let mut play = field(HeroId::Ambra, 0, vec![], vec![floor]);
    stand(&mut play, floor.center);
    let troll = enemy(&mut play, TROLL, Vec3::NEG_Z * 20.0);
    let mut stunned = 0;
    for step in 0..60 * 5 {
        let at = place(&play, troll) + Vec3::Y;
        press(&mut play, at, step == 0);
        if play.feet().z < -4.5 {
            stunned += 1;
        }
        let world = play.0.world_mut();
        let mut conditions = world.query_filtered::<&mut Conditions, With<Hero>>();
        conditions.single_mut(world).unwrap().stunned = if (1..60).contains(&stunned) { 1.0 } else { 0.0 };
    }
    assert!(stunned > 120, "never gets to the rim, at {}", play.feet());
    assert!(play.feet().y > 9.9, "fell to {}", play.feet());
}

/// A drone up in the air: he runs under it and stands there, even if it sways or circles around him.
#[test]
fn he_stands_still_under_a_drone_that_he_cannot_reach() {
    for seconds in [0, 5] {
        let mut play = field(HeroId::Zeno, 0, vec![], vec![]);
        let drone = enemy(&mut play, DRONE, Vec3::new(3.0, 9.0, -9.0));
        let mut feet = vec![];
        for step in 0..60 * 6 {
            if step <= 60 * seconds {
                let at = place(&play, drone) + Vec3::Y * 0.5;
                press(&mut play, at, step == 0);
            } else {
                play.steps(1);
            }
            let sway = (step as f32 * 0.05).cos();
            walk(&mut play, drone, Vec3::new(sway, 0.0, sway) * 0.3);
            feet.push(play.feet());
        }
        let gap = gap(&mut play, drone);
        assert!(gap < reach(HeroId::Zeno, 0).unwrap(), "{gap} m beside it");
        let ways = feet[60 * 3..].windows(2).map(|two| two[0].distance(two[1]));
        assert!(ways.sum::<f32>() < 0.01, "trembles under it");
    }
    // One that always stays ahead of him
    let mut play = field(HeroId::Zeno, 0, vec![], vec![]);
    let drone = enemy(&mut play, DRONE, Vec3::new(0.0, 1.15, -5.4));
    click_on(&mut play, drone);
    for step in 0..60 * 5 {
        let turn = Quat::from_rotation_y(step as f32 * 0.03);
        let at = play.feet() + turn * Vec3::new(0.0, 1.15, -5.4);
        let mut body = play.0.world_mut().get_mut::<Body>(drone).unwrap();
        body.mover.feet = at;
        play.steps(1);
    }
    assert!(speed(&mut play) < 0.01, "runs in circles for ever");
}

/// As long as the button is held on him the hero stays on his heels. Afterwards he stands, and the pointer beside the enemy leads
/// away from him.
#[test]
fn a_held_button_stays_on_the_heels_of_an_enemy() {
    let reach = reach(HeroId::Toro, 0).unwrap();
    let mut play = field(HeroId::Toro, 0, vec![], vec![]);
    let troll = enemy(&mut play, TROLL, Vec3::NEG_Z * 6.0);
    for step in 0..60 * 5 {
        let at = place(&play, troll) + Vec3::Y;
        press(&mut play, at, step == 0);
        walk(&mut play, troll, Vec3::X * 2.0);
        let gap = gap(&mut play, troll);
        assert!(step < 120 || gap < reach + 0.4, "{gap} m after {step} steps");
        assert!(gap > 0.9 * Shape::HERO.radius, "runs into him");
    }
    // Let go
    for _ in 0..60 * 3 {
        walk(&mut play, troll, Vec3::X * 2.0);
        play.steps(1);
    }
    assert!(
        gap(&mut play, troll) > reach + 2.0,
        "runs after him without being asked"
    );
    // Down on him again and then over to the ground beside him
    let ground = play.feet() + Vec3::new(-6.0, 0.0, 4.0);
    click_on(&mut play, troll);
    for _ in 0..60 * 3 {
        press(&mut play, ground, false);
    }
    assert!(play.feet().distance(ground) < 0.6, "at {}", play.feet());
}

/// Stumps in a row from one side to the other. The pointer shows what stands behind them.
pub(super) fn wall(half: i32) -> Vec<Capsule> {
    let stump = |x: i32| {
        let foot = Vec3::new(x as f32 * 1.2, 0.0, -6.0);
        Capsule::new(foot - Vec3::Y, foot + Vec3::Y * 2.0, 0.6)
    };
    (-half..=half).map(stump).collect()
}

/// A wall between them: he runs around it, also while the troll walks behind it. The way is looked for eight times a second at most, and
/// its memory does not grow.
#[test]
fn he_finds_the_way_around_a_wall_to_an_enemy_that_walks() {
    for velocity in [Vec3::ZERO, Vec3::X * 1.0, Vec3::NEG_X * 1.6, Vec3::X * 3.6] {
        let mut play = field(HeroId::Toro, 0, wall(6), vec![]);
        let (_, room) = effort(&mut play);
        let troll = enemy(&mut play, TROLL, Vec3::new(0.0, 0.0, -11.0));
        click_on(&mut play, troll);
        let (mut seconds, mut searches, mut longest) = (0.0, 1, 0.0_f32);
        while gap(&mut play, troll) > 0.8 * reach(HeroId::Toro, 0).unwrap() {
            walk(&mut play, troll, velocity);
            let before = std::time::Instant::now();
            play.steps(1);
            seconds += STEP_SECONDS;
            assert!(seconds < 6.0, "at {} with {velocity} m/s", play.feet());
            let (has_searched, memory) = effort(&mut play);
            assert_eq!(memory, room, "a corner more than fits");
            if has_searched {
                searches += 1;
                longest = longest.max(before.elapsed().as_secs_f32() * 1000.0);
            }
        }
        println!(
            "{seconds:.1} s around the wall to a troll with {velocity} m/s, {searches} searches, a step with one of them took up to \
             {longest:.2} ms (indicative)"
        );
        assert!(
            searches as f32 <= seconds / 0.12 + 2.0,
            "{searches} searches in {seconds} s"
        );
        assert!(
            velocity != Vec3::ZERO || searches == 1,
            "looks again for somebody who stands"
        );
    }
}

/// Farther away than one search sees, and a wall in between: he finds the way in pieces.
#[test]
fn he_gets_to_an_enemy_far_behind_a_wall() {
    let mut play = field(HeroId::Toro, 0, wall(6), vec![]);
    let troll = enemy(&mut play, TROLL, Vec3::new(0.0, 0.0, -52.0));
    click_on(&mut play, troll);
    assert_eq!(foe(&mut play), Some(troll));
    let reach = reach(HeroId::Toro, 0).unwrap();
    for _ in 0..60 * 12 {
        walk(&mut play, troll, Vec3::X * 0.5);
        play.steps(1);
        if gap(&mut play, troll) <= reach {
            return;
        }
    }
    panic!("never gets there, at {}", play.feet());
}

/// Whoever is as fast as a drone does not make him look for a way more often.
#[test]
fn a_fast_enemy_does_not_cost_more_searches() {
    let mut play = field(HeroId::Toro, 0, wall(10), vec![]);
    let drone = enemy(&mut play, DRONE, Vec3::new(0.0, 1.15, -11.0));
    click_on(&mut play, drone);
    let mut searches = 1;
    for step in 0..60 * 3 {
        walk(&mut play, drone, Vec3::X * if step % 60 < 30 { 8.0 } else { -8.0 });
        play.steps(1);
        searches += u32::from(effort(&mut play).0);
    }
    println!("{searches} searches in 3 s for a drone behind a wall");
    assert!((8..=26).contains(&searches), "{searches} searches in 3 s");
}

/// Behind a fence that leaves no gap: he runs as near as he gets and stands there. For a way that there is not he looks once, and now and
/// then if the button is held, but not all the time.
#[test]
fn an_enemy_behind_a_closed_fence_ends_the_pursuit() {
    for (is_held, most) in [(false, 2), (true, 8)] {
        let fence = (0..40).map(|post| {
            let way = Quat::from_rotation_y(post as f32 * std::f32::consts::TAU / 40.0) * Vec3::X * 5.0;
            let foot = Vec3::new(0.0, 0.0, -14.0) + way;
            Capsule::new(foot - Vec3::Y, foot + Vec3::Y * 2.0, 0.42)
        });
        let mut play = field(HeroId::Toro, 0, fence.collect(), vec![]);
        let troll = enemy(&mut play, TROLL, Vec3::new(0.0, 0.0, -14.0));
        click_on(&mut play, troll);
        let mut searches = 1;
        for step in 0..60 * 6 {
            walk(&mut play, troll, Vec3::X * if step % 120 < 60 { 1.6 } else { -1.6 });
            if is_held {
                let at = place(&play, troll) + Vec3::Y;
                press(&mut play, at, false);
            } else {
                play.steps(1);
            }
            searches += u32::from(effort(&mut play).0);
        }
        play.steps(60 * 2);
        let feet = play.feet();
        play.steps(60);
        assert!(
            feet.z < -7.0 && play.feet() == feet,
            "still runs, from {feet} to {}",
            play.feet()
        );
        println!("held: {is_held}, {searches} searches in 6 s for a way that there is not");
        assert!(searches <= most, "{searches} searches for a way that there is not");
    }
}

/// On his way to an enemy Enter means the fight, not a vine that hangs beside the way. Unless the pointer shows the vine.
#[test]
fn enter_means_the_enemy_on_the_way_to_him() {
    let mut play = Play::new(Difficulty::Medio);
    hold(&mut play, 1);
    // Beside the way from the start to the troll the ladder leads up.
    let ladder = play.vine(4);
    let troll = enemy(&mut play, TROLL, Vec3::new(5.0, 0.1, -14.0));
    play.0.world_mut().spawn((MainCamera, Transform::default()));
    click_on(&mut play, troll);
    let mut has_passed = false;
    for _ in 0..60 * 5 {
        play.steps(1);
        if flat(ladder.tip - play.feet()).length() < 2.5 && play.feet().distance(place(&play, troll)) > 6.0 {
            has_passed = true;
            assert_eq!(play.action(), MainAction::Attack, "at {}", play.feet());
        }
    }
    assert!(has_passed && gap(&mut play, troll) < 2.3, "at {}", play.feet());
}

/// Whoever taps on for the way over a vine means that way, even if an enemy runs through under the pointer.
#[test]
fn taps_for_the_way_over_a_vine_do_not_turn_into_a_pursuit() {
    const EYE: Vec3 = Vec3::new(1.5, 3.5, 3.0);
    let mut play = Play::new(Difficulty::Medio);
    hold(&mut play, 1);
    play.0.world_mut().spawn((MainCamera, Transform::default()));
    let ladder = play.vine(4).tip + Vec3::Y;
    let direction = Dir3::new(ladder - play.feet() - EYE).unwrap();
    let tap = |play: &mut Play| {
        let pointer = Some(Ray3d::new(play.feet() + EYE, direction));
        play.step(Intent {
            pointer,
            click: true,
            ..default()
        });
    };
    tap(&mut play);
    play.steps(10);
    let at = play.feet() + EYE + *direction * 5.0;
    let troll = enemy(&mut play, TROLL, at.with_y(0.1));
    tap(&mut play);
    let world = play.0.world_mut();
    let motion = world.query::<&crate::motion::Motion>().single(world).unwrap();
    assert_eq!(motion.foe, Some(troll), "is his target");
    assert!(!motion.pursues());
    play.0.world_mut().despawn(troll);
    play.until("the first platform", 8.0, |play| play.stands_on(0));
}

/// One step with the button down on this place, as the camera of the game sees it: from behind the hero and a little above him.
fn press_from_behind(play: &mut Play, at: Vec3, click: bool, go: Vec3) {
    let eye = play.feet() + Vec3::new(0.0, 3.4, 5.5);
    let pointer = Some(Ray3d::new(eye, Dir3::new(at - eye).unwrap()));
    play.step(Intent {
        pointer,
        click,
        is_held: true,
        go,
        ..default()
    });
}

#[test]
fn a_held_pointer_that_slips_off_an_enemy_finds_him_again() {
    let on_him = |_| Vec3::ZERO;
    // For a tenth of a second, as when a hand follows somebody who walks. And a button that went down on the ground beside him.
    let slips = |step| {
        if (60..66).contains(&step) {
            Vec3::NEG_X * 2.0
        } else {
            on_him(step)
        }
    };
    let comes = |step| if step < 40 { Vec3::X * 3.0 } else { on_him(step) };
    for (place_of, name) in [
        (&on_him as &dyn Fn(i32) -> Vec3, "never leaves"),
        (&slips, "slips"),
        (&comes, "comes"),
    ] {
        let mut play = field(HeroId::Toro, 0, vec![], vec![]);
        let troll = enemy(&mut play, TROLL, Vec3::NEG_Z * 9.0);
        let mut least = f32::MAX;
        for step in 0..60 * 5 {
            let at = place(&play, troll) + place_of(step) + Vec3::Y * 1.4;
            press_from_behind(&mut play, at, step == 0, Vec3::ZERO);
            least = least.min(gap(&mut play, troll));
        }
        let (feet, last) = (play.feet(), gap(&mut play, troll));
        assert!(
            least > 1.0 && feet.z > -9.0,
            "{name}: {least:.2} m before him, ends at {feet}"
        );
        assert!(last < 2.8, "{name}: ends {last:.2} m before him");
    }
}

#[test]
fn keys_lead_around_a_root_while_the_button_is_held_on_an_enemy() {
    let root = Capsule::new(Vec3::new(1.2, 0.3, -6.0), Vec3::new(2.6, 0.2, -3.6), 0.35);
    let trunk = Capsule::new(Vec3::new(0.0, -3.0, -6.0), Vec3::new(0.0, 40.0, -6.0), 1.3);
    let mut play = field(HeroId::Toro, 0, vec![trunk, root], vec![]);
    let troll = enemy(&mut play, TROLL, Vec3::new(9.0, 0.0, 6.0));
    stand(&mut play, Vec3::X * 0.9);
    for step in 0..60 * 5 {
        let at = place(&play, troll) + Vec3::Y * 1.4;
        press_from_behind(&mut play, at, step == 0, Vec3::NEG_Z);
    }
    assert!(play.feet().z < -8.0, "stuck behind the root at {}", play.feet());
}

/// He runs on more slowly while he strikes or casts, but looks at his target and not where he runs: with the keys and after a click, from
/// the side and away from it, from the first blow to the last one. Afterwards he looks ahead again.
#[test]
fn whoever_strikes_while_he_runs_looks_at_his_target() {
    for (go, deed) in [
        (Vec3::NEG_Z, Deed::Attack(0)),
        (Vec3::ZERO, Deed::Attack(0)),
        (Vec3::NEG_Z, Deed::Cast(1)),
        (Vec3::NEG_Z, Deed::Windup),
    ] {
        for aside in [-90.0_f32, 60.0, 120.0, 180.0] {
            let mut play = field(HeroId::Toro, 0, vec![], vec![]);
            if go == Vec3::ZERO {
                press(&mut play, Vec3::Z * -30.0, true);
            }
            let run = |play: &mut Play| play.step(Intent { go, ..default() });
            (0..30).for_each(|_| run(&mut play));
            let troll = enemy(&mut play, TROLL, Vec3::Z * 30.0);
            strike_at(&mut play, troll, deed);
            let what = format!("{deed:?} at {aside} degrees with the keys at {go}");
            for step in 0..100 {
                // It stays at his side.
                let beside = play.feet() + Quat::from_rotation_y(aside.to_radians()) * Vec3::NEG_Z * 2.4;
                play.0.world_mut().get_mut::<Body>(troll).unwrap().mover.feet = beside;
                run(&mut play);
                // Half a turn takes a quarter of a second.
                let past = looks_past(&mut play, beside);
                assert!(
                    step < 15 || past < 5.0,
                    "{what}: looks {past} degrees past it in step {step}"
                );
                // With Enter held one blow follows the other, and between the two there is one step without any.
                if step < 80 && play.hero::<Act>().deed.is_none() {
                    strike_at(&mut play, troll, deed);
                }
            }
            let velocity = play.hero::<Body>().mover.velocity;
            assert!((-3.0..-1.0).contains(&velocity.z), "{what}: runs on with {velocity}");
            (0..40).for_each(|_| run(&mut play));
            let ahead = play.feet() + Vec3::NEG_Z;
            assert!(looks_past(&mut play, ahead) < 1.0, "{what}: does not look ahead again");
        }
    }
}

/// Ambra runs to a ladder or a vine and shoots at somebody far away meanwhile, who is behind her or at her side. She looks at him, but Enter
/// means the ladder as soon as she gets there, just as without him.
#[test]
fn a_vine_ahead_is_offered_to_whoever_shoots_on_the_way_there() {
    let ladder = Vine::ladder(Vec3::new(0.0, 12.0, -14.0), 11.0);
    let rope = Vine::new(Vec3::new(0.0, 13.0, -14.0), 10.4);
    for (vine, what) in [(ladder, "a ladder"), (rope, "a vine")] {
        // Metres that are left when it is offered
        let mut offered = vec![];
        for aside in [None, Some(90.0_f32), Some(180.0)] {
            let mut play = field(HeroId::Ambra, 0, vec![], vec![]);
            play.0.insert_resource(Vines(vec![vine]));
            play.steps(2);
            let troll = enemy(&mut play, TROLL, Vec3::ZERO);
            let run = |play: &mut Play| {
                let go = Vec3::NEG_Z;
                play.step(Intent { go, ..default() });
            };
            while play.action() != MainAction::Grab(0) {
                let far = Quat::from_rotation_y(aside.unwrap_or(0.0).to_radians()) * Vec3::NEG_Z * 14.0;
                let at = play.feet() + if aside.is_some() { far } else { Vec3::Z * 60.0 };
                play.0.world_mut().get_mut::<Body>(troll).unwrap().mover.feet = at;
                if aside.is_some() && play.hero::<Act>().deed.is_none() {
                    strike_at(&mut play, troll, Deed::Attack(0));
                }
                run(&mut play);
                let feet = play.feet();
                assert!(
                    feet.z > vine.tip.z,
                    "{what} with an enemy at {aside:?}: not offered up to {feet}"
                );
            }
            offered.push(flat(vine.tip - play.feet()).length());
        }
        println!("{what} is offered from {offered:.2?} m on: without an enemy, at her side, behind her");
        assert!(
            offered.iter().all(|far| (far - offered[0]).abs() < 0.2),
            "{what}: {offered:?}"
        );
    }
}
