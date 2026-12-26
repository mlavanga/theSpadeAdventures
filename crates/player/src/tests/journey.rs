//! Journeys on the practice course: one word where to, and the hero gets there over ladders and vines. The real forest is in
//! `bins/thespade/tests/journey.rs`.

use ts_contracts::{Banner, Does, GoalAt, Hunted, Journey, Landmark, Person, SimSet, Travel};
use ts_core::PersonId;
use ts_traversal::tuning;

use super::chase::stand;
use super::*;
use crate::motion::{Mode, Motion, Paths};

/// What an enemy near by would tell in every step, as `ts_enemies` does.
#[derive(Resource, Default)]
struct Scare(Option<f32>);

fn on_course(difficulty: Difficulty) -> Play {
    let (realm, vines) = course();
    within(realm, vines, difficulty)
}

fn within(realm: Realm, vines: Vines, difficulty: Difficulty) -> Play {
    let mut play = Play::within(realm, vines, difficulty);
    play.0.init_resource::<Scare>();
    let scare = |mut hunted: ResMut<Hunted>, scare: Res<Scare>| hunted.0 = scare.0;
    play.0.add_systems(FixedUpdate, scare.in_set(SimSet::Intent));
    play
}

fn send(play: &mut Play, to: Vec3) {
    play.0.world_mut().write_message(Travel(to));
    play.steps(1);
}

/// A click right on a place, from above, where no trunk hides it.
fn tap(at: Vec3) -> Intent {
    Intent {
        pointer: Some(Ray3d::new(at + Vec3::Y * 3.0, Dir3::NEG_Y)),
        click: true,
        is_held: true,
        ..default()
    }
}

fn journey(play: &Play) -> Journey {
    play.0.world().resource::<Journey>().clone()
}

fn is_away(play: &Play) -> bool {
    journey(play).to.is_some()
}

fn banners(play: &mut Play) -> Vec<&'static str> {
    play.messages::<Banner>().iter().map(|banner| banner.text).collect()
}

/// Lets some steps pass. Returns in how many of them he was on a journey, and what was told. Two steps later nobody could ask for that.
fn watch(play: &mut Play, steps: u32) -> (u32, Vec<&'static str>) {
    let (mut away, mut told) = (0, Vec::new());
    for _ in 0..steps {
        play.steps(1);
        away += u32::from(is_away(play));
        told.extend(banners(play));
    }
    (away, told)
}

/// Lets him go until he is there: nobody gets hurt on the way, and there is nothing to tell. Returns the vines that he has had in his hands,
/// in their order.
fn go(play: &mut Play) -> Vec<usize> {
    let mut vines = Vec::new();
    for _ in 0..60 * 90 {
        let strikes = play.messages::<Strike>();
        assert!(strikes.is_empty(), "falls at {}: {strikes:?}", play.feet());
        assert!(banners(play).is_empty(), "stopped at {}", play.feet());
        if let Way::Vine(vine) | Way::Climb(vine, _) = play.way()
            && vines.last() != Some(&vine)
        {
            vines.push(vine);
        }
        if !is_away(play) {
            return vines;
        }
        play.steps(1);
    }
    panic!("never arrives, at {} {:?}", play.feet(), play.way());
}

#[test]
fn one_word_leads_up_the_ladder_and_over_every_vine_and_back() {
    for difficulty in Difficulty::ALL {
        let mut play = on_course(*difficulty);
        let (start, seed) = (play.feet(), play.0.world().resource::<Realm>().places.seeds[0]);
        send(&mut play, seed);
        assert_eq!(go(&mut play), [4, 0, 1, 2, 3], "{difficulty:?}");
        assert!(play.stands_on(4) && play.feet().distance(seed) < 1.0, "{}", play.feet());
        send(&mut play, start);
        assert_eq!(go(&mut play), [3, 2, 1, 0, 4], "{difficulty:?}");
        assert!(play.feet().distance(start) < 1.0, "{}", play.feet());
    }
}

#[test]
fn everybody_hears_of_the_journey_in_its_first_step_and_how_it_goes() {
    let mut play = on_course(Difficulty::Medio);
    let to = play.floor(2) + Vec3::Z * 2.2;
    let start = play.feet();
    send(&mut play, to);
    assert_eq!(journey(&play).to, Some(to));
    play.steps(5);
    assert!(play.feet().distance(start) > 0.1, "sets out at once");
    let mut last = f32::MAX;
    while is_away(&play) {
        let now = journey(&play);
        if !now.is_looking {
            assert!(now.metres < last + 3.0, "{} m after {last} m", now.metres);
            assert!(!now.route.is_empty());
            assert!(now.route.last().is_some_and(|end| end.distance(to) < 0.5), "{now:?}");
            last = now.metres;
        }
        play.steps(1);
    }
    assert!(last < 3.0, "{last} m were left");
    let now = journey(&play);
    assert!(now.route.is_empty() && now.metres == 0.0 && !now.is_looking);
    // The game is over in the middle of the next one.
    let start = play.floor(0);
    send(&mut play, start);
    assert!(is_away(&play));
    let world = play.0.world_mut();
    world.resource_mut::<NextState<AppState>>().set(AppState::MainMenu);
    play.steps(2);
    assert!(!is_away(&play));
}

/// How a journey begins: with a word from the map, the compass or the key, or with a click in the picture. What ends it is the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    Word,
    Click,
}

const BOTH: [By; 2] = [By::Word, By::Click];

/// On the way to the last platform, as soon as he is there: on the ground, on the ladder, on a platform, on a vine, in the air.
fn on_the_way(by: By, what: &str, is_there: impl Fn(&mut Play) -> bool) -> Play {
    let mut play = on_course(Difficulty::Medio);
    play.0.world_mut().spawn((MainCamera, Transform::default()));
    let to = play.floor(4) + Vec3::Z * 2.2;
    match by {
        By::Word => send(&mut play, to),
        By::Click => play.step(tap(to)),
    }
    play.until(what, 40.0, |play| is_there(play));
    assert!(is_away(&play), "{by:?} to {what}");
    play
}

fn mode(play: &mut Play) -> Mode {
    let world = play.0.world_mut();
    world.query::<&Motion>().single(world).expect("there is one hero").mode
}

type Moment = (&'static str, fn(&mut Play) -> bool);

const MOMENTS: [Moment; 6] = [
    ("the ground", |play| play.is_on_ground() && play.feet().z < 7.0),
    ("the ladder", |play| {
        matches!(play.way(), Way::Climb(..)) && play.feet().y > 4.0
    }),
    ("the second platform", |play| play.stands_on(1)),
    ("the second vine", |play| {
        play.way() == Way::Vine(1) && play.feet().z < play.vine(1).anchor.z
    }),
    ("the leap to the second vine", |play| {
        matches!(mode(play), Mode::Flight { vine: Some(1), .. })
    }),
    ("the flight from it", |play| {
        matches!(mode(play), Mode::Flight { vine: None, .. }) && play.feet().z < play.vine(1).anchor.z
    }),
];

/// Every moment of a journey, however it has begun.
fn everywhere() -> impl Iterator<Item = (By, Moment)> {
    BOTH.into_iter().flat_map(|by| MOMENTS.map(|moment| (by, moment)))
}

/// His journey is over for good: he stands still where he is or, if it ended on a vine, on a ladder or in a leap, on the next platform. Nobody
/// wants to be left hanging. He goes nowhere by himself any longer, and nothing more is told.
fn is_over(play: &mut Play, title: &str) {
    let nothing = (0, vec![]);
    let (from, was_on_ground) = (play.feet(), play.is_on_ground());
    assert!(!is_away(play), "{title}: still on his way");
    let has_landed = (0..60 * 12).any(|_| {
        assert_eq!(watch(play, 1), nothing, "{title}, before he has ground under his feet");
        play.is_on_ground()
    });
    assert!(has_landed, "{title}: left hanging at {}", play.feet());
    assert_eq!(watch(play, 60), nothing, "{title}");
    let feet = play.feet();
    assert_eq!(watch(play, 120), nothing, "{title}, from {feet}");
    assert!(play.feet().distance(feet) < 0.01, "{title}: goes on to {}", play.feet());
    if was_on_ground {
        assert!(feet.distance(from) < 1.0, "{title}: went on from {from} to {feet}");
    } else {
        assert!(feet.y > 9.0, "{title}: at {feet}");
    }
}

#[test]
fn an_enemy_who_knows_of_him_ends_the_journey_in_the_same_step() {
    let alone = tuning().journey.alone;
    for (by, (what, is_there)) in everywhere() {
        let title = format!("{by:?}, {what}");
        let mut play = on_the_way(by, what, is_there);
        // Farther away he does not matter.
        play.0.insert_resource(Scare(Some(alone + 0.5)));
        play.steps(1);
        assert!(is_away(&play), "{title}");
        play.0.insert_resource(Scare(Some(alone - 0.5)));
        play.steps(1);
        assert!(!is_away(&play), "{title}");
        assert_eq!(banners(&mut play), ["viaggio-interrotto"], "{title}");
        is_over(&mut play, &title);
        let feet = play.feet();
        // As long as he is there, the hero does not leave either.
        let to = play.floor(0) + Vec3::X * 2.0;
        send(&mut play, to);
        assert!(!is_away(&play), "{title}");
        assert_eq!(banners(&mut play), ["viaggio-interrotto"], "{title}");
        play.steps(30);
        assert!(play.feet().distance(feet) < 0.1, "{title}");
        play.0.insert_resource(Scare(None));
        send(&mut play, to);
        assert!(is_away(&play), "{title}");
    }
}

/// He runs on, as after every other click, but not on a journey, and there is nothing to tell.
#[test]
fn a_click_on_the_ground_still_counts_when_an_enemy_comes() {
    let mut play = after_a_far_click();
    let (feet, alone) = (play.feet(), tuning().journey.alone);
    play.0.insert_resource(Scare(Some(alone - 0.5)));
    play.steps(1);
    assert!(!is_away(&play) && banners(&mut play).is_empty());
    assert_eq!(watch(&mut play, 60), (0, vec![]));
    assert!(flat(play.feet() - feet).length() > 3.0, "stands at {}", play.feet());
}

/// He is hurt, by somebody or by a fall. Whoever strikes from farther away than an enemy ends a journey by being there ends it by that, too.
fn wound(play: &mut Play, by: Option<Entity>, push: Vec3) {
    let world = play.0.world_mut();
    let to = world.query_filtered::<Entity, With<Hero>>().single(world).unwrap();
    let strike = Strike {
        to,
        by,
        damage: 5.0,
        harm: Harm::Blunt,
        at: Vec3::ZERO,
        push,
        stun: 0.0,
    };
    world.write_message(Wound {
        strike,
        lost: 5.0,
        is_critical: false,
    });
    play.steps(1);
}

#[test]
fn a_blow_ends_the_journey_too() {
    for (by, (what, is_there)) in everywhere() {
        for (who, metres, told) in [
            (Some(Entity::PLACEHOLDER), None, &["viaggio-interrotto"][..]),
            (Some(Entity::PLACEHOLDER), Some(25.0), &["viaggio-interrotto"]),
            // An enemy who comes near and strikes in the same step
            (Some(Entity::PLACEHOLDER), Some(9.0), &["viaggio-interrotto"]),
            // By a fall: he sees himself what has happened.
            (None, None, &[]),
        ] {
            let title = format!("{by:?}, {what}, by {who:?} at {metres:?}");
            let mut play = on_the_way(by, what, is_there);
            play.0.insert_resource(Scare(metres));
            wound(&mut play, who, Vec3::ZERO);
            assert!(!is_away(&play), "{title}: still on his way");
            assert_eq!(banners(&mut play), told, "{title}");
            is_over(&mut play, &title);
        }
    }
}

#[test]
fn every_own_key_and_every_click_takes_over_at_once() {
    // On the platform where he is, or on the ground close by
    let click = |play: &mut Play| {
        let place = play.feet().with_y(0.0) + Vec3::new(4.0, 0.0, 3.0);
        Intent {
            pointer: Some(play.ray(place)),
            click: true,
            ..default()
        }
    };
    let wishes: [(&str, fn(&mut Play) -> Intent); 7] = [
        ("a key", |_| Intent {
            go: Vec3::Z,
            ..default()
        }),
        ("a click", click),
        ("Enter", |_| Intent {
            main: true,
            ..default()
        }),
        ("a roll", |_| Intent {
            dodge: true,
            ..default()
        }),
        ("a power", |_| Intent {
            powers: [true, false],
            ..default()
        }),
        ("the other power", |_| Intent {
            powers: [false, true],
            ..default()
        }),
        ("the key for it", |_| Intent {
            travel: true,
            ..default()
        }),
    ];
    for (by, (what, is_there)) in everywhere() {
        for (number, (name, wish)) in wishes.into_iter().enumerate() {
            let title = format!("{by:?}, {name} on {what}");
            let mut play = on_the_way(by, what, is_there);
            if number == 0 {
                // These lead nowhere.
                let (weapon, heal) = (Some(1), true);
                play.step(Intent { weapon, ..default() });
                play.step(Intent { heal, ..default() });
                assert!(is_away(&play), "{by:?}, another weapon and a sip on {what}");
            }
            let intent = wish(&mut play);
            play.step(intent);
            assert!(!is_away(&play), "{title}");
            assert!(banners(&mut play).is_empty(), "{title}: he knows why");
            assert_eq!(watch(&mut play, 60 * 6), (0, vec![]), "{title}: sets out again");
            assert!(play.feet().z > -40.0, "{title}: goes on to {}", play.feet());
        }
    }
    // Where the key leads, he goes in the same step.
    for by in BOTH {
        let mut play = on_the_way(by, "the ground", MOMENTS[0].1);
        let before = play.hero::<Body>().mover.velocity.z;
        assert!(before < -5.0);
        for _ in 0..18 {
            play.step(Intent {
                go: Vec3::Z,
                ..default()
            });
        }
        assert!(play.hero::<Body>().mover.velocity.z > 5.0);
    }
}

/// The course with one more platform, to which nothing leads.
fn with_a_lonely_platform(difficulty: Difficulty) -> (Play, Vec3) {
    let (mut realm, vines) = course();
    let lonely = Floor {
        center: Vec3::new(40.0, 10.0, -10.0),
        radius: 3.0,
    };
    let floors: Vec<Floor> = realm.solids.floors().iter().copied().chain([lonely]).collect();
    let trunks = realm.solids.capsules().to_vec();
    realm.solids = Solids::new(160.0, 161, |x, z| realm.solids.ground(x, z), trunks, floors);
    (within(realm, vines, difficulty), lonely.center)
}

/// Before the far map knows that nobody gets there, it has looked at the whole forest. Until then he is on his way, and that is what is told.
#[test]
fn whoever_cannot_get_there_sets_out_at_once_and_hears_it_when_it_is_certain() {
    let (mut play, lonely) = with_a_lonely_platform(Difficulty::Facile);
    let feet = play.feet();
    send(&mut play, lonely);
    assert!(is_away(&play) && journey(&play).is_looking);
    play.steps(30);
    assert!(play.feet().distance(feet) > 2.0, "stands at {}", play.feet());
    let mut told = Vec::new();
    for _ in 0..60 * 30 {
        play.steps(1);
        told.extend(banners(&mut play));
        if !is_away(&play) {
            break;
        }
    }
    assert_eq!(told, ["viaggio-fermo"]);
    play.steps(30);
    let feet = play.feet();
    play.steps(60);
    assert!(play.feet().distance(feet) < 0.01, "stands still");
}

/// He has something in his hands or nothing under his feet: the way begins with that.
#[test]
fn a_journey_begins_on_a_vine_on_a_ladder_and_in_the_air() {
    // On the vine, forwards and back
    for (goal, vines) in [(3, vec![1, 2]), (0, vec![1, 0]), (1, vec![1]), (2, vec![1])] {
        let mut play = on_the_way(By::Word, "the second vine", MOMENTS[3].1);
        // Somebody hangs there and wants nothing.
        play.step(Intent {
            go: Vec3::NEG_Z,
            ..default()
        });
        play.steps(90);
        assert_eq!(play.way(), Way::Vine(1));
        let to = play.floor(goal) + Vec3::X * 2.0;
        send(&mut play, to);
        assert_eq!(go(&mut play), vines, "from the vine to platform {goal}");
        assert!(play.stands_on(goal));
    }
    // On the ladder, up and down
    for (to, vines) in [
        (course().0.solids.floors()[1].center + Vec3::X * 2.0, vec![4, 0]),
        (Vec3::new(20.0, 0.0, 20.0), vec![4]),
    ] {
        for up in [1.0, -1.0] {
            let mut play = on_the_way(By::Word, "the ladder", MOMENTS[1].1);
            play.step(Intent {
                go: Vec3::NEG_Z * up,
                ..default()
            });
            play.steps(3);
            assert!(!is_away(&play));
            send(&mut play, to);
            assert_eq!(go(&mut play), vines, "from the ladder to {to}");
            assert!(flat(play.feet() - to).length() < 1.0, "{} instead of {to}", play.feet());
        }
    }
    // In the air: he comes down first.
    let mut play = on_course(Difficulty::Medio);
    let to = play.floor(0) + Vec3::X * 2.0;
    let world = play.0.world_mut();
    let mut bodies = world.query_filtered::<&mut Body, With<Hero>>();
    bodies
        .single_mut(world)
        .unwrap()
        .teleport(Vec3::new(0.0, 5.0, 12.0), 0.0);
    send(&mut play, to);
    assert!(is_away(&play) && !play.is_on_ground());
    assert_eq!(go(&mut play), [4]);
    assert!(play.stands_on(0));
}

/// A click in the picture is enough where one search on foot does not reach: far away, and behind more than one vine.
#[test]
fn a_far_click_is_enough_however_slow_it_is() {
    let far = Vec3::new(-20.0, 0.0, -38.0);
    for steps in [1, 18, 28] {
        for (at, is_up) in [
            (course().0.solids.floors()[2].center + Vec3::X * 2.4, true),
            (far, false),
        ] {
            let mut play = on_course(Difficulty::Facile);
            play.0.world_mut().spawn((MainCamera, Transform::default()));
            for step in 0..steps {
                play.step(Intent {
                    pointer: Some(Ray3d::new(at + Vec3::Y * 3.0, Dir3::NEG_Y)),
                    click: step == 0,
                    is_held: true,
                    ..default()
                });
            }
            play.steps(2);
            assert!(is_away(&play), "after {steps} steps to {at}");
            go(&mut play);
            play.steps(60);
            assert!(
                flat(play.feet() - at).length() < 0.6,
                "at {} instead of {at}",
                play.feet()
            );
            assert_eq!(play.feet().y > 5.0, is_up);
        }
    }
    // Here he sees the whole way himself.
    let mut play = on_course(Difficulty::Facile);
    play.click(Vec3::new(3.0, 0.0, -20.0));
    play.steps(2);
    assert!(!is_away(&play));
    // Whoever is hunted does not go a way that he does not see, but he runs.
    let mut play = on_course(Difficulty::Facile);
    play.0.insert_resource(Scare(Some(9.0)));
    play.click(far);
    play.steps(60);
    assert!(!is_away(&play) && play.hero::<Body>().mover.velocity.length() > 5.0);
    // And who sees an enemy after such a click goes on running, too.
    let mut play = on_course(Difficulty::Facile);
    play.click(far);
    play.steps(30);
    assert!(is_away(&play));
    play.0.insert_resource(Scare(Some(9.0)));
    assert_eq!(watch(&mut play, 30), (0, vec![]), "nothing has stopped him");
    assert!(play.hero::<Body>().mover.velocity.length() > 5.0);
}

/// He nearly always hangs on a vine when the player sees where to go next.
#[test]
fn a_far_click_from_a_vine_is_enough_too() {
    let hangs = || {
        let mut play = on_the_way(By::Word, "the first vine", |play| play.way() == Way::Vine(0));
        play.step(Intent {
            go: Vec3::NEG_Z,
            ..default()
        });
        play
    };
    let ground = Vec3::new(-20.0, 0.0, -50.0);
    for (at, vines) in [
        (
            course().0.solids.floors()[3].center + Vec3::new(-2.0, 0.0, 1.0),
            vec![0, 1, 2],
        ),
        (ground, vec![0, 4]),
    ] {
        let mut play = hangs();
        play.step(tap(at));
        play.steps(1);
        assert!(is_away(&play), "to {at}");
        assert_eq!(go(&mut play), vines);
        play.steps(60);
        assert!(play.feet().distance(at) < 0.8, "at {} instead of {at}", play.feet());
    }
    // To the platform where this vine leads he swings as ever, and on the ground right below nobody is sent on a journey.
    for (at, lands) in [
        (course().0.solids.floors()[1].center + Vec3::new(1.4, 0.0, 1.8), true),
        (Vec3::new(4.0, 0.0, -12.0), false),
    ] {
        let mut play = hangs();
        play.step(tap(at));
        play.steps(1);
        assert!(!is_away(&play), "to {at}");
        play.steps(60 * 8);
        assert_eq!(play.stands_on(1), lands, "at {}", play.feet());
        assert_eq!(play.way() == Way::Vine(0), !lands);
    }
}

#[test]
fn he_stops_before_the_person_at_the_end_of_his_way() {
    let mut play = on_course(Difficulty::Facile);
    let place = play.floor(1) + Vec3::new(1.6, 0.0, 1.6);
    let person = Person {
        id: PersonId::Mirta,
        does: Does::Stands,
    };
    play.0.world_mut().spawn((person, Transform::from_translation(place)));
    send(&mut play, place);
    assert_eq!(go(&mut play), [4, 0]);
    play.steps(60);
    let gap = flat(play.feet() - place).length();
    let near = &tuning().near;
    assert!((near.beside - 0.3..near.talk).contains(&gap), "{gap} m before her");
    assert_eq!(play.action(), MainAction::Talk(PersonId::Mirta));
}

/// One key sets out for the golden marker, and the same key stops him.
#[test]
fn the_key_leads_to_the_golden_marker() {
    let travel = Intent {
        travel: true,
        ..default()
    };
    let mut play = on_course(Difficulty::Facile);
    play.step(travel);
    assert!(!is_away(&play), "there is no marker");
    let ladder = play.vine(4).tip;
    play.0.insert_resource(GoalAt(Some(ladder)));
    play.step(travel);
    assert_eq!(journey(&play).to, Some(ladder));
    play.step(travel);
    assert!(!is_away(&play));
    play.steps(20);
    let feet = play.feet();
    play.steps(20);
    assert_eq!(play.feet(), feet, "stands still");
    play.step(travel);
    go(&mut play);
    assert_eq!(
        play.action(),
        MainAction::Grab(4),
        "at the foot of the ladder, at {}",
        play.feet()
    );
    // The marker at the end of a vine means the place from which one gets hold of it.
    play.climb_up();
    for vine in [0, 1] {
        let end = play.vine(vine).tip;
        play.0.insert_resource(GoalAt(Some(end)));
        play.step(travel);
        go(&mut play);
        play.steps(30);
        assert!(play.stands_on(vine), "before vine {vine}, at {}", play.feet());
        assert_eq!(play.action(), MainAction::Grab(vine));
    }
}

/// The arena of a lord in the middle between two places.
fn arena(beaten: u8) -> Play {
    let realm = Realm {
        solids: Solids::new(160.0, 161, |_, _| 0.0, vec![], vec![]),
        places: Places {
            start: Vec3::X * 50.0,
            seeds: [Vec3::Z * 70.0; 3],
            heart: Vec3::Z * -70.0,
            landmarks: vec![Landmark {
                name: "luogo-piazzale",
                center: Vec3::ZERO,
                radius: 18.0,
            }],
            ..default()
        },
    };
    let mut play = within(realm, Vines::default(), Difficulty::Facile);
    play.0.world_mut().resource_mut::<Game>().0.bosses_defeated = beaten;
    play
}

#[test]
fn a_journey_leads_around_a_living_lord_and_not_to_him() {
    let edge = 18.0 + tuning().journey.apart;
    let least = |play: &mut Play| {
        let mut least = f32::MAX;
        while is_away(play) {
            play.steps(1);
            least = least.min(flat(play.feet()).length());
        }
        least
    };
    // The lords of the other arenas do not matter.
    for beaten in [0, 0b101] {
        let mut play = arena(beaten);
        send(&mut play, Vec3::X * -50.0);
        let least = least(&mut play);
        assert!((edge - 0.5..edge + 6.0).contains(&least), "{least} m from him");
        assert!(play.feet().distance(Vec3::X * -50.0) < 1.0);
        // Whoever is sent to him stops at the edge.
        send(&mut play, Vec3::ZERO);
        go(&mut play);
        play.steps(30);
        let gap = flat(play.feet()).length();
        assert!((edge - 0.5..edge + 2.0).contains(&gap), "{gap} m from him");
        // Not after a click: whoever sees the arena and clicks into it wants to get there.
        stand(&mut play, Vec3::X * 50.0);
        play.click(Vec3::X * 2.0);
        play.steps(2);
        assert!(is_away(&play));
        go(&mut play);
        assert!(play.feet().distance(Vec3::X * 2.0) < 1.0, "at {}", play.feet());
        // And who is with him gets away.
        stand(&mut play, Vec3::X * 3.0);
        send(&mut play, Vec3::X * 40.0);
        go(&mut play);
        assert!(play.feet().distance(Vec3::X * 40.0) < 1.0);
    }
    let mut play = arena(0b010);
    send(&mut play, Vec3::X * -50.0);
    assert!(least(&mut play) < 1.0, "nobody is there any longer");
    send(&mut play, Vec3::ZERO);
    go(&mut play);
    assert!(flat(play.feet()).length() < 1.0);
}

/// The map knows nothing of people. Three of them fill the gap in a wall, and he takes the other one.
#[test]
fn what_the_map_does_not_know_is_gone_around() {
    let wall = |from: f32, to: f32| Capsule::new(Vec3::new(from, 0.6, 0.0), Vec3::new(to, 0.6, 0.0), 1.5);
    let realm = Realm {
        solids: Solids::new(
            160.0,
            161,
            |_, _| 0.0,
            vec![wall(-70.0, -2.9), wall(2.9, 30.0), wall(36.0, 70.0)],
            vec![],
        ),
        places: Places {
            start: Vec3::Z * 25.0,
            ..default()
        },
    };
    let mut play = within(realm, Vines::default(), Difficulty::Facile);
    for x in [-1.0, 0.0, 1.0] {
        let person = Person {
            id: PersonId::Mirta,
            does: Does::Stands,
        };
        play.0.world_mut().spawn((person, Transform::from_xyz(x, 0.0, 0.0)));
    }
    let to = Vec3::Z * -25.0;
    send(&mut play, to);
    go(&mut play);
    assert!(play.feet().distance(to) < 1.0, "{} instead of {to}", play.feet());
}

/// Whoever closes the window without saving goes on where he was a second ago.
#[test]
fn the_game_knows_where_he_is() {
    let mut play = on_course(Difficulty::Medio);
    let to = play.floor(3) + Vec3::X * 2.0;
    send(&mut play, to);
    let mut firm = vec![play.feet()];
    while is_away(&play) {
        play.steps(1);
        let last = firm[firm.len() - 1];
        let (feet, is_firm) = (play.feet(), play.is_on_ground());
        firm.push(if is_firm { feet } else { last });
        let kept = play.0.world().resource::<Game>().0.place.map(Vec3::from_array);
        // The first second is not over yet.
        let Some(kept) = kept else {
            assert!(firm.len() < 62);
            continue;
        };
        let second = &firm[firm.len().saturating_sub(62)..];
        assert!(
            second.iter().any(|place| place.distance(kept) < 0.05),
            "{kept} in the game, he is at {feet}"
        );
    }
    // Nobody goes on where he has fallen, with no life left.
    let before = play.0.world().resource::<Game>().0.clone();
    let world = play.0.world_mut();
    world.query::<&mut Life>().single_mut(world).unwrap().now = 0.0;
    play.steps(90);
    assert_eq!(play.0.world().resource::<Game>().0.life, before.life);
}

/// Runs on a journey that began with a click on the ground far away.
fn after_a_far_click() -> Play {
    let mut play = on_course(Difficulty::Facile);
    play.0.world_mut().spawn((MainCamera, Transform::default()));
    play.step(tap(Vec3::new(-20.0, 0.0, -50.0)));
    play.steps(30);
    assert!(is_away(&play) && play.is_on_ground());
    play
}

/// Somebody hits him from where he cannot be seen: nobody within 20 m knows of him.
fn hit(play: &mut Play, push: Vec3) {
    wound(play, Some(Entity::PLACEHOLDER), push);
}

/// `every_own_key_and_every_click_takes_over_at_once` clicks on a platform up there. To a place far away on the ground another rule sends him.
#[test]
fn every_own_key_takes_over_after_a_far_click_too() {
    let wishes = [
        (
            "a roll",
            Intent {
                dodge: true,
                ..default()
            },
        ),
        (
            "a power",
            Intent {
                powers: [true, false],
                ..default()
            },
        ),
        (
            "the other power",
            Intent {
                powers: [false, true],
                ..default()
            },
        ),
        (
            "the key for it",
            Intent {
                travel: true,
                ..default()
            },
        ),
    ];
    let goes_on = |wish: Intent| {
        let mut play = after_a_far_click();
        play.step(wish);
        let now = is_away(&play);
        play.steps(90);
        (now, is_away(&play))
    };
    let wrong: Vec<_> = wishes
        .into_iter()
        .map(|(name, wish)| (name, goes_on(wish)))
        .filter(|(_, after)| *after != (false, false))
        .collect();
    assert!(wrong.is_empty(), "still on his way (at once, after 1.5 s): {wrong:?}");
}

#[test]
fn the_key_leads_to_the_golden_marker_after_a_far_click_too() {
    let mut play = after_a_far_click();
    let marker = Vec3::new(20.0, 0.0, 20.0);
    play.0.insert_resource(GoalAt(Some(marker)));
    // The first press may only stop him, as after `Travel`.
    for _ in 0..2 {
        play.step(Intent {
            travel: true,
            ..default()
        });
        play.steps(10);
    }
    let to = journey(&play).to.expect("a journey");
    assert!(flat(to - marker).length() < 1.0, "to {to} instead of {marker}");
}

#[test]
fn a_blow_from_afar_ends_the_journey_after_a_far_click_too() {
    let mut play = after_a_far_click();
    hit(&mut play, Vec3::ZERO);
    assert!(!is_away(&play), "still on his way");
    assert_eq!(banners(&mut play), ["viaggio-interrotto"]);
}

/// Two lords hit hard enough for that: the charge of the Colosso and the eruption of the Re.
#[test]
fn a_blow_that_throws_him_up_ends_the_journey_too() {
    let mut play = on_course(Difficulty::Facile);
    send(&mut play, Vec3::new(-20.0, 0.0, -50.0));
    play.steps(30);
    assert!(is_away(&play) && play.is_on_ground());
    let from = play.feet();
    hit(&mut play, Vec3::Y * 5.0);
    assert!(!is_away(&play) && !play.is_on_ground());
    assert_eq!(banners(&mut play), ["viaggio-interrotto"]);
    play.steps(60 * 6);
    let gone = flat(play.feet() - from).length();
    assert!(gone < 10.0, "goes on for {gone} m by himself");
}

/// A blow in the middle of a leap: he misses the vine, falls down, and does not climb up again by himself.
#[test]
fn whoever_is_struck_out_of_a_leap_stays_where_he_comes_down() {
    let (what, is_there) = MOMENTS[4];
    for by in BOTH {
        let mut play = on_the_way(by, what, is_there);
        hit(&mut play, Vec3::X * 9.0);
        assert!(!is_away(&play), "{by:?}");
        assert_eq!(banners(&mut play), ["viaggio-interrotto"], "{by:?}");
        play.until("the ground", 12.0, |play| play.is_on_ground());
        play.steps(30);
        let feet = play.feet();
        assert!(feet.y < 3.0, "{by:?}: comes down at {feet}");
        assert_eq!(watch(&mut play, 180), (0, vec![]), "{by:?}: sets out again");
        assert!(
            play.feet().distance(feet) < 0.01,
            "{by:?}: from {feet} to {}",
            play.feet()
        );
    }
}

/// An enemy has ended the journey on a vine, and perhaps he waits where it leads. A key keeps the hero from getting there by himself.
#[test]
fn a_key_takes_over_what_is_left_of_a_journey() {
    let (what, is_there) = MOMENTS[3];
    for by in BOTH {
        let mut play = on_the_way(by, what, is_there);
        play.0.insert_resource(Scare(Some(9.0)));
        play.steps(1);
        assert!(!is_away(&play), "{by:?}");
        play.step(Intent {
            go: Vec3::Z,
            ..default()
        });
        play.steps(60 * 8);
        assert_eq!(play.way(), Way::Vine(1), "{by:?}: at {}", play.feet());
    }
}

/// In a pause and in the menus the far map looks at the forest, so that journeys begin without waiting. A question that the hero has just been
/// called away from does not hold it up.
#[test]
fn a_question_that_nobody_waits_for_keeps_nobody_from_looking_around() {
    let calls: [(&str, fn(&mut Play, Vec3)); 4] = [
        ("nobody", |_, _| {}),
        ("a click", |play, _| {
            let near = play.feet() + Vec3::X * 3.0;
            play.click(near);
        }),
        // From a while on he runs after the pointer.
        ("a held button", |play, lonely| {
            play.step(tap(lonely));
            let held = Intent {
                click: false,
                ..tap(lonely)
            };
            (0..40).for_each(|_| play.step(held));
        }),
        ("the menu", |play, _| {
            for state in [AppState::MainMenu, AppState::InGame] {
                play.0.world_mut().resource_mut::<NextState<AppState>>().set(state);
                play.steps(2);
            }
        }),
    ];
    for (name, call) in calls {
        let (mut play, lonely) = with_a_lonely_platform(Difficulty::Medio);
        play.0.world_mut().spawn((MainCamera, Transform::default()));
        if name != "nobody" {
            // It takes seconds until this is answered.
            play.step(tap(lonely));
            play.steps(20);
            assert!(journey(&play).is_looking);
            call(&mut play, lonely);
            assert!(!is_away(&play), "{name}");
        }
        let knows = |play: &Play| play.0.world().resource::<Paths>().is_known();
        assert!(!knows(&play), "{name}");
        play.0.world_mut().resource_mut::<NextState<Phase>>().set(Phase::Paused);
        play.steps(120);
        assert!(knows(&play), "after {name} the map does not look around any longer");
    }
}
