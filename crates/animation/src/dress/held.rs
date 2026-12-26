//! Looks at the weapons in the hands: whether both hands hold what needs both, whether anything jumps, and whether a weapon goes
//! through the body.

use std::collections::BTreeMap;

use bevy::prelude::*;
use ts_contracts::{Act, Deed};
use ts_core::{HeroId, WeaponId};

use super::film::{LANDS, Model, Moment, SCENES, Scene, deed, leap_short, let_go, walk};
use super::{Part, Parts, looks};
use crate::looks::Style;
use crate::motion::wrap;
use crate::pose::Side;

pub fn scene(name: &str) -> Scene {
    *SCENES.iter().find(|(known, ..)| *known == name).expect("a known scene")
}

pub fn grip(parts: &Parts, side: Side) -> Isometry3d {
    parts.rig.grip_of(&parts.motion.shown.pose, side)
}

fn weapon_of(hero: HeroId, held: u8) -> WeaponId {
    hero.weapons()[usize::from(held)]
}

/// The parts of a weapon that are in the hands.
fn held_parts(parts: &Parts) -> impl Iterator<Item = &Part> {
    parts.weapons.iter().filter(|part| part.is_in_hand == Some(true))
}

/// Metres between the left hand and its place on the weapon.
fn gap(parts: &Parts, weapon: WeaponId) -> f32 {
    let second = looks().handling(weapon).second.as_ref().expect("it is for both hands");
    let place = grip(parts, Side::Right) * second.place;
    place.distance(grip(parts, Side::Left).translation.into())
}

#[test]
fn both_hands_hold_the_hammer_all_the_time() {
    let model = Model::load(HeroId::Toro);
    let weapon = weapon_of(HeroId::Toro, 0);
    for name in [
        "standing",
        "walking",
        "trotting",
        "running",
        "racing",
        "going back",
        "going to the left",
        "going to the right",
        "leaping",
        "drawing",
        "the first blow",
        "a blow on the run",
    ] {
        model.play(scene(name), 0, |seconds, parts, _| {
            let gap = gap(parts, weapon);
            assert!(
                gap < 0.01,
                "{name}: the left hand is {gap} m beside the shaft after {seconds:.2} s"
            );
        });
    }
}

/// The axe, the staff and the sickle are carried in one hand, but both hands strike with them.
#[test]
fn both_hands_strike_with_the_long_weapons() {
    for (hero, held) in [(HeroId::Toro, 1), (HeroId::Iara, 0), (HeroId::Iara, 1)] {
        let model = Model::load(hero);
        let weapon = weapon_of(hero, held);
        for name in [
            "the first blow",
            "the second blow",
            "the third blow",
            "a blow on the run",
        ] {
            model.play(scene(name), held, |seconds, parts, moment| {
                // At the end the right hand brings it back alone.
                let is_grasped = seconds > 0.16 && moment.act.deed.is_some() && moment.act.share() < 0.72;
                let gap = gap(parts, weapon);
                assert!(
                    !is_grasped || gap < 0.01,
                    "{weapon:?}, {name}: {gap} m beside it after {seconds:.2} s"
                );
            });
        }
    }
}

/// A hand that is as quick as it can be gains this many metres from one frame to the next.
pub const QUICK: f32 = 0.1;

/// How far a place goes on its own from one frame to the next, beyond what it did in the frame before.
#[derive(Default)]
pub struct Jumps(BTreeMap<String, Vec<Vec3>>);

impl Jumps {
    pub fn see(&mut self, what: String, place: Vec3) -> f32 {
        let places = self.0.entry(what).or_default();
        places.push(place);
        match places[..] {
            [.., a, b, c] => (c - 2.0 * b + a).length(),
            _ => 0.0,
        }
    }
}

#[test]
fn nothing_jumps_when_the_weapon_changes() {
    let changes: [Scene; 4] = [
        ("taking the second weapon", 1.0, |s| Moment {
            takes: Some(u8::from(s > 0.2)),
            ..walk(0.0, 0.0)
        }),
        ("taking the first weapon", 1.0, |s| Moment {
            takes: Some(u8::from(s <= 0.2)),
            ..walk(0.0, 0.0)
        }),
        ("taking the second weapon on the run", 1.0, |s| Moment {
            takes: Some(u8::from(s > 0.2)),
            ..walk(0.0, 6.0)
        }),
        ("taking the first weapon on the run", 1.0, |s| Moment {
            takes: Some(u8::from(s <= 0.2)),
            ..walk(0.0, 6.0)
        }),
    ];
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        for (i, change) in changes.into_iter().enumerate() {
            let mut jumps = Jumps::default();
            let mut changed = 9.0;
            model.play(change, i as u8 % 2, |seconds, parts, _| {
                for side in Side::BOTH {
                    let jump = jumps.see(format!("{side:?}"), grip(parts, side).translation.into());
                    assert!(
                        jump < QUICK,
                        "{hero:?}, {}: {side:?} hand by {jump} m at {seconds:.2} s",
                        change.0
                    );
                }
                let frames = model.frames(parts);
                for part in &parts.weapons {
                    let node = part.entity.index_u32() as usize;
                    let jump = jumps.see(model.name(node).to_owned(), frames[node].translation.into());
                    assert!(
                        jump < 2.0 * QUICK,
                        "{hero:?}, {}: {} by {jump} m at {seconds:.2} s",
                        change.0,
                        model.name(node)
                    );
                    // It does not fly after the hand.
                    if parts.motion.held == part.slot && seconds > changed + 0.12 {
                        let apart = Vec3::from(frames[node].translation - grip(parts, part.side).translation);
                        assert!(
                            apart.length() < 0.03,
                            "{hero:?}, {}: {} is {} m from the hand at {seconds:.2} s",
                            change.0,
                            model.name(node),
                            apart.length()
                        );
                    }
                }
                if held_parts(parts).all(|part| part.slot == (i as u8 + 1) % 2) {
                    changed = f32::min(changed, seconds);
                }
            });
            assert!(
                (0.2..0.5).contains(&changed),
                "{hero:?} has it in hand after {changed} s"
            );
        }
    }
}

#[test]
fn a_blow_does_not_wait_for_its_weapon() {
    let model = Model::load(HeroId::Toro);
    let change: Scene = ("striking at once", 0.5, |s| Moment {
        takes: Some(u8::from(s > 0.1)),
        ..deed(Deed::Attack(0), (s - 0.15).max(0.0), 0.0)
    });
    model.play(change, 0, |seconds, parts, _| {
        assert!(
            seconds < 0.16 || held_parts(parts).all(|part| part.slot == 1),
            "{seconds}"
        );
    });
}

/// Where the hands are from half a second after a landing on. The weapon has to be in them by then.
fn hands_after_landing(
    model: &Model,
    held: u8,
    (name, seconds, at): (String, f32, impl Fn(f32) -> Moment),
    wrong: &mut Vec<String>,
) -> Vec<[Vec3; 2]> {
    let weapon = weapon_of(model.hero, held);
    let needs_both = looks().handling(weapon).carry.as_ref().is_some_and(|carry| carry.both);
    let (mut hands, mut empty, mut beside) = (Vec::new(), 0, 0.0_f32);
    model.play(("landing", seconds, at), held, |seconds, parts, _| {
        if seconds < LANDS + 0.5 {
            return;
        }
        let is_held = held_parts(parts).any(|part| part.slot == held && part.glides == 0.0);
        empty += usize::from(!(parts.motion.is_armed && is_held));
        if needs_both {
            beside = beside.max(gap(parts, weapon));
        }
        hands.push(Side::BOTH.map(|side| grip(parts, side).translation.into()));
    });
    if empty > 0 {
        wrong.push(format!(
            "{weapon:?}, {name}: not in the hand in {empty} frames of {}",
            hands.len()
        ));
    }
    if beside > 0.015 {
        wrong.push(format!("{weapon:?}, {name}: the left hand is {beside:.3} m beside it"));
    }
    hands
}

/// Plays a landing with different numbers. It ends as with the first one, whatever happened before.
fn check_landings(seconds: f32, numbers: &[f32], name: &str, at: fn(f32, f32) -> Moment) {
    let mut wrong = Vec::new();
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        for held in 0..2 {
            let mut usual = None;
            for number in numbers {
                let scene = (format!("{name} {number} m"), seconds, |s: f32| at(s, *number));
                let hands = hands_after_landing(&model, held, scene, &mut wrong);
                let usual = usual.get_or_insert_with(|| hands.clone());
                let pairs = hands.iter().flatten().zip(usual.iter().flatten());
                let apart = pairs.map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
                if apart > 0.01 {
                    let weapon = weapon_of(*hero, held);
                    wrong.push(format!(
                        "{weapon:?}, {name} {number} m: a hand is {apart:.2} m from its usual place"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Whoever flies to a vine puts the weapon on the back and stretches out for it. If the ground comes first, that is over.
#[test]
fn a_leap_that_ends_before_a_vine_brings_the_weapon_back() {
    // Nobody sees the first one, which is far away.
    check_landings(2.4, &[99.0, 0.8, 1.2, 1.6, 2.0, 2.4], "a vine ahead by", leap_short);
}

/// The first one is climbed down to its end.
#[test]
fn whoever_lets_go_of_a_ladder_has_the_weapon_in_the_hands_again() {
    check_landings(
        3.0,
        &[0.0, 0.3, 0.49, 0.89, 1.29, 2.0, 3.0],
        "let go of a ladder at",
        let_go,
    );
}

/// On the way to a vine the weapon goes to the back and the arms stretch out. They come back when he has missed it, and when he lands
/// before he gets there.
#[test]
fn nothing_jumps_around_a_vine() {
    let mut wrong = Vec::new();
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        for held in 0..2 {
            for far in [99.0, -1.5, 0.8, 1.6, 2.4] {
                let mut jumps = Jumps::default();
                let mut worst = (0.0, 0.0, Side::Left);
                model.play(("leaping", 1.8, |s| leap_short(s, far)), held, |seconds, parts, _| {
                    for side in Side::BOTH {
                        let jump = jumps.see(format!("{side:?}"), grip(parts, side).translation.into());
                        if jump > worst.0 {
                            worst = (jump, seconds, side);
                        }
                    }
                });
                let (jump, seconds, side) = worst;
                let weapon = weapon_of(*hero, held);
                println!("{weapon:?}, a vine {far} m ahead: the {side:?} hand by {jump:.3} m at {seconds:.2} s");
                if jump > QUICK {
                    wrong.push(format!(
                        "{weapon:?}, a vine {far} m ahead: the {side:?} hand by {jump:.2} m at {seconds:.2} s"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// What the weapons in the hands go through in a movement: how many frames, of all.
fn faults(model: &Model, scene: Scene, held: u8) -> (BTreeMap<String, usize>, usize) {
    let mut found = BTreeMap::<String, usize>::new();
    let (mut frames, mut seen) = (0, 0);
    model.play(scene, held, |_, parts, _| {
        frames += 1;
        // While it is lifted and put back it may be anywhere for a moment.
        if frames % 2 == 0 || held_parts(parts).any(|part| part.glides > 0.0) {
            return;
        }
        seen += 1;
        let corners = model.corners(parts);
        let mut all: Vec<String> = Vec::new();
        for part in held_parts(parts) {
            // The hand is around it, and the forearm above a gauntlet or beside a string.
            let own = ["hand", "thumb", "index", "middle", "ring", "pinky"];
            for through in model.through(part, &corners, parts) {
                let is_hand = own.iter().any(|name| through.starts_with(name));
                if !is_hand {
                    all.push(through.to_owned());
                }
            }
        }
        all.sort();
        all.dedup();
        for through in all {
            *found.entry(through).or_default() += 1;
        }
    });
    (found, seen)
}

/// Seen from behind everybody would notice a weapon that sticks in the body while nobody fights.
#[test]
fn a_weapon_that_is_carried_stays_out_of_the_body() {
    let calm = [
        "waiting",
        "standing",
        "walking",
        "trotting",
        "running",
        "racing",
        "going back",
        "going to the left",
        "going to the right",
        "leaping",
    ];
    let mut wrong = Vec::new();
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        for held in 0..2 {
            for name in calm {
                let (found, frames) = faults(&model, scene(name), held);
                for (through, count) in found {
                    // The forearm lies on the weapon, and cloth may be touched for a moment.
                    if !through.starts_with("lowerarm") && 5 * count > frames {
                        let weapon = weapon_of(*hero, held);
                        wrong.push(format!("{weapon:?}, {name}: {through} in {count} frames of {frames}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// A wrist bends by about 80 degrees, and a forearm turns the thumb from inwards over upwards to outwards. An arm that needs more
/// looks broken, and turns over from one frame to the next.
#[test]
fn a_weapon_is_carried_with_a_straight_wrist() {
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        for (held, name) in [
            (0, "standing"),
            (0, "walking"),
            (0, "running"),
            (1, "standing"),
            (1, "walking"),
            (1, "running"),
        ] {
            model.play(scene(name), held, |seconds, parts, _| {
                let (rig, pose) = (&parts.rig, &parts.motion.shown.pose);
                for part in held_parts(parts) {
                    let side = part.side;
                    let hand = rig.way_from_rest(pose, side.hand());
                    let forearm = rig.place_of(pose, side.hand()) - rig.place_of(pose, side.elbow());
                    let bend = (hand * Vec3::X * side.sign()).angle_between(forearm);
                    let turn = rig.way_from_rest(pose, side.elbow()).inverse() * hand;
                    // The forearm has taken half of it already.
                    let twist = -2.0 * wrap(2.0 * turn.x.atan2(turn.w));
                    let what = format!("{:?}, {name}, {side:?} at {seconds:.2} s", weapon_of(*hero, held));
                    assert!(bend < 1.4, "{what}: the wrist is bent by {bend}");
                    assert!((-0.3..2.4).contains(&twist), "{what}: the hand is turned by {twist}");
                }
            });
        }
    }
}

#[test]
#[ignore = "a list"]
fn everything_that_weapons_in_hand_go_through() {
    let only = std::env::var("ONLY").unwrap_or_default();
    for hero in HeroId::ALL
        .iter()
        .filter(|hero| only.is_empty() || only.contains(hero.key()))
    {
        let model = Model::load(*hero);
        for held in 0..2 {
            for scene in SCENES {
                let (found, frames) = faults(&model, scene, held);
                if !found.is_empty() {
                    println!("{:?} {}: {found:?} of {frames}", weapon_of(*hero, held), scene.0);
                }
            }
        }
    }
}

#[test]
fn the_free_hand_casts_while_the_other_one_holds_the_crossbow() {
    let model = Model::load(HeroId::Zeno);
    let slot = HeroId::Zeno.powers().iter().position(|power| looks().casts[power].free);
    assert_eq!(slot, Some(0));
    assert_eq!(looks().handling(weapon_of(HeroId::Zeno, 1)).style, Style::Crossbow);
    let mut before = None;
    let mut farthest: f32 = 0.0;
    model.play(scene("casting the first power"), 1, |_, parts, moment| {
        let [left, right] = Side::BOTH.map(|side| Vec3::from(grip(parts, side).translation));
        // When the blow lands, the free hand is far ahead and the crossbow where it was before.
        let before = before.get_or_insert(right);
        if (Act::LANDS..0.6).contains(&moment.act.share()) {
            let ahead = right.z - before.z;
            assert!(ahead < 0.1, "the crossbow is thrust {ahead} m ahead");
            farthest = farthest.max(left.z);
        }
    });
    assert!(farthest > 0.5, "the free hand gets {farthest} m ahead");
    // With the gauntlet on, that is the hand.
    let mut farthest: f32 = 0.0;
    model.play(scene("casting the first power"), 0, |_, parts, moment| {
        if (0.3..0.5).contains(&moment.act.share()) {
            farthest = farthest.max(grip(parts, Side::Right).translation.z);
        }
    });
    assert!(
        farthest > 0.5 && Act::LANDS < 0.5,
        "the gauntlet gets {farthest} m ahead"
    );
}
