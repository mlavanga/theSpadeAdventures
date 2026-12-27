use std::f32::consts::{PI, TAU};

use ts_collision::{Capsule, Floor, Nearby, STEP_SECONDS, Shape, Solids, graze};
use ts_contracts::course;

use super::crowd::{View, over};
use super::*;

mod fight;
mod flight;
mod lord;
mod platform;
mod review;
mod talk;

/// Like the drone and the troll in `assets/data/enemies.ron`.
const DRONE: Shape = Shape {
    radius: 0.5,
    height: 1.0,
    ..Shape::HERO
};
const TROLL: Shape = Shape {
    radius: 0.75,
    height: 2.8,
    ..Shape::HERO
};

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
        wish: Vec3::ZERO,
        is_on_ground: true,
        way: Way::Free,
        is_over: false,
        lord: None,
        rival: None,
    }
}

struct Shot {
    rig: Rig,
    solids: Solids,
    tuning: Tuning,
    is_calm: bool,
}

impl Shot {
    fn new(solids: Solids, hero: &Seen) -> Self {
        let tuning = tuning();
        Self {
            rig: Rig::behind(&solids, hero, &tuning.follow),
            solids,
            tuning,
            is_calm: false,
        }
    }

    fn step(&mut self, hero: &Seen, input: &FrameInput) -> Transform {
        self.rig
            .step(&self.solids, hero, input, STEP_SECONDS, &self.tuning, self.is_calm)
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
    println!("{jumps} jumps in three minutes");
    assert!(jumps < 8, "{jumps} jumps in three minutes");
}

/// The body of the hero passes a platform from below, and the view goes on with him.
#[test]
fn it_rises_through_a_platform_with_the_hero() {
    let floor = Floor {
        center: Vec3::new(0.0, 8.0, -3.0),
        radius: 3.2,
    };
    let trunk = trunk(0.0, -3.0, 1.1);
    let mut hero = standing(Vec3::new(0.0, 0.0, -1.2));
    (hero.way, hero.is_on_ground) = (Way::Climb(0, 3.0), false);
    let mut shot = Shot::new(plain(vec![trunk], vec![floor]), &hero);
    shot.rest(&hero, 1.0);
    let mut places = vec![];
    for step in 0..60 * 4 {
        if hero.soles.y < 8.0 {
            hero.velocity = Vec3::Y * 3.0;
            hero.soles.y += 3.0 * STEP_SECONDS;
        } else {
            hero.velocity = Vec3::ZERO;
            (hero.way, hero.is_on_ground) = (Way::Free, true);
        }
        let eye = shot.step(&hero, &FrameInput::default()).translation;
        assert!(is_free(&shot.solids, eye), "step {step}: {eye}");
        places.push(eye);
    }
    let jerks = places
        .windows(3)
        .map(|three| (three[2] - 2.0 * three[1] + three[0]).length());
    let worst = jerks.fold(0.0, f32::max);
    assert!(worst < 0.04, "{worst} m from one step to the next");
}

/// One trunk hides the hero while another one comes to where the camera is.
#[test]
fn it_slides_past_a_trunk_that_stands_where_it_is() {
    for aside in [0.5, 0.2, -0.2, -0.5] {
        let start = Vec3::X * -5.0;
        let mut hero = standing(start);
        let mut shot = Shot::new(plain(vec![trunk(0.0, 2.0, 0.6), trunk(aside, 5.4, 0.5)], vec![]), &hero);
        shot.rest(&hero, 1.0);
        hero.velocity = Vec3::X * 6.0;
        let mut places = vec![];
        let mut hidden = 0;
        for _ in 0..110 {
            hero.soles += hero.velocity * STEP_SECONDS;
            let eye = shot.step(&hero, &FrameInput::default()).translation;
            assert!(is_free(&shot.solids, eye), "{eye}");
            let chest = hero.soles + Vec3::Y * 1.3;
            let hit = shot.solids.cast(&mut Nearby::default(), chest, eye - chest, 0.0);
            hidden += u32::from(hit.is_some());
            places.push(eye);
        }
        let jerks = places
            .windows(3)
            .map(|three| (three[2] - 2.0 * three[1] + three[0]).length());
        let worst = jerks.fold(0.0, f32::max);
        println!("{aside}: {worst:.2} m from one step to the next, hidden for {hidden} steps");
        assert!(worst < 0.3, "{aside}: {worst} m from one step to the next");
        assert!(hidden < 45, "{aside}: hidden for {hidden} steps");
    }
}

/// Runs through a dense forest between banks of earth. Where a trunk hides the hero for long, the camera shows him from beside it
/// and does not jump into his neck.
#[test]
fn it_never_jumps_into_the_neck_of_the_hero() {
    let spread = |index: i32, share: f32| (index as f32 * share).fract();
    let trunks = (0..260).map(|index| {
        let (x, z) = (spread(index, 0.754_878), spread(index, 0.569_840));
        trunk(x * 100.0 - 50.0, z * 100.0 - 50.0, 0.4 + spread(index, 0.618_034))
    });
    let height = |x: f32, z: f32| 1.6 * (x * 0.35).sin() * (z * 0.3).cos();
    let solids = Solids::new(120.0, 241, height, trunks.collect(), vec![]);
    let mut mover = ts_collision::Mover::at(ts_collision::Shape::HERO, Vec3::Y * 3.0);
    let (mut nearby, mut shot) = (Nearby::default(), Shot::new(solids, &standing(Vec3::Y * 3.0)));
    let (mut last, mut far, mut jumps, mut close) = (Vec3::ZERO, 5.5, 0, vec![]);
    for step in 0..60 * 1200 {
        let angle = (step as f32 * 0.0053).sin() * 2.5 + step as f32 * 0.0011;
        let home = -mover.feet.with_y(0.0);
        let way = if home.length() > 45.0 {
            home.normalize()
        } else {
            Vec3::new(angle.sin(), 0.0, angle.cos())
        };
        mover.walk(&shot.solids, &mut nearby, way * 6.0);
        let mut hero = standing(mover.feet);
        hero.velocity = mover.velocity;
        let eye = shot.step(&hero, &FrameInput::default()).translation;
        assert!(is_free(&shot.solids, eye), "step {step}: {eye}");
        let arm = eye.distance(mover.feet + Vec3::Y * shot.tuning.follow.height);
        let is_jump = step > 0 && eye.distance(last) > 0.8;
        jumps += u32::from(is_jump);
        if is_jump && arm < 1.8 {
            close.push((step, far, arm));
        }
        (last, far) = (eye, arm);
    }
    println!("{jumps} jumps in twenty minutes, into his neck: {close:.1?}");
    assert!(
        close.is_empty() && jumps < 12,
        "{jumps} jumps, into his neck: {close:.1?}"
    );
}

/// The player looks around slowly, close to trunks and farther away. The camera comes closer before one of them hides the hero.
#[test]
fn turned_by_hand_among_trunks_it_does_not_jump() {
    let trunks = [
        (2.6, 1.4, 0.9),
        (-3.4, 3.0, 0.6),
        (0.6, -4.2, 1.1),
        (-2.2, -2.6, 0.4),
        (6.5, -3.0, 1.3),
        (-7.5, -1.0, 1.0),
        (3.5, 7.8, 1.2),
    ];
    for zoom in [1.0, 2.0] {
        for rate in [0.3, 0.6, 1.0, 1.7, 2.5] {
            let hero = standing(Vec3::ZERO);
            let trunks = trunks.map(|(x, z, radius)| trunk(x, z, radius));
            let mut shot = Shot::new(plain(trunks.to_vec(), vec![]), &hero);
            let first = FrameInput { zoom, ..default() };
            let mut last = shot.step(&hero, &first).translation;
            let turn = FrameInput {
                orbit: Vec2::X * rate * STEP_SECONDS,
                ..default()
            };
            let (mut jumps, mut worst, mut hidden) = (0, 0.0_f32, 0);
            let steps = (2.0 * TAU / rate / STEP_SECONDS) as u32;
            for step in 0..steps {
                let eye = shot.step(&hero, &turn).translation;
                assert!(is_free(&shot.solids, eye), "{eye}");
                let chest = Vec3::Y * 1.3;
                let hit = shot.solids.cast(&mut Nearby::default(), chest, eye - chest, 0.0);
                hidden += u32::from(hit.is_some());
                if step > 60 {
                    jumps += u32::from(eye.distance(last) > 0.5);
                    worst = worst.max(eye.distance(last));
                }
                last = eye;
            }
            let hidden = 100.0 * hidden as f32 / steps as f32;
            let told = format!(
                "zoom {zoom}, {rate} rad/s: {jumps} jumps, {worst:.2} m at most, hidden {hidden:.0} % of the time"
            );
            println!("{told}");
            // Where one trunk follows upon the other, once in two turns is allowed.
            assert!(jumps < 2 && worst < 1.6, "{told}");
        }
    }
}

/// Speed on a vine is seen: the picture opens and shows where one goes. On foot it stays as it is.
#[test]
fn it_sees_more_and_looks_ahead_at_high_speed() {
    let mut hero = standing(Vec3::Y * 9.0);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    let follow = |shot: &mut Shot, hero: &mut Seen, seconds: f32| {
        for _ in 0..(seconds / STEP_SECONDS) as u32 {
            hero.soles += hero.velocity * STEP_SECONDS;
            shot.step(hero, &FrameInput::default());
        }
        shot.rig.rush
    };
    hero.velocity = Vec3::NEG_Z * 6.0;
    assert_eq!(follow(&mut shot, &mut hero, 1.0), 0.0, "on foot");
    (hero.way, hero.is_on_ground) = (Way::Vine(0), false);
    hero.velocity = Vec3::NEG_Z * 10.5;
    assert!(follow(&mut shot, &mut hero, 1.5) > 0.8, "at full speed");
    assert!(shot.rig.ahead.z < -1.0, "{}", shot.rig.ahead);
    hero.velocity = Vec3::NEG_Z * 1.0;
    assert!(follow(&mut shot, &mut hero, 1.5) < 0.05, "at the end of the swing");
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

/// `docs/workflow/b3/movement.md`, part 1: a troll between the two hides the hero completely. The camera rises or moves aside until the
/// hero is seen again.
#[test]
fn a_troll_does_not_hide_the_hero() {
    use bevy::state::app::StatesPlugin;
    use bevy::time::{TimePlugin, TimeUpdateStrategy};
    use ts_collision::{Shape, graze};
    use ts_contracts::{ContractsPlugin, Enemy, Places};
    /// As in `assets/data/enemies.ron`.
    const TROLL: Shape = Shape {
        radius: 0.75,
        height: 2.8,
        ..Shape::HERO
    };
    // Right behind the hero, and a little to either side. He stands still, or runs on with the troll at his heels.
    for (aside, speed) in [(0.0, 0.0), (0.3, 0.0), (-0.3, 0.0), (0.0, 3.6)] {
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
        let kind = ron::from_str("troll_di_fango").expect("an enemy");
        let world = app.world_mut();
        let hero = world
            .spawn((hero, Body::new(Shape::HERO, Vec3::ZERO, 0.0), Way::default()))
            .id();
        let troll = Vec3::new(aside, 0.0, 2.2);
        let troll = world.spawn((Enemy { kind }, Body::new(TROLL, troll, 0.0))).id();
        // One second for the camera to notice, and after that he has to be seen nearly all the time.
        let mut hidden = 0;
        for step in 0..60 * 4 {
            let world = app.world_mut();
            for body in [hero, troll] {
                let mut body = world.get_mut::<Body>(body).expect("just made");
                body.mover.velocity = Vec3::NEG_Z * speed;
                body.mover.feet += Vec3::NEG_Z * speed * STEP_SECONDS;
            }
            app.update();
            let world = app.world_mut();
            let eye = world
                .query_filtered::<&Transform, With<MainCamera>>()
                .single(world)
                .expect("one camera")
                .translation;
            let chest = world.get::<Transform>(hero).expect("just made").translation + Vec3::Y * 1.3;
            let troll = world.get::<Body>(troll).expect("just made").mover.core();
            let is_hidden = graze(troll, TROLL.radius, eye, chest - eye).is_some();
            hidden += u32::from(step >= 60 && is_hidden);
        }
        assert!(
            hidden < 18,
            "troll {aside} m aside, {speed} m/s: it hides the hero for {hidden} of 180 steps"
        );
    }
}

fn foe(shape: Shape, soles: Vec3) -> Foe {
    Foe {
        core: ts_collision::Mover::at(shape, soles).core(),
        radius: shape.radius,
        velocity: Vec3::ZERO,
    }
}

/// Whether one of the enemies is between the camera and the chest of the hero.
fn is_hidden(foes: &[Foe], hero: &Seen, eye: Vec3) -> bool {
    let chest = hero.soles + Vec3::Y * 1.3;
    let mut foes = foes.iter();
    foes.any(|foe| graze(foe.core, foe.radius, eye, chest - eye).is_some())
}

/// The largest change of speed from one step to the next, in metres per step.
fn jerk(places: &[Vec3]) -> f32 {
    let jerks = places
        .windows(3)
        .map(|three| (three[2] - 2.0 * three[1] + three[0]).length());
    jerks.fold(0.0, f32::max)
}

/// It looks over everybody who is in its way, and not higher than that. Nobody else matters.
#[test]
fn it_looks_just_over_the_enemies_in_its_way() {
    const ROOM: f32 = 0.2;
    const LEVEL: f32 = 0.3;
    let view = View {
        chest: Vec3::Y * 1.2,
        way: Vec3::Z,
        far: 5.5,
    };
    let needed = |foes: &[Foe]| over(foes, &view, LEVEL, ROOM, 0.35);
    let sees = |foes: &[Foe], pitch: f32| {
        let arm = Vec3::new(0.0, pitch.sin(), pitch.cos()) * view.far;
        let mut foes = foes.iter();
        foes.all(|foe| graze(foe.core, foe.radius + ROOM, view.chest, arm).is_none())
    };
    let troll = |x: f32, z: f32| foe(TROLL, Vec3::new(x, 0.0, z));
    let drone = |y: f32, z: f32| foe(DRONE, Vec3::new(0.0, y, z));
    // The last one flies over the head of the troll.
    let in_the_way = [
        vec![troll(0.0, 2.2)],
        vec![troll(0.6, 3.0)],
        vec![troll(0.0, 4.5), troll(0.3, 2.5)],
        vec![drone(1.4, 2.0)],
        vec![troll(0.0, 2.2), drone(3.0, 2.5)],
    ];
    for foes in in_the_way {
        let pitch = needed(&foes);
        assert!(pitch > LEVEL && sees(&foes, pitch + 0.01), "{pitch}: {foes:?}");
        assert!(!sees(&foes, pitch - 0.01), "{pitch} is more than enough: {foes:?}");
    }
    // Beside the view, in front of the hero, behind the camera and above the view
    for foe in [troll(1.1, 2.2), troll(0.0, -1.5), troll(0.0, 8.0), drone(4.0, 2.0)] {
        assert_eq!(needed(&[foe]), LEVEL, "{foe:?}");
    }
    let runs_past = Foe {
        velocity: Vec3::X * 5.0,
        ..troll(0.0, 2.2)
    };
    assert_eq!(needed(&[runs_past]), LEVEL);
}

/// It rises over a troll who walks up to the hero from behind, stays calm while he stands there, and comes down again.
#[test]
fn it_rises_over_a_troll_and_comes_down_again() {
    let hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![], vec![]), &hero);
    let before = shot.rest(&hero, 1.0).translation;
    let (mut far, mut hidden, mut places) = (9.4, 0, vec![]);
    for step in 0..60 * 12 {
        let speed = match step {
            0..120 => -3.6,
            120..300 => 0.0,
            _ => 3.6,
        };
        far += speed * STEP_SECONDS;
        let mut troll = foe(TROLL, Vec3::Z * far);
        troll.velocity = Vec3::Z * speed;
        shot.rig.foes = vec![troll];
        let eye = shot.step(&hero, &FrameInput::default()).translation;
        hidden += u32::from(is_hidden(&shot.rig.foes, &hero, eye));
        places.push(eye);
    }
    let (worst, still) = (jerk(&places), places[299].distance(places[270]));
    println!("{worst:.3} m from one step to the next, hidden for {hidden} steps, still to {still:.3} m");
    assert!(worst < 0.04, "{worst} m from one step to the next");
    assert!(hidden < 12, "hidden for {hidden} steps");
    assert!(still < 0.1, "it moves by {still} m while nothing happens");
    let after = places[719];
    assert!(after.distance(before) < 0.05, "{before} and {after}");
}

/// Nobody can look over a troll who stands at the back of the hero. The camera goes around him, on the shorter way.
#[test]
fn it_goes_around_a_troll_who_stands_too_close() {
    let hero = standing(Vec3::ZERO);
    for aside in [0.0, 0.25, -0.25] {
        let mut shot = Shot::new(plain(vec![], vec![]), &hero);
        shot.rest(&hero, 1.0);
        shot.rig.foes = vec![foe(TROLL, Vec3::new(aside, 0.0, 0.95))];
        let mut step = || shot.step(&hero, &FrameInput::default()).translation;
        let places: Vec<Vec3> = (0..180).map(|_| step()).collect();
        let late = places[60..].iter();
        let hidden = late.filter(|eye| is_hidden(&shot.rig.foes, &hero, **eye)).count();
        let (worst, yaw) = (jerk(&places), shot.rig.yaw);
        println!("{aside}: turned by {yaw:.2}, {worst:.3} m from one step to the next, hidden for {hidden} steps");
        assert!(hidden == 0, "{aside}: hidden for {hidden} steps after the first second");
        assert!(worst < 0.04, "{aside}: {worst} m from one step to the next");
        assert!((0.2..1.6).contains(&yaw.abs()) && yaw * aside <= 0.0, "{aside}: {yaw}");
    }
}

/// While it rises over a troll, a giant trunk beside it gets wider. It does not rise into the wood, where it would lose the hero and
/// jump to him in the end.
#[test]
fn it_rises_beside_a_giant_without_a_jump() {
    let hero = standing(Vec3::ZERO);
    let (mut worst, mut touched) = ((0.0, Vec3::ZERO), 0);
    for index in 0..80 {
        let (x, z) = (-5.0 + (index % 10) as f32 * 0.4, 2.0 + (index / 10) as f32 * 0.5);
        let foot = Vec3::new(x, 6.3, z);
        let giant = Capsule::new(foot, foot + Vec3::Y * 1.7, 3.1);
        let mut shot = Shot::new(plain(vec![giant], vec![]), &hero);
        let start = shot.rest(&hero, 1.0).translation;
        if start.distance(Vec3::Y * 1.5) < 5.4 {
            continue;
        }
        shot.rig.foes = vec![foe(TROLL, Vec3::new(0.7, 0.0, 1.5))];
        let mut places = vec![];
        for step in 0..180 {
            let eye = shot.step(&hero, &FrameInput::default()).translation;
            assert!(is_free(&shot.solids, eye), "{foot}, step {step}: {eye}");
            places.push(eye);
        }
        touched += u32::from(shot.rig.yaw.abs() > 0.02);
        if jerk(&places) > worst.0 {
            worst = (jerk(&places), foot);
        }
    }
    println!("{worst:.3?} from one step to the next, {touched} giants in its way");
    assert!(touched > 5, "{touched} giants in its way");
    assert!(worst.0 < 0.2, "{worst:.3?} from one step to the next");
}

/// Six enemies turn up anywhere, even in the hero and in the camera itself.
#[test]
fn whatever_the_enemies_do_it_keeps_its_place_behind_the_hero() {
    let spread = |index: usize, share: f64| (index as f64 * share).fract() as f32 * 2.0 - 1.0;
    let hero = standing(Vec3::ZERO);
    let mut shot = Shot::new(plain(vec![trunk(3.0, 3.0, 1.2)], vec![]), &hero);
    for step in 0..60 * 200 {
        if step % 20 == 0 {
            shot.rig.foes.clear();
            shot.rig.foes.extend((step..step + 6).map(|index| {
                let (x, z) = (spread(index, 0.754_877_666), spread(index, 0.569_840_291));
                // Every third one right where the hero is
                let far = if index % 3 == 0 { 0.0 } else { 6.5 };
                let shape = if index % 2 == 0 { TROLL } else { DRONE };
                let mut foe = foe(shape, Vec3::new(x * far, spread(index, 0.618_034) + 1.0, z * far));
                foe.velocity = Vec3::new(z, 0.0, x) * 8.0;
                foe
            }));
        }
        let eye = shot.step(&hero, &FrameInput::default());
        let (place, arm) = (eye.translation, eye.translation.distance(Vec3::Y * 1.5));
        assert!(eye.is_finite() && is_free(&shot.solids, place), "step {step}: {eye:?}");
        assert!((1.0..6.5).contains(&arm), "step {step}: {arm} m from the hero");
    }
}

/// The hero runs through a dense forest with two trolls at his heels.
#[test]
fn between_trolls_and_trunks_it_neither_jumps_nor_loses_him() {
    let spread = |index: i32, share: f32| (index as f32 * share).fract();
    let trunks = (0..200).map(|index| {
        let (x, z) = (spread(index, 0.754_878), spread(index, 0.569_840));
        trunk(x * 100.0 - 50.0, z * 100.0 - 50.0, 0.4 + spread(index, 0.618_034))
    });
    let solids = plain(trunks.collect(), vec![]);
    let mut mover = ts_collision::Mover::at(Shape::HERO, Vec3::Y);
    let (mut nearby, mut shot) = (Nearby::default(), Shot::new(solids, &standing(Vec3::Y)));
    let (mut path, mut last) = (vec![Vec3::Y; 2], Vec3::ZERO);
    let (mut hidden, mut jumps) = (0, 0);
    for step in 0..60 * 300 {
        let angle = (step as f32 * 0.0053).sin() * 2.5 + step as f32 * 0.0011;
        let home = -mover.feet.with_y(0.0);
        let way = if home.length() > 45.0 {
            home.normalize()
        } else {
            Vec3::new(angle.sin(), 0.0, angle.cos())
        };
        mover.walk(&shot.solids, &mut nearby, way * 5.0);
        let mut hero = standing(mover.feet);
        hero.velocity = mover.velocity;
        path.push(mover.feet);
        // They come after him on his own way.
        shot.rig.foes.clear();
        for late in [26, 50] {
            let now = (path.len() - 1).saturating_sub(late).max(1);
            let mut troll = foe(TROLL, path[now - 1]);
            troll.velocity = (path[now] - path[now - 1]) / STEP_SECONDS - hero.velocity;
            shot.rig.foes.push(troll);
        }
        let eye = shot.step(&hero, &FrameInput::default()).translation;
        assert!(is_free(&shot.solids, eye), "step {step}: {eye}");
        jumps += u32::from(step > 0 && eye.distance(last) > 0.8);
        hidden += u32::from(step > 60 && is_hidden(&shot.rig.foes, &hero, eye));
        last = eye;
    }
    let share = hidden as f32 / 18_000.0;
    println!(
        "{jumps} jumps in five minutes, the trolls hide him {:.1} % of the time",
        share * 100.0
    );
    assert!(jumps < 6, "{jumps} jumps in five minutes");
    assert!(share < 0.1, "the trolls hide him {:.0} % of the time", share * 100.0);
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
