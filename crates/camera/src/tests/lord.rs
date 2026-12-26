//! The fight with the lord of a zone: he is three times as high as the hero and as wide as a tree, and he comes from every side.

use ts_collision::Mover;

use super::*;

/// The three of them, as in `assets/data/enemies.ron`: radius, height, and how fast they walk.
const LORDS: [(&str, f32, f32, f32); 3] = [
    ("Mapinguari", 1.3, 4.6, 5.0),
    ("Colosso Disboscatore", 1.5, 5.2, 4.0),
    ("Re della Fangaia", 1.4, 4.8, 3.4),
];

const LORD: Shape = Shape {
    radius: 1.3,
    height: 4.6,
    ..Shape::HERO
};

/// A share between 0 and 1 that belongs to this number.
fn chance(index: usize, share: f64) -> f32 {
    (index as f64 * share + 0.31).fract() as f32
}

/// Level and round, with five broken giants in it and the forest around it.
fn arena() -> Solids {
    let pillars = (0..5).map(|index| {
        let (sin, cos) = (index as f32 / 5.0 * TAU).sin_cos();
        let foot = Vec3::new(10.0 * sin, -2.0, 10.0 * cos);
        Capsule::new(foot, foot + Vec3::Y * 6.8, 0.7)
    });
    let trees = (0..90).map(|index| {
        let (sin, cos) = (index as f32 * 2.399).sin_cos();
        let away = 20.0 + 26.0 * chance(index, 0.754_877_666);
        trunk(away * sin, away * cos, 0.5 + 0.8 * chance(index, 0.569_840_291))
    });
    plain(pillars.chain(trees).collect(), vec![])
}

/// What somebody who watches the fight writes down.
#[derive(Debug, Default)]
struct Told {
    steps: u32,
    /// Steps for which the lord hides the hero, and the most of them in a row
    hidden: u32,
    longest: u32,
    /// Steps for which the lord is in a wide picture
    seen: u32,
    jumps: u32,
    /// Fastest turn of the view in radians per second, without the jumps
    turn: f32,
    /// Mean distance to the hero
    away: f32,
}

/// The hero stands and strikes, circles around the lord, rolls past him and runs away from him, and the lord comes after him and leaps over him.
fn fight(lord: (&str, f32, f32, f32), hand: &dyn Fn(usize) -> Vec2, is_calm: bool) -> Told {
    fight_number(0, lord, hand, is_calm)
}

/// From here on [`chance`] says something else.
const OTHER: usize = 1777;

fn fight_number(number: usize, lord: (&str, f32, f32, f32), hand: &dyn Fn(usize) -> Vec2, is_calm: bool) -> Told {
    const SECONDS: usize = 240;
    let chance = |index: usize, share: f64| chance(index + number * OTHER, share);
    let (_, radius, height, speed) = lord;
    let shape = Shape {
        radius,
        height,
        ..Shape::HERO
    };
    let mut nearby = Nearby::default();
    let mut mover = Mover::at(Shape::HERO, Vec3::Z * 7.0);
    let mut shot = Shot::new(arena(), &standing(mover.feet));
    shot.is_calm = is_calm;
    let (mut own, mut leap) = (Vec3::ZERO, None::<(Vec3, Vec3, f32)>);
    let mut told = Told::default();
    let (mut last, mut row) = (None::<Transform>, 0);
    for step in 0..60 * SECONDS {
        let (deed, share) = (step / 96, (step % 96) as f32 / 96.0);
        let to_him = (own - mover.feet).with_y(0.0);
        let (far, ahead) = (to_him.length(), to_him.normalize_or(Vec3::NEG_Z));
        let around = Vec3::new(-ahead.z, 0.0, ahead.x);
        let closer = ahead * ((far - radius - 1.9) * 2.0).clamp(-3.0, 6.0);
        let mut way = match (chance(deed, 0.618_034) * 5.0) as u32 {
            0 => closer,
            1 => around * 5.0 + closer * 0.6,
            2 => around * -5.0 + closer * 0.6,
            // Past him, and around behind him
            3 if share < 0.45 => (ahead + around * 0.75).normalize() * 9.0,
            3 => closer,
            _ => ahead * -6.0,
        };
        // Nobody leaves the arena, and nobody walks through a lord.
        if mover.feet.with_y(0.0).length() > 16.0 {
            way = -mover.feet.with_y(0.0).normalize() * 6.0;
        }
        if far < radius + 0.4 {
            way -= ahead * 8.0;
        }
        mover.walk(&shot.solids, &mut nearby, way.clamp_length_max(9.0));
        let before = own;
        if let Some((from, to, gone)) = &mut leap {
            *gone += STEP_SECONDS / 0.9;
            own = from.lerp(*to, gone.min(1.0)) + Vec3::Y * 5.6 * *gone * (1.0 - *gone).max(0.0);
            if *gone >= 1.0 {
                (own.y, leap) = (0.0, None);
            }
        } else if step % 420 == 419 {
            // Over the hero, to the ground right behind him
            leap = Some((own, mover.feet.with_y(0.0) + ahead * -2.6, 0.0));
        } else if far > 3.0 && chance(step / 70, 0.754_877_666) > 0.35 {
            own += ahead * -speed * STEP_SECONDS;
        }
        let mut hero = standing(mover.feet);
        (hero.velocity, hero.wish) = (mover.velocity, way);
        shot.rig.foes.clear();
        let mut foe = foe(shape, own);
        let speed = (own - before) / STEP_SECONDS;
        foe.velocity = speed - hero.velocity;
        hero.lord = Some((own, speed));
        shot.rig.foes.push(foe);
        let input = FrameInput {
            orbit: hand(step),
            ..default()
        };
        let eye = shot.step(&hero, &input);
        assert!(is_free(&shot.solids, eye.translation), "step {step}: {eye:?}");
        if step < 60 {
            last = Some(eye);
            continue;
        }
        told.steps += 1;
        row = if is_hidden(&shot.rig.foes, &hero, eye.translation) {
            row + 1
        } else {
            0
        };
        told.hidden += u32::from(row > 0);
        told.longest = told.longest.max(row);
        let middle = eye.rotation.inverse() * (own + Vec3::Y * 0.5 * height - eye.translation);
        told.seen += u32::from(middle.z < 0.0 && middle.x.abs() < -middle.z * 0.98);
        told.away += eye.translation.distance(mover.feet + Vec3::Y * 1.5);
        let was = last.replace(eye).unwrap_or(eye);
        let is_jump = eye.translation.distance(was.translation) > 0.8;
        told.jumps += u32::from(is_jump);
        if !is_jump || is_calm {
            let turn = angle(eye.rotation, was.rotation) - input.orbit.length();
            told.turn = told.turn.max(turn / STEP_SECONDS);
        }
    }
    told.away /= told.steps as f32;
    told
}

/// Every four seconds the player turns the view by a good part of a circle, wherever that leads.
fn mouse(step: usize) -> Vec2 {
    let (turn, at) = (step / 240, step % 240);
    let far = 2.6 * chance(turn, 0.618_034) - 1.3;
    if at < 18 { Vec2::X * far / 18.0 } else { Vec2::ZERO }
}

impl Told {
    fn share(&self, steps: u32) -> f32 {
        100.0 * steps as f32 / self.steps as f32
    }

    fn say(&self, whose: &str) {
        println!(
            "{whose}: hidden {:.1} % of the time and {:.2} s at most, in the picture {:.0} %, {} jumps, turns by {:.1} rad/s, {:.1} m away",
            self.share(self.hidden),
            self.longest as f32 * STEP_SECONDS,
            self.share(self.seen),
            self.jumps,
            self.turn,
            self.away
        );
    }
}

/// Angle between two views. The one of the engine is too coarse for so small ones.
fn angle(one: Quat, other: Quat) -> f32 {
    2.0 * (one.inverse() * other).xyz().length().min(1.0).asin()
}

/// Before, one saw only fur, moss or mushrooms for 13 to 17 % of the time and for up to 2.2 seconds on end. A lord strikes every two seconds.
#[test]
fn a_lord_does_not_hide_the_hero_and_stays_in_the_picture() {
    for lord in LORDS {
        let told = fight(lord, &|_| Vec2::ZERO, false);
        told.say(lord.0);
        assert!(told.share(told.hidden) < 1.0, "{told:?}");
        assert!(told.longest <= 24, "0.4 seconds: {told:?}");
        assert!(told.share(told.seen) > 98.0 && told.jumps < 5, "{told:?}");
        // As strange as it is, the player may turn the view to where he sees less.
        let told = fight(lord, &mouse, false);
        told.say(&format!("{} and a mouse", lord.0));
        assert!(told.share(told.hidden) < 3.0, "{told:?}");
        assert!(told.longest <= 60, "a second: {told:?}");
        assert!(told.share(told.seen) > 95.0 && told.jumps < 5, "{told:?}");
    }
}

/// One fight says little: from one to the next this goes up and down by half a percent.
#[test]
fn on_average_a_lord_does_not_hide_the_hero_of_a_restless_player() {
    const FIGHTS: usize = 8;
    for lord in LORDS {
        let hidden = |number: usize| {
            let told = fight_number(number, lord, &|step| mouse(step + number * OTHER * 240), false);
            told.share(told.hidden) / FIGHTS as f32
        };
        let share: f32 = (0..FIGHTS).map(hidden).sum();
        println!(
            "{}, a mouse and {FIGHTS} fights: hidden {share:.2} % of the time",
            lord.0
        );
        assert!(share < 3.0, "{}: {share}", lord.0);
    }
}

/// The key leads where the camera looks. If that turned back to the lord, so would whoever runs away from him.
#[test]
fn whoever_turns_his_back_on_a_lord_gets_away_from_him() {
    let run = |way_of: &dyn Fn(Vec3, Vec3) -> Vec3, seconds: usize, turns: bool| {
        let (mut nearby, mut mover) = (Nearby::default(), Mover::at(Shape::HERO, Vec3::ZERO));
        let mut hero = standing(Vec3::ZERO);
        let mut shot = Shot::new(plain(vec![], vec![]), &hero);
        let (mut lord, shape) = (Vec3::NEG_Z * 5.0, LORD);
        let mut eye = shot.rest(&hero, 1.0);
        for step in 0..60 * seconds {
            let to_him = (lord - mover.feet).with_y(0.0);
            // He comes after him.
            let speed = to_him.normalize() * if to_him.length() > 3.0 { -4.5 } else { 0.0 };
            lord += speed * STEP_SECONDS;
            let way = way_of(eye.forward().with_y(0.0).normalize(), to_him.normalize());
            mover.walk(&shot.solids, &mut nearby, way * 6.0);
            hero = standing(mover.feet);
            (hero.velocity, hero.lord) = (mover.velocity, Some((lord, speed)));
            shot.rig.foes.clear();
            shot.rig.foes.push(Foe {
                velocity: speed - mover.velocity,
                ..foe(shape, lord)
            });
            // Half a turn in a third of a second
            let input = FrameInput {
                orbit: if turns && step < 20 {
                    Vec2::X * PI / 20.0
                } else {
                    Vec2::ZERO
                },
                ..default()
            };
            eye = shot.step(&hero, &input);
        }
        (mover.feet, lord, eye.forward().with_y(0.0).normalize())
    };
    // Turned round, and straight on
    let (feet, lord, _) = run(&|ahead, _| ahead, 5, true);
    assert!(feet.z > 22.0, "he only got to {feet}");
    assert!(feet.distance(lord) > 8.0, "{feet} {lord}");
    // The other key makes him step back with his eyes on the lord.
    let (feet, lord, ahead) = run(&|ahead, _| -ahead, 5, false);
    assert!(feet.z > 22.0, "he only got to {feet}");
    assert!(ahead.dot((lord - feet).with_y(0.0).normalize()) > 0.9, "{ahead}");
    // And a third one leads around him.
    let (feet, lord, ahead) = run(&|ahead, _| ahead.cross(Vec3::Y), 5, false);
    assert!(feet.distance(lord) < 9.0, "{feet} {lord}");
    assert!(ahead.dot((lord - feet).with_y(0.0).normalize()) > 0.8, "{ahead}");
}

/// Beyond the arena there are vines, and there he has to see where he flies.
#[test]
fn on_a_vine_the_camera_looks_ahead_and_not_back_to_the_lord() {
    let view = |lord: Option<(Vec3, Vec3)>| {
        let mut hero = standing(Vec3::Y * 9.0);
        let mut shot = Shot::new(plain(vec![], vec![]), &hero);
        shot.rest(&hero, 1.0);
        (hero.way, hero.is_on_ground) = (Way::Vine(0), false);
        (hero.velocity, hero.lord) = (Vec3::NEG_Z * 6.0, lord);
        let mut eye = Transform::IDENTITY;
        for _ in 0..180 {
            hero.soles += hero.velocity * STEP_SECONDS;
            eye = shot.step(&hero, &FrameInput::default());
        }
        (eye.translation - hero.soles, eye.rotation)
    };
    let (usual, chased) = (view(None), view(Some((Vec3::Z * 12.0, Vec3::ZERO))));
    let far = (usual.0.distance(chased.0), angle(usual.1, chased.1));
    assert!(far.0 < 0.05 && far.1 < 0.01, "{far:?}");
}

/// How far the camera is from the head of the hero.
fn away(shot: &Shot, eye: Transform, hero: &Seen) -> f32 {
    eye.translation
        .distance(hero.soles + Vec3::Y * shot.tuning.follow.height)
}

#[test]
fn the_camera_is_1_35_times_as_far_away_from_the_fight_with_a_lord_and_comes_back_softly() {
    let mut hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    let eye = shot.rest(&hero, 2.0);
    let usual = away(&shot, eye, &hero);
    for (lord, wanted) in [(Some((Vec3::NEG_Z * 9.0, Vec3::ZERO)), 1.35 * usual), (None, usual)] {
        hero.lord = lord;
        let places: Vec<Vec3> = (0..60 * 5)
            .map(|_| shot.step(&hero, &FrameInput::default()).translation)
            .collect();
        let ways: Vec<f32> = places.windows(2).map(|two| two[1].distance(two[0])).collect();
        let fastest = ways.iter().copied().fold(0.0, f32::max) / STEP_SECONDS;
        assert!(fastest < 2.5, "it does not leap: {fastest} m/s");
        assert!(jerk(&places) < 0.006, "{}", jerk(&places));
        let last = Transform::from_translation(places[places.len() - 1]);
        let now = away(&shot, last, &hero);
        assert!((now / wanted - 1.0).abs() < 0.01, "{now} instead of {wanted}");
        // Most of the way in a second, and not all of it at once.
        let early = away(&shot, Transform::from_translation(places[59]), &hero);
        let share = (early - wanted).abs() / (0.35 * usual);
        assert!((0.1..0.6).contains(&share), "{share} is left after a second");
    }
}

/// The same way at every number of pictures per second.
#[test]
fn a_fight_looks_the_same_at_30_and_at_144_pictures_per_second() {
    let after = |rate: u32, is_calm: bool| {
        let mut hero = standing(Vec3::ZERO);
        let mut shot = Shot::new(plain(vec![], vec![]), &hero);
        let mut eye = Transform::IDENTITY;
        for step in 0..3 * rate {
            let time = step as f32 / rate as f32;
            // He stands up before the hero, and a second later he is beside him.
            let aside = ((time - 1.0) * 2.0).clamp(0.0, 1.8);
            let place = Vec3::new(aside.sin(), 0.0, -aside.cos()) * 7.0;
            hero.lord = Some((place, Vec3::ZERO));
            let rest = FrameInput::default();
            eye = shot
                .rig
                .step(&shot.solids, &hero, &rest, 1.0 / rate as f32, &shot.tuning, is_calm);
        }
        eye
    };
    for is_calm in [false, true] {
        let usual = after(60, is_calm);
        for rate in [30, 45, 90, 120, 144] {
            let eye = after(rate, is_calm);
            let (far, turn) = (
                eye.translation.distance(usual.translation),
                angle(eye.rotation, usual.rotation),
            );
            assert!(far < 0.25 && turn < 0.035, "{rate}, calm {is_calm}: {far} m, {turn}");
        }
    }
}

// The calm view.

/// By itself it turns by 0.8 radians a second at most, whatever a lord does and wherever trunks stand.
#[test]
fn the_calm_view_never_turns_fast_by_itself() {
    for lord in LORDS {
        for (name, hand) in [
            ("", &(|_| Vec2::ZERO) as &dyn Fn(usize) -> Vec2),
            (" and a mouse", &mouse),
        ] {
            let told = fight(lord, hand, true);
            told.say(&format!("{}{name}, calm", lord.0));
            assert!(told.turn < 0.81, "{told:?}");
        }
    }
}

/// Seconds of a game in which the hero flies on a vine and is struck, or of the title: every place and every angle of view.
fn film(state: AppState, is_calm: bool) -> Vec<(Transform, f32)> {
    use bevy::state::app::StatesPlugin;
    use bevy::time::{TimePlugin, TimeUpdateStrategy};
    use ts_contracts::{ContractsPlugin, Options, Places};
    let mut app = App::new();
    app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin, CameraPlugin))
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .insert_resource(Realm {
            solids: plain(vec![], vec![]),
            places: Places::default(),
        });
    app.world_mut().resource_mut::<Options>().0.is_calm = is_calm;
    app.finish();
    app.cleanup();
    app.update();
    app.world_mut().resource_mut::<NextState<AppState>>().set(state);
    let hero = Hero {
        id: ron::from_str("ambra").expect("a hero"),
        held: 0,
    };
    let body = Body::new(Shape::HERO, Vec3::Y * 20.0, 0.0);
    let hero = app.world_mut().spawn((hero, body, Way::Vine(0))).id();
    let mut film = Vec::new();
    for step in 0..240 {
        let world = app.world_mut();
        let mut body = world.get_mut::<Body>(hero).expect("just made");
        body.mover.velocity = Vec3::NEG_Z * 10.5;
        body.mover.feet += Vec3::NEG_Z * 10.5 * STEP_SECONDS;
        if step % 60 == 30 {
            world.write_message(Shake(1.0));
        }
        app.update();
        let world = app.world_mut();
        let mut cameras = world.query_filtered::<(&Transform, &Projection), With<MainCamera>>();
        let (place, Projection::Perspective(lens)) = cameras.single(world).expect("one camera") else {
            panic!("it sees like an eye");
        };
        film.push((*place, lens.fov));
    }
    // Loading, and the moment in which the game begins
    film.split_off(5)
}

#[test]
fn the_calm_view_keeps_its_lens_does_not_shake_and_stands_still_in_the_title() {
    let turn = |film: &[(Transform, f32)]| {
        let turns = film
            .windows(2)
            .map(|two| angle(two[1].0.rotation, two[0].0.rotation) / STEP_SECONDS);
        turns.fold(0.0, f32::max)
    };
    let lens = |film: &[(Transform, f32)]| {
        let all = film.iter().map(|(_, fov)| fov.to_degrees());
        all.clone().fold(0.0, f32::max) - all.fold(180.0, f32::min)
    };
    let usual = film(AppState::InGame, false);
    assert!(
        lens(&usual) > 6.0 && turn(&usual) > 1.0,
        "{} {}",
        lens(&usual),
        turn(&usual)
    );
    let calm = film(AppState::InGame, true);
    assert_eq!(lens(&calm), 0.0);
    assert!(turn(&calm) < 0.05, "{}", turn(&calm));
    let far = |film: &[(Transform, f32)]| film[film.len() - 1].0.translation.distance(film[0].0.translation);
    assert!(far(&film(AppState::Title, false)) > 0.5);
    let calm = film(AppState::Title, true);
    assert_eq!((far(&calm), turn(&calm)), (0.0, 0.0));
}
