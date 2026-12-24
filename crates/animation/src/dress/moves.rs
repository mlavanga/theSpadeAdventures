//! Looks at the movements: whether a roll is low, a run has weight, a turn a lean, a swing a rhythm, and whether somebody who only
//! stands there is alive.

use bevy::prelude::*;
use ts_contracts::{Act, Deed};
use ts_core::HeroId;

use super::Parts;
use super::film::{Model, Moment, Scene, swing, walk};
use super::held::{grip, scene};
use crate::motion::Footing;
use crate::pose::{HEAD, HIPS, SPINE, Side};

/// The way from rest to the present turn of a joint, together with the lean of the whole body.
fn way(parts: &Parts, joint: usize) -> Quat {
    let shown = &parts.motion.shown;
    shown.turn * parts.rig.way_from_rest(&shown.pose, joint)
}

/// Where a joint is, seen from the feet.
fn place(parts: &Parts, joint: usize) -> Vec3 {
    let shown = &parts.motion.shown;
    shown.place + shown.turn * parts.rig.place_of(&shown.pose, joint)
}

#[test]
fn a_roll_is_low_from_its_beginning_on() {
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        model.play(scene("rolling"), 0, |seconds, parts, moment| {
            if moment.act.deed != Some(Deed::Dodge) || moment.act.share() < 0.12 {
                return;
            }
            let share = moment.act.share();
            let hips = place(parts, HIPS).y;
            assert!(hips < 0.85, "{hero:?}: the hips are {hips} m high after {seconds:.2} s");
            let head = place(parts, HEAD).y;
            assert!(
                share > 0.6 || head < 0.95,
                "{hero:?}: the head is {head} m high after {seconds:.2} s"
            );
            // Nobody flies. What is worn on the back may touch the ground.
            let faces = model.faces.iter().filter(|face| face.weapon.is_none());
            let corners = model.corners(parts);
            let lowest = faces.map(|face| corners[face.corners[0]].y).fold(f32::MAX, f32::min);
            assert!(
                lowest < 0.08,
                "{hero:?} is {lowest} m above the ground after {seconds:.2} s"
            );
        });
    }
}

#[test]
fn a_runner_leans_into_a_turn_and_looks_where_he_goes() {
    let turn: Scene = ("turning to the left", 1.4, |s| Moment {
        turning: if s < 0.4 { 5.0 } else { 0.0 },
        ..walk(0.0, 6.0)
    });
    let model = Model::load(HeroId::Ambra);
    let (mut lean, mut look, mut after) = (0.0_f32, 0.0_f32, 0.0_f32);
    model.play(turn, 0, |seconds, parts, _| {
        let up = parts.motion.shown.turn * Vec3::Y;
        if seconds < 0.5 {
            lean = lean.max(up.x);
            look = look.max((way(parts, HEAD) * Vec3::Z).x);
        }
        if seconds > 1.2 {
            after = after.max(up.x.abs());
        }
    });
    assert!((0.12..0.45).contains(&lean), "she leans by {lean}");
    assert!(look > 0.3, "she looks {look} into the turn");
    assert!(after < 0.04, "she still leans by {after} after the turn");
}

#[test]
fn hips_and_shoulders_carry_a_runner() {
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        let (mut low, mut high) = ([f32::MAX; 4], [f32::MIN; 4]);
        model.play(scene("running"), 0, |_, parts, _| {
            // Tilt of the hips, way of the hips to the side, and up and down, and where the chest looks.
            let hips = place(parts, HIPS);
            let chest = way(parts, SPINE[2]) * Vec3::Z;
            let now = [(way(parts, HIPS) * Vec3::X).y, hips.x, hips.y, chest.x.atan2(chest.z)];
            for i in 0..4 {
                (low[i], high[i]) = (low[i].min(now[i]), high[i].max(now[i]));
            }
        });
        let [tilt, aside, up, turn] = [0, 1, 2, 3].map(|i| high[i] - low[i]);
        assert!((0.12..0.5).contains(&tilt), "{hero:?} tilts the hips by {tilt}");
        assert!((0.02..0.12).contains(&aside), "{hero:?} shifts the hips by {aside} m");
        assert!((0.05..0.2).contains(&up), "{hero:?} goes up and down by {up} m");
        assert!(
            (0.2..1.1).contains(&turn),
            "{hero:?} throws the chest to and fro by {turn}"
        );
    }
}

#[test]
fn whoever_only_stands_there_is_alive() {
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        for name in ["waiting", "standing"] {
            let (known, _, at) = scene(name);
            let (mut hips, mut looks) = (Vec::new(), Vec::new());
            let mut feet: Option<[Vec3; 2]> = None;
            model.play((known, 16.0, at), 0, |seconds, parts, _| {
                hips.push(place(parts, HIPS).x);
                let ahead = way(parts, HEAD) * Vec3::Z;
                looks.push(ahead.x.atan2(ahead.z));
                let now = Side::BOTH.map(|side| place(parts, side.foot()));
                let before = feet.get_or_insert(now);
                for (now, before) in now.iter().zip(before) {
                    let slid = now.distance(*before);
                    assert!(
                        slid < 0.02,
                        "{hero:?}, {name}: a foot slides by {slid} m after {seconds:.1} s"
                    );
                }
            });
            let range = |values: &[f32]| {
                values.iter().copied().fold(f32::MIN, f32::max) - values.iter().copied().fold(f32::MAX, f32::min)
            };
            assert!(range(&hips) > 0.04, "{hero:?}, {name}: the weight stays where it is");
            assert!(range(&looks) > 0.3, "{hero:?}, {name}: looks {} around", range(&looks));
        }
    }
}

/// How far the ankles are ahead of the hips, seen from the body that hangs on the vine.
fn legs(parts: &Parts) -> f32 {
    let ankles = Side::BOTH.map(|side| parts.rig.place_of(&parts.motion.shown.pose, side.foot()).z);
    0.5 * (ankles[0] + ankles[1]) - parts.rig.place_of(&parts.motion.shown.pose, HIPS).z
}

/// Metres between a hand and the line of the vine that the body hangs on.
fn from_vine(parts: &Parts, moment: &Moment, side: Side) -> f32 {
    let Footing::Swing(rope) = moment.footing else {
        return f32::MAX;
    };
    let shown = &parts.motion.shown;
    let hand = shown.place + shown.turn * Vec3::from(grip(parts, side).translation);
    (hand - rope.end).reject_from(rope.up).length()
}

#[test]
fn legs_fly_ahead_on_the_way_up_and_stay_behind_on_the_way_down() {
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        let (mut up, mut down) = (Vec::new(), Vec::new());
        model.play(scene("swinging"), 0, |seconds, parts, moment| {
            for side in Side::BOTH {
                let far = from_vine(parts, moment, side);
                assert!(
                    far < 0.05,
                    "{hero:?}: the {side:?} hand is {far} m beside the vine after {seconds:.2} s"
                );
            }
            let velocity = moment.velocity;
            // The legs need a moment to follow.
            if seconds > 0.8 && velocity.length() > 3.5 && velocity.y.abs() > 0.45 * velocity.length() {
                if velocity.y > 0.0 { &mut up } else { &mut down }.push(legs(parts));
            }
        });
        let mean = |values: &[f32]| values.iter().sum::<f32>() / values.len() as f32;
        assert!(up.len() > 10 && down.len() > 10);
        assert!(mean(&up) > 0.2, "{hero:?}: {} m ahead on the way up", mean(&up));
        assert!(mean(&down) < -0.1, "{hero:?}: {} m ahead on the way down", mean(&down));
    }
}

#[test]
fn one_hand_casts_on_a_vine_and_the_other_one_holds() {
    let cast: Scene = ("casting on a vine", 0.9, |s| {
        let mut moment = swing(1.0 + s);
        if s < 0.7 {
            moment.act.begin(Deed::Cast(0), 0.7);
            moment.act.seconds = s;
        }
        moment
    });
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        let (mut free, mut ahead) = (0.0_f32, 0.0_f32);
        model.play(cast, 0, |seconds, parts, moment| {
            let [left, right] = Side::BOTH.map(|side| from_vine(parts, moment, side));
            assert!(left < 0.05, "{hero:?} has lost the vine after {seconds:.2} s");
            if (Act::LANDS..0.6).contains(&moment.act.share()) {
                let shown = &parts.motion.shown;
                let hand = shown.place + shown.turn * Vec3::from(grip(parts, Side::Right).translation);
                free = free.max(right);
                ahead = ahead.max(hand.z - place(parts, HEAD).z);
            }
            let is_over = moment.act.deed.is_none() && seconds > 0.85;
            assert!(!is_over || right < 0.05, "{hero:?} does not take hold again");
        });
        assert!(
            free > 0.35 && ahead > 0.3,
            "{hero:?} stretches a hand {free} m from the vine, {ahead} m ahead"
        );
    }
}

#[test]
fn a_blow_is_felt_on_a_vine() {
    let hit: Scene = ("being hit on a vine", 1.2, |s| Moment {
        hurt: ((s * 60.0).round() == 6.0).then_some(Vec3::NEG_Z),
        ..swing(0.0)
    });
    for hero in HeroId::ALL {
        let model = Model::load(*hero);
        let (mut before, mut most, mut last) = (None, 0.0_f32, 0.0);
        model.play(hit, 0, |_, parts, _| {
            let head = place(parts, HEAD);
            last = head.distance(*before.get_or_insert(head));
            most = most.max(last);
        });
        assert!((0.05..0.35).contains(&most), "{hero:?}: the head goes {most} m");
        assert!(last < 0.04, "{hero:?}: the head stays {last} m away");
    }
}

/// The way of the end of the sickle from the beginning of a blow to its end.
fn cut(model: &Model, number: u8) -> Vec<(f32, Vec3)> {
    let name = ["the first blow", "the second blow", "the third blow"][usize::from(number)];
    let mut way = Vec::new();
    model.play(scene(name), 1, |_, parts, moment| {
        if moment.act.deed.is_some() {
            let part = parts
                .weapons
                .iter()
                .find(|part| part.is_in_hand == Some(true))
                .expect("a weapon");
            let shown = &parts.motion.shown;
            let tip = shown.turn * model.tip(part, &model.corners(parts), parts);
            way.push((moment.act.share(), tip));
        }
    });
    way
}

#[test]
fn every_blow_of_the_sickle_is_another_one_from_the_right() {
    let model = Model::load(HeroId::Iara);
    let cuts = [0, 1, 2].map(|number| cut(&model, number));
    for (number, cut) in cuts.iter().enumerate() {
        // Seen from above it turns to the left while it lands, as `weapons.ron` says about its light.
        let near: Vec<Vec3> = cut
            .iter()
            .filter(|(share, _)| (0.25..0.45).contains(share))
            .map(|(_, tip)| *tip)
            .collect();
        let turned: f32 = near
            .windows(2)
            .map(|pair| {
                pair[0]
                    .with_y(0.0)
                    .cross(pair[1].with_y(0.0))
                    .y
                    .atan2(pair[0].xz().dot(pair[1].xz()))
            })
            .sum();
        assert!(turned > 0.8, "blow {}: it turns by {turned}", number + 1);
    }
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        let apart = cuts[a]
            .iter()
            .zip(&cuts[b])
            .map(|((_, a), (_, b))| a.distance(*b))
            .fold(0.0, f32::max);
        assert!(apart > 0.6, "blows {} and {} are {apart} m apart at most", a + 1, b + 1);
    }
}
