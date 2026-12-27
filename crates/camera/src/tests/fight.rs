//! An ordinary fight: the view keeps the enemy whom the hero fights in the picture, and nobody else moves it.

use ts_collision::Mover;

use super::*;
use crate::fight::{Fight, Quarrel, Rival};

/// Half of the picture as a tangent, from its middle: 16 to 9, and the narrowest one.
const WIDE: f32 = 0.985;
const NARROW: f32 = 0.81;
const HIGH: f32 = 0.554;

fn at(degrees: f32, far: f32) -> Vec3 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Vec3::new(sin, 0.0, -cos) * far
}

/// Somebody at whom the hero strikes.
fn rival(place: Vec3) -> Option<Rival> {
    Some(Rival {
        place,
        velocity: Vec3::ZERO,
        since: f32::INFINITY,
        idle: 0.0,
    })
}

/// Where the middle of an enemy lies: 1 is the edge of a picture of this width. Nothing if he is behind the camera.
fn shown(eye: &Transform, place: Vec3, wide: f32) -> Option<Vec2> {
    let seen = eye.rotation.inverse() * (place + Vec3::Y * 0.7 - eye.translation);
    (seen.z < 0.0).then(|| seen.xy() / (-seen.z * Vec2::new(wide, HIGH)))
}

fn is_in_the_picture(eye: &Transform, place: Vec3) -> bool {
    shown(eye, place, NARROW).is_some_and(|at| at.abs().max_element() < 1.0)
}

/// From one step to the next: how fast the view turns, and how fast that changes.
fn turns(yaws: &[f32]) -> (f32, f32) {
    let turn = |two: &[f32]| ((two[1] - two[0] + PI).rem_euclid(TAU) - PI) / STEP_SECONDS;
    let rates: Vec<f32> = yaws.windows(2).map(turn).collect();
    let changes = rates.windows(2).map(|two| (two[1] - two[0]).abs() / STEP_SECONDS);
    (
        rates.iter().map(|rate| rate.abs()).fold(0.0, f32::max),
        changes.fold(0.0, f32::max),
    )
}

fn yaw_of(eye: &Transform) -> f32 {
    let ahead = eye.forward();
    (-ahead.x).atan2(-ahead.z)
}

#[test]
fn whoever_is_well_in_the_picture_does_not_move_the_view() {
    for degrees in [-36.0, -20.0, 0.0, 20.0, 36.0] {
        for far in [2.0, 4.0, 8.0, 14.0] {
            let mut hero = standing(Vec3::ZERO);
            let mut shot = Shot::new(plain(vec![], vec![]), &hero);
            let before = shot.rest(&hero, 1.0);
            hero.rival = rival(at(degrees, far));
            let after = shot.rest(&hero, 3.0);
            assert!(
                is_in_the_picture(&after, at(degrees, far)),
                "{degrees} degrees, {far} m"
            );
            let turn = yaw_of(&after) - yaw_of(&before);
            assert!(turn.abs() < 1e-4, "{degrees} degrees, {far} m: {turn}");
        }
    }
}

/// An ambush comes from where the player does not look.
#[test]
fn it_turns_gently_after_an_enemy_outside_the_picture() {
    let fight = tuning().fight;
    for degrees in [-180.0, -150.0, -100.0, -70.0, 70.0, 100.0, 150.0, 179.0] {
        for far in [3.0, 6.0, 10.0, 20.0] {
            let place = at(degrees, far);
            let mut hero = standing(Vec3::ZERO);
            let mut shot = Shot::new(plain(vec![], vec![]), &hero);
            shot.rest(&hero, 1.0);
            hero.rival = rival(place);
            let eyes: Vec<Transform> = (0..240).map(|_| shot.step(&hero, &FrameInput::default())).collect();
            let yaws: Vec<f32> = eyes.iter().map(yaw_of).collect();
            let (fastest, sharpest) = turns(&yaws);
            let name = format!("{degrees} degrees, {far} m");
            assert!(fastest < fight.turn + 0.01, "{name}: {fastest} rad/s");
            assert!(sharpest < 12.0, "{name}: {sharpest} rad/s2");
            let late = eyes.iter().position(|eye| is_in_the_picture(eye, place));
            assert!(late.is_some_and(|step| step < 130), "{name}: {late:?}");
            assert!(eyes[150..].iter().all(|eye| is_in_the_picture(eye, place)), "{name}");
            // It comes to rest, and beside the middle: it does not go farther than it has to.
            assert!((yaws[239] - yaws[210]).abs() < 0.01, "{name}");
            let left = shown(&eyes[239], place, WIDE).map_or(0.0, |at| at.x.abs());
            assert!(far < 4.0 || left > 0.3, "{name}: {left}");
        }
    }
}

/// Whoever is aimed at may suspect nothing, or stand far away while the hero only runs past.
#[test]
fn only_whoever_strikes_or_is_hunted_fights() {
    let fight = tuning().fight;
    let [one, other] = [1, 2].map(|id| Entity::from_raw_u32(id).unwrap());
    let look = |quarrel: &mut Quarrel, target: (Entity, f32), hunted: Option<f32>, strikes: bool| {
        quarrel.step(Some(target), hunted, strikes, STEP_SECONDS, &fight)
    };
    let quarrel = &mut Quarrel::default();
    assert_eq!(quarrel.step(None, Some(5.0), true, STEP_SECONDS, &fight), None);
    // He suspects nothing: nobody knows of the hero, or only somebody farther away.
    assert_eq!(look(quarrel, (one, 9.0), None, false), None);
    assert_eq!(look(quarrel, (one, 9.0), Some(12.0), false), None);
    // He is the one who hunts, or belongs to him, but far away he does not count either.
    assert!(look(quarrel, (one, 9.0), Some(9.1), false).is_some_and(|(_, idle)| idle == f32::INFINITY));
    assert!(look(quarrel, (one, 9.0), Some(4.0), false).is_some());
    assert_eq!(look(quarrel, (one, 24.0), Some(24.0), false), None);
    // A blow counts at every distance and for a while.
    assert!(look(quarrel, (one, 24.0), None, true).is_some_and(|(_, idle)| idle == 0.0));
    let steps = (fight.strikes / STEP_SECONDS) as u32;
    let counts = |quarrel: &mut Quarrel, target| {
        (0..2 * steps)
            .take_while(|_| look(quarrel, target, None, false).is_some())
            .count() as u32
    };
    assert!(counts(quarrel, (one, 24.0)).abs_diff(steps) < 3);
    // Not for the next one, for whom everything begins anew.
    assert!(look(quarrel, (one, 9.0), None, true).is_some());
    assert_eq!(look(quarrel, (other, 9.0), None, false), None);
    assert!(look(quarrel, (other, 9.0), None, true).is_some_and(|(since, _)| since < 2.0 * STEP_SECONDS));
}

/// He runs on, the enemy behind him, and strikes back now and then. The key leads where the camera looks: a view that turned back would lead him
/// there.
#[test]
fn whoever_runs_away_from_an_enemy_goes_on_to_run_away() {
    let flight = |is_struck: bool, counts: bool| {
        let (mut nearby, mut mover) = (Nearby::default(), Mover::at(Shape::HERO, Vec3::ZERO));
        let mut hero = standing(Vec3::ZERO);
        let mut shot = Shot::new(plain(vec![], vec![]), &hero);
        let (mut enemy, mut eye) = (Vec3::Z * 5.0, shot.rest(&hero, 1.0));
        for step in 0..60 * 5 {
            let to_hero = (mover.feet - enemy).with_y(0.0);
            let velocity = to_hero.normalize() * if to_hero.length() > 2.0 { 4.0 } else { 0.0 };
            enemy += velocity * STEP_SECONDS;
            // A blow or a sip stops him for a moment.
            let is_halting = (120..140).contains(&step);
            let ahead = eye.forward().with_y(0.0).normalize();
            let way = if is_halting { Vec3::ZERO } else { ahead * 6.0 };
            mover.walk(&shot.solids, &mut nearby, way);
            hero = standing(mover.feet);
            (hero.velocity, hero.wish) = (mover.velocity, way);
            hero.rival = counts.then_some(Rival {
                place: enemy,
                velocity,
                since: step as f32 * STEP_SECONDS,
                idle: if is_struck && !is_halting { 0.0 } else { f32::INFINITY },
            });
            eye = shot.step(&hero, &FrameInput::default());
        }
        (mover.feet, mover.feet.distance(enemy))
    };
    let (_, usual) = flight(false, false);
    for is_struck in [false, true] {
        let (feet, far) = flight(is_struck, true);
        assert!(
            feet.z < -24.0 && far > usual - 0.5,
            "{is_struck}: {feet}, {far} instead of {usual} m"
        );
    }
}

/// He stops and strikes: from then on the view shows him whom he strikes.
#[test]
fn whoever_turns_round_and_strikes_sees_his_enemy() {
    let mut hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    shot.rest(&hero, 1.0);
    (hero.velocity, hero.wish) = (Vec3::NEG_Z * 6.0, Vec3::NEG_Z);
    let hunts = |hero: &Seen, idle| {
        let place = hero.soles + Vec3::Z * 7.0;
        rival(place).map(|rival| Rival { idle, ..rival })
    };
    for _ in 0..60 {
        hero.soles += hero.velocity * STEP_SECONDS;
        hero.rival = hunts(&hero, f32::INFINITY);
        shot.step(&hero, &FrameInput::default());
    }
    assert!(shot.rig.yaw.abs() < 1e-3, "{}", shot.rig.yaw);
    (hero.velocity, hero.wish, hero.rival) = (Vec3::ZERO, Vec3::ZERO, hunts(&hero, 0.0));
    let eye = shot.rest(&hero, 2.2);
    assert!(is_in_the_picture(&eye, hero.soles + Vec3::Z * 7.0), "{eye:?}");
}

/// With the other keys he steps back or aside with his eyes on the enemy, as long as he strikes.
#[test]
fn whoever_strikes_on_his_way_keeps_his_enemy_in_the_picture() {
    for turn in [PI, 0.5 * PI, -0.5 * PI, 0.8 * PI] {
        let (mut nearby, mut mover) = (Nearby::default(), Mover::at(Shape::HERO, Vec3::ZERO));
        let mut hero = standing(Vec3::ZERO);
        let mut shot = Shot::new(plain(vec![], vec![]), &hero);
        let (mut enemy, mut eye) = (Vec3::NEG_Z * 6.0, shot.rest(&hero, 1.0));
        let mut outside = 0;
        for step in 0..60 * 5 {
            let to_hero = (mover.feet - enemy).with_y(0.0);
            let velocity = to_hero.normalize() * if to_hero.length() > 3.0 { 3.0 } else { 0.0 };
            enemy += velocity * STEP_SECONDS;
            let way = Quat::from_rotation_y(turn) * eye.forward().with_y(0.0).normalize() * 3.6;
            mover.walk(&shot.solids, &mut nearby, way);
            hero = standing(mover.feet);
            (hero.velocity, hero.wish) = (mover.velocity, way);
            hero.rival = rival(enemy).map(|rival| Rival { velocity, ..rival });
            eye = shot.step(&hero, &FrameInput::default());
            outside += u32::from(step > 30 && !is_in_the_picture(&eye, enemy));
        }
        assert!(outside == 0, "{turn}: outside for {outside} of 270 steps");
    }
}

/// One falls, and the next one stands on the other side.
#[test]
fn from_one_enemy_to_the_next_it_turns_without_a_jerk() {
    let mut hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    shot.rest(&hero, 1.0);
    let mut yaws = vec![];
    for step in 0..60 * 24 {
        let (number, since) = (step / 90, (step % 90) as f32 * STEP_SECONDS);
        let place = at(if number % 2 == 0 { 75.0 } else { -75.0 }, 7.0);
        hero.rival = rival(place).map(|rival| Rival { since, ..rival });
        yaws.push(yaw_of(&shot.step(&hero, &FrameInput::default())));
    }
    let (fastest, sharpest) = turns(&yaws);
    assert!(fastest < 1.61 && sharpest < 14.0, "{fastest} rad/s, {sharpest} rad/s2");
}

#[test]
fn it_waits_after_the_player_has_turned_the_view() {
    let mut hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    shot.rest(&hero, 1.0);
    hero.rival = rival(Vec3::NEG_Z * 8.0);
    let turn = FrameInput {
        orbit: Vec2::X * 2.0 / 20.0,
        ..default()
    };
    for _ in 0..20 {
        shot.step(&hero, &turn);
    }
    let begun = shot.rig.yaw;
    shot.rest(&hero, shot.tuning.follow.rest - 0.1);
    assert!((shot.rig.yaw - begun).abs() < 1e-3, "{} {begun}", shot.rig.yaw);
    let eye = shot.rest(&hero, 2.5);
    assert!(is_in_the_picture(&eye, Vec3::NEG_Z * 8.0));
}

#[test]
fn in_the_calm_view_it_turns_slowly_after_an_enemy() {
    let mut hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    shot.is_calm = true;
    shot.rest(&hero, 1.0);
    hero.rival = rival(Vec3::Z * 8.0);
    let eyes: Vec<Transform> = (0..300).map(|_| shot.step(&hero, &FrameInput::default())).collect();
    let (fastest, _) = turns(&eyes.iter().map(yaw_of).collect::<Vec<_>>());
    assert!(fastest < 0.81, "{fastest} rad/s");
    assert!(is_in_the_picture(&eyes[299], Vec3::Z * 8.0));
}

/// Running past somebody, on a vine, on a ladder, in the air, on his own way to a clicked place: the same view as if nobody was there.
#[test]
fn whoever_runs_climbs_flies_or_goes_by_himself_keeps_his_view() {
    let view = |change: &dyn Fn(&mut Seen), foe: Option<Rival>| {
        let mut hero = standing(Vec3::ZERO);
        let mut shot = Shot::new(plain(vec![], vec![]), &hero);
        shot.rest(&hero, 1.0);
        change(&mut hero);
        hero.rival = foe;
        let mut eye = Transform::IDENTITY;
        for _ in 0..120 {
            hero.soles += hero.velocity * STEP_SECONDS;
            eye = shot.step(&hero, &FrameInput::default());
        }
        eye
    };
    let way = Vec3::new(0.6, 0.0, -0.8) * 6.0;
    let struck = rival(Vec3::Z * 9.0);
    let [hunts, before] = [f32::INFINITY, 1.0].map(|idle| struck.map(|rival| Rival { idle, ..rival }));
    let runs = |hero: &mut Seen| (hero.velocity, hero.wish) = (way, way);
    let goes = |hero: &mut Seen| hero.velocity = way;
    let climbs = |hero: &mut Seen| {
        (hero.way, hero.is_on_ground, hero.velocity) = (Way::Climb(0, 3.0), false, Vec3::Y * 3.0);
    };
    let swings = |hero: &mut Seen| (hero.way, hero.is_on_ground, hero.velocity) = (Way::Vine(0), false, way);
    let leaps = |hero: &mut Seen| (hero.is_on_ground, hero.velocity) = (false, way);
    let cases: [(&str, &dyn Fn(&mut Seen), Option<Rival>); 6] = [
        ("runs", &runs, hunts),
        ("goes by himself", &goes, hunts),
        ("goes by himself a second after a blow", &goes, before),
        ("climbs", &climbs, struck),
        ("swings", &swings, struck),
        ("leaps", &leaps, struck),
    ];
    for (name, change, foe) in cases {
        let (usual, now) = (view(change, None), view(change, foe));
        let far = usual.translation.distance(now.translation);
        assert!(
            far < 1e-3 && usual.rotation.angle_between(now.rotation) < 2e-3,
            "{name}: {far}"
        );
    }
}

/// Everything about a hero in a dense forest who strikes at somebody somewhere around him.
#[test]
fn among_trunks_it_gets_there_and_does_not_swing_to_and_fro() {
    let spread = |index: usize, share: f64| (index as f64 * share).fract() as f32;
    let (mut lost, mut turned_back, mut longest, mut hidden, mut steps) = (vec![], vec![], 0, 0, 0);
    const PLACES: usize = 240;
    for number in 0..PLACES {
        let trunks = (0..34).filter_map(|index| {
            let index = index + number * 34;
            let (sin, cos) = (spread(index, 0.754_877_666) * TAU).sin_cos();
            let (away, radius) = (
                2.2 + 14.0 * spread(index, 0.569_840_291),
                0.3 + 0.8 * spread(index, 0.618_034),
            );
            (away > radius + 1.2).then(|| trunk(sin * away, cos * away, radius))
        });
        let mut hero = standing(Vec3::ZERO);
        let mut shot = Shot::new(plain(trunks.collect(), vec![]), &hero);
        shot.rest(&hero, 1.0);
        let place = at(
            360.0 * spread(number, 0.569_840_291),
            4.0 + 9.0 * spread(number, 0.754_877_666),
        );
        hero.rival = rival(place);
        let (mut row, mut reversals, mut way, mut late) = (0, 0, 0.0_f32, None);
        let mut last = shot.rig.yaw;
        for step in 0..60 * 6 {
            let eye = shot.step(&hero, &FrameInput::default());
            assert!(is_free(&shot.solids, eye.translation), "{number}, step {step}: {eye:?}");
            let chest = Vec3::Y * 1.3;
            let hit = shot
                .solids
                .cast(&mut Nearby::default(), chest, eye.translation - chest, 0.0);
            row = if hit.is_some() { row + 1 } else { 0 };
            (longest, hidden, steps) = (longest.max(row), hidden + u32::from(row > 0), steps + 1);
            let turn = (shot.rig.yaw - last + PI).rem_euclid(TAU) - PI;
            last = shot.rig.yaw;
            // Only what one sees: a tenth of a radian to the other side.
            way = if way * turn < 0.0 { turn } else { way + turn };
            reversals += u32::from(way.abs() > 0.1 && (way - turn).abs() <= 0.1);
            if is_in_the_picture(&eye, place) {
                late = late.or(Some(step));
            } else if late.is_some() {
                late = None;
            }
        }
        if late.is_none_or(|step| step > 60 * 3) {
            lost.push((number, late));
        }
        if reversals > 2 {
            turned_back.push((number, reversals));
        }
    }
    let share = 100.0 * hidden as f32 / steps as f32;
    println!(
        "not in the picture after three seconds: {lost:?}, to and fro: {turned_back:?}, hidden {share:.1} % of the time and {longest} steps at most"
    );
    assert!(
        lost.len() < PLACES / 20 && turned_back.len() < PLACES / 40,
        "{lost:?} {turned_back:?}"
    );
    assert!(share < 6.0 && longest < 80, "hidden {share} %, {longest} steps");
}

/// With the hero right before a giant there is hardly any room behind him. From right above him the view would not reach the enemy, so it
/// rises less there and looks up to him.
#[test]
fn with_his_back_to_a_giant_the_hero_sees_whom_he_fights() {
    let mut told = vec![];
    for (radius, gap) in [(1.0, 0.8), (1.6, 0.8), (3.0, 0.8), (3.0, 1.0), (3.0, 1.6)] {
        for (begins, aside) in [
            (0.0, 0.0),
            (90.0, 0.0),
            (-150.0, 0.0),
            (90.0, 25.0),
            (-90.0, 25.0),
            (0.0, -25.0),
        ] {
            let mut hero = standing(Vec3::ZERO);
            let mut shot = Shot::new(plain(vec![], vec![]), &hero);
            shot.rig.yaw = f32::to_radians(begins);
            shot.solids = plain(vec![trunk(0.0, radius + gap, radius)], vec![]);
            let place = at(aside, 9.0);
            hero.rival = rival(place);
            let eyes: Vec<Transform> = (0..300).map(|_| shot.step(&hero, &FrameInput::default())).collect();
            let outside = eyes[150..].iter().filter(|eye| !is_in_the_picture(eye, place)).count();
            let (last, before) = (eyes[299], eyes[250]);
            let still = (yaw_of(&last) - yaw_of(&before)).abs();
            if outside > 0 || still > 0.05 {
                told.push((radius, gap, begins, aside, shown(&last, place, WIDE), outside, still));
            }
        }
    }
    assert!(told.is_empty(), "{told:.2?}");
    // The same while the hand of the player holds the view.
    let mut hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    shot.solids = plain(vec![trunk(0.0, 3.8, 3.0)], vec![]);
    let place = at(0.0, 9.0);
    hero.rival = rival(place);
    let hold = FrameInput {
        orbit: Vec2::new(1e-6, 0.0),
        ..default()
    };
    let eyes: Vec<Transform> = (0..200).map(|_| shot.step(&hero, &hold)).collect();
    assert!(
        eyes[60..].iter().all(|eye| is_in_the_picture(eye, place)),
        "{:?}",
        shown(&eyes[199], place, WIDE)
    );
}

#[test]
fn a_turn_to_an_enemy_is_the_same_at_30_and_at_144_pictures_per_second() {
    let after = |rate: u32| {
        let mut hero = standing(Vec3::ZERO);
        let mut shot = Shot::new(plain(vec![], vec![]), &hero);
        let mut eye = Transform::IDENTITY;
        for step in 0..2 * rate {
            let since = step as f32 / rate as f32;
            hero.rival = rival(at(150.0, 8.0)).map(|rival| Rival { since, ..rival });
            let rest = FrameInput::default();
            eye = shot
                .rig
                .step(&shot.solids, &hero, &rest, 1.0 / rate as f32, &shot.tuning, false);
        }
        yaw_of(&eye)
    };
    let usual = after(60);
    for rate in [30, 45, 90, 120, 144] {
        let yaw = after(rate);
        assert!((yaw - usual).abs() < 0.04, "{rate}: {yaw} and {usual}");
    }
}

/// The whole crate: the lord goes before the target, and a target that suspects nothing does not count.
#[test]
fn the_lord_goes_before_the_target_and_an_unaware_target_counts_for_nothing() {
    use bevy::state::app::StatesPlugin;
    use bevy::time::{TimePlugin, TimeUpdateStrategy};
    use ts_contracts::{ContractsPlugin, Places};
    // Yaw of the view after three seconds: the lord stands ahead, somebody else on the right and a little behind.
    let look = |has_lord: bool, has_target: bool, hunted: Option<f32>, deed: Option<Deed>| {
        let mut app = App::new();
        app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin, CameraPlugin))
            .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
            .insert_resource(Realm {
                solids: plain(vec![], vec![]),
                places: Places::default(),
            });
        app.finish();
        app.cleanup();
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        let hero = Hero {
            id: ron::from_str("ambra").expect("a hero"),
            held: 0,
        };
        let world = app.world_mut();
        let act = Act {
            deed,
            seconds: 0.0,
            lasts: 100.0,
        };
        let mut body = Body::new(Shape::HERO, Vec3::ZERO, 0.0);
        body.mover.ground = Some(ts_collision::Ground {
            normal: Vec3::Y,
            capsule: None,
        });
        world.spawn((hero, body, Way::default(), act));
        let mut enemy = |kind: &str, place: Vec3| {
            let kind = ron::from_str(kind).expect("an enemy");
            world.spawn((Enemy { kind }, Body::new(TROLL, place, 0.0))).id()
        };
        let (lord, target) = (
            enemy("mapinguari", Vec3::NEG_Z * 7.0),
            enemy("troll_di_fango", at(110.0, 7.0)),
        );
        app.insert_resource(BossFight(has_lord.then_some(lord)))
            .insert_resource(Target(has_target.then_some(target)))
            .insert_resource(Hunted(hunted));
        (0..180).for_each(|_| app.update());
        let world = app.world_mut();
        let mut cameras = world.query_filtered::<&Transform, With<MainCamera>>();
        yaw_of(cameras.single(world).expect("one camera"))
    };
    assert!(look(false, false, Some(7.0), None).abs() < 1e-3);
    assert!(look(false, true, Some(7.0), None) < -0.5, "he hunts the hero");
    assert!(
        look(false, true, None, Some(Deed::Attack(0))) < -0.5,
        "the hero strikes"
    );
    assert!(look(false, true, None, None).abs() < 1e-3, "he suspects nothing");
    assert!(
        look(true, true, Some(7.0), Some(Deed::Attack(0))).abs() < 1e-3,
        "the lord"
    );
}

/// The numbers fit together.
#[test]
fn the_view_begins_to_turn_before_the_enemy_leaves_the_narrowest_picture() {
    let Fight { free, .. } = tuning().fight;
    assert!(free.to_radians().tan() < 0.8 * NARROW, "{free}");
}
