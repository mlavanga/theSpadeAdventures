//! Water and mud: he wades where it is deep, and it splashes under his steps and where he falls in.

use ts_contracts::{Burst, Effect, PlaySound, Sound};
use ts_traversal::tuning;

use super::chase::stand;
use super::*;

/// Level ground under water up to this height, these platforms, and the hero ten metres before the middle.
fn lake(level: Option<f32>, floors: Vec<Floor>) -> Play {
    let solids = Solids::new(80.0, 81, |_, _| 0.0, vec![], floors).with_water(|_, _| level);
    let places = Places {
        start: Vec3::Z * 10.0,
        ..default()
    };
    Play::within(Realm { solids, places }, Vines::default(), Difficulty::Medio)
}

/// What is seen and heard of him.
#[derive(Default)]
struct Noticed {
    splashes: Vec<Burst>,
    dust: usize,
    steps: usize,
    landings: usize,
}

impl Noticed {
    fn step(&mut self, play: &mut Play, intent: Intent) {
        play.step(intent);
        for burst in play.messages::<Burst>() {
            match burst.effect {
                Effect::Splash => self.splashes.push(burst),
                Effect::Dust => self.dust += 1,
                _ => {}
            }
        }
        for heard in play.messages::<PlaySound>() {
            match heard.sound {
                Sound::Step => self.steps += 1,
                Sound::Land => self.landings += 1,
                _ => {}
            }
        }
    }
}

/// The key W.
fn ahead() -> Intent {
    Intent {
        go: Vec3::NEG_Z,
        ..default()
    }
}

/// 65 % of his speed at half a metre, all of it at 20 cm. With the keys and after a click. The body stands a centimetre above the ground,
/// so the exact limits are tested where they are reckoned, in `ts_traversal`.
#[test]
fn he_wades_slowly_through_deep_water_and_runs_through_a_puddle() {
    for (level, share) in [
        (None, 1.0),
        (Some(0.2), 1.0),
        (Some(0.4), 0.65),
        (Some(0.5), 0.65),
        (Some(0.85), 0.65),
    ] {
        for has_keys in [true, false] {
            let mut play = lake(level, vec![]);
            let intent = if has_keys { ahead() } else { Intent::default() };
            if !has_keys {
                play.click(Vec3::Z * -12.0);
            }
            (0..30).for_each(|_| play.step(intent));
            let from = play.feet();
            (0..60).for_each(|_| play.step(intent));
            let speed = flat(play.feet() - from).length();
            let expected = share * tuning().run.speed;
            assert!(
                (speed - expected).abs() < 0.1,
                "{speed} m/s instead of {expected} in water up to {level:?}, with keys: {has_keys}"
            );
        }
    }
}

/// The fights count on it.
#[test]
fn a_roll_through_deep_water_is_as_long_and_as_quick_as_on_land() {
    let roll = |level: Option<f32>| {
        let (mut play, mut noticed) = (lake(level, vec![]), Noticed::default());
        let from = play.feet();
        let dodge = Intent {
            dodge: true,
            ..default()
        };
        noticed.step(&mut play, dodge);
        let mut steps = 1;
        while play.way() == Way::Dash {
            noticed.step(&mut play, Intent::default());
            steps += 1;
            assert!(steps < 60, "rolls on and on");
        }
        let safe = play.hero::<Conditions>().untouchable;
        ((flat(play.feet() - from).length(), steps, safe), noticed.splashes)
    };
    let (land, splashes) = roll(None);
    assert!((3.8..4.4).contains(&land.0), "{} m", land.0);
    assert!(splashes.is_empty());
    for level in [0.2, 0.5, 0.85] {
        let (water, splashes) = roll(Some(level));
        assert_eq!(water, land, "in water up to {level} m");
        // He throws himself into it.
        assert_eq!(splashes.len(), 1, "in water up to {level} m");
        assert!(splashes[0].at.y == level && splashes[0].toward.length() > 5.0);
    }
}

#[test]
fn every_step_in_water_splashes_and_none_on_wet_ground() {
    for (level, is_deep) in [(None, false), (Some(0.02), false), (Some(0.1), true), (Some(0.5), true)] {
        let (mut play, mut noticed) = (lake(level, vec![]), Noticed::default());
        for _ in 0..120 {
            let heard = noticed.steps;
            let splashed = noticed.splashes.len();
            noticed.step(&mut play, ahead());
            let is_step = noticed.steps > heard;
            assert_eq!(
                noticed.splashes.len() > splashed,
                is_step && is_deep,
                "in water up to {level:?}"
            );
            if let (true, Some(splash)) = (is_step, noticed.splashes.last()) {
                assert_eq!(Some(splash.at.y), level, "at the surface");
                assert!(flat(splash.at - play.feet()).length() < 0.5, "under his feet");
                // Only a foot, and not the whole hero.
                assert!((0.2..1.0).contains(&splash.toward.length()), "{}", splash.toward);
            }
        }
        assert!(noticed.steps >= 3, "{} steps", noticed.steps);
        assert_eq!(noticed.dust, 0);
    }
}

/// From a platform over the water, as heroes come down who miss a vine.
#[test]
fn whoever_falls_into_water_splashes_at_its_surface() {
    let platform = Floor {
        center: Vec3::new(0.0, 3.0, 8.0),
        radius: 3.2,
    };
    for (level, is_deep) in [
        (Some(0.85), true),
        (Some(0.1), true),
        (Some(0.02), false),
        (None, false),
    ] {
        let mut play = lake(level, vec![platform]);
        stand(&mut play, platform.center);
        // Up there he is dry.
        let mut above = Noticed::default();
        while play.is_on_ground() {
            above.step(&mut play, ahead());
            assert!(play.feet().z > 2.0, "never gets over the rim");
        }
        assert!(
            above.steps > 0 && above.splashes.is_empty(),
            "over water up to {level:?}"
        );
        // Now he falls.
        let mut noticed = Noticed::default();
        while !play.is_on_ground() {
            let earlier = noticed.splashes.len();
            noticed.step(&mut play, Intent::default());
            assert!(play.feet().y > -0.1);
            if let (Some(level), Some(splash)) = (level, noticed.splashes.get(earlier)) {
                // In the moment in which his soles get into it, and not when they reach the bottom.
                let deep = level - play.feet().y;
                assert!((0.0..0.25).contains(&deep), "it splashes when they are {deep} m deep");
                assert!(splash.at.y == level && flat(splash.at - play.feet()).length() < 0.2);
                assert!((-12.0..-6.0).contains(&splash.toward.y), "{} m/s", splash.toward);
            }
        }
        assert_eq!(noticed.landings, 1);
        let expected = if is_deep { (1, 0) } else { (0, 1) };
        assert_eq!(
            (noticed.splashes.len(), noticed.dust),
            expected,
            "in water up to {level:?}"
        );
        // On the bottom, with his feet in the water: nothing falls any more.
        (0..60).for_each(|_| noticed.step(&mut play, Intent::default()));
        assert_eq!(noticed.splashes.len(), expected.0, "splashes on and on");
    }
}

/// The bank slopes down before him, and the water begins a step ahead. Whoever rolls into it throws himself in, whoever runs only gets his
/// feet wet.
#[test]
fn a_roll_from_the_bank_splashes_where_he_gets_into_the_water() {
    for rolls in [true, false] {
        let solids = Solids::new(80.0, 81, |_, z| 0.1 * (z - 9.0), vec![], vec![]).with_water(|_, _| Some(0.0));
        let places = Places {
            start: Vec3::new(0.0, 0.1, 10.0),
            ..default()
        };
        let mut play = Play::within(Realm { solids, places }, Vines::default(), Difficulty::Medio);
        let (mut noticed, intent) = (Noticed::default(), if rolls { Intent::default() } else { ahead() });
        noticed.step(&mut play, Intent { dodge: rolls, ..intent });
        assert!(noticed.splashes.is_empty(), "he begins on dry land");
        while play.feet().z > 6.5 {
            noticed.step(&mut play, intent);
        }
        let speeds: Vec<f32> = noticed.splashes.iter().map(|splash| splash.toward.length()).collect();
        if rolls {
            assert!(speeds.len() == 1 && speeds[0] > 5.0, "{speeds:?}");
            let at = noticed.splashes[0].at;
            assert!(at.y == 0.0 && (8.0..8.6).contains(&at.z), "at {at}");
        } else {
            assert!(speeds.iter().all(|speed| *speed < 1.0), "{speeds:?}");
        }
    }
}

/// A blow lifts him by a few centimetres, or he is put there: his feet were in the water before.
#[test]
fn whoever_stands_in_water_does_not_fall_into_it() {
    let mut play = lake(Some(0.5), vec![]);
    let world = play.0.world_mut();
    let mut bodies = world.query_filtered::<&mut Body, With<Hero>>();
    bodies.single_mut(world).unwrap().teleport(Vec3::Y * 0.3, 0.0);
    let mut noticed = Noticed::default();
    (0..30).for_each(|_| noticed.step(&mut play, Intent::default()));
    assert!(play.is_on_ground() && noticed.splashes.is_empty());
}
