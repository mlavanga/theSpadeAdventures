//! Plays the practice course with nothing but intents, without a window.

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use ts_collision::{Capsule, Floor, Solids};
use ts_contracts::{
    Act, AppState, Body, Conditions, ContractsPlugin, Dash, Deed, Enemy, Energy, Game, Harm, Hero, Intent, Keep, Life,
    MainAction, MainCamera, Phase, Places, Realm, Respawn, SaveNow, Strike, Target, Vine, Vines, Way, Wound, course,
};
use ts_core::{Difficulty, EnemyKind, HeroId, Progress, Rng};
use ts_traversal::flat;

use crate::PlayerPlugin;

mod chase;
mod feel;
mod journey;
mod people;
mod stones;
mod waking;
mod water;

struct Play(App);

impl Play {
    fn new(difficulty: Difficulty) -> Self {
        let (realm, vines) = course();
        Self::within(realm, vines, difficulty)
    }

    fn within(realm: Realm, vines: Vines, difficulty: Difficulty) -> Self {
        Self::go_on(realm, vines, Progress::new(HeroId::Ambra, difficulty, 1))
    }

    fn go_on(realm: Realm, vines: Vines, progress: Progress) -> Self {
        let mut app = App::new();
        app.add_plugins((TimePlugin, StatesPlugin, ContractsPlugin, PlayerPlugin))
            .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
            .insert_resource(realm)
            .insert_resource(vines)
            .insert_resource(Game(progress));
        app.finish();
        app.cleanup();
        app.update();
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::InGame);
        let mut play = Self(app);
        play.steps(20);
        play
    }

    /// One step with an intent.
    fn step(&mut self, intent: Intent) {
        self.0.insert_resource(intent);
        self.0.update();
        if std::env::var_os("TRACE").is_some() {
            let action = self.action();
            let world = self.0.world_mut();
            let mut heroes = world.query::<(&Body, &crate::motion::Motion)>();
            for (body, motion) in heroes.iter(world) {
                let (feet, speed) = (body.mover.feet, body.mover.velocity.length());
                println!("{feet:.2} {speed:.1} m/s {action:?} {motion}");
            }
        }
        self.0.insert_resource(Intent::default());
    }

    /// Everything counts that has happened since the hero came into the world.
    fn seconds(&self) -> f32 {
        self.0.world().resource::<Time<Fixed>>().elapsed_secs()
    }

    fn steps(&mut self, count: u32) {
        (0..count).for_each(|_| self.step(Intent::default()));
    }

    fn until(&mut self, what: &str, longest: f32, mut has_happened: impl FnMut(&mut Self) -> bool) -> f32 {
        for step in 0..(longest * 60.0) as u32 {
            if has_happened(self) {
                return step as f32 / 60.0;
            }
            self.steps(1);
        }
        panic!("waited in vain for: {what}, at {:?} {:?}", self.feet(), self.way());
    }

    fn hero<T: Component + Clone>(&mut self) -> T {
        let world = self.0.world_mut();
        world
            .query_filtered::<&T, With<Hero>>()
            .single(world)
            .expect("there is one hero")
            .clone()
    }

    fn feet(&mut self) -> Vec3 {
        self.hero::<Body>().mover.feet
    }

    fn way(&mut self) -> Way {
        self.hero()
    }

    fn is_on_ground(&mut self) -> bool {
        self.hero::<Body>().mover.ground.is_some()
    }

    fn action(&self) -> MainAction {
        *self.0.world().resource()
    }

    fn enter(&mut self) {
        self.step(Intent {
            main: true,
            ..default()
        });
    }

    /// A ray to a place from above the hero, where nothing is in the way that is not in his way too.
    fn ray(&mut self, to: Vec3) -> Ray3d {
        let eye = self.feet() + Vec3::Y * 3.5;
        Ray3d::new(eye, Dir3::new(to - eye).expect("a direction"))
    }

    fn click(&mut self, at: Vec3) {
        let pointer = Some(self.ray(at));
        self.step(Intent {
            pointer,
            click: true,
            is_held: true,
            ..default()
        });
    }

    fn vine(&self, index: usize) -> Vine {
        self.0.world().resource::<Vines>().0[index]
    }

    fn floor(&self, index: usize) -> Vec3 {
        self.0.world().resource::<Realm>().solids.floors()[index].center
    }

    fn stands_on(&mut self, floor: usize) -> bool {
        let center = self.floor(floor);
        let feet = self.feet();
        self.is_on_ground() && (feet.y - center.y).abs() < 0.1 && flat(feet - center).length() < 3.3
    }

    fn messages<M: Message + Clone>(&mut self) -> Vec<M> {
        self.0.world_mut().resource_mut::<Messages<M>>().drain().collect()
    }

    /// From the start up the ladder to the first platform.
    fn climb_up(&mut self) {
        self.click(self.vine(4).tip + Vec3::Y * 2.0);
        self.until("the first platform", 12.0, |play| play.stands_on(0));
    }
}

/// With the pointer and Enter: click on a vine, swing, let go.
fn run_the_course_by_pointer(difficulty: Difficulty) -> f32 {
    let mut play = Play::new(difficulty);
    play.climb_up();
    for vine in 0..4 {
        // Around the trunk to where the vine can be seen.
        let (grip, center) = (play.vine(vine).tip, play.floor(vine));
        let ahead = flat(grip - center).normalize();
        let aside = Vec3::new(ahead.z, 0.0, -ahead.x);
        let aside = aside * aside.dot(play.feet() - center).signum();
        for place in [center + aside * 2.3, center + ahead * 2.2] {
            play.click(place);
            play.until("the way around the trunk", 5.0, |play| {
                flat(play.feet() - place).length() < 0.6
            });
        }
        play.click(grip + Vec3::Y);
        play.until("a hold on the vine", 8.0, |play| play.way() == Way::Vine(vine));
        // The pointer rests on the next platform.
        let next = play.floor(vine + 1);
        for tries in 0.. {
            assert!(tries < 600, "never gets across");
            let pointer = Some(play.ray(next));
            play.step(Intent { pointer, ..default() });
            let (feet, body) = (play.feet(), play.hero::<Body>());
            let speed = body.mover.velocity.z;
            let gap = (feet.z - next.z) - 3.2;
            // A player lets go near the end of the swing.
            if gap < 0.8 && speed < 0.0 && speed > -4.0 {
                break;
            }
        }
        assert_eq!(play.action(), MainAction::LetGo);
        play.enter();
        play.until("the next platform", 4.0, |play| play.stands_on(vine + 1));
    }
    play.seconds()
}

#[test]
fn the_course_can_be_played_with_the_pointer_and_enter() {
    for difficulty in [Difficulty::Facile, Difficulty::Medio] {
        let seconds = run_the_course_by_pointer(difficulty);
        println!("{difficulty:?}: {seconds} s");
        assert!(seconds < 60.0, "{difficulty:?} takes {seconds} s");
    }
}

/// With W, A, S, D and Enter alone, as somebody plays who never touches the pointer.
fn run_the_course_by_keys(difficulty: Difficulty) -> f32 {
    let mut play = Play::new(difficulty);
    let go = |play: &mut Play, way: Vec3, main: bool| {
        play.step(Intent {
            go: flat(way).normalize_or_zero(),
            main,
            ..default()
        });
        assert!(play.seconds() < 60.0, "too slow, at {}", play.feet());
    };
    // To the ladder and up.
    while play.action() != MainAction::Grab(4) {
        go(&mut play, Vec3::NEG_Z, false);
    }
    play.enter();
    play.until("the first platform", 12.0, |play| play.stands_on(0));
    for vine in 0..4 {
        let (center, next) = (play.floor(vine), play.floor(vine + 1));
        // Around the trunk in the middle of the platform.
        let (feet, ahead) = (play.feet(), flat(next - center).normalize());
        let aside = Vec3::new(ahead.z, 0.0, -ahead.x);
        let aside = aside * aside.dot(feet - center).signum();
        for place in [center + aside * 2.1 - ahead * 0.5, center + aside * 1.2 + ahead * 2.0] {
            while flat(place - play.feet()).length() > 0.3 {
                let way = place - play.feet();
                go(&mut play, way, false);
            }
        }
        while play.action() != MainAction::Grab(vine) {
            let way = play.vine(vine).tip - play.feet();
            go(&mut play, way, false);
        }
        play.enter();
        play.until("a hold on the vine", 5.0, |play| play.way() == Way::Vine(vine));
        // W all the time, and Enter as soon as the next platform is close.
        loop {
            go(&mut play, next - center, false);
            let (feet, velocity) = (play.feet(), play.hero::<Body>().mover.velocity);
            let gap = flat(next - feet).length() - 3.2;
            if gap < 1.0 && velocity.dot(ahead) > 0.0 && feet.y > next.y - 0.2 {
                break;
            }
        }
        go(&mut play, next - center, true);
        play.until("the next platform", 5.0, |play| play.stands_on(vine + 1));
    }
    play.seconds()
}

#[test]
fn the_course_can_be_played_with_the_keys_alone() {
    for difficulty in Difficulty::ALL {
        let seconds = run_the_course_by_keys(*difficulty);
        println!("{difficulty:?}: {seconds} s");
        assert!(seconds < 60.0, "{difficulty:?} takes {seconds} s");
    }
}

/// The trackpad without any key: a click on a vine leaps there, a click on a platform lets go in time.
#[test]
fn clicks_alone_lead_from_platform_to_platform() {
    for difficulty in [Difficulty::Facile, Difficulty::Medio] {
        let mut play = Play::new(difficulty);
        play.climb_up();
        for vine in 0..2 {
            let (center, next) = (play.floor(vine), play.floor(vine + 1));
            let ahead = flat(next - center).normalize();
            let aside = Vec3::new(ahead.z, 0.0, -ahead.x);
            let aside = aside * aside.dot(play.feet() - center).signum();
            for place in [center + aside * 2.3, center + ahead * 2.2] {
                play.click(place);
                play.until("the way around the trunk", 5.0, |play| {
                    flat(play.feet() - place).length() < 0.6
                });
            }
            play.click(play.vine(vine).tip + Vec3::Y);
            play.until("a hold on the vine", 5.0, |play| play.way() == Way::Vine(vine));
            play.click(next - ahead * 2.2);
            play.until("the next platform", 12.0, |play| play.stands_on(vine + 1));
        }
    }
}

/// Nothing but clicks on the platform where the player wants to be, the first one from below.
#[test]
fn a_click_on_a_platform_leads_there_by_the_vine_in_between() {
    for difficulty in [Difficulty::Facile, Difficulty::Medio] {
        let mut play = Play::new(difficulty);
        let from_below = play.floor(0) + Vec3::new(1.5, 0.0, 1.5);
        let eye = play.feet() + Vec3::new(0.0, 3.0, 4.0);
        play.step(Intent {
            pointer: Some(Ray3d::new(eye, Dir3::new(from_below - eye).unwrap())),
            click: true,
            ..default()
        });
        play.until("the first platform", 12.0, |play| play.stands_on(0));
        for next in 1..5 {
            // The player clicks on a part of the next platform that is not behind the trunk. If need be the camera looks past it.
            let (center, feet) = (play.floor(next), play.feet());
            let (solids, vines) = (
                &play.0.world().resource::<Realm>().solids,
                play.0.world().resource::<Vines>(),
            );
            let eyes = [0.0, 3.0, -3.0].map(|aside: f32| feet + Vec3::new(aside, 3.5, 5.0 - 0.3 * aside.abs()));
            let to = |eye: Vec3| {
                [0.0, 2.5, -2.5, 1.5, -1.5]
                    .map(|aside| Ray3d::new(eye, Dir3::new(center + Vec3::X * aside - eye).unwrap()))
            };
            let pointer = eyes.into_iter().flat_map(to).find(|ray| {
                let mut nearby = ts_collision::Nearby::default();
                // Not on the vine: that one would only be grabbed.
                match crate::pointer::look(*ray, solids, &mut nearby, feet, [], [], vines, |_| 1.0) {
                    crate::pointer::Spot::Place(place) => flat(place - center).length() < 3.2,
                    _ => false,
                }
            });
            assert!(pointer.is_some(), "platform {next} is hidden");
            play.step(Intent {
                pointer,
                click: true,
                ..default()
            });
            play.until("the next platform", 15.0, |play| play.stands_on(next));
        }
        let seconds = play.seconds();
        println!("{difficulty:?}: {seconds} s by clicks on platforms");
        assert!(seconds < 60.0);
        // On the same platform a click is only a place to run to, and across the whole forest it leads over all the vines in between.
        play.click(play.floor(4) + Vec3::Z * 2.0);
        play.steps(60);
        assert!(play.stands_on(4), "at {}", play.feet());
        play.click(play.floor(1));
        play.until("the platform behind three vines", 30.0, |play| play.stands_on(1));
    }
}

/// The platform around the great tree is so wide that the vine at its rim is far away from the other side.
#[test]
fn a_click_leads_across_a_wide_platform_and_over_the_vine_at_its_rim() {
    const LEVEL: f32 = 10.0;
    let wide = Floor {
        center: Vec3::Y * LEVEL,
        radius: 8.0,
    };
    let next = Floor {
        center: Vec3::new(0.0, LEVEL, -21.0),
        radius: 3.0,
    };
    let trunk = |floor: Floor, radius| Capsule::new(floor.center.with_y(-2.0), floor.center.with_y(40.0), radius);
    let trunks = vec![trunk(wide, 2.2), trunk(next, 0.9)];
    let realm = Realm {
        solids: Solids::new(100.0, 101, |_, _| 0.0, trunks, vec![wide, next]),
        places: Places {
            start: wide.center + Vec3::Z * 7.0,
            ..default()
        },
    };
    let vines = Vines(vec![Vine::new(Vec3::new(0.0, LEVEL + 13.0, -13.0), 12.0)]);
    let mut play = Play::within(realm, vines, Difficulty::Medio);
    assert!(play.feet().y > LEVEL - 0.1);
    let from_above = next.center + Vec3::new(1.0, 3.0, 1.8);
    play.step(Intent {
        pointer: Some(Ray3d::new(from_above, Dir3::NEG_Y)),
        click: true,
        ..default()
    });
    play.until("the other platform", 15.0, |play| play.stands_on(1));
}

#[test]
fn the_hero_gets_to_every_place_that_is_clicked_and_stands_still_there() {
    let mut play = Play::new(Difficulty::Facile);
    let mut rng = Rng::new(11, "clicks");
    let mut longest: f32 = 0.0;
    for click in 0..50 {
        let feet = play.feet();
        let goal = loop {
            let way = rng.heading() * rng.range(1.0, 32.0);
            let (x, z) = (feet.x + way.x, feet.z + way.z);
            let realm = play.0.world().resource::<Realm>();
            let is_free = realm
                .solids
                .capsules()
                .iter()
                .all(|trunk| flat(trunk.segment.a - Vec3::new(x, 0.0, z)).length() > trunk.radius + 0.4);
            if x.abs() < 55.0 && (-70.0..35.0).contains(&z) && is_free {
                break Vec3::new(x, realm.solids.ground(x, z), z);
            }
        };
        // From high above, so that no trunk hides the goal.
        let eye = goal + Vec3::Y * 9.0;
        play.step(Intent {
            pointer: Some(Ray3d::new(eye, Dir3::NEG_Y)),
            click: true,
            is_held: true,
            ..default()
        });
        let seconds = play.until("the end of the way", 12.0, |play| {
            play.hero::<Body>().mover.velocity.length() < 0.01 && flat(play.feet() - goal).length() < 0.05
        });
        longest = longest.max(seconds - flat(goal - feet).length() / 6.0);
        let there = play.feet();
        for _ in 0..30 {
            play.steps(1);
            assert!(
                play.feet().distance(there) < 1e-3,
                "click {click}: does not stand still at {there}"
            );
        }
    }
    assert!(longest < 2.0, "a detour of {longest} s");
}

/// On a trackpad a click easily lasts a third of a second.
#[test]
fn a_slow_click_is_still_a_click() {
    let mut play = Play::new(Difficulty::Facile);
    let hold = |play: &mut Play, at: Vec3, steps: u32| {
        let eye = play.feet() + Vec3::new(0.0, 3.5, 5.0);
        for step in 0..steps {
            play.step(Intent {
                pointer: Some(Ray3d::new(eye, Dir3::new(at - eye).unwrap())),
                click: step == 0,
                is_held: true,
                ..default()
            });
        }
    };
    let height = play.0.world().resource::<Realm>().solids.ground(5.0, 0.0);
    let goal = Vec3::new(5.0, height, 0.0);
    hold(&mut play, goal, 22);
    play.until("the end of the way", 5.0, |play| {
        flat(play.feet() - goal).length() < 1.0
    });
    let platform = play.floor(0) + Vec3::new(1.5, 0.0, 1.5);
    hold(&mut play, platform, 22);
    play.until("the platform", 15.0, |play| play.stands_on(0));
    // On from the end of the ladder to where the click was
    play.steps(60);
    assert!(play.feet().x > 0.8, "at {}", play.feet());
}

/// The arc begins in the step in which the hands open, or one would see the hero stop for a moment.
#[test]
fn a_release_never_stands_still() {
    let mut play = Play::new(Difficulty::Facile);
    play.climb_up();
    play.click(Vec3::new(2.3, 10.0, 0.0));
    play.steps(60);
    play.click(play.floor(0) + Vec3::new(1.0, 0.0, -2.0));
    play.steps(60);
    play.click(play.vine(0).tip + Vec3::Y);
    play.until("a hold on the vine", 5.0, |play| play.way() == Way::Vine(0));
    play.click(play.floor(1));
    let mut last = play.feet();
    while !play.is_on_ground() {
        play.steps(1);
        let feet = play.feet();
        assert!(feet.distance(last) > 0.02, "stands still in the air at {feet}");
        last = feet;
    }
    assert!(play.stands_on(1));
}

#[test]
fn whoever_holds_the_button_runs_after_the_pointer_and_stops_when_it_is_let_go() {
    let mut play = Play::new(Difficulty::Facile);
    let goal = |step: i32| Vec3::new(step as f32 * 0.05, 0.0, -20.0);
    for step in 0..120 {
        let pointer = Some(Ray3d::new(goal(step) + Vec3::Y * 9.0, Dir3::NEG_Y));
        play.step(Intent {
            pointer,
            click: step == 0,
            is_held: true,
            ..default()
        });
    }
    let running = play.hero::<Body>().mover.velocity;
    assert!(running.length() > 5.5, "{running}");
    play.steps(15);
    assert!(
        play.hero::<Body>().mover.velocity.length() < 0.01,
        "stops within a quarter of a second"
    );
    // The pointer rests on the hero itself.
    let feet = play.feet();
    for step in 0..60 {
        let pointer = Some(Ray3d::new(feet + Vec3::new(0.1, 9.0, 0.1), Dir3::NEG_Y));
        play.step(Intent {
            pointer,
            click: step == 0,
            is_held: true,
            ..default()
        });
    }
    assert!(play.feet().distance(feet) < 0.3);
}

#[test]
fn the_hero_starts_stops_and_turns_quickly() {
    let mut play = Play::new(Difficulty::Facile);
    let go = |play: &mut Play, way: Vec3, steps: u32| {
        for _ in 0..steps {
            play.step(Intent { go: way, ..default() });
        }
        play.hero::<Body>().mover.velocity
    };
    assert!(go(&mut play, Vec3::X, 1).x > 0.5, "moves in the very first step");
    assert!(
        (go(&mut play, Vec3::X, 9).x - 6.0).abs() < 0.1,
        "at full speed after a sixth of a second"
    );
    assert!(
        go(&mut play, Vec3::NEG_X, 15).x < -4.0,
        "turns around within a quarter of a second"
    );
    go(&mut play, Vec3::ZERO, 7);
    assert!(
        play.hero::<Body>().mover.velocity.length() < 0.01,
        "stops after a tenth of a second"
    );
}

#[test]
fn a_dodge_is_a_roll_of_four_metres_and_makes_untouchable() {
    let mut play = Play::new(Difficulty::Facile);
    let feet = play.feet();
    play.step(Intent {
        go: Vec3::X,
        dodge: true,
        ..default()
    });
    assert_eq!(play.way(), Way::Dash);
    assert_eq!(play.hero::<Act>().deed, Some(Deed::Dodge));
    assert!((play.hero::<Conditions>().untouchable - 0.35).abs() < 0.02);
    play.until("the end of the roll", 1.0, |play| play.way() == Way::Free);
    let way = play.feet() - feet;
    assert!((3.8..4.4).contains(&way.x) && way.z.abs() < 0.1, "{way}");
    // Another one only after a moment.
    play.step(Intent {
        dodge: true,
        ..default()
    });
    assert_eq!(play.way(), Way::Free);
}

#[test]
fn nobody_rolls_off_a_platform() {
    let mut play = Play::new(Difficulty::Facile);
    play.climb_up();
    for _ in 0..5 {
        play.step(Intent {
            go: Vec3::Z,
            dodge: true,
            ..default()
        });
        play.steps(60);
        assert!(play.stands_on(0), "at {}", play.feet());
    }
}

/// With the bow a click on an enemy is only for the fights. Everything else about clicks on enemies: `chase.rs`.
#[test]
fn a_click_on_an_enemy_does_not_move_the_hero_and_a_strike_turns_it_there() {
    let mut play = Play::new(Difficulty::Facile);
    let feet = play.feet();
    let place = feet + Vec3::new(4.0, 0.0, 0.5);
    let enemy = (
        Enemy {
            kind: EnemyKind::ALL[0],
        },
        Body::new(ts_collision::Shape::HERO, place, 0.0),
    );
    let enemy = play.0.world_mut().spawn(enemy).id();
    play.click(place + Vec3::Y);
    play.steps(60);
    assert!(play.feet().distance(feet) < 0.05, "{}", play.feet());
    // While it strikes, it looks there and moves slowly.
    play.0.world_mut().resource_mut::<Target>().0 = Some(enemy);
    let world = play.0.world_mut();
    let mut acts = world.query_filtered::<&mut Act, With<Hero>>();
    *acts.single_mut(world).unwrap() = Act {
        deed: Some(Deed::Attack(0)),
        seconds: 0.0,
        lasts: 0.5,
    };
    for _ in 0..15 {
        play.step(Intent {
            go: Vec3::Z,
            ..default()
        });
    }
    let body = play.hero::<Body>();
    assert!(body.forward().x > 0.9, "{}", body.forward());
    assert!((1.0..3.0).contains(&body.mover.velocity.z), "{}", body.mover.velocity);
}

#[test]
fn a_dash_covers_its_way() {
    let mut play = Play::new(Difficulty::Facile);
    let feet = play.feet();
    play.0.world_mut().write_message(Dash {
        way: Vec3::new(0.0, 0.0, 12.0),
        seconds: 0.4,
    });
    play.until("the end of the dash", 1.0, |play| {
        play.way() == Way::Free && flat(play.feet() - feet).length() > 5.0
    });
    play.steps(20);
    let way = flat(play.feet() - feet);
    assert!((11.5..13.2).contains(&way.z), "{way}");
}

#[test]
fn a_long_fall_is_told_and_a_short_one_is_not() {
    for (height, expected) in [(5.0, None), (10.0, Some(36.0))] {
        let mut play = Play::new(Difficulty::Medio);
        let world = play.0.world_mut();
        let mut bodies = world.query_filtered::<&mut Body, With<Hero>>();
        let mut body = bodies.single_mut(world).unwrap();
        let feet = body.mover.feet + Vec3::Y * height;
        body.teleport(feet, 0.0);
        play.messages::<Strike>();
        let mut strikes = vec![];
        for _ in 0..120 {
            play.steps(1);
            strikes.extend(play.messages::<Strike>());
        }
        assert!(play.is_on_ground());
        let harm: Vec<_> = strikes.iter().map(|strike| (strike.harm, strike.by)).collect();
        match expected {
            None => assert!(harm.is_empty(), "{harm:?}"),
            Some(damage) => {
                assert_eq!(harm, [(Harm::Fall, None)]);
                assert!((strikes[0].damage - damage).abs() < 2.0, "{}", strikes[0].damage);
            }
        }
    }
}

#[test]
fn blows_push_the_hero_and_a_stun_holds_it() {
    let mut play = Play::new(Difficulty::Facile);
    let feet = play.feet();
    let to = {
        let world = play.0.world_mut();
        world.query_filtered::<Entity, With<Hero>>().single(world).unwrap()
    };
    let strike = Strike {
        to,
        by: None,
        damage: 5.0,
        harm: Harm::Blunt,
        at: feet,
        push: Vec3::X * 6.0,
        stun: 0.0,
    };
    play.0.world_mut().write_message(Wound {
        strike,
        lost: 5.0,
        is_critical: false,
    });
    play.steps(60);
    let pushed = play.feet() - feet;
    assert!((0.5..1.5).contains(&pushed.x), "{pushed}");
    play.0.world_mut().get_mut::<Conditions>(to).unwrap().stunned = 5.0;
    let feet = play.feet();
    for _ in 0..30 {
        play.step(Intent {
            go: Vec3::X,
            dodge: true,
            ..default()
        });
    }
    assert!(play.feet().distance(feet) < 0.01, "a stunned hero stays where it is");
}

#[test]
fn a_vine_swings_on_after_the_release_and_comes_to_rest() {
    let mut play = Play::new(Difficulty::Facile);
    play.climb_up();
    let rest = play.vine(0).tip;
    play.click(Vec3::new(-2.0, 10.0, 0.0));
    play.steps(60);
    play.click(play.floor(0) + Vec3::new(0.4, 0.0, -2.2));
    play.steps(60);
    play.click(rest + Vec3::Y);
    play.until("a hold on the vine", 5.0, |play| play.way() == Way::Vine(0));
    play.steps(60);
    play.enter();
    let moving = play.vine(0).tip;
    play.steps(30);
    assert!(play.vine(0).tip.distance(moving) > 0.5);
    play.steps(60 * 40);
    assert_eq!(play.vine(0).tip, rest);
}

#[test]
fn a_kept_game_goes_on_where_it_was_kept() {
    let mut play = Play::new(Difficulty::Facile);
    play.click(Vec3::new(6.0, 0.0, 14.0));
    play.steps(150);
    let kept = play.feet();
    let set = |play: &mut Play, share: f32| {
        let world = play.0.world_mut();
        let (mut life, mut energy) = world.query::<(&mut Life, &mut Energy)>().single_mut(world).unwrap();
        (life.now, energy.now) = (life.full * share, energy.full * share);
    };
    set(&mut play, 0.4);
    play.0.world_mut().resource_mut::<NextState<Phase>>().set(Phase::Paused);
    play.steps(2);
    play.0.world_mut().write_message(Keep);
    play.steps(1);
    assert_eq!(play.messages::<SaveNow>().len(), 1);
    let progress = play.0.world().resource::<Game>().0.clone();
    assert!((progress.life - 0.4).abs() < 1e-4 && (progress.energy - 0.4).abs() < 1e-4);
    assert!(
        progress
            .place
            .is_some_and(|place| Vec3::from_array(place).distance(kept) < 0.05)
    );
    assert!(
        (2.4..3.2).contains(&progress.seconds_played),
        "{}",
        progress.seconds_played
    );

    // Whoever loads the game goes on right there, with what he had.
    let (realm, vines) = course();
    let mut again = Play::go_on(realm, vines, progress);
    assert!(again.feet().distance(kept) < 0.1, "{} instead of {kept}", again.feet());
    assert!((again.hero::<Life>().share() - 0.4).abs() < 0.01);

    // The hero leaves with the game.
    again
        .0
        .world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::MainMenu);
    again.steps(2);
    let world = again.0.world_mut();
    assert_eq!(world.query::<&Hero>().iter(world).count(), 0);
}

/// "Continua dall'ultimo altare" is meant literally, wherever the player has saved since then.
#[test]
fn after_a_defeat_the_hero_gets_up_at_the_last_altar() {
    let altar = course().0.places.altars[0];
    let keep_at = |play: &mut Play, place: Vec3| {
        let world = play.0.world_mut();
        let mut bodies = world.query_filtered::<&mut Body, With<Hero>>();
        bodies.single_mut(world).unwrap().teleport(place + Vec3::Y * 0.05, 0.0);
        play.steps(20);
        play.0.world_mut().write_message(Keep);
        play.steps(1);
        play.feet()
    };
    let fall = |play: &mut Play| {
        let world = play.0.world_mut();
        world.query::<&mut Life>().single_mut(world).unwrap().now = 0.0;
        world.resource_mut::<NextState<Phase>>().set(Phase::Fallen);
        play.steps(2);
        play.0.world_mut().write_message(Respawn);
        play.0
            .world_mut()
            .resource_mut::<NextState<Phase>>()
            .set(Phase::Running);
        play.steps(20);
        assert_eq!((play.hero::<Life>().share(), play.hero::<Energy>().now), (1.0, 100.0));
        play.feet()
    };
    let far = Vec3::new(20.0, 1.0, 20.0);
    let start = Play::new(Difficulty::Facile).feet();
    // No altar yet: at the start of the forest
    let mut play = Play::new(Difficulty::Facile);
    keep_at(&mut play, far);
    let up = fall(&mut play);
    assert!(up.distance(start) < 0.1, "{up} instead of {start}");
    // Rests, and saves twice on the way: still at the altar, also after the second defeat
    let rest = keep_at(&mut play, altar + Vec3::X * 2.0);
    for place in [far, -far.with_y(-1.0)] {
        keep_at(&mut play, place);
        let up = fall(&mut play);
        assert!(up.distance(rest) < 0.1, "{up} instead of {rest}");
    }
    // The game that was saved on the way is loaded, and he is defeated then
    let on_the_way = keep_at(&mut play, altar + Vec3::new(8.0, 0.0, 3.0));
    let progress = play.0.world().resource::<Game>().0.clone();
    let (realm, vines) = course();
    let mut again = Play::go_on(realm, vines, progress);
    assert!(again.feet().distance(on_the_way) < 0.1, "goes on where he was");
    let up = fall(&mut again);
    assert!(up.distance(rest) < 0.1, "{up} instead of {rest}");
}

#[test]
fn enter_means_the_seed_and_then_the_heart_where_no_vine_is_in_reach() {
    let mut play = Play::new(Difficulty::Facile);
    assert_eq!(play.action(), MainAction::Attack);
    let put = |play: &mut Play, place: Vec3| {
        let world = play.0.world_mut();
        let mut bodies = world.query_filtered::<&mut Body, With<Hero>>();
        bodies.single_mut(world).unwrap().teleport(place + Vec3::Y * 0.05, 0.0);
        play.steps(10);
        play.action()
    };
    let places = play.0.world().resource::<Realm>().places.clone();
    assert_eq!(put(&mut play, places.seeds[1] + Vec3::X), MainAction::TakeSeed(1));
    assert_eq!(
        put(&mut play, places.heart),
        MainAction::Attack,
        "not without the seeds"
    );
    play.0.world_mut().resource_mut::<Game>().0.seeds_found = 0b111;
    assert_eq!(put(&mut play, places.heart), MainAction::Rekindle);
    assert_eq!(
        put(&mut play, places.seeds[1]),
        MainAction::Attack,
        "nobody takes a seed twice"
    );
    play.0.world_mut().resource_mut::<Game>().0.is_won = true;
    assert_eq!(put(&mut play, places.heart), MainAction::Attack, "it burns already");
}

/// At the rim of the first platform, in front of the vine that leads to the second one.
fn at_the_first_vine(difficulty: Difficulty) -> Play {
    let mut play = Play::new(difficulty);
    let center = play.floor(0);
    let ahead = flat(play.floor(1) - center).normalize();
    let world = play.0.world_mut();
    let mut bodies = world.query_filtered::<&mut Body, With<Hero>>();
    let mut body = bodies.single_mut(world).unwrap();
    body.teleport(center + ahead * 2.4 + Vec3::Y * 0.05, 0.0);
    body.turn_to(ahead, 9.0);
    play.steps(20);
    assert_eq!(play.action(), MainAction::Grab(0));
    play
}

/// Impatient players click twice. The second click must not take back the first one.
#[test]
fn the_same_click_again_during_the_leap_still_leads_to_the_platform() {
    for difficulty in [Difficulty::Facile, Difficulty::Medio] {
        for steps in [3, 15, 30, 40] {
            let mut play = at_the_first_vine(difficulty);
            let place = play.floor(1) + Vec3::new(1.4, 0.0, 1.8);
            play.click(place);
            play.until("the leap", 3.0, |play| !play.is_on_ground());
            play.steps(steps);
            assert!(!play.is_on_ground() && play.way() == Way::Free, "still in the air");
            play.click(place);
            play.until("the platform that was clicked twice", 12.0, |play| play.stands_on(1));
        }
    }
}

/// The hero leaps to the vine already: Enter once more must not make him miss it.
#[test]
fn enter_twice_still_catches_the_vine() {
    for difficulty in [Difficulty::Facile, Difficulty::Medio, Difficulty::Difficile] {
        for steps in [1, 4, 8, 12, 24] {
            let mut play = at_the_first_vine(difficulty);
            play.enter();
            play.steps(steps);
            play.enter();
            let mut is_caught = false;
            for _ in 0..90 {
                play.steps(1);
                is_caught |= play.way() == Way::Vine(0);
            }
            assert!(
                is_caught,
                "{difficulty:?}: missed after a second Enter {steps} steps after the first"
            );
        }
    }
}

/// A click on the way up counts as soon as the hero has arrived there.
#[test]
fn a_click_on_the_ladder_is_not_forgotten() {
    let mut play = Play::new(Difficulty::Facile);
    play.click(play.vine(4).tip + Vec3::Y * 2.0);
    play.until("the ladder", 6.0, |play| matches!(play.way(), Way::Climb(..)));
    play.steps(60);
    let place = play.floor(0) + Vec3::new(2.3, 0.0, -1.0);
    let eye = place + Vec3::new(1.0, 5.0, 3.0);
    play.step(Intent {
        pointer: Some(Ray3d::new(eye, Dir3::new(place - eye).unwrap())),
        click: true,
        ..default()
    });
    play.until("the place that was clicked on the ladder", 10.0, |play| {
        flat(play.feet() - place).length() < 0.5
    });
}

/// Nobody gets from one platform to a ladder that hangs from the next one. Whoever clicks right on it wants to get over there.
#[test]
fn a_click_on_the_ladder_of_the_next_platform_leads_over_there() {
    let (realm, mut vines) = course();
    let floors = realm.solids.floors();
    let rim = floors[1].center + flat(floors[0].center - floors[1].center).normalize() * (floors[1].radius - 0.1);
    vines.0.push(Vine::ladder(rim, rim.y - 1.0));
    let mut play = Play::within(realm, vines, Difficulty::Facile);
    play.climb_up();
    // Around the trunk to where the ladder can be seen.
    let center = play.floor(0);
    let ahead = flat(rim - center).normalize();
    let aside = Vec3::new(ahead.z, 0.0, -ahead.x);
    let aside = aside * aside.dot(play.feet() - center).signum();
    for place in [center + aside * 2.3, center + ahead * 2.2] {
        play.click(place);
        play.until("the way around the trunk", 5.0, |play| {
            flat(play.feet() - place).length() < 0.6
        });
    }
    play.click(rim);
    play.until("the next platform", 15.0, |play| play.stands_on(1));
}

/// Whoever holds the button and points ahead runs through the forest. A thin trunk on the way is no goal.
#[test]
fn the_held_button_leads_around_a_trunk() {
    for radius in [0.15, 0.3, 1.2] {
        let trunk = Capsule::new(Vec3::Y * -2.0, Vec3::Y * 20.0, radius);
        let realm = Realm {
            solids: Solids::new(80.0, 81, |_, _| 0.0, vec![trunk], vec![]),
            places: Places {
                start: Vec3::Z * 10.0,
                ..default()
            },
        };
        let mut play = Play::within(realm, Vines::default(), Difficulty::Facile);
        // The pointer rests above the hero in the picture, as the camera behind him shows it.
        for step in 0..60 * 6 {
            let eye = play.feet() + Vec3::new(0.0, 3.0, 5.0);
            let pointer = Some(Ray3d::new(eye, Dir3::new(Vec3::new(0.0, -0.12, -1.0)).unwrap()));
            play.step(Intent {
                pointer,
                click: step == 0,
                is_held: true,
                ..default()
            });
        }
        let feet = play.feet();
        assert!(feet.z < -5.0, "stands before a trunk of radius {radius} at {feet}");
    }
}

/// Enter leads to the vine, and a click in the air says where to go from there.
#[test]
fn a_click_in_the_air_counts_as_soon_as_the_hero_holds_the_vine() {
    for difficulty in [Difficulty::Facile, Difficulty::Medio] {
        for steps in [1, 20, 45] {
            let mut play = at_the_first_vine(difficulty);
            play.enter();
            play.steps(steps);
            assert!(!play.is_on_ground() && play.way() == Way::Free, "still in the air");
            play.click(play.floor(1) + Vec3::new(1.4, 0.0, 1.8));
            play.until("the platform that was clicked in the air", 12.0, |play| {
                play.stands_on(1)
            });
        }
    }
    // The last click counts, also back to where he comes from.
    let mut play = at_the_first_vine(Difficulty::Facile);
    play.click(play.floor(1) + Vec3::new(1.4, 0.0, 1.8));
    play.until("the leap", 3.0, |play| !play.is_on_ground());
    play.steps(10);
    let back = play.floor(0) + Vec3::new(2.2, 0.0, 0.6);
    play.click(back);
    play.until("the place on the first platform", 15.0, |play| {
        play.is_on_ground() && play.feet().distance(back) < 0.1
    });
}

/// Who does not move the pointer clicks on the same thing once more, even if the picture has moved on meanwhile.
#[test]
fn a_second_click_with_the_pointer_at_rest_changes_nothing() {
    /// From the hero to the camera, which never turns here. So a pointer at rest is a ray that never turns.
    const EYE: Vec3 = Vec3::new(1.5, 3.5, 3.0);
    fn point(play: &mut Play, direction: Vec3, click: bool) {
        let ray = Ray3d::new(play.feet() + EYE, Dir3::new(direction).expect("a direction"));
        play.step(Intent {
            pointer: Some(ray),
            click,
            is_held: click,
            ..default()
        });
    }
    let click_twice = |steps: u32, aside: Vec3| {
        let mut play = at_the_first_vine(Difficulty::Medio);
        play.0.world_mut().spawn((MainCamera, Transform::default()));
        let direction = play.floor(1) + Vec3::new(1.4, 0.0, 2.4) - play.feet() - EYE;
        point(&mut play, direction, true);
        play.until("the leap", 3.0, |play| !play.is_on_ground());
        for _ in 0..steps {
            point(&mut play, direction, false);
        }
        point(&mut play, direction + aside, true);
        (0..60 * 12).any(|_| {
            play.steps(1);
            play.stands_on(1)
        })
    };
    for steps in [2, 10, 25, 40, 70] {
        assert!(click_twice(steps, Vec3::ZERO), "{steps} steps after the leap");
    }
    // It does count if the pointer has moved: to the ground far behind the platform.
    assert!(!click_twice(25, Vec3::Y * 1.5));
    // And always on foot. Whoever taps on the ground ahead of the hero again and again keeps him running.
    let mut play = Play::new(Difficulty::Medio);
    play.0.world_mut().spawn((MainCamera, Transform::default()));
    let start = play.feet();
    for step in 0..120 {
        point(&mut play, Vec3::new(3.0, 0.0, 0.5) - EYE, step % 15 == 0);
        let speed = play.hero::<Body>().mover.velocity.length();
        assert!(step < 15 || speed > 5.0, "{speed} m/s after {step} steps");
    }
    assert!(play.feet().distance(start) > 10.0);
}

/// A click on the ground below leads to the rim of the platform, and the next one down from there. A double click is only one.
#[test]
fn a_double_click_on_the_way_to_the_rim_does_not_lead_over_it() {
    let mut play = Play::new(Difficulty::Facile);
    play.climb_up();
    for place in [Vec3::new(2.4, 10.0, 0.8), Vec3::new(2.0, 10.0, -1.2)] {
        play.click(place);
        play.until("the place on the platform", 5.0, |play| {
            play.feet().distance(place) < 0.1
        });
    }
    play.steps(30);
    let click = |play: &mut Play| {
        let eye = play.feet() + Vec3::new(0.0, 3.5, 5.0);
        let direction = Vec3::new(14.0, 0.0, -25.0) - eye;
        play.step(Intent {
            pointer: Some(Ray3d::new(eye, Dir3::new(direction).unwrap())),
            click: true,
            ..default()
        });
    };
    click(&mut play);
    play.steps(15);
    click(&mut play);
    play.steps(60 * 3);
    let feet = play.feet();
    assert!(play.stands_on(0) && flat(feet).length() > 2.6, "at {feet}");
    // Now he waits there. The next click is meant for the ground, however often it comes.
    click(&mut play);
    play.steps(5);
    click(&mut play);
    play.until("the ground", 5.0, |play| play.is_on_ground() && play.feet().y < 1.0);
}

/// On the way up a click on the ground leads down again and on to the place, however high it seems to be in the picture.
#[test]
fn a_click_on_the_ground_leads_down_the_ladder_and_on() {
    for (x, z) in [(7.0, 9.0), (-16.0, -18.0), (22.0, -30.0)] {
        for is_repeated in [false, true] {
            let mut play = Play::new(Difficulty::Facile);
            play.click(play.vine(4).tip + Vec3::Y * 2.0);
            play.until("the ladder", 6.0, |play| matches!(play.way(), Way::Climb(..)));
            play.steps(60);
            let ground = play.0.world().resource::<Realm>().solids.ground(x, z);
            let place = Vec3::new(x, ground, z);
            for _ in 0..if is_repeated { 4 } else { 1 } {
                play.step(Intent {
                    pointer: Some(Ray3d::new(place + Vec3::Y * 20.0, Dir3::NEG_Y)),
                    click: true,
                    ..default()
                });
                play.steps(10);
            }
            play.until("the place on the ground", 12.0, |play| {
                play.is_on_ground() && flat(play.feet() - place).length() < 0.05
            });
        }
    }
}

#[test]
fn a_click_on_a_platform_is_kept_during_the_climb_however_often_it_is_repeated() {
    let place = |play: &Play| play.floor(0) + Vec3::new(2.3, 0.0, -1.0);
    for steps in [30, 90, 140, 170] {
        let mut play = Play::new(Difficulty::Medio);
        let place = place(&play);
        let click = |play: &mut Play| {
            play.step(Intent {
                pointer: Some(Ray3d::new(place + Vec3::Y * 4.0, Dir3::NEG_Y)),
                click: true,
                ..default()
            });
        };
        click(&mut play);
        for _ in 0..3 {
            play.steps(steps);
            click(&mut play);
        }
        play.until("the place on the platform", 10.0, |play| {
            play.is_on_ground() && play.feet().distance(place) < 0.1
        });
    }
}

/// The trunk with the ladder fills the picture of whoever climbs. Above the hero it means up, and below him down.
#[test]
fn a_click_on_the_trunk_of_the_ladder_says_only_up_or_down() {
    let mut play = Play::new(Difficulty::Facile);
    play.click(play.vine(4).tip + Vec3::Y * 2.0);
    play.until("the ladder", 6.0, |play| matches!(play.way(), Way::Climb(..)));
    play.steps(70);
    let mut click = |height: f32| {
        let (feet, eye) = (play.feet(), play.feet() + Vec3::new(0.0, 3.0, 5.5));
        let at = Vec3::new(0.4, feet.y + height, 1.0);
        play.step(Intent {
            pointer: Some(Ray3d::new(eye, Dir3::new(at - eye).unwrap())),
            click: true,
            is_held: true,
            ..default()
        });
        play.steps(5);
        match play.way() {
            Way::Climb(_, speed) => speed.signum(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(click(3.5), 1.0, "above him");
    assert_eq!(click(1.0), 1.0, "on himself");
    assert_eq!(click(-1.0), -1.0, "below him");
    assert_eq!(click(1.0), -1.0, "on himself");
    assert_eq!(click(3.5), 1.0, "above him again");
    play.until("the platform", 5.0, |play| play.stands_on(0));
}

/// W and S mean the vine itself. Nobody comes back to an earlier click after that.
#[test]
fn keys_on_the_ladder_replace_the_click() {
    let mut play = Play::new(Difficulty::Facile);
    let place = play.floor(0) + Vec3::new(2.3, 0.0, -1.0);
    let pointer = Some(Ray3d::new(place + Vec3::Y * 4.0, Dir3::NEG_Y));
    play.step(Intent {
        pointer,
        click: true,
        ..default()
    });
    play.until("the ladder", 6.0, |play| matches!(play.way(), Way::Climb(..)));
    play.steps(60);
    for _ in 0..10 {
        play.step(Intent {
            go: Vec3::Z,
            ..default()
        });
    }
    play.until("the ground", 5.0, |play| play.is_on_ground());
    play.steps(120);
    assert!(play.is_on_ground() && play.feet().y < 1.0, "at {}", play.feet());
}

/// On Facile the hero lets go and flies to the next vine by himself. Enter on the way must not spoil it.
#[test]
fn enter_during_the_flight_to_the_next_vine_still_catches_it() {
    let world = || {
        let realm = Realm {
            solids: Solids::new(100.0, 101, |_, _| 0.0, vec![], vec![]),
            places: Places {
                start: Vec3::new(0.0, 12.0, 6.0),
                ..default()
            },
        };
        let vines = [0.0, -13.0].map(|z| Vine::new(Vec3::new(0.0, 25.0, z), 11.0));
        (realm, Vines(vines.to_vec()))
    };
    // Lets go in the same moment every time, and presses once more after some steps.
    let fly = |again: Option<u32>| {
        let (realm, vines) = world();
        let mut play = Play::within(realm, vines, Difficulty::Facile);
        let map = play.0.world_mut();
        let mut bodies = map.query_filtered::<&mut Body, With<Hero>>();
        let mut body = bodies.single_mut(map).unwrap();
        body.teleport(Vec3::new(0.0, 12.0, 1.0), 0.0);
        play.until("the first vine is offered", 1.0, |play| {
            play.action() == MainAction::Grab(0)
        });
        play.enter();
        play.until("a hold on it", 1.0, |play| play.way() == Way::Vine(0));
        let go = Intent {
            go: Vec3::NEG_Z,
            ..default()
        };
        loop {
            assert!(play.seconds() < 30.0, "never swings high enough");
            play.step(go);
            let body = play.hero::<Body>().mover;
            if body.feet.z < -4.0 && body.velocity.z < -3.0 {
                break;
            }
        }
        play.step(Intent { main: true, ..go });
        for step in 0..120 {
            if play.way() == Way::Vine(1) {
                return Some(step);
            }
            play.step(Intent {
                main: again == Some(step),
                ..default()
            });
        }
        None
    };
    let alone = fly(None).expect("he gets there without another press");
    assert!(alone > 20, "{alone}");
    for again in 0..alone {
        let caught = fly(Some(again));
        assert!(
            caught.is_some_and(|step| step <= alone),
            "Enter after {again} of {alone} steps: {caught:?}"
        );
    }
}

/// Only who holds the button wants to get past a trunk. A click on it, even a slow one, leads to its foot.
#[test]
fn a_click_on_a_trunk_still_leads_to_its_foot() {
    let trunk = Capsule::new(Vec3::Y * -2.0, Vec3::Y * 20.0, 0.8);
    for steps in [1, 24] {
        let realm = Realm {
            solids: Solids::new(80.0, 81, |_, _| 0.0, vec![trunk], vec![]),
            places: Places {
                start: Vec3::Z * 10.0,
                ..default()
            },
        };
        let mut play = Play::within(realm, Vines::default(), Difficulty::Facile);
        for step in 0..steps {
            let eye = play.feet() + Vec3::new(0.0, 3.0, 5.0);
            let pointer = Some(Ray3d::new(eye, Dir3::new(Vec3::new(0.0, -0.12, -1.0)).unwrap()));
            play.step(Intent {
                pointer,
                click: step == 0,
                is_held: true,
                ..default()
            });
        }
        play.steps(60 * 5);
        let feet = play.feet();
        assert!(
            (1.1..1.5).contains(&feet.z) && feet.x.abs() < 0.3,
            "after {steps} steps at {feet}"
        );
    }
}

/// The trunk in the middle of a platform hides its other side, and behind that is nothing but air.
#[test]
fn the_held_button_leads_around_the_trunk_of_a_platform_but_not_over_its_rim() {
    let mut play = Play::new(Difficulty::Facile);
    play.climb_up();
    let center = play.floor(0);
    assert!(play.feet().z > 1.5, "the trunk is ahead");
    for step in 0..60 * 4 {
        let eye = play.feet() + Vec3::new(0.0, 3.0, 5.0);
        let direction = Vec3::new(center.x, 11.5, center.z) - eye;
        play.step(Intent {
            pointer: Some(Ray3d::new(eye, Dir3::new(direction).unwrap())),
            click: step == 0,
            is_held: true,
            ..default()
        });
        assert!(
            play.feet().y > center.y - 0.2,
            "falls off after {step} steps at {}",
            play.feet()
        );
        if play.feet().z < -1.4 {
            return;
        }
    }
    panic!("never gets around the trunk, at {}", play.feet());
}

/// The thumb stays on the stick, or a finger on W, for a moment after he has landed: he runs to the rim and along it, but not over it.
/// Whoever lets go and pushes again means it.
#[test]
fn keys_that_are_down_since_the_flight_do_not_lead_over_the_rim() {
    for aside in [0.0, 0.6, -0.6] {
        let mut play = at_the_first_vine(Difficulty::Medio);
        let (center, next) = (play.floor(0), play.floor(1));
        play.enter();
        play.until("a hold on the vine", 5.0, |play| play.way() == Way::Vine(0));
        let ahead = flat(next - center).normalize();
        let go = |play: &mut Play, way: Vec3, main: bool| {
            play.step(Intent {
                go: way,
                main,
                ..default()
            });
        };
        for tries in 0.. {
            assert!(tries < 900, "never gets across");
            go(&mut play, ahead, false);
            let (feet, velocity) = (play.feet(), play.hero::<Body>().mover.velocity);
            let gap = flat(next - feet).length() - 3.2;
            if gap < 1.0 && velocity.dot(ahead) > 0.0 && feet.y > next.y - 0.2 {
                break;
            }
        }
        go(&mut play, ahead, true);
        let way = (ahead + aside * Vec3::X).normalize();
        for step in 0..60 * 4 {
            go(&mut play, way, false);
            assert!(
                play.feet().y > next.y - 0.3 || step < 60,
                "over the rim at {}",
                play.feet()
            );
        }
        assert!(play.stands_on(1), "at {}", play.feet());
        let out = flat(play.feet() - next);
        assert!(out.length() > 2.0, "he runs as far as he can: {out}");
        assert!(
            out.normalize().dot(way) > 0.95,
            "and to where the keys lead: {out}, {way}"
        );
        play.steps(1);
        for _ in 0..60 * 2 {
            go(&mut play, way, false);
        }
        assert!(play.feet().y < next.y - 3.0, "now he means it, at {}", play.feet());
    }
}

/// He lands on the second platform and has held these keys since the flight.
fn lands_with_the_keys_down() -> (Play, Vec3, Vec3) {
    let mut play = at_the_first_vine(Difficulty::Medio);
    let (center, next) = (play.floor(0), play.floor(1));
    play.enter();
    play.until("a hold on the vine", 5.0, |play| play.way() == Way::Vine(0));
    let go = flat(next - center).normalize();
    for tries in 0.. {
        assert!(tries < 900, "never gets across");
        play.step(Intent { go, ..default() });
        let (feet, velocity) = (play.feet(), play.hero::<Body>().mover.velocity);
        let gap = flat(next - feet).length() - 3.2;
        if gap < 1.0 && velocity.dot(go) > 0.0 && feet.y > next.y - 0.2 {
            break;
        }
    }
    play.step(Intent {
        go,
        main: true,
        ..default()
    });
    for tries in 0.. {
        assert!(tries < 240, "never lands, at {}", play.feet());
        play.step(Intent { go, ..default() });
        if play.stands_on(1) {
            return (play, go, next);
        }
    }
    unreachable!()
}

/// Whoever lets go in the middle of a roll has let go as well, and means it when he pushes again.
#[test]
fn keys_let_go_during_a_roll_have_been_let_go() {
    let (mut play, go, next) = lands_with_the_keys_down();
    play.step(Intent {
        go,
        dodge: true,
        ..default()
    });
    play.step(Intent { go, ..default() });
    assert_eq!(play.hero::<Act>().deed, Some(Deed::Dodge));
    play.steps(6);
    assert_eq!(play.hero::<Act>().deed, Some(Deed::Dodge), "still in the roll");
    for _ in 0..60 * 5 {
        play.step(Intent { go, ..default() });
    }
    assert!(
        play.feet().y < next.y - 3.0,
        "still up there, {:.2} m from the middle",
        flat(play.feet() - next).length()
    );
}

/// What is left of his wish leads along the rim for as long as it lasts. With the stick a little aside he runs around the platform, because the
/// camera turns after him (`follow` of camera.ron), and does not stick to the rim after one round.
#[test]
fn whoever_pushes_along_the_rim_does_not_stick_to_it() {
    /// Radians per second.
    const TURNS: f32 = 1.45;
    let (mut play, go, next) = lands_with_the_keys_down();
    let mut camera = f32::atan2(-go.x, -go.z);
    let mut still = 0;
    for step in 0..60 * 8 {
        let way = Quat::from_rotation_y(camera - 20_f32.to_radians()) * Vec3::NEG_Z;
        let before = play.feet();
        play.step(Intent { go: way, ..default() });
        let gone = flat(play.feet() - before);
        if gone.length() > 0.02 {
            let left = f32::atan2(-gone.x, -gone.z) - camera;
            let left = f32::atan2(left.sin(), left.cos());
            camera += left.clamp(-TURNS / 60.0, TURNS / 60.0);
        }
        let out = flat(play.feet() - next);
        let is_along = way.reject_from(out).length() > 0.5;
        still = if is_along && gone.length() < 0.01 { still + 1 } else { 0 };
        assert!(
            still < 30,
            "stands still after {:.1} s, {:.2} m from the middle, and the stick leads {:.0} degrees aside from outwards",
            step as f32 / 60.0,
            out.length(),
            out.angle_between(way).to_degrees()
        );
    }
}

/// Whoever points at an enemy wants to strike at it, just as whoever points at a vine wants to grab it.
#[test]
fn enter_strikes_at_the_enemy_under_the_pointer() {
    fn set_weapon(play: &mut Play, held: u8) {
        let world = play.0.world_mut();
        world.query::<&mut Hero>().single_mut(world).unwrap().held = held;
    }
    let mut play = at_the_first_vine(Difficulty::Medio);
    let enemy = play.0.world_mut().spawn((
        Enemy {
            kind: EnemyKind::ALL[0],
        },
        Body::new(ts_collision::Shape::HERO, Vec3::ZERO, 0.0),
        Life { now: 50.0, full: 50.0 },
    ));
    let enemy = enemy.id();
    play.0.world_mut().resource_mut::<Target>().0 = Some(enemy);
    let point = |play: &mut Play, at: Option<Vec3>| {
        let pointer = at.map(|at| play.ray(at));
        play.step(Intent { pointer, ..default() });
        play.action()
    };
    let rim = play.feet();
    for (ahead, aside, lower) in [
        (8.0, 2.0, 0.0),
        (8.0, 5.0, 0.0),
        (12.0, 2.0, 0.0),
        (12.0, -5.0, 0.0),
        (12.0, 2.0, 10.0),
        (18.0, 5.0, 10.0),
        (18.0, -5.0, 10.0),
    ] {
        let place = rim + Vec3::new(aside, -lower, -ahead);
        play.0.world_mut().get_mut::<Body>(enemy).unwrap().teleport(place, 0.0);
        let at = Some(place + Vec3::Y);
        assert_eq!(
            point(&mut play, at),
            MainAction::Attack,
            "with the bow, the enemy at {place}"
        );
        let pointer = Some(play.ray(place + Vec3::Y));
        play.step(Intent {
            pointer,
            main: true,
            ..default()
        });
        play.steps(20);
        assert!(play.feet().distance(rim) < 0.05, "leaps although he aims at {place}");
        // The pointer on the vine, where nobody stands behind it, and no pointer at all mean the vine.
        let grip = play.vine(0).tip + Vec3::Y * 3.0;
        assert_eq!(point(&mut play, Some(grip)), MainAction::Grab(0));
        assert_eq!(point(&mut play, None), MainAction::Grab(0));
        // Blades do not reach that far.
        set_weapon(&mut play, 1);
        assert_eq!(
            point(&mut play, at),
            MainAction::Grab(0),
            "with the blades, the enemy at {place}"
        );
        set_weapon(&mut play, 0);
        play.0.world_mut().get_mut::<Life>(enemy).unwrap().now = 0.0;
        assert_eq!(point(&mut play, at), MainAction::Grab(0), "nobody strikes at the dead");
        play.0.world_mut().get_mut::<Life>(enemy).unwrap().now = 50.0;
    }
    // Whatever was clicked there before: who holds the button on an enemy does not leap off the platform after him.
    let place = rim + Vec3::new(5.0, 0.0, -8.0);
    play.0.world_mut().spawn((MainCamera, Transform::default()));
    let intent = |play: &mut Play, click: bool| {
        let pointer = Some(play.ray(place + Vec3::Y));
        play.step(Intent {
            pointer,
            click,
            is_held: true,
            ..default()
        });
    };
    play.0
        .world_mut()
        .get_mut::<Body>(enemy)
        .unwrap()
        .teleport(Vec3::ZERO, 0.0);
    intent(&mut play, true);
    play.steps(5);
    play.0.world_mut().get_mut::<Body>(enemy).unwrap().teleport(place, 0.0);
    play.step(Intent::default());
    for step in 0..60 {
        intent(&mut play, step == 0);
    }
    assert!(play.stands_on(0), "leaps after the enemy, at {}", play.feet());
    // Right here he fights in any case.
    let place = rim + Vec3::new(3.0, 0.0, -4.0);
    play.0.world_mut().get_mut::<Body>(enemy).unwrap().teleport(place, 0.0);
    assert_eq!(point(&mut play, None), MainAction::Attack);
}
