//! A leap, a fight or a roll may end on top of a stone or of a fallen trunk. Whatever leads the hero somewhere else leads him down from there
//! too, and never off a platform. Stones of every kind, without the hero: `crates/nav/tests/stones.rs`.

use ts_contracts::{Banner, Travel};

use super::chase::{field, press, stand};
use super::*;

/// How high he stands above the ground: just too high for a step, as most stones of the forest are, and as high as he still gets down from.
const TOPS: [f32; 5] = [0.6, 0.8, 1.5, 2.3, 3.4];
const SIDES: [Vec3; 5] = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z, Vec3::new(-0.6, 0.0, 0.8)];

/// He stands in the middle of a fallen trunk, whose axis is X and which is three metres long.
fn on_a_trunk(top: f32) -> Play {
    let end = |x: f32| Vec3::new(x, top - 0.6, 0.0);
    let mut play = field(HeroId::Ambra, 0, vec![Capsule::new(end(-0.9), end(0.9), 0.6)], vec![]);
    stand(&mut play, Vec3::Y * top);
    let feet = play.feet();
    assert!(
        play.is_on_ground() && (feet.y - top).abs() < 0.05,
        "at {feet} instead of {top} m"
    );
    play
}

/// A click right on a place, however near to him it is.
fn from_above(at: Vec3) -> Intent {
    Intent {
        pointer: Some(Ray3d::new(at + Vec3::Y * 9.0, Dir3::NEG_Y)),
        click: true,
        is_held: true,
        ..default()
    }
}

/// Metres over the ground until he stands there.
fn follow(play: &mut Play, what: &str, to: Vec3) -> f32 {
    let (mut metres, mut before) = (0.0, play.feet());
    play.until(what, 4.0, |play| {
        let feet = play.feet();
        metres += flat(feet - before).length();
        before = feet;
        flat(to - feet).length() < 0.1 && play.is_on_ground()
    });
    assert!(play.feet().y < 0.05, "{what}: he is still at {}", play.feet());
    metres
}

#[test]
fn one_click_leads_down_from_a_stone() {
    for top in TOPS {
        for way in SIDES {
            let mut play = on_a_trunk(top);
            play.click(way * 8.0);
            let metres = follow(&mut play, &format!("from {top} m to {way}"), way * 8.0);
            assert!(metres < 8.5, "{metres} m for eight, from {top} m to {way}");
        }
    }
}

/// From up there no roll and no journey leads down by itself, because the fall hurts. A click on the ground says that he wants to.
#[test]
fn one_click_leads_down_from_something_high_as_well() {
    for top in [4.0, 8.4, 15.0] {
        for way in SIDES {
            let mut play = on_a_trunk(top);
            play.click(way * 9.0);
            play.steps(4 * 60);
            let feet = play.feet();
            assert!(
                play.is_on_ground() && feet.y < 0.05,
                "from {top} m to {way}: he is still at {feet}"
            );
        }
    }
}

/// He clicks on a place right below him, and flies farther than that.
#[test]
fn a_click_beside_the_stone_leads_there_as_well() {
    for top in TOPS {
        for way in [Vec3::Z * 1.3, Vec3::new(0.7, 0.0, -1.4), Vec3::X * 2.3] {
            let mut play = on_a_trunk(top);
            play.step(from_above(way));
            let metres = follow(&mut play, &format!("from {top} m to {way}"), way);
            assert!(metres < way.length() + 5.0, "{metres} m from {top} m to {way}");
        }
    }
}

/// The way to a vine leads down first. One that hangs near enough he reaches from up there.
#[test]
fn a_click_on_a_vine_leads_from_the_stone_onto_the_vine() {
    for top in TOPS {
        for vine in [
            Vine::ladder(Vec3::new(9.0, 9.6, -3.0), 9.0),
            Vine::new(Vec3::new(-11.0, 11.8, 2.0), 9.0),
            Vine::new(Vec3::new(0.5, 12.0, 4.0), 9.0),
        ] {
            let end = |x: f32| Vec3::new(x, top - 0.6, 0.0);
            let realm = Realm {
                solids: Solids::new(
                    80.0,
                    81,
                    |_, _| 0.0,
                    vec![Capsule::new(end(-0.9), end(0.9), 0.6)],
                    vec![],
                ),
                places: Places::default(),
            };
            let mut play = Play::within(realm, Vines(vec![vine]), Difficulty::Medio);
            stand(&mut play, Vec3::Y * top);
            assert!((play.feet().y - top).abs() < 0.05, "at {}", play.feet());
            play.click(vine.tip + Vec3::Y);
            play.until("a hold on the vine", 6.0, |play| {
                matches!(play.way(), Way::Vine(0) | Way::Climb(0, _))
            });
        }
    }
}

#[test]
fn the_held_button_leads_down_from_a_stone() {
    for top in TOPS {
        for way in SIDES {
            let mut play = on_a_trunk(top);
            let from = play.feet();
            for step in 0..60 {
                let ahead = flat(play.feet()) + way * 5.0;
                press(&mut play, ahead, step == 0);
            }
            let gone = flat(play.feet() - from).dot(way);
            assert!(gone > 4.5 && play.feet().y < 0.05, "{gone} m from {top} m to {way}");
        }
    }
}

#[test]
fn a_roll_leads_down_from_a_stone() {
    for top in TOPS {
        for way in SIDES {
            let mut play = on_a_trunk(top);
            play.step(Intent {
                go: way,
                dodge: true,
                ..default()
            });
            assert_eq!(play.way(), Way::Dash);
            play.steps(70);
            let feet = play.feet();
            assert!(play.is_on_ground() && feet.y < 0.05, "from {top} m to {way}: at {feet}");
            assert!((3.0..7.0).contains(&feet.dot(way)), "from {top} m to {way}: at {feet}");
        }
    }
}

/// On the map or on the compass: "Di qui non si passa" was what he said on every stone.
#[test]
fn a_journey_begins_on_a_stone() {
    for top in TOPS {
        let mut play = on_a_trunk(top);
        let to = Vec3::new(-28.0, 0.0, 34.0);
        play.0.world_mut().write_message(Travel(to));
        play.until("the end of the journey", 11.0, |play| {
            flat(play.feet() - to).length() < 1.0
        });
        assert!(play.messages::<Banner>().is_empty(), "from {top} m");
    }
}

/// A platform is no stone, as low as it may be, and neither is a chest that stands on it.
#[test]
fn a_roll_never_leads_off_a_platform() {
    for height in [0.8, 1.5, 6.0] {
        let center = Vec3::Y * height;
        let floor = Floor { center, radius: 3.2 };
        let end = |z: f32| center + Vec3::new(1.8, 0.2, z);
        let chest = Capsule::new(end(-0.4), end(0.4), 0.6);
        for (from, trunks) in [(center, vec![]), (center + Vec3::new(1.8, 0.8, 0.0), vec![chest])] {
            for way in SIDES {
                let mut play = field(HeroId::Ambra, 0, trunks.clone(), vec![floor]);
                stand(&mut play, from);
                assert!((play.feet().y - from.y).abs() < 0.05, "at {}", play.feet());
                for _ in 0..3 {
                    play.step(Intent {
                        go: way,
                        dodge: true,
                        ..default()
                    });
                    play.steps(50);
                    let feet = play.feet();
                    let is_up = play.is_on_ground() && feet.y > height - 0.05 && flat(feet - center).length() < 3.25;
                    assert!(is_up, "from {from} to {way}: at {feet}");
                }
            }
        }
    }
}
