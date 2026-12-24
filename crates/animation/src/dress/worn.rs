//! Plays the movements with the files of the game and looks whether a weapon that is worn goes through anything: the body and its
//! clothes, the weapon in hand, and on a vine the other weapon that is worn there.

use std::collections::BTreeMap;

use bevy::math::Affine3A;
use bevy::prelude::*;
use serde_json::Value;
use ts_contracts::{Act, Deed};
use ts_core::HeroId;

use super::tests::{description, entity_at, list, numbers, read};
use super::{Clips, Parts, looks};
use crate::load::{clips_file, model_file};
use crate::motion::{Footing, Now, Rope};
use crate::pose::Side;

/// Every how many frames the bodies are looked at.
const EVERY: usize = 2;

struct Node {
    name: String,
    above: Option<usize>,
    place: Transform,
}

struct Face {
    corners: [usize; 3],
    /// The joint that moves it most, and the weapon that it belongs to.
    joint: usize,
    weapon: Option<usize>,
}

struct Model {
    hero: HeroId,
    nodes: Vec<Node>,
    /// The joints that each corner follows: their shares, and its places seen from them.
    corners: Vec<[(usize, f32, Vec3); 4]>,
    faces: Vec<Face>,
    clips: Clips,
}

fn floats(bytes: &[u8]) -> Vec<f32> {
    let fours = bytes.as_chunks::<4>().0.iter();
    fours.map(|four| f32::from_le_bytes(*four)).collect()
}

fn shorts(bytes: &[u8]) -> Vec<u16> {
    let twos = bytes.as_chunks::<2>().0.iter();
    twos.map(|two| u16::from_le_bytes(*two)).collect()
}

impl Model {
    fn load(hero: HeroId) -> Self {
        let bytes = read(&model_file(hero));
        let file = description(&bytes);
        let number = |value: &Value| value.as_u64().unwrap_or_default() as usize;
        // The numbers follow the description and the head of their own block.
        let start = 28 + u32::from_le_bytes(bytes[12..16].try_into().expect("four bytes")) as usize;
        let count = |accessor: &Value| number(&list(&file, "accessors")[number(accessor)]["count"]);
        let data = |accessor: &Value| {
            let accessor = &list(&file, "accessors")[number(accessor)];
            let view = &list(&file, "bufferViews")[number(&accessor["bufferView"])];
            let first = start + number(&view["byteOffset"]);
            &bytes[first + number(&accessor["byteOffset"])..first + number(&view["byteLength"])]
        };
        let nodes = list(&file, "nodes");
        let has = |node: &Value, index| list(node, "children").iter().any(|child| number(child) == index);
        let nodes = nodes.iter().enumerate().map(|(index, node)| Node {
            name: node["name"].as_str().unwrap_or_default().to_owned(),
            above: nodes.iter().position(|node| has(node, index)),
            place: Transform {
                translation: numbers(&node["translation"]).map_or(Vec3::ZERO, Vec3::from_array),
                rotation: numbers(&node["rotation"]).map_or(Quat::IDENTITY, Quat::from_array),
                ..default()
            },
        });
        let mut model = Self {
            hero,
            nodes: nodes.collect(),
            corners: Vec::new(),
            faces: Vec::new(),
            clips: Clips::read(&read(&clips_file(&looks().of(hero).body))).expect("the clips are complete"),
        };
        let skin = &list(&file, "skins")[0];
        let joints: Vec<usize> = list(skin, "joints").iter().map(number).collect();
        let backs = floats(data(&skin["inverseBindMatrices"]));
        let backs = backs.as_chunks::<16>().0.iter();
        let backs: Vec<_> = backs
            .map(|matrix| Affine3A::from_mat4(Mat4::from_cols_array(matrix)))
            .collect();
        for mesh in list(&file, "meshes") {
            let part = &list(mesh, "primitives")[0];
            let lists = &part["attributes"];
            let places = floats(data(&lists["POSITION"]));
            let follows = data(&lists["JOINTS_0"]);
            let shares = shorts(data(&lists["WEIGHTS_0"]));
            let first = model.corners.len();
            model.corners.extend((0..count(&lists["POSITION"])).map(|i| {
                let place = Vec3::from_slice(&places[3 * i..]);
                std::array::from_fn(|k| {
                    let joint = usize::from(follows[4 * i + k]);
                    let share = f32::from(shares[4 * i + k]) / 65535.0;
                    (joints[joint], share, backs[joint].transform_point3(place))
                })
            }));
            let corners = shorts(data(&part["indices"]));
            for three in corners[..count(&part["indices"])].as_chunks::<3>().0 {
                let corners = three.map(|corner| first + usize::from(corner));
                let mut shares = BTreeMap::<usize, f32>::new();
                for (joint, share, _) in corners.iter().flat_map(|corner| model.corners[*corner]) {
                    *shares.entry(joint).or_default() += share;
                }
                let most = shares.into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
                let joint = most.map_or(0, |(joint, _)| joint);
                let mut up = std::iter::successors(Some(joint), |node| model.nodes[*node].above);
                let weapon = up.find(|node| model.nodes[*node].name.starts_with("weapon_"));
                model.faces.push(Face { corners, joint, weapon });
            }
        }
        model
    }

    fn parts(&self) -> Parts {
        let parts = Parts::new(
            |name| self.nodes.iter().position(|node| node.name == name).map(entity_at),
            |entity| self.nodes[entity.index_u32() as usize].place,
            |entity| self.nodes[entity.index_u32() as usize].above.map(entity_at),
        );
        parts.unwrap_or_else(|missing| panic!("{:?} has no joint {missing}", self.hero))
    }

    /// Every node in the frame of the model, moved as [`super::animate`] does it. `held` is the weapon in hand.
    fn frames(&self, parts: &Parts, held: Option<u8>) -> Vec<Affine3A> {
        let mut nodes: Vec<_> = self.nodes.iter().map(|node| (node.above, node.place)).collect();
        let index = |entity: Entity| entity.index_u32() as usize;
        let pose = &parts.motion.shown.pose;
        for (joint, turn) in parts.joints.iter().zip(&pose.turns) {
            nodes[index(*joint)].1.rotation = *turn;
        }
        nodes[index(parts.joints[0])].1.translation = pose.hips;
        for (entity, turn) in parts.tail_turns() {
            nodes[index(entity)].1.rotation = turn;
        }
        for part in &parts.weapons {
            let home = if held == Some(part.slot) { part.grip } else { part.wear };
            nodes[index(part.entity)].0 = Some(index(home));
        }
        if let (Some((string, _)), Some((pulled, moved))) = (parts.string, parts.string_places()) {
            nodes[index(string)].1.translation = pulled;
            if let Some(arrow) = parts.arrow {
                let arrow = &mut nodes[index(arrow)].1;
                arrow.translation = moved;
                arrow.scale = Vec3::splat(if parts.motion.has_arrow { 1.0 } else { 0.0 });
            }
        }
        let up = |node| std::iter::successors(Some(node), |node: &usize| nodes[*node].0);
        let frame = |node| up(node).fold(Affine3A::IDENTITY, |frame, node| nodes[node].1.compute_affine() * frame);
        (0..nodes.len()).map(frame).collect()
    }

    /// What a worn weapon goes through while the hero moves.
    fn faults(&self, (name, seconds, at): Scene, held: u8) -> Vec<String> {
        /// The body has stood or run like that for a while when it begins.
        const BEFORE: usize = 48;
        let weapon = self.hero.weapons()[usize::from(held)];
        let mut parts = self.parts();
        let mut faults = BTreeMap::new();
        for frame in 0..BEFORE + (seconds * 60.0) as usize {
            let seconds = (frame as f32 - BEFORE as f32) / 60.0;
            let mut moment = at(seconds.max(0.0));
            if frame < BEFORE {
                moment.act = Act::default();
            }
            let now = Now {
                dt: 1.0 / 60.0,
                footing: moment.footing,
                velocity: moment.velocity,
                act: moment.act,
                weapon,
                powers: self.hero.powers(),
                is_full: Side::BOTH.map(|side| parts.weapons.iter().any(|part| part.slot == held && part.side == side)),
                aim: moment.aim,
                ahead: None,
                floor: Vec3::Y,
                string: parts.string.map_or(Vec3::ZERO, |(_, rest)| rest),
            };
            parts.motion.advance(&parts.rig, &self.clips, &now);
            if frame < BEFORE || !frame.is_multiple_of(EVERY) {
                continue;
            }
            let is_hanging = matches!(moment.footing, Footing::Swing(_) | Footing::Climb(..));
            let is_rolling = moment.act.deed == Some(Deed::Dodge);
            for (worn, through) in self.crossings(&parts, (!is_hanging).then_some(held)) {
                // A body that rolls turns over within its loincloth, which hangs down as before, and so do the weapons on it.
                if !(is_rolling && through.starts_with("tail_")) {
                    let fault = format!("{:?}, {name} with {weapon:?}: {worn} goes through {through}", self.hero);
                    faults.entry(fault).or_insert(seconds);
                }
            }
        }
        let faults = faults.into_iter();
        faults
            .map(|(fault, seconds)| format!("{fault} after {seconds:.2} s"))
            .collect()
    }

    /// The worn weapons, each with the joints or weapons whose faces go through it.
    fn crossings(&self, parts: &Parts, held: Option<u8>) -> Vec<(&str, &str)> {
        let frames = self.frames(parts, held);
        let corners = self.corners.iter().map(|follows| {
            let places = follows.iter().filter(|(_, share, _)| *share > 0.0);
            places
                .map(|(joint, share, place)| frames[*joint].transform_point3(*place) * *share)
                .sum()
        });
        let corners: Vec<Vec3> = corners.collect();
        let mut found = Vec::new();
        for part in parts.weapons.iter().filter(|part| held != Some(part.slot)) {
            let weapon = part.entity.index_u32() as usize;
            // Seen from the weapon, its box is narrow and not much lies in it.
            let back = frames[weapon].inverse();
            let corners: Vec<Vec3> = corners.iter().map(|corner| back.transform_point3(*corner)).collect();
            let faces = self.faces.iter().map(|face| {
                let places = face.corners.map(|corner| corners[corner]);
                (face, places, bounds(places))
            });
            let (worn, others): (Vec<_>, Vec<_>) = faces.partition(|(face, ..)| face.weapon == Some(weapon));
            let all = bounds(worn.iter().flat_map(|(_, places, _)| *places));
            for (other, places, size) in others.iter().filter(|(_, _, size)| overlap(*size, all)) {
                let mut near = worn.iter().filter(|(_, _, worn)| overlap(*worn, *size));
                if near.any(|(_, worn, _)| cross(*worn, *places)) {
                    let through = other.weapon.unwrap_or(other.joint);
                    found.push((self.nodes[weapon].name.as_str(), self.nodes[through].name.as_str()));
                }
            }
        }
        found
    }
}

type Triangle = [Vec3; 3];
type Bounds = (Vec3, Vec3);

/// Whether a line goes through a triangle.
fn pierces(from: Vec3, to: Vec3, [a, b, c]: Triangle) -> bool {
    let (way, ab, ac) = (to - from, b - a, c - a);
    let across = way.cross(ac);
    let volume = ab.dot(across);
    if volume.abs() < 1e-14 {
        return false;
    }
    let from = from - a;
    let up = from.cross(ab);
    let (u, v, t) = (from.dot(across) / volume, way.dot(up) / volume, ac.dot(up) / volume);
    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t)
}

fn cross(a: Triangle, b: Triangle) -> bool {
    (0..3).any(|i| pierces(a[i], a[(i + 1) % 3], b) || pierces(b[i], b[(i + 1) % 3], a))
}

fn bounds(places: impl IntoIterator<Item = Vec3>) -> Bounds {
    let places = places.into_iter();
    places.fold((Vec3::MAX, Vec3::MIN), |(low, high), place| {
        (low.min(place), high.max(place))
    })
}

fn overlap(a: Bounds, b: Bounds) -> bool {
    a.0.cmple(b.1).all() && b.0.cmple(a.1).all()
}

/// What the body does at a moment, in the frame of the model: it looks along +Z.
struct Moment {
    footing: Footing,
    velocity: Vec3,
    act: Act,
    aim: f32,
}

/// A movement: its name, how many seconds it takes, and what the body does after some of them.
type Scene = (&'static str, f32, fn(f32) -> Moment);

const SCENES: [Scene; 27] = [
    ("waiting", 2.0, waiting),
    ("standing", 2.0, |_| walk(0.0, 0.0)),
    ("walking", 1.5, |_| walk(0.0, 1.2)),
    ("trotting", 1.0, |_| walk(0.0, 3.0)),
    ("running", 1.0, |_| walk(0.0, 6.0)),
    ("racing", 0.8, |_| walk(0.0, 9.0)),
    ("going back", 1.0, |_| walk(0.0, -3.0)),
    ("going to the left", 1.0, |_| walk(3.0, 0.0)),
    ("going to the right", 1.0, |_| walk(-3.0, 0.0)),
    ("leaping", 1.6, leap),
    ("swinging", 5.0, swing),
    ("climbing", 3.6, climb),
    ("dashing", 0.8, dash),
    ("rolling", 0.9, |s| deed(Deed::Dodge, s, 9.0)),
    ("casting the first power", 1.0, |s| deed(Deed::Cast(0), s, 0.0)),
    ("casting the second power", 1.0, |s| deed(Deed::Cast(1), s, 0.0)),
    ("casting the first power on the run", 1.0, |s| {
        deed(Deed::Cast(0), s, 6.0)
    }),
    ("casting the second power on the run", 1.0, |s| {
        deed(Deed::Cast(1), s, 6.0)
    }),
    ("drawing", 1.0, |s| deed(Deed::Windup, s, 0.0)),
    ("aiming high", 1.0, |s| shot(s, 0.6)),
    ("aiming low", 1.0, |s| shot(s, -0.6)),
    ("the first blow", 1.0, |s| shot(s, 0.0)),
    ("the second blow", 1.0, |s| deed(Deed::Attack(1), s, 0.0)),
    ("the third blow", 1.0, |s| deed(Deed::Attack(2), s, 0.0)),
    ("a blow on the run", 1.0, |s| deed(Deed::Attack(0), s, 6.0)),
    ("staggering", 1.0, |s| deed(Deed::Stagger, s, 0.0)),
    ("falling down", 0.75, |s| deed(Deed::Down, s, 0.0)),
];

fn walk(x: f32, z: f32) -> Moment {
    Moment {
        footing: Footing::Ground,
        velocity: Vec3::new(x, 0.0, z),
        act: Act::default(),
        aim: 0.0,
    }
}

fn waiting(_: f32) -> Moment {
    let footing = Footing::Ease;
    Moment {
        footing,
        ..walk(0.0, 0.0)
    }
}

/// Something that takes 0.75 seconds, at some speed.
fn deed(deed: Deed, seconds: f32, speed: f32) -> Moment {
    const TAKES: f32 = 0.75;
    let mut moment = walk(0.0, speed);
    if seconds < TAKES {
        moment.act.begin(deed, TAKES);
        moment.act.seconds = seconds;
    }
    moment
}

fn shot(seconds: f32, aim: f32) -> Moment {
    let moment = deed(Deed::Attack(0), seconds, 0.0);
    Moment { aim, ..moment }
}

fn leap(seconds: f32) -> Moment {
    let mut moment = walk(0.0, 6.0);
    if (0.2..1.2).contains(&seconds) {
        moment.footing = Footing::Air;
        moment.velocity.y = 7.0 - 14.0 * (seconds - 0.2);
    }
    moment
}

fn swing(seconds: f32) -> Moment {
    let up = |seconds: f32| {
        let angle = 0.85 * (1.3 * seconds).sin();
        Vec3::new(0.12 * (0.7 * seconds).sin(), angle.cos(), -angle.sin()).normalize()
    };
    let end = Vec3::Y * 2.05;
    Moment {
        footing: Footing::Swing(Rope { end, up: up(seconds) }),
        velocity: (up(seconds) - up(seconds + 0.01)) * 100.0 * 12.0,
        ..walk(0.0, 0.0)
    }
}

/// Up, a rest, and down again.
fn climb(seconds: f32) -> Moment {
    let speed = [4.0, 0.0, -4.0][((seconds / 1.2) as usize).min(2)];
    let end = Vec3::new(0.0, -1.0, 0.42);
    Moment {
        footing: Footing::Climb(Rope { end, up: Vec3::Y }, speed),
        velocity: Vec3::Y * speed,
        ..walk(0.0, 0.0)
    }
}

/// The leap of a power.
fn dash(seconds: f32) -> Moment {
    if seconds < 0.42 {
        let footing = Footing::Dash;
        return Moment {
            footing,
            ..deed(Deed::Cast(1), seconds, 28.0)
        };
    }
    deed(Deed::Cast(1), seconds, 0.0)
}

fn check(hero: HeroId) {
    let model = Model::load(hero);
    let faults = SCENES
        .iter()
        .flat_map(|scene| [0, 1].map(|held| model.faults(*scene, held)));
    let faults: Vec<String> = faults.flatten().collect();
    assert!(faults.is_empty(), "\n{}", faults.join("\n"));
}

#[test]
fn a_weapon_in_a_wrong_place_is_noticed() {
    let mut model = Model::load(HeroId::Toro);
    let swinging = SCENES.into_iter().find(|(name, ..)| *name == "swinging");
    let swinging = swinging.expect("he can swing");
    assert_eq!(model.faults(swinging, 0), [""; 0]);
    let place = |model: &Model, name| model.nodes.iter().position(|node| node.name == name);
    let [hammer, axe] = ["wear_0_r", "wear_1_r"].map(|name| place(&model, name).expect("he wears both"));
    model.nodes[axe].place = model.nodes[hammer].place;
    let faults = model.faults(swinging, 0);
    assert!(
        faults
            .iter()
            .any(|fault| fault.contains("weapon_1_r goes through weapon_0_r"))
    );
}

#[test]
fn nothing_goes_through_the_weapons_that_ambra_wears() {
    check(HeroId::Ambra);
}

#[test]
fn nothing_goes_through_the_weapons_that_toro_wears() {
    check(HeroId::Toro);
}

#[test]
fn nothing_goes_through_the_weapons_that_iara_wears() {
    check(HeroId::Iara);
}

#[test]
fn nothing_goes_through_the_weapons_that_zeno_wears() {
    check(HeroId::Zeno);
}
