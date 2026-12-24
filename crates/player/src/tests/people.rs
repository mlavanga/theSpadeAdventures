//! The people of the village: one click and the hero stands before somebody, Enter talks, and nobody walks through anybody.

use std::time::Duration;

use ts_contracts::{Does, Hunted, Person, SimSet, Speech, Talk};
use ts_core::PersonId;
use ts_traversal::tuning;

use super::chase::{TROLL, enemy, field, looks_past, press, speed, stand, strike_at, wall};
use super::*;

/// Two people who touch each other.
const TOUCH: f32 = 0.7;
const MIRTA: PersonId = PersonId::Mirta;

/// What `ts_story` hears, and whether it begins a conversation then.
#[derive(Resource, Default)]
struct Story {
    asked: Vec<PersonId>,
    talks: bool,
    /// How often Enter was there while the step still finds out what the player wants.
    early: usize,
}

fn hear(
    intent: Res<Intent>,
    action: Res<MainAction>,
    mut story: ResMut<Story>,
    mut talk: ResMut<Talk>,
    mut next: ResMut<NextState<Phase>>,
) {
    if let (true, MainAction::Talk(who)) = (intent.main, *action) {
        story.asked.push(who);
        if story.talks {
            let (text, answers) = ("", vec![""]);
            talk.0 = Some(Speech { who, text, answers });
            next.set(Phase::Talking);
        }
    }
}

/// The fights read the intent in this set as well, before or after [`crate::action::choose`] as it happens. So nobody changes it there.
fn overhear(intent: Res<Intent>, mut story: ResMut<Story>) {
    story.early += usize::from(intent.main);
}

/// Toro with his hammer in the middle of flat ground with these trunks and platforms.
fn village(trunks: Vec<Capsule>, floors: Vec<Floor>) -> Play {
    let mut play = field(HeroId::Toro, 0, trunks, floors);
    tell(&mut play);
    play
}

fn tell(play: &mut Play) {
    play.0.init_resource::<Story>();
    let overhear = overhear.in_set(SimSet::Intent).after(crate::action::choose);
    play.0
        .add_systems(FixedUpdate, (overhear, hear.in_set(SimSet::Outcome)));
}

fn asked(play: &Play) -> &[PersonId] {
    &play.0.world().resource::<Story>().asked
}

fn person(play: &mut Play, id: PersonId, feet: Vec3) -> Entity {
    let does = Does::Stands;
    let person = (Person { id, does }, Transform::from_translation(feet));
    play.0.world_mut().spawn(person).id()
}

fn click(play: &mut Play, at: Vec3) {
    press(play, at, true);
}

/// From high above her, where no trunk hides her.
fn click_from_above(play: &mut Play, at: Vec3) {
    let pointer = Some(Ray3d::new(at + Vec3::Y * 9.0, Dir3::NEG_Y));
    play.step(Intent {
        pointer,
        click: true,
        ..default()
    });
}

fn apart(play: &mut Play, person: Vec3) -> f32 {
    flat(person - play.feet()).length()
}

/// How directly the hero looks at a place: 1 straight at it.
fn looks_at(play: &mut Play, place: Vec3) -> f32 {
    let body = play.hero::<Body>();
    body.forward().dot(flat(place - body.mover.feet).normalize())
}

/// Waits until the hero stands before this person, and looks whether he does that well. Returns the seconds.
fn arrives(play: &mut Play, id: PersonId, place: Vec3, longest: f32, what: &str) -> f32 {
    let seconds = play.until(what, longest, |play| {
        play.action() == MainAction::Talk(id) && speed(play) < 0.01 && looks_at(play, place) > 0.99
    });
    let (gap, feet) = (apart(play, place), play.feet());
    assert!((0.9..2.0).contains(&gap), "{what}: ends {gap} m before the person");
    play.steps(40);
    assert!(play.feet().distance(feet) < 1e-3, "{what}: does not stand still");
    assert_eq!(play.action(), MainAction::Talk(id), "{what}");
    seconds
}

/// From all sides, from near and far, wherever on her the click falls.
#[test]
fn a_click_on_a_person_leads_there_and_ends_before_her() {
    let mut longest = 0.0_f32;
    for side in 0..8 {
        for (far, height) in [(3.2, 0.1), (7.5, 1.0), (24.0, 1.7)] {
            let mut play = village(vec![], vec![]);
            let place = Quat::from_rotation_y(side as f32 * 0.8) * Vec3::NEG_Z * far;
            person(&mut play, MIRTA, place);
            click(&mut play, place + Vec3::Y * height);
            let what = format!("{far} m on side {side}");
            longest = longest.max(arrives(&mut play, MIRTA, place, 6.0, &what) - (far - 1.5) / 6.0);
            let gap = apart(&mut play, place);
            assert!(
                (gap - tuning().near.beside).abs() < 0.05,
                "{what}: stands {gap} m before her"
            );
            assert_eq!(asked(&play), [], "a click on somebody far away only leads there");
        }
    }
    assert!(longest < 0.4, "{longest} s more than the way takes");
}

/// People stand beside trunks, behind walls and in corners.
#[test]
fn he_gets_to_people_beside_trunks_and_behind_walls() {
    let trunk = |x: f32, z: f32, radius: f32| Capsule::new(Vec3::new(x, -1.0, z), Vec3::new(x, 9.0, z), radius);
    let corner = vec![trunk(-0.9, -10.0, 0.5), trunk(0.0, -10.9, 0.5), trunk(0.9, -10.0, 0.5)];
    for (trunks, place, what) in [
        (vec![trunk(0.0, -5.0, 1.0)], Vec3::Z * -7.0, "behind a trunk"),
        (vec![trunk(0.75, -8.0, 0.4)], Vec3::Z * -8.0, "beside a trunk"),
        (vec![trunk(0.0, -7.25, 0.4)], Vec3::Z * -8.0, "right behind a trunk"),
        (corner, Vec3::Z * -10.0, "in a corner"),
        (wall(6), Vec3::new(0.5, 0.0, -6.95), "right behind a wall"),
        (wall(6), Vec3::new(0.0, 0.0, -11.0), "far behind a wall"),
    ] {
        let mut play = village(trunks, vec![]);
        person(&mut play, MIRTA, place);
        click_from_above(&mut play, place);
        arrives(&mut play, MIRTA, place, 8.0, what);
        // On the side where she is: nothing stands between them.
        let (from, to) = (play.feet() + Vec3::Y * 1.2, place + Vec3::Y * 1.2);
        let realm = play.0.world().resource::<Realm>();
        let hit = realm.solids.cast(&mut Default::default(), from, to - from, 0.05);
        assert!(hit.is_none(), "{what}: talks through a trunk");
    }
}

/// The village of the design: from one to the next, seen by a camera behind the hero, and up the ladder right behind Mirta.
#[test]
fn one_click_leads_from_one_villager_to_the_next() {
    let people = [
        (MIRTA, 4.0, -25.0_f32),
        (PersonId::Zeno, 6.0, -70.0),
        (PersonId::Ambra, 6.0, -120.0),
        (PersonId::Toro, 5.5, 140.0),
        (PersonId::Iara, 5.0, 40.0),
    ];
    let ladder = Vine::ladder(Vec3::new(0.0, 12.0, -10.9), 11.0);
    let platform = Floor {
        center: Vec3::new(0.0, 10.0, -13.0),
        radius: 3.0,
    };
    let trunk = Capsule::new(Vec3::new(0.0, -1.0, -13.0), Vec3::new(0.0, 30.0, -13.0), 1.2);
    let realm = Realm {
        solids: Solids::new(120.0, 121, |_, _| 0.0, vec![trunk], vec![platform]),
        places: Places {
            seeds: [Vec3::X * 50.0; 3],
            ..default()
        },
    };
    let mut play = Play::within(realm, Vines(vec![ladder]), Difficulty::Medio);
    tell(&mut play);
    let places = people.map(|(id, far, degrees)| {
        let place = Quat::from_rotation_y(-degrees.to_radians()) * Vec3::NEG_Z * far;
        person(&mut play, id, place);
        (id, place)
    });
    let click = |play: &mut Play, at: Vec3| {
        let ahead = flat(at - play.feet()).normalize();
        let eye = play.feet() + Vec3::Y * 3.4 - ahead * 5.5;
        play.step(Intent {
            pointer: Some(Ray3d::new(eye, Dir3::new(at - eye).unwrap())),
            click: true,
            is_held: true,
            ..default()
        });
    };
    for round in 0..2 {
        for (index, (id, place)) in places.into_iter().enumerate() {
            click(&mut play, place + Vec3::Y * [1.1, 0.2][round]);
            arrives(&mut play, id, place, 3.0, &format!("{id:?} in round {round}"));
            assert_eq!(asked(&play).len(), 5 * round + index);
            click(&mut play, place + Vec3::Y * 1.5);
            assert_eq!(asked(&play).last(), Some(&id), "the second click");
        }
    }
    click(&mut play, ladder.tip + Vec3::Y * 3.0);
    play.until("the platform behind Mirta", 9.0, |play| play.stands_on(0));
}

/// All over the hills of the course and between its trunks, and Zeno stands somewhere near the way to her.
#[test]
fn he_gets_to_people_all_over_the_forest() {
    let mut play = Play::new(Difficulty::Medio);
    let mirta = person(&mut play, MIRTA, Vec3::ZERO);
    let zeno = person(&mut play, PersonId::Zeno, Vec3::ZERO);
    let mut rng = Rng::new(7, "people");
    let (mut longest, mut least) = (0.0_f32, f32::MAX);
    for click in 0..40 {
        let feet = play.feet();
        let realm = play.0.world().resource::<Realm>();
        let on_ground = |place: Vec3| place.with_y(realm.solids.ground(place.x, place.z));
        let is_free = |place: Vec3, room: f32| {
            let mut trunks = realm.solids.capsules().iter();
            let is_inside = place.x.abs() < 55.0 && (-70.0..35.0).contains(&place.z);
            is_inside && trunks.all(|trunk| flat(trunk.segment.a - place).length() > trunk.radius + room)
        };
        let (place, other) = loop {
            let place = on_ground(feet + rng.heading() * rng.range(4.0, 28.0));
            let aside = rng.heading() * rng.range(0.0, 0.8);
            let other = on_ground(feet.lerp(place, rng.range(0.3, 0.7)) + aside);
            if is_free(place, 0.4) && is_free(other, 0.4) {
                break (place, other);
            }
        };
        for (who, place) in [(mirta, place), (zeno, other)] {
            let mut transform = play.0.world_mut().get_mut::<Transform>(who).unwrap();
            transform.translation = place;
        }
        // Whoever begins inside of Zeno gets out first.
        play.steps(15);
        click_from_above(&mut play, place);
        let seconds = play.until(&format!("click {click}"), 12.0, |play| {
            least = least.min(apart(play, place)).min(apart(play, other));
            apart(play, place) < 2.0 && speed(play) < 0.01 && looks_at(play, place) > 0.99
        });
        longest = longest.max(seconds - flat(place - feet).length() / 6.0);
        play.steps(1);
        let (gap, feet) = (apart(&mut play, place), play.feet());
        assert!((0.9..2.0).contains(&gap), "click {click}: ends {gap} m before her");
        // With an ancient seed at his feet he takes that first.
        let seeds = play.0.world().resource::<Realm>().places.seeds;
        let seed = seeds.iter().position(|seed| seed.distance(feet) <= tuning().near.seed);
        let expected = seed.map_or(MainAction::Talk(MIRTA), |seed| MainAction::TakeSeed(seed as u8));
        assert_eq!(play.action(), expected, "click {click}");
    }
    println!("at most {longest:.2} s more than straight there, never closer than {least:.3} m");
    assert!(least > TOUCH - 0.03, "comes within {least} m of somebody");
    assert!(longest < 2.0, "a detour of {longest} s");
}

/// Up a ladder to somebody on a platform. From the ladder and from the rim to somebody on the ground.
#[test]
fn he_gets_to_people_on_platforms_and_below_them() {
    let mut play = Play::new(Difficulty::Medio);
    let (above, below) = (play.floor(0) + Vec3::new(2.0, 0.0, 1.5), Vec3::new(1.0, 0.0, 7.5));
    let below = below.with_y(play.0.world().resource::<Realm>().solids.ground(below.x, below.z));
    person(&mut play, MIRTA, above);
    person(&mut play, PersonId::Zeno, below);
    let eye = play.feet() + Vec3::new(0.0, 3.0, 4.0);
    for steps in [1, 25, 60] {
        play.step(Intent {
            pointer: Some(Ray3d::new(eye, Dir3::new(above + Vec3::Y - eye).unwrap())),
            click: true,
            ..default()
        });
        play.steps(steps);
    }
    play.until("the ladder", 5.0, |play| matches!(play.way(), Way::Climb(..)));
    play.steps(60);
    assert!(play.feet().y > 2.0);
    click_from_above(&mut play, below);
    arrives(&mut play, PersonId::Zeno, below, 8.0, "down from the ladder");
    click_from_above(&mut play, above);
    arrives(&mut play, MIRTA, above, 12.0, "on the platform");
    // As with a click on the ground: the first one leads to the rim, and there one more leads down.
    click_from_above(&mut play, below);
    play.until("the rim", 3.0, |play| speed(play) < 0.01);
    assert!(play.stands_on(0));
    click_from_above(&mut play, below);
    arrives(&mut play, PersonId::Zeno, below, 5.0, "down from the rim");
}

/// To nobody on the other side of a closed fence.
#[test]
fn he_gives_up_at_a_closed_fence() {
    let post = |post: i32| {
        let way = Quat::from_rotation_y(post as f32 * std::f32::consts::TAU / 40.0) * Vec3::X * 5.0;
        let foot = Vec3::new(0.0, 0.0, -14.0) + way;
        Capsule::new(foot - Vec3::Y, foot + Vec3::Y * 2.0, 0.42)
    };
    let mut play = village((0..40).map(post).collect(), vec![]);
    person(&mut play, MIRTA, Vec3::Z * -14.0);
    click(&mut play, Vec3::new(0.0, 1.0, -14.0));
    play.steps(60 * 5);
    let feet = play.feet();
    play.steps(60);
    assert!(feet.z < -7.0 && play.feet() == feet, "stands at the fence: {feet}");
    assert_eq!(play.action(), MainAction::Attack);
}

/// The keys straight at her and a little aside, a roll, a leap of his weapon, a blow, a troll that pushes him, and a fall from above: he
/// slides along her or stops, and never stands inside of her.
#[test]
fn nobody_walks_through_a_person() {
    let mut play = village(vec![], vec![]);
    person(&mut play, MIRTA, Vec3::ZERO);
    let hero = {
        let world = play.0.world_mut();
        world.query_filtered::<Entity, With<Hero>>().single(world).unwrap()
    };
    // The least distance during so many steps. Only the first one has a press.
    let closest = |play: &mut Play, steps: u32, mut intent: Intent| {
        let mut least = f32::MAX;
        for _ in 0..steps {
            play.step(intent);
            intent.dodge = false;
            least = least.min(apart(play, Vec3::ZERO));
        }
        least
    };
    let go = Vec3::NEG_Z;
    for aside in [0.0, 0.05, 0.4] {
        stand(&mut play, Vec3::new(aside, 0.0, 4.0));
        let least = closest(&mut play, 150, Intent { go, ..default() });
        assert!(least > TOUCH - 0.02, "{aside} m aside he comes within {least} m");
        // Straight at her he stops for a while.
        let has_passed = play.feet().z < -4.0;
        assert!(has_passed || aside == 0.0, "{aside} m aside he ends at {}", play.feet());
        for ahead in [0.75, 1.5, 3.0] {
            stand(&mut play, Vec3::new(aside, 0.0, ahead));
            let roll = Intent {
                go,
                dodge: true,
                ..default()
            };
            let least = closest(&mut play, 40, roll);
            assert!(least > TOUCH - 0.03, "a roll from {ahead} m ends {least} m from her");
            stand(&mut play, Vec3::new(aside, 0.0, ahead));
            let (way, seconds) = (go * 3.0, 0.2);
            play.0.world_mut().write_message(Dash { way, seconds });
            let least = closest(&mut play, 30, Intent::default());
            assert!(least > TOUCH - 0.03, "a leap from {ahead} m ends {least} m from her");
        }
        stand(&mut play, Vec3::new(aside, 0.0, 0.8));
        let strike = Strike {
            to: hero,
            by: None,
            damage: 1.0,
            harm: Harm::Blunt,
            at: Vec3::ZERO,
            push: go * 9.0,
            stun: 0.0,
        };
        let (lost, is_critical) = (1.0, false);
        play.0.world_mut().write_message(Wound {
            strike,
            lost,
            is_critical,
        });
        let least = closest(&mut play, 40, Intent::default());
        assert!(least > TOUCH - 0.03, "a blow pushes him within {least} m");
    }
    // Between her and a troll that walks at him
    stand(&mut play, Vec3::new(0.05, 0.0, 1.0));
    let troll = enemy(&mut play, TROLL, Vec3::new(0.0, 0.0, 4.0));
    for _ in 0..90 {
        let mut body = play.0.world_mut().get_mut::<Body>(troll).unwrap();
        body.mover.feet.z -= 2.0 / 60.0;
        let least = closest(&mut play, 1, Intent::default());
        assert!(least > TOUCH - 0.03, "a troll pushes him within {least} m");
    }
    play.0.world_mut().despawn(troll);
    // From above, and where somebody appears in the same place: at once beside her.
    for (aside, height) in [(0.0, 6.0), (0.3, 3.0), (0.2, 0.05), (0.0, 0.05)] {
        let mut body = play.0.world_mut().get_mut::<Body>(hero).unwrap();
        body.teleport(Vec3::new(aside, height, 0.0), 0.0);
        play.until("the ground", 2.0, |play| play.is_on_ground());
        play.steps(10);
        let gap = apart(&mut play, Vec3::ZERO);
        assert!(gap > TOUCH - 0.01, "stands {gap} m from her after a fall of {height} m");
    }
    // High above her nobody is in the way.
    let floor = Floor {
        center: Vec3::Y * 5.0,
        radius: 9.0,
    };
    let mut play = village(vec![], vec![floor]);
    person(&mut play, MIRTA, Vec3::ZERO);
    stand(&mut play, Vec3::new(0.0, 5.0, 4.0));
    let least = closest(&mut play, 80, Intent { go, ..default() });
    assert!(least < 0.1 && play.feet().z < -3.0, "ends at {}", play.feet());
}

/// Somebody stands exactly on the way to a place, also between two trunks. The hero runs around him without stopping.
#[test]
fn a_click_behind_people_leads_past_them() {
    let trunk = |x: f32| Capsule::new(Vec3::new(x, -1.0, -6.0), Vec3::new(x, 9.0, -6.0), 0.8);
    for (trunks, most) in [(vec![], 0.35), (vec![trunk(1.6)], 0.4), (vec![trunk(-1.6)], 0.4)] {
        for is_held in [false, true] {
            let mut play = village(trunks.clone(), vec![]);
            let people = [Vec3::Z * -6.0, Vec3::new(0.4, 0.0, -11.0)];
            person(&mut play, MIRTA, people[0]);
            person(&mut play, PersonId::Zeno, people[1]);
            let goal = Vec3::Z * -16.0;
            let (mut least, mut slowest, mut seconds) = (f32::MAX, f32::MAX, 0.0);
            click(&mut play, goal);
            // Whoever holds the button stops a little earlier.
            while apart(&mut play, goal) > if is_held { 0.5 } else { 0.1 } {
                if is_held {
                    press(&mut play, goal, false);
                } else {
                    play.steps(1);
                }
                seconds += 1.0 / 60.0;
                assert!(seconds < 6.0, "does not get there, at {}", play.feet());
                least = people
                    .iter()
                    .fold(least, |least, person| least.min(apart(&mut play, *person)));
                if seconds > 0.3 && apart(&mut play, goal) > 1.0 {
                    slowest = slowest.min(speed(&mut play));
                }
            }
            assert!(least > TOUCH - 0.01, "comes within {least} m");
            assert!(slowest > 5.0, "slows down to {slowest} m/s");
            assert!(seconds < 16.0 / 6.0 + most, "takes {seconds} s");
        }
    }
}

/// Somebody stands beside a trunk, and between the two there is hardly any room. From the first step on the hero takes the other side,
/// even if his way leads through between them, and never turns back.
#[test]
fn he_takes_the_side_that_leads_on() {
    let goal = Vec3::Z * -14.0;
    for side in [-1.0, 1.0] {
        for gap in [0.75, 0.9, 1.1, 1.25] {
            for aside in [0.1, 0.4, 0.7] {
                // The trunk stands a little behind him, where it cannot be seen from the front.
                let him = Vec3::new(side * aside, 0.0, -6.0);
                let foot = him + Vec3::new(-side * 0.8, 0.0, -0.6) * (gap + 1.0);
                let trunk = Capsule::new(foot - Vec3::Y, foot + Vec3::Y * 9.0, 1.0);
                let what = format!("{gap} m between them, {aside} m aside, side {side}");
                let mut play = village(vec![trunk], vec![]);
                person(&mut play, PersonId::Zeno, him);
                person(&mut play, MIRTA, goal);
                click_from_above(&mut play, goal);
                let (mut least, mut farthest, mut back) = (f32::MAX, 0.0_f32, 0.0_f32);
                let seconds = play.until(&what, 4.0, |play| {
                    let feet = play.feet();
                    least = least.min(flat(feet - him).length());
                    back = back.max(feet.z - farthest);
                    farthest = farthest.min(feet.z);
                    apart(play, goal) < 2.0 && speed(play) < 0.01
                });
                assert!(least > TOUCH - 0.01, "{what}: comes within {least} m");
                assert!(back < 0.05, "{what}: turns back by {back} m");
                assert!(seconds < 12.6 / 6.0 + 0.7, "{what}: takes {seconds} s");
            }
        }
    }
}

#[test]
fn talk_is_offered_only_near_on_foot_and_without_a_fight() {
    let talk = MainAction::Talk(MIRTA);
    let mut play = village(vec![], vec![]);
    let mirta = person(&mut play, MIRTA, Vec3::ZERO);
    for (far, expected) in [
        (2.6, MainAction::Attack),
        (2.3, talk),
        (0.8, talk),
        (2.5, MainAction::Attack),
    ] {
        for side in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            stand(&mut play, side * far);
            assert_eq!(play.action(), expected, "{far} m away");
        }
    }
    // In the air and during a roll he has nobody to talk to.
    stand(&mut play, Vec3::X * 2.0);
    let mut has_rolled = false;
    let dodge = Intent {
        go: Vec3::Z,
        dodge: true,
        ..default()
    };
    play.step(dodge);
    while play.way() == Way::Dash {
        play.steps(1);
        // What Enter does was chosen before he moved on.
        if play.way() == Way::Dash {
            has_rolled = true;
            assert_eq!(play.action(), MainAction::Attack);
        }
    }
    assert!(has_rolled);
    stand(&mut play, Vec3::X * 2.0);
    let world = play.0.world_mut();
    let mut body = world
        .query_filtered::<&mut Body, With<Hero>>()
        .single_mut(world)
        .unwrap();
    body.teleport(Vec3::new(2.0, 1.2, 0.0), 0.0);
    play.steps(2);
    assert!(!play.is_on_ground());
    assert_eq!(play.action(), MainAction::Attack, "in the air");

    // Somebody hunts him: from behind a trunk, or an enemy is his target, or the pointer shows one, or he runs to one.
    stand(&mut play, Vec3::X * 2.0);
    assert_eq!(play.action(), talk);
    for (metres, expected) in [(5.0, MainAction::Attack), (12.0, MainAction::Attack), (30.0, talk)] {
        play.0.insert_resource(Hunted(Some(metres)));
        play.steps(1);
        assert_eq!(play.action(), expected, "hunted from {metres} m away");
    }
    play.0.insert_resource(Hunted(None));
    play.steps(1);
    assert_eq!(play.action(), talk);
    let troll = enemy(&mut play, TROLL, Vec3::new(5.0, 0.0, 0.0));
    play.0.insert_resource(Target(Some(troll)));
    play.steps(1);
    assert_eq!(play.action(), MainAction::Attack, "a troll that he aims at");
    play.0.insert_resource(Target(None));
    play.steps(1);
    assert_eq!(play.action(), talk, "a troll that sleeps");
    press(&mut play, Vec3::new(5.0, 1.0, 0.0), true);
    play.steps(1);
    assert_eq!(play.action(), MainAction::Attack, "on his way to a troll");
    play.0.world_mut().despawn(troll);
    stand(&mut play, Vec3::X * 2.0);
    assert_eq!(play.action(), talk);
    play.0.world_mut().despawn(mirta);
    play.steps(1);
    assert_eq!(play.action(), MainAction::Attack, "nobody there");
}

/// LetGo, Grab, TakeSeed, Rekindle, Talk, Attack: the first one that is possible.
#[test]
fn enter_means_one_thing_after_the_other() {
    let place = Vec3::Z * -2.0;
    let ladder = Vine::ladder(Vec3::new(0.0, 12.0, 0.0), 11.0);
    let rope = Vine::new(Vec3::new(4.0, 13.0, -2.0), 10.4);
    let mut play = Play::within(
        Realm {
            solids: Solids::new(120.0, 121, |_, _| 0.0, vec![], vec![]),
            places: Places {
                start: Vec3::Z * 20.0,
                seeds: [Vec3::Z * -3.5, Vec3::X * 50.0, Vec3::X * 50.0],
                heart: Vec3::new(-4.0, 0.0, -2.0),
                ..default()
            },
        },
        Vines(vec![ladder, rope]),
        Difficulty::Medio,
    );
    let mirta = person(&mut play, MIRTA, Vec3::new(-1.0, 0.0, -3.0));
    let set = |play: &mut Play, seeds: u8| {
        play.0.world_mut().resource_mut::<Game>().0.seeds_found = seeds;
        play.steps(1);
        play.action()
    };
    let show = |play: &mut Play, at: Vec3| {
        let eye = play.feet() + Vec3::new(0.0, 3.4, 6.0);
        let pointer = Some(Ray3d::new(eye, Dir3::new(at - eye).unwrap()));
        play.step(Intent { pointer, ..default() });
        play.action()
    };
    // Close to everything: the ladder at his back, the vine beside him, a seed, the heart and Mirta.
    stand(&mut play, place);
    let on_the_vine = rope.tip + Vec3::Y * 0.5;
    assert_eq!(
        show(&mut play, on_the_vine),
        MainAction::Grab(1),
        "the pointer shows it"
    );
    assert_eq!(set(&mut play, 0), MainAction::TakeSeed(0));
    assert_eq!(set(&mut play, 0b111), MainAction::Rekindle);
    assert_eq!(set(&mut play, 1), MainAction::Talk(MIRTA));
    assert_eq!(
        show(&mut play, on_the_vine),
        MainAction::Grab(1),
        "the pointer shows it"
    );
    // With the ladder before his eyes he grabs that, unless the pointer shows whom he means.
    let world = play.0.world_mut();
    let mut body = world
        .query_filtered::<&mut Body, With<Hero>>()
        .single_mut(world)
        .unwrap();
    body.turn_to(Vec3::Z, 9.0);
    assert_eq!(set(&mut play, 1), MainAction::Grab(0));
    assert_eq!(show(&mut play, Vec3::new(-1.0, 1.0, -3.0)), MainAction::Talk(MIRTA));
    play.enter();
    play.until("the ladder", 3.0, |play| {
        play.way() == Way::Climb(0, 1.0) || matches!(play.way(), Way::Climb(..))
    });
    play.steps(1);
    assert_eq!(play.action(), MainAction::LetGo, "with a vine in his hands");
    play.enter();
    play.0.world_mut().despawn(mirta);
    stand(&mut play, place);
    assert_eq!(set(&mut play, 1), MainAction::Attack, "nothing and nobody");
}

/// The one whom the pointer shows, or who was clicked, or the nearest one.
#[test]
fn he_talks_to_the_one_who_is_meant() {
    let mut play = village(vec![], vec![]);
    let (near, far) = (Vec3::new(-0.8, 0.0, -1.2), Vec3::new(1.0, 0.0, -1.9));
    person(&mut play, PersonId::Zeno, near);
    person(&mut play, MIRTA, far);
    play.steps(1);
    assert_eq!(play.action(), MainAction::Talk(PersonId::Zeno), "the nearest one");
    let pointer = Some(super::chase::over(&mut play, far + Vec3::Y));
    play.step(Intent { pointer, ..default() });
    assert_eq!(play.action(), MainAction::Talk(MIRTA), "whom the pointer shows");
    // From afar to her, past him.
    stand(&mut play, Vec3::new(-2.0, 0.0, 6.0));
    click(&mut play, far + Vec3::Y);
    arrives(&mut play, MIRTA, far, 4.0, "the one who was clicked");
}

/// The first click leads there. Beside her a click talks at once, and so does Enter: one press, one conversation.
#[test]
fn a_second_click_talks_and_so_does_enter() {
    let place = Vec3::Z * -8.0;
    let mut play = village(vec![], vec![]);
    person(&mut play, MIRTA, place);
    for _ in 0..3 {
        click(&mut play, place + Vec3::Y);
        play.steps(5);
    }
    arrives(&mut play, MIRTA, place, 4.0, "Mirta");
    assert_eq!(asked(&play), [], "whoever taps on while he runs is only led there");
    let feet = play.feet();
    click(&mut play, place + Vec3::Y);
    press(&mut play, place + Vec3::Y, false);
    play.steps(20);
    assert_eq!(asked(&play), [MIRTA], "the second click");
    assert!(play.feet().distance(feet) < 1e-3, "he stays where he stands");
    let early = |play: &Play| play.0.world().resource::<Story>().early;
    assert_eq!(
        early(&play),
        0,
        "the click becomes an Enter while others read the intent"
    );
    play.enter();
    play.steps(20);
    assert_eq!((asked(&play), early(&play)), (&[MIRTA, MIRTA][..], 1), "Enter");
    click(&mut play, Vec3::new(3.0, 0.0, -4.0));
    play.steps(60);
    assert_eq!(asked(&play).len(), 2, "a click on the ground leads away");
    assert!(apart(&mut play, Vec3::new(3.0, 0.0, -4.0)) < 0.1);
    assert_eq!(play.action(), MainAction::Attack);
}

/// He runs by, and somebody presses Enter in the middle of a stride, with a key still down. As long as the conversation lasts he stands
/// there without a tremble, whatever frames there are, and turns to her in one go.
#[test]
fn whoever_talks_stands_still_and_turns_to_the_other_one() {
    let place = Vec3::new(1.2, 0.0, -9.0);
    for (go, dodge) in [(Vec3::NEG_Z, false), (Vec3::new(0.2, 0.0, -1.0), true)] {
        let mut play = village(vec![], vec![]);
        play.0.world_mut().resource_mut::<Story>().talks = true;
        person(&mut play, MIRTA, place);
        let run = |play: &mut Play, main: bool| {
            let intent = Intent {
                go: go.normalize(),
                main,
                dodge: main && dodge,
                ..default()
            };
            play.step(intent);
        };
        while play.action() != MainAction::Talk(MIRTA) {
            run(&mut play, false);
            assert!(play.feet().z > place.z, "runs by without a word");
        }
        run(&mut play, false);
        assert!(speed(&mut play) > 5.0);
        run(&mut play, true);
        assert_eq!(asked(&play), [MIRTA]);
        assert_eq!(speed(&mut play), 0.0, "stops at once");
        let model = |play: &mut Play| {
            *play
                .0
                .world_mut()
                .query_filtered::<&Transform, With<Hero>>()
                .single(play.0.world())
                .unwrap()
        };
        let (stands, mut looks, mut seconds) = (model(&mut play).translation, -1.0_f32, 0.0);
        for frame in 0..90 {
            let length = Duration::from_millis([7, 16, 33, 5, 12][frame % 5]);
            play.0.insert_resource(TimeUpdateStrategy::ManualDuration(length));
            run(&mut play, false);
            let shown = model(&mut play);
            assert!(
                shown.translation.distance(stands) < 0.002,
                "trembles: {} and {stands}",
                shown.translation
            );
            let now = (shown.rotation * Vec3::NEG_Z).dot(flat(place - stands).normalize());
            assert!(now > looks - 1e-4, "turns away again: {now} after {looks}");
            looks = now;
            seconds += length.as_secs_f32();
            if seconds > 0.4 {
                assert!(looks > 0.999, "looks at her: {looks}");
            }
        }
        assert_eq!(asked(&play).len(), 1);
        // And on he runs.
        play.0.insert_resource(TimeUpdateStrategy::FixedTimesteps(1));
        play.0
            .world_mut()
            .resource_mut::<NextState<Phase>>()
            .set(Phase::Running);
        let feet = play.feet();
        for _ in 0..60 {
            run(&mut play, false);
        }
        assert!(play.feet().distance(feet) > 4.0);
    }
}

/// The button goes down on her and moves on: then he follows the pointer, as after every other click. A button that rests, or stays on
/// her, means only her.
#[test]
fn a_held_button_that_leaves_her_leads_on() {
    let place = Vec3::Z * -8.0;
    let mut play = village(vec![], vec![]);
    person(&mut play, MIRTA, place);
    press(&mut play, place + Vec3::Y, true);
    for _ in 0..150 {
        press(&mut play, place + Vec3::Y, false);
    }
    let gap = apart(&mut play, place);
    assert!((0.9..2.0).contains(&gap), "stays before her: {gap}");
    let aside = Vec3::new(9.0, 0.0, -3.0);
    for _ in 0..180 {
        press(&mut play, aside, false);
    }
    assert!(apart(&mut play, aside) < 0.6, "follows the pointer, at {}", play.feet());
    assert_eq!(asked(&play), []);
}

/// She is gone before he is there. Keys and other clicks lead him elsewhere.
#[test]
fn a_person_who_vanishes_and_a_change_of_mind_do_no_harm() {
    let place = Vec3::Z * -9.0;
    let mut play = village(vec![], vec![]);
    let mirta = person(&mut play, MIRTA, place);
    click(&mut play, place + Vec3::Y);
    play.steps(30);
    play.0.world_mut().despawn(mirta);
    play.until("the end of the way", 4.0, |play| speed(play) < 0.01);
    assert!(apart(&mut play, place) < 2.0, "at {}", play.feet());

    let mut play = village(vec![], vec![]);
    person(&mut play, MIRTA, place);
    click(&mut play, place + Vec3::Y);
    play.steps(30);
    for _ in 0..20 {
        play.step(Intent {
            go: Vec3::X,
            ..default()
        });
    }
    play.steps(60);
    assert!(
        speed(&mut play) < 0.01 && apart(&mut play, place) > 3.0,
        "the keys end the way to her"
    );
    click(&mut play, place + Vec3::Y);
    play.steps(10);
    let elsewhere = Vec3::new(-6.0, 0.0, 2.0);
    click(&mut play, elsewhere);
    play.until("the other place", 4.0, |play| apart(play, elsewhere) < 0.05);
}

/// An enemy goes before a person, a person before a vine, and what stands behind a trunk is not seen.
#[test]
fn the_pointer_shows_enemies_then_people_then_vines() {
    use crate::pointer::{Spot, look};
    let trunk = Capsule::new(Vec3::new(5.0, -1.0, -6.0), Vec3::new(5.0, 9.0, -6.0), 1.0);
    let solids = Solids::new(60.0, 61, |_, _| 0.0, vec![trunk], vec![]);
    let vines = Vines(vec![Vine::new(Vec3::new(0.0, 12.0, -5.0), 11.0)]);
    let [troll, mirta, zeno] = [1, 2, 3].map(|id| Entity::from_raw_u32(id).unwrap());
    let body = Body::new(TROLL, Vec3::Z * -9.0, 0.0);
    let eye = Vec3::new(0.0, 3.0, 2.0);
    let shows = |at: Vec3, enemies: &[(Entity, &Body)], people: &[(Entity, Vec3)]| {
        let ray = Ray3d::new(eye, Dir3::new(at - eye).unwrap());
        let (enemies, people) = (enemies.iter().copied(), people.iter().copied());
        look(
            ray,
            &solids,
            &mut Default::default(),
            Vec3::Y,
            enemies,
            people,
            &vines,
            |_| 1.0,
        )
    };
    let ahead = Vec3::new(0.0, 1.2, -7.0);
    let people = [(zeno, Vec3::new(8.0, 0.0, -10.0)), (mirta, Vec3::Z * -7.0)];
    assert_eq!(shows(ahead, &[], &[]), Spot::Vine(0));
    assert_eq!(shows(ahead, &[], &people), Spot::Person(mirta));
    assert_eq!(shows(ahead, &[(troll, &body)], &people), Spot::Enemy(troll));
    let hidden = Vec3::new(8.0, 1.0, -10.0);
    assert!(
        matches!(shows(hidden, &[], &people), Spot::Place(_)),
        "behind the trunk"
    );
    let beside = Vec3::new(4.0, 0.0, -2.0);
    assert!(matches!(shows(beside, &[], &people), Spot::Place(_)), "on the ground");
}

/// A click has led him to Mirta, and a troll has come after him. As everywhere else he turns to his target while he strikes or casts, and
/// not back to her between two blows.
#[test]
fn he_turns_from_a_person_to_the_enemy_he_strikes_at() {
    let place = Vec3::Z * -6.0;
    for deed in [Deed::Attack(0), Deed::Cast(0)] {
        let mut play = village(vec![], vec![]);
        person(&mut play, MIRTA, place);
        click(&mut play, place + Vec3::Y);
        arrives(&mut play, MIRTA, place, 4.0, "Mirta");
        let behind = play.feet() + Vec3::new(0.3, 0.0, 2.4);
        let troll = enemy(&mut play, TROLL, behind);
        play.0.insert_resource(Hunted(Some(2.4)));
        play.0.insert_resource(Target(Some(troll)));
        play.steps(1);
        assert_eq!(play.action(), MainAction::Attack);
        let world = play.0.world_mut();
        let mut acts = world.query_filtered::<&mut Act, With<Hero>>();
        acts.single_mut(world).unwrap().begin(deed, 0.6);
        for (steps, when) in [(30, "during it"), (30, "after it")] {
            play.steps(steps);
            let aside = looks_at(&mut play, behind).clamp(-1.0, 1.0).acos().to_degrees();
            assert!(aside < 10.0, "{deed:?}: {when} he looks {aside} degrees past the troll");
        }
    }
}

/// He strikes or casts at a troll beside the way to her. That is no change of mind: he still stops before her and looks at her, unless the
/// fight goes on when he gets there. Then he looks at the troll.
#[test]
fn a_blow_on_the_way_to_a_person_does_not_lead_into_her() {
    let place = Vec3::Z * -12.0;
    for deed in [Deed::Attack(0), Deed::Cast(0)] {
        // How far away she is when it begins, and whether he gets there before it ends.
        for (far, gets_there) in [(9.0, false), (4.0, false), (1.8, true)] {
            let mut play = village(vec![], vec![]);
            person(&mut play, MIRTA, place);
            click(&mut play, place + Vec3::Y);
            play.until("a part of the way", 4.0, |play| apart(play, place) < far);
            let beside = play.feet() + Vec3::new(2.2, 0.0, 0.5);
            let troll = enemy(&mut play, TROLL, beside);
            strike_at(&mut play, troll, deed);
            play.steps(20);
            let what = format!("{deed:?} {far} m before her");
            let past = looks_past(&mut play, beside);
            assert!(past < 5.0, "{what}: looks {past} degrees past the troll");
            play.steps(15);
            // It has fallen.
            play.0.world_mut().despawn(troll);
            play.0.insert_resource(Target(None));
            if !gets_there {
                arrives(&mut play, MIRTA, place, 4.0, &what);
                continue;
            }
            play.steps(30);
            let (gap, past) = (apart(&mut play, place), looks_past(&mut play, beside));
            assert!((0.9..2.0).contains(&gap), "{what}: ends {gap} m before her");
            assert!(past < 5.0, "{what}: turns {past} degrees away from where the troll was");
            assert_eq!(play.action(), MainAction::Talk(MIRTA), "{what}: Enter talks again");
        }
    }
}

/// On a display with more than 60 pictures a second the first ones after a conversation often have no step yet. They show him as the last
/// one did, turned to her, and not for a moment on his way back to where he looked before.
#[test]
fn he_does_not_flick_back_when_the_conversation_ends() {
    let place = Vec3::new(1.2, 0.0, -9.0);
    for pictures in 60..68 {
        let mut play = village(vec![], vec![]);
        play.0.world_mut().resource_mut::<Story>().talks = true;
        person(&mut play, MIRTA, place);
        let run = |play: &mut Play, main: bool| {
            let go = Vec3::NEG_Z;
            play.step(Intent { go, main, ..default() });
        };
        while play.feet().z > place.z {
            run(&mut play, false);
        }
        run(&mut play, true);
        assert_eq!(asked(&play), [MIRTA]);
        let shown = |play: &mut Play| {
            let world = play.0.world_mut();
            let mut heroes = world.query_filtered::<&Transform, With<Hero>>();
            heroes.single(world).unwrap().rotation
        };
        let length = Duration::from_micros(6_944);
        play.0.insert_resource(TimeUpdateStrategy::ManualDuration(length));
        play.steps(pictures);
        let turned = shown(&mut play);
        let mut next = play.0.world_mut().resource_mut::<NextState<Phase>>();
        next.set(Phase::Running);
        for picture in 1..=6 {
            play.steps(1);
            let back = shown(&mut play).angle_between(turned).to_degrees();
            assert!(back < 3.0, "picture {picture} shows him turned back by {back} degrees");
        }
    }
}
