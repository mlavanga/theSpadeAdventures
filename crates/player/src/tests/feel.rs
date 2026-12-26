//! How it feels: nothing jerks, every press answers, nobody is stuck.

use super::*;

/// The model of the hero as it is shown.
fn shown(play: &mut Play) -> Vec3 {
    play.hero::<Transform>().translation
}

fn put(play: &mut Play, feet: Vec3, look: Vec3) {
    let world = play.0.world_mut();
    let mut bodies = world.query_filtered::<&mut Body, With<Hero>>();
    let mut body = bodies.single_mut(world).unwrap();
    body.teleport(feet + Vec3::Y * 0.05, 0.0);
    body.turn_to(look, 9.0);
    play.steps(20);
}

/// Flat ground with these trunks and roots, and the hero ten metres before its middle.
fn plain(trunks: Vec<Capsule>, vines: Vec<Vine>) -> Play {
    let realm = Realm {
        solids: Solids::new(80.0, 81, |_, _| 0.0, trunks, vec![]),
        places: Places {
            start: Vec3::Z * 10.0,
            ..default()
        },
    };
    Play::within(realm, Vines(vines), Difficulty::Medio)
}

/// Largest change of the speed up or down from one step to the next, in m/s.
fn roughest(heights: &[f32]) -> f32 {
    let changes = heights.windows(3).map(|three| three[2] - 2.0 * three[1] + three[0]);
    changes.map(f32::abs).fold(0.0, f32::max) * 60.0
}

/// The body of the rules gets onto roots and stones in one step. Nobody sees that, and nobody sees the feet sink into them.
#[test]
fn running_over_roots_and_stones_is_shown_without_a_jerk() {
    for (radius, middle, aside) in [(0.15, 0.1, 0.0), (0.3, 0.0, 0.0), (0.6, -0.27, 0.0), (0.45, -0.15, 0.5)] {
        let root = Capsule::new(
            Vec3::new(-6.0, middle, 0.0),
            Vec3::new(6.0, middle, 3.0 * aside),
            radius,
        );
        let mut play = plain(vec![root], vec![]);
        let (mut body, mut model) = (vec![], vec![]);
        for _ in 0..60 * 3 {
            // One step behind the body, as it is drawn
            let before = play.feet();
            play.step(Intent {
                go: Vec3::NEG_Z,
                ..default()
            });
            let place = shown(&mut play);
            let line = root.segment;
            let share = ((place.x - line.a.x) / (line.b.x - line.a.x)).clamp(0.0, 1.0);
            let beside = (place.z - line.a.lerp(line.b, share).z).abs();
            let top = middle + (radius * radius - beside * beside).max(0.0).sqrt();
            let solid = if beside < radius { top.max(0.0) } else { 0.0 };
            assert!(place.y > solid - 0.035, "{} m inside of what is solid", solid - place.y);
            assert!((place.y - before.y).abs() < 0.3, "far from the body");
            body.push(before.y);
            model.push(place.y);
        }
        assert!(play.feet().z < -5.0, "gets over it");
        let (body, model) = (roughest(&body), roughest(&model));
        println!("root of {radius} m: {body:.1} m/s for the body, {model:.1} m/s for the model");
        assert!(model < 2.1 && model < body, "{model} m/s, and {body} m/s for the body");
    }
}

/// A troll is as solid as a tree. The hero slides along it, stays where he runs straight at it, and gives way when it walks at him.
#[test]
fn nobody_runs_through_an_enemy() {
    let shape = ts_collision::Shape {
        radius: 0.75,
        height: 2.8,
        ..ts_collision::Shape::HERO
    };
    let troll = |play: &mut Play, feet: Vec3| {
        let enemy = Enemy {
            kind: ts_core::EnemyKind::TrollDiFango,
        };
        play.0.world_mut().spawn((enemy, Body::new(shape, feet, 0.0))).id()
    };
    let room = shape.radius + ts_collision::Shape::HERO.radius;
    for aside in [0.0, 0.05, 0.5] {
        let mut play = plain(vec![], vec![]);
        troll(&mut play, Vec3::X * aside);
        for _ in 0..60 * 4 {
            play.step(Intent {
                go: Vec3::NEG_Z,
                ..default()
            });
            let apart = flat(play.feet() - Vec3::X * aside).length();
            assert!(
                apart > room - 0.03,
                "{apart} m from the middle of a troll {aside} m aside"
            );
        }
        let has_passed = play.feet().z < -5.0;
        assert_eq!(has_passed, aside > 0.0, "{aside} m aside he ends at {}", play.feet());
    }
    let mut play = plain(vec![], vec![]);
    let feet = play.feet();
    let troll = troll(&mut play, feet + Vec3::Z * 4.0);
    for _ in 0..60 * 2 {
        let world = play.0.world_mut();
        let mut body = world.get_mut::<Body>(troll).unwrap();
        body.mover.feet.z -= 3.0 / 60.0;
        let at = body.mover.feet;
        play.steps(1);
        let apart = flat(play.feet() - at).length();
        assert!(apart > room - 0.15, "{apart} m from the middle of a troll that walks");
    }
    assert!(play.feet().z < feet.z - 2.0, "makes room: {}", play.feet());
}

/// The vine takes the weight: neither the body nor its speed jump when the hands close around it.
#[test]
fn a_grab_takes_the_speed_over() {
    for difficulty in Difficulty::ALL {
        let mut play = at_the_first_vine(*difficulty);
        play.enter();
        let (mut places, mut grabbed) = (vec![], 0);
        for step in 0..90 {
            play.steps(1);
            places.push(shown(&mut play));
            if grabbed == 0 && play.way() == Way::Vine(0) {
                grabbed = step;
            }
        }
        assert!(grabbed > 5, "a hold on the vine");
        let jerks = places
            .windows(3)
            .map(|three| (three[2] - 2.0 * three[1] + three[0]).length() * 60.0);
        let worst = jerks.skip(grabbed - 3).take(8).fold(0.0, f32::max);
        println!("{difficulty:?}: {worst:.2} m/s from one step to the next at the grab");
        assert!(worst < 1.6, "{difficulty:?}: {worst} m/s from one step to the next");
    }
}

/// `combat-2`: the hero rushes at an enemy, and the player wants to get away from there.
#[test]
fn a_dodge_during_a_rush_begins_as_soon_as_that_ends() {
    let mut play = plain(vec![], vec![]);
    play.0.world_mut().write_message(Dash {
        way: Vec3::NEG_Z * 3.0,
        seconds: 0.4,
    });
    play.steps(5);
    play.step(Intent {
        go: Vec3::X,
        dodge: true,
        ..default()
    });
    assert_ne!(
        play.hero::<Act>().deed,
        Some(Deed::Dodge),
        "not in the middle of the rush"
    );
    let waited = play.until("the dodge", 0.5, |play| play.hero::<Act>().deed == Some(Deed::Dodge));
    assert!((0.25..0.4).contains(&waited), "{waited} s");
    let from = play.feet();
    play.until("the end of the roll", 1.0, |play| play.way() == Way::Free);
    let way = play.feet() - from;
    assert!(way.x > 3.5 && way.z.abs() < 0.5, "to where the key showed: {way}");
    // Who wanted it long ago does not want it any longer.
    play.steps(60);
    play.0.world_mut().write_message(Dash {
        way: Vec3::NEG_Z * 6.0,
        seconds: 1.2,
    });
    play.steps(2);
    play.step(Intent {
        dodge: true,
        ..default()
    });
    for _ in 0..100 {
        play.steps(1);
        assert_ne!(play.hero::<Act>().deed, Some(Deed::Dodge));
    }
}

/// A glide over a root or a stone stands still as well when the player pauses in the middle of it.
#[test]
fn whoever_pauses_on_a_root_does_not_tremble() {
    let root = Capsule::new(Vec3::NEG_X * 6.0, Vec3::X * 6.0, 0.3);
    let mut glides = 0;
    for steps in 10..50 {
        let mut play = plain(vec![root], vec![]);
        put(&mut play, Vec3::Z * 3.0, Vec3::NEG_Z);
        for _ in 0..steps {
            play.step(Intent {
                go: Vec3::NEG_Z,
                ..default()
            });
        }
        play.0
            .insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f64(
                1.0 / 144.0,
            )));
        play.0.world_mut().resource_mut::<NextState<Phase>>().set(Phase::Paused);
        play.steps(4);
        let seen: Vec<Vec3> = (0..12)
            .map(|_| {
                play.steps(1);
                shown(&mut play)
            })
            .collect();
        assert!(
            seen.iter().all(|now| now.distance(seen[0]) < 1e-4),
            "trembles when he pauses after {steps} steps: {seen:.3?}"
        );
        glides += i32::from((seen[0].y - play.feet().y).abs() > 0.03);
    }
    assert!(glides > 2, "he has never glided");
}

/// `hero-5`: between a trunk and its root nobody gets on straight ahead. Whoever keeps the key pressed is led around.
#[test]
fn a_held_key_leads_out_of_the_pocket_between_a_trunk_and_its_root() {
    let trunk = Capsule::new(Vec3::Y * -2.0, Vec3::Y * 20.0, 1.2);
    for side in [1.0, -1.0] {
        let root = Capsule::new(Vec3::new(0.0, 1.1, 0.0), Vec3::new(1.3 * side, 0.4, 4.0), 0.45);
        let mut play = plain(vec![trunk, root], vec![]);
        put(&mut play, Vec3::new(-0.2 * side, 0.0, 6.0), Vec3::NEG_Z);
        let mut stood = 0;
        for _ in 0..60 * 4 {
            let before = play.feet();
            play.step(Intent {
                go: Vec3::new(0.12 * side, 0.0, -1.0),
                ..default()
            });
            stood += u32::from(flat(play.feet() - before).length() < 0.02);
        }
        let feet = play.feet();
        assert!(feet.z < -4.0, "still in the pocket at {feet}");
        assert!(stood < 45, "stood there for {stood} steps");
    }
}

/// Whoever is led around a trunk goes straight on as soon as nothing is in his way, and does not turn back to where he would have
/// come out behind it.
#[test]
fn a_held_key_leads_past_a_trunk_and_straight_on() {
    for radius in [0.6, 1.0, 1.6] {
        let trunk = Capsule::new(Vec3::Y * -2.0, Vec3::Y * 20.0, radius);
        let mut play = plain(vec![trunk], vec![]);
        put(&mut play, Vec3::new(0.02, 0.0, radius + 3.0), Vec3::NEG_Z);
        let (mut widest, mut slowest, mut is_past) = (0.0_f32, f32::MAX, false);
        let mut steps = 0;
        while play.feet().z > -radius - 3.0 {
            play.step(Intent {
                go: Vec3::NEG_Z,
                ..default()
            });
            let body = play.hero::<Body>().mover;
            widest = widest.max(body.feet.x.abs());
            // Once he is beside it
            is_past |= body.feet.z < 0.0;
            if is_past {
                slowest = slowest.min(flat(body.velocity).length());
            }
            steps += 1;
            assert!(steps < 240, "{radius} m: does not get past it, at {}", body.feet);
        }
        let (aside, seconds) = (play.feet().x.abs(), steps as f32 / 60.0);
        println!("{radius} m: past it after {seconds:.2} s, {aside:.2} m aside, never slower than {slowest:.1} m/s");
        assert!(
            aside > widest - 0.3,
            "{radius} m: comes back from {widest} to {aside} m"
        );
        assert!(slowest > 4.0, "{radius} m: only {slowest} m/s beside the trunk");
    }
}

/// `hero-6`: the forest may get other vines while somebody has one in his hands.
#[test]
fn vines_may_be_replaced_while_somebody_hangs_on_one() {
    let others = |play: &Play| {
        let mut vines = play.0.world().resource::<Vines>().clone();
        vines.0.reverse();
        vines
    };
    // On the vine, on the ladder and on the way to a vine
    let mut swings = at_the_first_vine(Difficulty::Medio);
    swings.enter();
    swings.until("a hold on the vine", 5.0, |play| play.way() == Way::Vine(0));
    swings.steps(30);
    let mut climbs = Play::new(Difficulty::Medio);
    climbs.click(climbs.vine(4).tip + Vec3::Y * 2.0);
    climbs.until("the ladder", 6.0, |play| matches!(play.way(), Way::Climb(..)));
    climbs.steps(40);
    let mut leaps = at_the_first_vine(Difficulty::Medio);
    leaps.click(leaps.floor(1) + Vec3::new(1.4, 0.0, 1.8));
    leaps.until("the leap", 3.0, |play| !play.is_on_ground());
    for (index, mut play) in [swings, climbs, leaps].into_iter().enumerate() {
        let (feet, speed) = (play.feet(), play.hero::<Body>().mover.velocity);
        let vines = if index == 0 { Vines::default() } else { others(&play) };
        play.0.insert_resource(vines);
        play.steps(1);
        assert_eq!(
            play.way(),
            Way::Free,
            "case {index}: holds what is not there any longer"
        );
        assert!(play.feet().distance(feet) < 0.3, "case {index}: is not thrown away");
        assert!(
            index > 0 || play.hero::<Body>().mover.velocity.distance(speed) < 1.0,
            "keeps the speed"
        );
        play.until("the ground", 6.0, |play| play.is_on_ground());
        play.steps(30);
        let feet = play.feet();
        for _ in 0..30 {
            play.step(Intent {
                go: Vec3::X,
                ..default()
            });
        }
        assert!(
            play.feet().distance(feet) > 1.0,
            "case {index}: does not answer any longer"
        );
    }
    // The same vine at the same place: he holds on to it.
    let mut play = at_the_first_vine(Difficulty::Medio);
    play.enter();
    play.until("a hold on the vine", 5.0, |play| play.way() == Way::Vine(0));
    let same = play.0.world().resource::<Vines>().clone();
    play.0.insert_resource(same);
    play.steps(5);
    assert_eq!(play.way(), Way::Vine(0));
}

/// `hero-7`: Enter at the upper end of the ladder would lead down again, and it has just led up.
#[test]
fn the_ladder_that_was_just_climbed_is_not_offered_at_once() {
    let mut play = Play::new(Difficulty::Medio);
    while play.action() != MainAction::Grab(4) {
        play.step(Intent {
            go: Vec3::NEG_Z,
            ..default()
        });
    }
    play.enter();
    play.until("the first platform", 12.0, |play| play.stands_on(0));
    for look in [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z] {
        let world = play.0.world_mut();
        let mut bodies = world.query_filtered::<&mut Body, With<Hero>>();
        bodies.single_mut(world).unwrap().turn_to(look, 9.0);
        play.steps(10);
        assert_ne!(play.action(), MainAction::Grab(4), "looking along {look}");
    }
    // As soon as he has been elsewhere it is one like any other.
    let ladder = flat(play.vine(4).tip);
    put(&mut play, Vec3::new(2.6, 10.0, -0.6), Vec3::Z);
    put(&mut play, ladder.with_y(10.0) + Vec3::X * 0.6, Vec3::NEG_X);
    assert_eq!(play.action(), MainAction::Grab(4), "at {}", play.feet());
}

/// `PX-04`: the pointer still rests on the ladder that was clicked, and now it shows its upper end. That is no new wish, and Enter does
/// not lead back down.
#[test]
fn a_pointer_that_rests_on_the_ladder_does_not_ask_for_the_way_back() {
    for up in [0.4, 1.2, 1.8] {
        let mut play = Play::new(Difficulty::Medio);
        play.climb_up();
        let ladder = play.vine(4).anchor.with_y(play.feet().y + up);
        for step in 0..90 {
            let pointer = Some(play.ray(ladder));
            let main = step % 30 == 29;
            play.step(Intent {
                pointer,
                main,
                ..default()
            });
            assert_ne!(play.action(), MainAction::Grab(4), "{step} steps after the climb");
        }
        play.steps(60);
        assert!(play.stands_on(0), "Enter leads to {}", play.feet());
    }
}

/// A new click on it is a new wish, from right beside it and from a few steps away.
#[test]
fn a_new_click_on_the_ladder_leads_down_again() {
    for aside in [0.0, 1.9] {
        let mut play = Play::new(Difficulty::Medio);
        play.climb_up();
        play.steps(60);
        if aside > 0.0 {
            // Still so near that the ladder counts as the one that he has just climbed
            let place = play.feet() + Vec3::X * aside;
            play.click(place);
            play.steps(60);
            assert!(play.feet().distance(place) < 0.1, "{}", play.feet());
        }
        let at = play.vine(4).anchor.with_y(play.feet().y + 1.2);
        play.click(at);
        let mut has_offered = play.action() == MainAction::Grab(4);
        play.until("the way down", 2.0, |play| {
            let pointer = Some(play.ray(at));
            play.step(Intent { pointer, ..default() });
            has_offered |= play.action() == MainAction::Grab(4);
            matches!(play.way(), Way::Climb(4, speed) if speed < 0.0)
        });
        assert!(has_offered, "from {aside} m beside it");
        play.until("the ground", 6.0, |play| play.is_on_ground());
        assert!(play.feet().y < 1.0, "{}", play.feet());
    }
}

/// Enter still means the enemy that was clicked, as long as the weapon reaches him, even when the pointer has left him.
#[test]
fn enter_still_strikes_at_the_enemy_that_was_clicked() {
    let mut play = at_the_first_vine(Difficulty::Medio);
    let rim = play.feet();
    let place = rim + Vec3::new(5.0, 0.0, -11.0);
    let enemy = play.0.world_mut().spawn((
        Enemy {
            kind: EnemyKind::ALL[0],
        },
        Body::new(ts_collision::Shape::HERO, place, 0.0),
        Life { now: 50.0, full: 50.0 },
    ));
    let enemy = enemy.id();
    play.click(place + Vec3::Y);
    play.0.world_mut().resource_mut::<Target>().0 = Some(enemy);
    let point = |play: &mut Play, at: Option<Vec3>| {
        let pointer = at.map(|at| play.ray(at));
        play.step(Intent { pointer, ..default() });
        play.step(Intent { pointer, ..default() });
        play.action()
    };
    let beside = place + Vec3::new(4.0, 6.0, 0.0);
    assert_eq!(point(&mut play, None), MainAction::Attack);
    assert_eq!(
        point(&mut play, Some(beside)),
        MainAction::Attack,
        "the pointer has left him"
    );
    let grip = play.vine(0).tip + Vec3::Y * 3.0;
    assert_eq!(
        point(&mut play, Some(grip)),
        MainAction::Grab(0),
        "the pointer rests on the vine"
    );
    // Not when he is out of reach, dead, or no longer the target
    let world = play.0.world_mut();
    world
        .get_mut::<Body>(enemy)
        .unwrap()
        .teleport(rim + Vec3::new(30.0, 0.0, -60.0), 0.0);
    assert_eq!(point(&mut play, None), MainAction::Grab(0), "out of reach");
    let world = play.0.world_mut();
    world.get_mut::<Body>(enemy).unwrap().teleport(place, 0.0);
    assert_eq!(point(&mut play, None), MainAction::Attack);
    play.0.world_mut().get_mut::<Life>(enemy).unwrap().now = 0.0;
    assert_eq!(point(&mut play, None), MainAction::Grab(0), "dead");
    play.0.world_mut().get_mut::<Life>(enemy).unwrap().now = 50.0;
    play.0.world_mut().resource_mut::<Target>().0 = None;
    assert_eq!(point(&mut play, None), MainAction::Grab(0), "no longer the target");
}

/// Four vines in a row must feel like flying: whoever keeps Enter pressed catches the next one without precision.
#[test]
fn a_held_enter_catches_every_vine_that_comes_within_reach() {
    for difficulty in Difficulty::ALL {
        let vines = (0..4).map(|index| Vine::new(Vec3::new(0.0, 22.0, -8.5 * index as f32), 12.0));
        let mut play = plain(vec![], vines.collect());
        play.0.world_mut().resource_mut::<Game>().0.difficulty = *difficulty;
        put(&mut play, Vec3::new(0.0, 0.0, 6.0), Vec3::NEG_Z);
        let start = play.vine(0).tip + Vec3::new(0.0, 0.8, 1.8);
        let world = play.0.world_mut();
        let mut bodies = world.query_filtered::<&mut Body, With<Hero>>();
        let mut body = bodies.single_mut(world).unwrap();
        body.teleport(start - Vec3::Y * 1.9, 0.0);
        body.mover.launch(Vec3::new(0.0, 1.0, -4.0));
        let held = |go: Vec3, main: bool| Intent {
            go,
            main,
            is_main_held: true,
            ..default()
        };
        play.step(held(Vec3::NEG_Z, false));
        for vine in 0..4 {
            let mut waited = 0;
            while play.way() != Way::Vine(vine) {
                play.step(held(Vec3::NEG_Z, false));
                waited += 1;
                assert!(
                    waited < 240 && play.feet().y > 2.0,
                    "{difficulty:?}: misses vine {vine} at {}",
                    play.feet()
                );
            }
            if vine == 3 {
                break;
            }
            // Lets go on the way up of a swing forwards
            for step in 0.. {
                play.step(held(Vec3::NEG_Z, false));
                let (tip, speed) = (play.vine(vine).tip, play.hero::<Body>().mover.velocity);
                let is_far = tip.z < play.vine(vine).anchor.z - 2.5;
                if is_far && speed.z < -3.0 && speed.y > 2.0 {
                    break;
                }
                assert!(step < 900, "{difficulty:?}: no swing");
            }
            play.step(held(Vec3::NEG_Z, true));
            assert_ne!(play.way(), Way::Vine(vine), "lets go");
        }
    }
}

/// `UI-7`: the time of play goes on every second, and with it where and how he is. Nothing else is touched for it.
#[test]
fn the_time_of_play_grows_every_second() {
    let mut play = Play::new(Difficulty::Facile);
    let feet = play.feet();
    let before = play.0.world().resource::<Game>().0.clone();
    let mut last = before.seconds_played;
    for _ in 0..5 {
        play.steps(60);
        let now = play.0.world().resource::<Game>().0.seconds_played;
        assert!((now - last - 1.0).abs() < 0.01, "from {last} to {now} in a second");
        last = now;
    }
    assert!(play.messages::<SaveNow>().is_empty(), "nothing is saved for it");
    let mut after = play.0.world().resource::<Game>().0.clone();
    let place = after.place.take().map(Vec3::from_array);
    assert!(
        place.is_some_and(|place| place.distance(feet) < 0.05),
        "{place:?} instead of {feet}"
    );
    after.seconds_played = before.seconds_played;
    assert_eq!(after, before);
    // Not during a pause
    play.0.world_mut().resource_mut::<NextState<Phase>>().set(Phase::Paused);
    play.steps(120);
    let paused = play.0.world().resource::<Game>().0.seconds_played;
    assert!(paused - last < 1.1, "{paused} after {last}");
}

/// A click from this eye through that place.
fn click_from(play: &mut Play, eye: Vec3, place: Vec3) {
    let pointer = Some(Ray3d::new(eye, Dir3::new(place - eye).unwrap()));
    play.step(Intent {
        pointer,
        click: true,
        ..default()
    });
}

/// The pointer is thicker than a point, but a click close beside the bark means what can be seen there.
#[test]
fn a_click_close_beside_a_trunk_means_what_lies_behind_it() {
    let trunk = Capsule::new(Vec3::Y * -2.0, Vec3::Y * 30.0, 1.0);
    for (aside, end) in [(1.015, -8.0), (0.98, 0.0)] {
        let mut play = plain(vec![trunk], vec![]);
        click_from(&mut play, Vec3::new(aside, 3.5, 14.0), Vec3::new(aside, 0.0, -8.0));
        play.steps(60 * 5);
        let feet = play.feet();
        assert!((feet.z - end).abs() < 1.5, "{aside} m beside its middle: at {feet}");
    }
}

/// A vine that swings between the camera and the hero is in the way of the view. Whoever clicks past it means what lies ahead.
#[test]
fn a_vine_behind_the_hero_does_not_catch_the_clicks_that_pass_it() {
    let vine = Vine::new(Vec3::new(0.25, 14.0, 13.0), 12.0);
    let eye = Vec3::new(0.0, 3.5, 16.0);
    let mut play = plain(vec![], vec![vine]);
    click_from(&mut play, eye, Vec3::ZERO);
    play.steps(60 * 3);
    assert!(play.feet().distance(Vec3::ZERO) < 0.3, "at {}", play.feet());
    // Whoever is right on it means it.
    let mut play = plain(vec![], vec![vine]);
    click_from(&mut play, eye, vine.tip + Vec3::Y);
    play.until("a hold on the vine", 5.0, |play| play.way() == Way::Vine(0));
    // Beside him, in front of the next platform: one that still sways and leads elsewhere
    for (aside, is_meant) in [(0.25, false), (0.0, true)] {
        let mut play = at_the_first_vine(Difficulty::Medio);
        let (feet, place) = (play.feet(), play.floor(1) + Vec3::new(1.4, 0.0, 1.8));
        let eye = feet + Vec3::new(1.5, 3.5, 5.0);
        let before = eye + (place - eye) * 0.35;
        let passing = Vine::new(before + Vec3::new(aside, 11.0, 0.0), 12.0);
        play.0.world_mut().resource_mut::<Vines>().0.push(passing);
        play.steps(1);
        click_from(&mut play, eye, place);
        if is_meant {
            play.until("a hold on the vine that he clicked", 8.0, |play| {
                play.way() == Way::Vine(5)
            });
        } else {
            play.until("the platform behind it", 12.0, |play| play.stands_on(1));
        }
    }
}

/// There and back again: the vine still sways from the last swing when he comes to the rim, and it is out of reach for a moment.
#[test]
fn he_waits_at_the_rim_for_a_vine_that_still_sways() {
    let mut waited = 0;
    for (push, late) in [
        (Vec3::NEG_Z, 0),
        (Vec3::NEG_Z, 60),
        (Vec3::Z, 100),
        (Vec3::X, 60),
        (Vec3::NEG_X, 30),
    ] {
        let mut play = at_the_first_vine(Difficulty::Medio);
        let mut ropes = play.0.world_mut().resource_mut::<crate::vines::Ropes>();
        ropes.all[0].take_hold(push * 8.0);
        ropes.release(0);
        play.steps(late);
        play.click(play.floor(1) + Vec3::new(1.4, 0.0, 1.8));
        play.steps(40);
        waited += u32::from(play.is_on_ground());
        play.until("the platform behind the swaying vine", 20.0, |play| play.stands_on(1));
    }
    assert!(waited > 0, "the vine was always within reach at once");
}

/// Whoever taps on a platform until the hero is there taps once more when he is. The picture has moved on, but not what he wants.
#[test]
fn taps_from_the_ladder_mean_the_same_place_until_he_stands_there() {
    const EYE: Vec3 = Vec3::new(1.5, 3.5, 3.0);
    for late in [5, 20, 40] {
        let mut play = Play::new(Difficulty::Medio);
        play.0.world_mut().spawn((MainCamera, Transform::default()));
        play.click(play.vine(4).tip + Vec3::Y * 2.0);
        play.until("the ladder", 6.0, |play| matches!(play.way(), Way::Climb(..)));
        play.steps(60);
        let place = play.floor(0) + Vec3::new(2.3, 0.0, -1.0);
        // From below the platform hides the place. Its lower side is what the pointer rests on.
        let direction = place - play.feet() - EYE;
        let tap = |play: &mut Play| {
            let ray = Ray3d::new(play.feet() + EYE, Dir3::new(direction).expect("a direction"));
            play.step(Intent {
                pointer: Some(ray),
                click: true,
                ..default()
            });
        };
        tap(&mut play);
        play.until("the platform", 8.0, |play| {
            play.steps(14);
            if !play.is_on_ground() {
                tap(play);
            }
            play.is_on_ground()
        });
        play.steps(late);
        tap(&mut play);
        play.steps(120);
        let feet = play.feet();
        assert!(
            feet.distance(place) < 0.3,
            "{late} steps after his arrival: at {feet} instead of {place}"
        );
    }
}

/// Two ways of the real forest on which one click once led nowhere: a vine hangs in front of the platform that was clicked, and a
/// ladder stands at its rim. The numbers are those of the forest, and the eye is where its camera was.
#[test]
fn one_click_leads_to_the_platform_behind_a_vine_and_behind_a_ladder() {
    struct Case {
        floors: [(Vec3, f32); 2],
        trunks: Vec<Capsule>,
        vines: Vec<Vine>,
        feet: Vec3,
        eye: Vec3,
        place: Vec3,
    }
    let capsule = |a: [f32; 3], b: [f32; 3], radius| Capsule::new(Vec3::from(a), Vec3::from(b), radius);
    let cases = [
        Case {
            floors: [(Vec3::new(1.48, 11.69, 22.38), 3.08), (Vec3::new(0.0, 11.31, 0.0), 7.4)],
            trunks: vec![
                capsule([1.48, -1.23, 22.37], [1.47, 15.96, 22.35], 0.98),
                capsule([0.0, 1.01, 0.0], [0.02, 22.71, 0.03], 4.33),
            ],
            vines: vec![
                Vine::new(Vec3::new(0.88, 25.06, 13.34), 12.56),
                Vine::ladder(Vec3::new(-3.68, 13.31, 4.79), 9.8),
                Vine::ladder(Vec3::new(3.26, 13.69, 22.14), 12.77),
            ],
            feet: Vec3::new(1.33, 11.7, 20.1),
            eye: Vec3::new(5.51, 14.79, 23.3),
            place: Vec3::new(-3.13, 11.34, 3.1),
        },
        Case {
            floors: [
                (Vec3::new(36.54, 10.39, 3.09), 2.99),
                (Vec3::new(20.44, 10.77, 1.46), 3.09),
            ],
            trunks: vec![
                capsule([36.54, -1.76, 3.09], [36.54, 13.67, 3.11], 1.1),
                capsule([20.44, -0.49, 1.46], [20.45, 13.2, 1.48], 0.97),
                capsule([32.96, 8.91, -1.62], [33.52, 15.76, -1.97], 0.14),
            ],
            vines: vec![
                Vine::new(Vec3::new(28.54, 22.85, 2.28), 11.27),
                Vine::ladder(Vec3::new(21.85, 12.77, 0.38), 12.27),
            ],
            feet: Vec3::new(34.37, 10.4, 2.87),
            eye: Vec3::new(38.79, 13.5, 0.03),
            place: Vec3::new(21.4, 10.8, 0.62),
        },
    ];
    for case in cases {
        for difficulty in Difficulty::ALL {
            let floors = case.floors.map(|(center, radius)| Floor { center, radius });
            let realm = Realm {
                solids: Solids::new(100.0, 101, |_, _| 0.0, case.trunks.clone(), floors.to_vec()),
                places: Places {
                    start: Vec3::new(40.0, 0.0, 40.0),
                    ..default()
                },
            };
            let mut play = Play::within(realm, Vines(case.vines.clone()), *difficulty);
            put(&mut play, case.feet, case.place - case.feet);
            let pointer = Some(Ray3d::new(case.eye, Dir3::new(case.place - case.eye).unwrap()));
            play.step(Intent {
                pointer,
                click: true,
                ..default()
            });
            let there = floors[1];
            play.until("the platform behind it", 12.0, |play| {
                let feet = play.feet();
                play.is_on_ground()
                    && (feet.y - there.center.y).abs() < 0.1
                    && flat(feet - there.center).length() < there.radius
            });
        }
    }
}

/// Of hundreds of vines only those are looked at that sway. None may be forgotten in the middle of its swing.
#[test]
fn a_vine_sways_on_when_nobody_holds_it_until_it_hangs_still() {
    let mut play = at_the_first_vine(Difficulty::Medio);
    let still = |play: &Play, index: usize| {
        let vine = play.vine(index);
        vine.tip == vine.anchor - Vec3::Y * vine.length
    };
    play.click(play.floor(1) + Vec3::new(1.4, 0.0, 1.8));
    play.until("the vine", 12.0, |play| play.way() == Way::Vine(0));
    play.until("the platform", 12.0, |play| play.stands_on(1));
    let tip = play.vine(0).tip;
    play.steps(20);
    assert!(play.vine(0).tip.distance(tip) > 0.1, "it goes on swinging");
    play.until("the vine hangs still", 60.0, |play| still(play, 0));
    // Somebody else moves one: it sways, too, and so does the one that takes the place of another.
    let mut vines = play.0.world_mut().resource_mut::<Vines>();
    vines.0[2].anchor += Vec3::X * 0.5;
    vines.0[2].tip = vines.0[2].anchor + Vec3::new(3.0, -4.0, 0.0);
    play.steps(2);
    assert!(!still(&play, 2));
    let tip = play.vine(2).tip;
    play.steps(20);
    assert!(play.vine(2).tip.distance(tip) > 0.1);
    play.until("the other one hangs still", 90.0, |play| still(play, 2));
}
