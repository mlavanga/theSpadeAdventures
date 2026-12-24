use std::f32::consts::{PI, TAU};

use ts_collision::{Capsule, Floor, Nearby, STEP_SECONDS, Solids};
use ts_contracts::course;

use super::*;

fn tuning() -> Tuning {
    Tuning::read()
}

/// Free of everything solid by nearly the radius of the camera.
fn is_free(solids: &Solids, place: Vec3) -> bool {
    let is_above_ground = place.y > solids.ground(place.x, place.z) + 0.15;
    let is_beside_trunks = solids.capsules().iter().all(|trunk| {
        let line = trunk.segment;
        let (a, b) = (line.a, line.b);
        let share = ((place - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        place.distance(a.lerp(b, share)) > trunk.radius + 0.15
    });
    is_above_ground && is_beside_trunks
}

fn standing(soles: Vec3) -> Seen {
    Seen {
        soles,
        yaw: 0.0,
        velocity: Vec3::ZERO,
        is_on_ground: true,
        way: Way::Free,
        is_over: false,
    }
}

struct Shot {
    rig: Rig,
    solids: Solids,
    tuning: Tuning,
}

impl Shot {
    fn new(solids: Solids, hero: &Seen) -> Self {
        let tuning = tuning();
        Self {
            rig: Rig::behind(&solids, hero, &tuning.follow),
            solids,
            tuning,
        }
    }

    fn step(&mut self, hero: &Seen, input: &FrameInput) -> Transform {
        let Tuning { follow, swing, .. } = &self.tuning;
        self.rig.step(&self.solids, hero, input, STEP_SECONDS, follow, swing)
    }

    fn rest(&mut self, hero: &Seen, seconds: f32) -> Transform {
        let steps = (seconds / STEP_SECONDS) as u32;
        (0..steps)
            .map(|_| self.step(hero, &FrameInput::default()))
            .last()
            .unwrap()
    }
}

fn plain(trunks: Vec<Capsule>, floors: Vec<Floor>) -> Solids {
    Solids::new(120.0, 61, |_, _| 0.0, trunks, floors)
}

fn trunk(x: f32, z: f32, radius: f32) -> Capsule {
    Capsule::new(Vec3::new(x, -2.0, z), Vec3::new(x, 30.0, z), radius)
}

#[test]
fn it_stands_behind_and_above_the_hero() {
    let hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    let eye = shot.rest(&hero, 1.0);
    assert!(
        eye.translation.x.abs() < 1e-3 && eye.translation.z > 4.5,
        "{}",
        eye.translation
    );
    assert!((2.0..4.5).contains(&eye.translation.y), "{}", eye.translation);
    assert!(eye.forward().z < -0.9, "it looks where the hero looks");
    let distance = eye.translation.distance(Vec3::Y * 1.5);
    assert!((distance - 5.5).abs() < 0.05, "{distance}");
}

#[test]
fn the_player_zooms_and_turns_within_limits() {
    let hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    for (zoom, expected) in [(1.1, 11.0), (0.9, 2.5)] {
        for _ in 0..100 {
            let input = FrameInput {
                zoom,
                ..FrameInput::default()
            };
            shot.step(&hero, &input);
        }
        let distance = shot.rest(&hero, 4.0).translation.distance(Vec3::Y * 1.5);
        assert!((distance - expected).abs() < 0.1, "{distance}");
    }
    let mut turn = |x: f32, y: f32| {
        let input = FrameInput {
            orbit: Vec2::new(x, y),
            ..FrameInput::default()
        };
        shot.step(&hero, &input)
    };
    // To the right: what was to the right of the hero comes into the middle.
    assert!(turn(PI / 2.0, 0.0).forward().x > 0.9);
    for up in [0.4, -0.4] {
        let eye = (0..20).map(|_| turn(0.0, up)).last().unwrap();
        assert!(eye.translation.y > 0.2 && eye.forward().y.abs() < 0.95, "{eye:?}");
        assert_eq!(eye.forward().y > 0.0, up > 0.0, "{eye:?}");
    }
}

#[test]
fn it_turns_gently_after_a_hero_who_runs_aside_and_leaves_one_who_comes_closer() {
    let mut hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    hero.velocity = Vec3::X * 6.0;
    let mut last = shot.step(&hero, &FrameInput::default()).rotation;
    for step in 0..180 {
        hero.soles += hero.velocity * STEP_SECONDS;
        let now = shot.step(&hero, &FrameInput::default());
        let rate = now.rotation.angle_between(last) / STEP_SECONDS;
        assert!(rate < 2.4, "{rate} rad/s in step {step}");
        last = now.rotation;
    }
    assert!((last * Vec3::NEG_Z).x > 0.85, "behind the hero after three seconds");
    let mut shot = Shot::new(plain(vec![], vec![]), &standing(hero.soles));
    hero.velocity = Vec3::Z * 6.0;
    for _ in 0..120 {
        hero.soles += hero.velocity * STEP_SECONDS;
        last = shot.step(&hero, &FrameInput::default()).rotation;
    }
    assert!((last * Vec3::NEG_Z).z < -0.9, "still looks the same way");
}

#[test]
fn it_is_never_inside_a_trunk_or_below_the_ground() {
    let (realm, _) = course();
    let mut shot = Shot::new(realm.solids, &standing(Vec3::ZERO));
    let mut nearby = Nearby::default();
    let mut mover = ts_collision::Mover::at(ts_collision::Shape::HERO, Vec3::new(0.0, 2.0, 12.0));
    // Runs along winding lines through the forest, and the player turns the camera now and then.
    let (mut jumps, mut last) = (0, Vec3::ZERO);
    for step in 0..60 * 180 {
        let angle = (step as f32 * 0.0021).sin() * 3.0 + step as f32 * 0.0007;
        let is_far = mover.feet.with_y(0.0).length() > 60.0;
        let home = -mover.feet.with_y(0.0).normalize_or_zero();
        let way = if is_far {
            home
        } else {
            Vec3::new(angle.sin(), 0.0, angle.cos())
        } * 6.0;
        mover.walk(&shot.solids, &mut nearby, way);
        let mut hero = standing(mover.feet);
        hero.velocity = mover.velocity;
        let input = FrameInput {
            orbit: match step % 700 {
                0..40 => Vec2::new(0.05, 0.03),
                300..330 => Vec2::new(-0.08, -0.05),
                _ => Vec2::ZERO,
            },
            ..FrameInput::default()
        };
        let eye = shot.step(&hero, &input).translation;
        assert!(is_free(&shot.solids, eye), "step {step}: {eye}");
        jumps += u32::from(step > 0 && eye.distance(last) > 0.8);
        last = eye;
    }
    assert!(jumps < 20, "{jumps} jumps in three minutes");
}

#[test]
fn it_moves_smoothly_over_steps_and_when_a_vine_is_let_go() {
    let mut hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    shot.rest(&hero, 1.0);
    // Up a step of 30 cm in no time.
    let before = shot.step(&hero, &FrameInput::default()).translation;
    hero.soles.y += 0.3;
    let after = shot.step(&hero, &FrameInput::default()).translation;
    assert!(after.y - before.y < 0.05, "{}", after.y - before.y);

    // On a vine, let go, and down on a platform.
    (hero.way, hero.is_on_ground) = (Way::Vine(0), false);
    let swing = |time: f32| Vec3::new(0.0, 3.0 - 2.0 * (time * 1.2).cos(), -5.0 * (time * 1.2).sin());
    let (mut last, mut speed) = (None::<Vec3>, None::<Vec3>);
    let mut roughest: f32 = 0.0;
    hero.soles = swing(0.0);
    shot.rig = Rig::behind(&shot.solids, &hero, &shot.tuning.follow);
    shot.rest(&hero, 2.0);
    for step in 0..150 {
        let time = step as f32 * STEP_SECONDS;
        if time > 1.0 && hero.soles.y < 0.1 {
            break;
        }
        if time < 1.0 {
            hero.velocity = (swing(time) - swing(time - STEP_SECONDS)) / STEP_SECONDS;
            hero.soles = swing(time);
        } else {
            hero.way = Way::Free;
            hero.velocity.y -= 14.0 * STEP_SECONDS;
            hero.soles += hero.velocity * STEP_SECONDS;
        }
        let eye = shot.step(&hero, &FrameInput::default()).translation;
        if let Some(last) = last {
            let now = (eye - last) / STEP_SECONDS;
            if let (Some(speed), true) = (speed, step > 5) {
                roughest = roughest.max((now - speed).length() / STEP_SECONDS);
            }
            speed = Some(now);
        }
        last = Some(eye);
    }
    assert!(roughest < 45.0, "{roughest} m/s2");
}

#[test]
fn on_a_vine_it_goes_farther_away() {
    let mut hero = standing(Vec3::Y * 9.0);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    let near = shot.rest(&hero, 2.0).translation.distance(hero.soles);
    (hero.way, hero.is_on_ground) = (Way::Vine(0), false);
    let far = shot.rest(&hero, 3.0).translation.distance(hero.soles);
    assert!(far > near + 1.0, "{near} and {far}");
}

#[test]
fn with_the_back_to_a_trunk_it_looks_from_beside_the_trunk() {
    let hero = standing(Vec3::ZERO);
    let solids = || plain(vec![trunk(0.2, 1.45, 1.0)], vec![]);
    // At once for a hero who appears there
    let eye = Shot::new(solids(), &hero)
        .step(&hero, &FrameInput::default())
        .translation;
    assert!(eye.distance(hero.soles) > 3.5, "{eye}");
    // And by turning around the trunk if the hero has come there
    let mut shot = Shot::new(solids(), &hero);
    shot.rig.yaw = 0.0;
    for _ in 0..240 {
        let eye = shot.step(&hero, &FrameInput::default()).translation;
        assert!(is_free(&shot.solids, eye), "{eye}");
    }
    let eye = shot.step(&hero, &FrameInput::default());
    assert!(eye.translation.distance(hero.soles) > 3.5, "{}", eye.translation);
    let still = shot.rest(&hero, 1.0);
    assert!(still.translation.distance(eye.translation) < 0.05, "it comes to rest");
}

/// On every platform the hero runs around the trunk in its middle.
#[test]
fn a_trunk_that_passes_by_does_not_move_it_and_one_that_stays_does() {
    let start = Vec3::X * -2.5;
    let mut hero = standing(start);
    let mut shot = Shot::new(plain(vec![trunk(0.0, 2.6, 0.9)], vec![]), &hero);
    shot.rest(&hero, 1.0);
    let is_seen = |shot: &Shot, hero: &Seen, eye: Vec3| {
        let chest = hero.soles + Vec3::Y * 1.3;
        shot.solids
            .cast(&mut Nearby::default(), chest, eye - chest, 0.0)
            .is_none()
    };
    hero.velocity = Vec3::X * 6.0;
    let (mut arm, mut hidden) = (None::<f32>, 0);
    for _ in 0..120 {
        hero.soles += hero.velocity * STEP_SECONDS;
        let eye = shot.step(&hero, &FrameInput::default()).translation;
        assert!(is_free(&shot.solids, eye), "{eye}");
        let now = eye.distance(hero.soles);
        assert!(
            arm.is_none_or(|arm| (now - arm).abs() < 0.1),
            "{arm:?} m and then {now} m"
        );
        arm = Some(now);
        hidden += u32::from(!is_seen(&shot, &hero, eye));
    }
    assert!((1..36).contains(&hidden), "hidden for {hidden} steps");
    // He stops behind the trunk.
    hero = standing(Vec3::ZERO);
    shot.rig.yaw = 0.0;
    let eye = shot.rest(&hero, 1.0).translation;
    assert!(is_seen(&shot, &hero, eye), "{eye}");
}

#[test]
fn in_a_niche_it_looks_from_above() {
    let niche = (0..7).map(|side| {
        let angle = (side as f32 / 6.0 - 0.5) * 4.0;
        trunk(angle.sin() * 1.5, angle.cos() * 1.5, 1.0)
    });
    let hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(niche.collect(), vec![]), &hero);
    shot.rig.yaw = 0.0;
    let eye = shot.rest(&hero, 3.0);
    assert!(is_free(&shot.solids, eye.translation), "{}", eye.translation);
    assert!(eye.translation.y > 3.0 && eye.forward().y < -0.6, "{eye:?}");
}

#[test]
fn under_a_platform_it_stays_under_it() {
    let floor = Floor {
        center: Vec3::Y * 4.0,
        radius: 5.0,
    };
    let hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![floor]), &hero);
    for _ in 0..40 {
        let input = FrameInput {
            orbit: Vec2::new(0.0, -0.05),
            ..FrameInput::default()
        };
        let eye = shot.step(&hero, &input).translation;
        assert!(eye.y < 3.5, "{eye}");
    }
}

#[test]
fn it_follows_at_once_a_hero_who_was_put_elsewhere() {
    let hero = standing(Vec3::ZERO);
    let rig = Rig::behind(&plain(vec![], vec![]), &hero, &tuning().follow);
    assert!(!rig.is_lost(&standing(Vec3::X)) && rig.is_lost(&standing(Vec3::X * 30.0)));
}

#[test]
fn the_flight_of_the_title_is_round_smooth_and_free() {
    let (realm, _) = course();
    let scenes = Scenes::new(&realm, &tuning().flight, &tuning().stand);
    assert_eq!(scenes.flight.collisions(&realm.solids, &mut Nearby::default()), 0);
    let mut last = scenes.flight.at(0.0);
    let mut turned = 0.0;
    for step in 1..4000 {
        let now = scenes.flight.at(step as f32 * 0.05);
        assert!(is_free(&realm.solids, now.translation), "{}", now.translation);
        assert!(now.translation.distance(last.translation) < 0.09, "no jump at {step}");
        assert!(now.rotation.angle_between(last.rotation) < 0.06, "no jerk at {step}");
        let place = |view: &Transform| {
            let away = view.translation - realm.places.start;
            away.x.atan2(away.z)
        };
        turned += (place(&now) - place(&last) + PI).rem_euclid(TAU) - PI;
        last = now;
    }
    assert!(turned.abs() > TAU, "all the way round");
}

/// Here the first circle leads close behind a ring of trunks.
#[test]
fn the_flight_of_the_title_takes_the_circle_with_the_clearest_view() {
    let ring = (0..12).map(|index| {
        let (sin, cos) = (index as f32 / 12.0 * TAU).sin_cos();
        trunk(11.5 * sin, 11.5 * cos, 0.6)
    });
    let solids = plain(ring.collect(), Vec::new());
    let tuning = &tuning().flight;
    let flight = scenes::Flight::around(&solids, Vec3::ZERO, tuning);
    let nearby = &mut Nearby::default();
    assert_eq!(flight.collisions(&solids, nearby), 0);
    let blind = flight.blind(&solids, nearby, tuning.free);
    assert!(blind < 10, "something in the way {blind} times");
}

#[test]
fn heroes_are_chosen_on_level_and_free_ground() {
    let (realm, _) = course();
    let stand = Scenes::new(&realm, &tuning().flight, &tuning().stand).stand;
    let (eye, ahead) = (stand.translation, stand.forward());
    let ground = realm.solids.ground(eye.x, eye.z);
    assert!((eye.y - ground - 1.4).abs() < 1e-3 && ahead.y.abs() < 1e-4);
    for step in 0..=12 {
        let place = eye + ahead * step as f32 * 0.5;
        assert!(is_free(&realm.solids, place), "{place}");
        assert!((realm.solids.ground(place.x, place.z) - ground).abs() < 0.36);
    }
}

#[test]
fn a_high_and_narrow_window_still_shows_the_forest_beside_the_hero() {
    let lens = tuning().lens;
    assert_eq!(angle_of_view(&lens, 16.0 / 9.0), lens.fov.to_radians());
    let narrow = angle_of_view(&lens, 0.8);
    let aside = 2.0 * ((narrow * 0.5).tan() * 0.8).atan();
    assert!(
        (aside.to_degrees() - lens.narrowest).abs() < 0.1,
        "{}",
        aside.to_degrees()
    );
}
