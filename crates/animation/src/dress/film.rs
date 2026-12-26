//! Plays the movements with the files of the game, without the engine, so that tests can look at the bodies.

use std::collections::BTreeMap;

use bevy::math::Affine3A;
use bevy::prelude::*;
use serde_json::Value;
use ts_collision::Floor;
use ts_contracts::{Act, Deed, Does, Rungs, Vine};
use ts_core::{HeroId, PersonId};

use super::tests::{description, entity_at, list, numbers, read};
use super::{Clips, Part, Parts, looks, rope_of, vine_ahead};
use crate::load::{clips_file, model_file};
use crate::looks::Look;
use crate::motion::{Footing, HANDS, Manner, Now, Rope, Shown};
use crate::pose::COUNT;

pub struct Node {
    pub name: String,
    above: Option<usize>,
    pub place: Transform,
}

pub struct Face {
    pub corners: [usize; 3],
    /// The joint that moves it most, and the weapon that it belongs to.
    pub joint: usize,
    pub weapon: Option<usize>,
}

pub struct Model {
    pub hero: HeroId,
    /// Who wears the body of this hero.
    pub who: PersonId,
    pub nodes: Vec<Node>,
    /// The joints that each corner follows: their shares, and its places seen from them.
    corners: Vec<[(usize, f32, Vec3); 4]>,
    pub faces: Vec<Face>,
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
    pub fn load(hero: HeroId) -> Self {
        Self::read(hero, &model_file(hero.key()))
    }

    /// Somebody of the village in his own body, or in that of a hero.
    pub fn of(who: PersonId) -> Self {
        let villager = looks().villagers.get(&who);
        let hero = villager.map_or(who.hero(), |villager| Some(villager.instead));
        let hero = hero.expect("everybody is a hero or described as a villager");
        let own = villager.and_then(|villager| villager.model.as_deref());
        Self {
            who,
            ..Self::read(hero, &model_file(own.unwrap_or(hero.key())))
        }
    }

    fn read(hero: HeroId, file: &str) -> Self {
        let bytes = read(file);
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
            who: hero.into(),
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

    pub fn parts(&self) -> Parts {
        let parts = Parts::new(
            |name| self.nodes.iter().position(|node| node.name == name).map(entity_at),
            |entity| self.nodes[entity.index_u32() as usize].place,
            |entity| self.nodes[entity.index_u32() as usize].above.map(entity_at),
        );
        parts.unwrap_or_else(|missing| panic!("{:?} has no joint {missing}", self.hero))
    }

    /// Every node in the frame of the model, moved as [`super::animate`] does it.
    pub fn frames(&self, parts: &Parts) -> Vec<Affine3A> {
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
            let at = part.place();
            let place = Transform::from_translation(at.translation.into()).with_rotation(at.rotation);
            nodes[index(part.entity)] = (Some(index(part.home())), place);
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

    /// Shows every frame of a movement after the body has stood or run like that for a while.
    pub fn play<At: Fn(f32) -> Moment>(&self, scene: Scene<At>, held: u8, look: impl FnMut(f32, &Parts, &Moment)) {
        self.play_at(60.0, scene, held, look);
    }

    /// The same with another number of frames per second.
    pub fn play_at<At: Fn(f32) -> Moment>(
        &self,
        rate: f32,
        (_, seconds, at): Scene<At>,
        held: u8,
        mut look: impl FnMut(f32, &Parts, &Moment),
    ) {
        let before = (0.8 * rate).round() as usize;
        let mut parts = self.parts();
        let mut velocity = None;
        for frame in 0..before + (seconds * rate) as usize {
            let seconds = (frame as f32 - before as f32) / rate;
            let mut moment = at(seconds.max(0.0));
            moment.dt = 1.0 / rate;
            // From one frame to the next he gets quicker or slower without a jump.
            let last = velocity.replace(moment.velocity).unwrap_or(moment.velocity);
            moment.moved = last.midpoint(moment.velocity) * moment.dt;
            if frame < before {
                moment.act = Act::default();
                (moment.takes, moment.hurt) = (None, None);
            }
            if let Some(way) = moment.hurt {
                parts.motion.hurt(way);
            }
            let now = self.now(&parts, &moment, held);
            self.go_on(&mut parts, &now);
            if frame >= before {
                look(seconds, &parts, &moment);
            }
        }
    }

    /// Goes on by one picture, as [`super::animate`] does it.
    pub fn go_on(&self, parts: &mut Parts, now: &Now) {
        parts.motion.advance(&parts.rig, &self.clips, now);
        let motion = &parts.motion;
        for part in &mut parts.weapons {
            let is_in_hand = motion.is_armed && part.slot == motion.held;
            part.follow(&parts.rig, &motion.shown.pose, is_in_hand, now.dt);
        }
    }

    fn now(&self, parts: &Parts, moment: &Moment, held: u8) -> Now {
        let holds = looks().villagers.get(&self.who).and_then(|villager| villager.holds);
        Now {
            dt: moment.dt,
            who: self.who,
            hero: self.hero,
            manner: moment.manner.map(|manner| Manner {
                is_armed: holds.is_some(),
                ..manner
            }),
            held: moment.takes.unwrap_or(held),
            footing: moment.footing,
            velocity: moment.velocity,
            moved: moment.moved,
            turning: moment.turning,
            act: moment.act,
            aim: moment.aim,
            ahead: moment.ahead,
            floor: Vec3::Y,
            string: parts.string.map_or(Vec3::ZERO, |(_, rest)| rest),
        }
    }

    /// How far a joint moves if the game pauses at this moment, for some frames in which no time passes.
    pub fn moves_in_a_pause(&self, parts: &Parts, moment: &Moment, held: u8) -> f32 {
        let mut motion = parts.motion.clone();
        let now = Now {
            dt: 0.0,
            moved: Vec3::ZERO,
            turning: 0.0,
            ..self.now(parts, moment, held)
        };
        for _ in 0..3 {
            motion.advance(&parts.rig, &self.clips, &now);
        }
        let place = |shown: &Shown, joint: usize| shown.place + shown.turn * parts.rig.place_of(&shown.pose, joint);
        let moved = |joint: usize| place(&motion.shown, joint).distance(place(&parts.motion.shown, joint));
        (0..COUNT).map(moved).fold(0.0, f32::max)
    }

    /// Every corner in the frame of the model.
    pub fn corners(&self, parts: &Parts) -> Vec<Vec3> {
        let frames = self.frames(parts);
        let corners = self.corners.iter().map(|follows| {
            let places = follows.iter().filter(|(_, share, _)| *share > 0.0);
            places
                .map(|(joint, share, place)| frames[*joint].transform_point3(*place) * *share)
                .sum()
        });
        corners.collect()
    }

    /// The end of a weapon that is farthest from the hand, in the frame of the model.
    pub fn tip(&self, weapon: &Part, corners: &[Vec3], parts: &Parts) -> Vec3 {
        let weapon = weapon.entity.index_u32() as usize;
        let from = Vec3::from(self.frames(parts)[weapon].translation);
        let faces = self.faces.iter().filter(|face| face.weapon == Some(weapon));
        let corners = faces.flat_map(|face| face.corners).map(|corner| corners[corner]);
        let far = corners.max_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
        far.unwrap_or(from)
    }

    pub fn name(&self, node: usize) -> &str {
        &self.nodes[node].name
    }

    /// The names of what goes through a weapon.
    pub fn through(&self, weapon: &Part, corners: &[Vec3], parts: &Parts) -> Vec<&str> {
        let weapon = weapon.entity.index_u32() as usize;
        // Seen from the weapon, its box is narrow and not much lies in it.
        let back = self.frames(parts)[weapon].inverse();
        let corners: Vec<Vec3> = corners.iter().map(|corner| back.transform_point3(*corner)).collect();
        let faces = self.faces.iter().map(|face| {
            let places = face.corners.map(|corner| corners[corner]);
            (face, places, bounds(places))
        });
        let (own, others): (Vec<_>, Vec<_>) = faces.partition(|(face, ..)| face.weapon == Some(weapon));
        let all = bounds(own.iter().flat_map(|(_, places, _)| *places));
        let mut found = Vec::new();
        for (other, places, size) in others.iter().filter(|(_, _, size)| overlap(*size, all)) {
            let mut near = own.iter().filter(|(_, _, own)| overlap(*own, *size));
            if near.any(|(_, own, _)| cross(*own, *places)) {
                found.push(self.name(other.weapon.unwrap_or(other.joint)));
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
pub struct Moment {
    pub footing: Footing,
    pub velocity: Vec3,
    pub turning: f32,
    pub act: Act,
    pub aim: f32,
    /// The rope that it flies to.
    pub ahead: Option<Rope>,
    /// The weapon that it wants from now on.
    pub takes: Option<u8>,
    /// Which way something hits it at this moment.
    pub hurt: Option<Vec3>,
    pub manner: Option<Manner>,
    /// Seconds since the moment before, and how far the body has come in them. [`Model::play`] knows that.
    pub dt: f32,
    pub moved: Vec3,
}

/// A movement: its name, how many seconds it takes, and what the body does after some of them.
pub type Scene<At = fn(f32) -> Moment> = (&'static str, f32, At);

pub const SCENES: [Scene; 27] = [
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

pub fn walk(x: f32, z: f32) -> Moment {
    Moment {
        footing: Footing::Ground,
        velocity: Vec3::new(x, 0.0, z),
        turning: 0.0,
        act: Act::default(),
        aim: 0.0,
        ahead: None,
        takes: None,
        hurt: None,
        manner: None,
        dt: 0.0,
        moved: Vec3::ZERO,
    }
}

/// What the people of the village do. They wear their weapons.
pub const VILLAGE: [Scene; 6] = [
    ("resting", 8.0, |_| person(Does::Stands, 0.0)),
    ("talking", 3.5, |_| person(Does::Talks, 0.0)),
    // All figures of the dance.
    ("dancing", 12.5, |_| person(Does::Dances, 0.0)),
    ("turning to the left", 1.7, |s| person(Does::Stands, turning(s))),
    ("turning to the right", 1.7, |s| person(Does::Dances, -turning(s))),
    ("one after the other", 3.0, |s| {
        let does = [Does::Stands, Does::Talks, Does::Dances, Does::Talks, Does::Stands];
        person(does[((s / 0.6) as usize).min(4)], 0.0)
    }),
];

/// Half around and back to rest as quickly as anybody in the village turns.
fn turning(seconds: f32) -> f32 {
    let [most, gain] = looks().people.turn.to_array();
    (gain * seconds).min(gain * (1.1 - seconds)).clamp(0.0, most)
}

fn person(does: Does, turning: f32) -> Moment {
    let manner = Manner {
        does,
        is_armed: false,
        sees: None,
    };
    Moment {
        turning,
        manner: Some(manner),
        ..waiting(0.0)
    }
}

pub fn waiting(_: f32) -> Moment {
    let footing = Footing::Ease;
    Moment {
        footing,
        ..walk(0.0, 0.0)
    }
}

/// Something that takes 0.75 seconds, at some speed.
pub fn deed(deed: Deed, seconds: f32, speed: f32) -> Moment {
    const TAKES: f32 = 0.75;
    let mut moment = walk(0.0, speed);
    if seconds < TAKES {
        moment.act.begin(deed, TAKES);
        moment.act.seconds = seconds;
    }
    moment
}

pub fn shot(seconds: f32, aim: f32) -> Moment {
    let moment = deed(Deed::Attack(0), seconds, 0.0);
    Moment { aim, ..moment }
}

pub fn leap(seconds: f32) -> Moment {
    let mut moment = walk(0.0, 6.0);
    if (0.2..1.2).contains(&seconds) {
        moment.footing = Footing::Air;
        moment.velocity.y = 7.0 - 14.0 * (seconds - 0.2);
    }
    moment
}

/// When the feet touch the ground again in the two movements below.
pub const LANDS: f32 = 1.0;

/// A leap at a vine that nobody catches. When the feet touch the ground, its end is still `far` metres ahead of the hands, or else he has
/// flown past it before. Then he runs on.
pub fn leap_short(seconds: f32, far: f32) -> Moment {
    const SPEED: f32 = 6.0;
    let mut moment = walk(0.0, SPEED);
    let left = LANDS - seconds;
    if (0.0..0.8).contains(&left) {
        moment.velocity.y = 14.0 * left - 5.6;
        let height = |left: f32| left * (5.6 - 7.0 * left);
        // At its closest it is a little above the hands.
        let closest = (-far / SPEED).max(0.0);
        let end = Vec3::new(0.0, HANDS + 0.2 + height(closest) - height(left), far + SPEED * left);
        fly(&mut moment, Vine::new(end + Vec3::Y * 8.0, 8.0));
    }
    moment
}

/// Down a ladder that ends above the ground, as they do in the forest. He lets go of it when his feet are `high` metres above the
/// ground, stands there for a while and runs on.
pub fn let_go(seconds: f32, high: f32) -> Moment {
    let falls = (2.0 * high / 14.0).sqrt();
    let left = LANDS - seconds;
    if left < 0.0 {
        return walk(0.0, if left < -1.2 { 6.0 } else { 0.0 });
    }
    let since = (falls - left).max(0.0);
    let height = high - 7.0 * since * since;
    let ladder = Vine::ladder(Vec3::new(0.0, 8.0 - height, 0.42), 7.6);
    let mut moment = walk(0.0, 0.0);
    if left > falls {
        let speed = -4.0;
        moment.footing = Footing::Climb(hangs(ladder), speed);
        moment.velocity.y = speed;
    } else {
        moment.velocity.y = -14.0 * since;
        fly(&mut moment, ladder);
    }
    moment
}

fn hangs(vine: Vine) -> Rope {
    Rope {
        end: vine.tip,
        up: Vec3::Y,
        rungs: None,
    }
}

/// In the air near a vine.
fn fly(moment: &mut Moment, near: Vine) {
    moment.footing = Footing::Air;
    moment.ahead = vine_ahead(&[near], Vec3::Y * HANDS, moment.velocity).map(|_| hangs(near));
}

pub fn swing(seconds: f32) -> Moment {
    let up = |seconds: f32| {
        let angle = 0.85 * (1.3 * seconds).sin();
        Vec3::new(0.12 * (0.7 * seconds).sin(), angle.cos(), -angle.sin()).normalize()
    };
    let end = Vec3::Y * 2.05;
    Moment {
        footing: Footing::Swing(Rope {
            end,
            up: up(seconds),
            rungs: None,
        }),
        velocity: (up(seconds) - up(seconds + 0.01)) * 100.0 * 12.0,
        ..walk(0.0, 0.0)
    }
}

/// Height of the platform to which the ladder below leads.
pub const PLATFORM: f32 = 10.3;

/// A ladder as they hang in the forest: its lower end is 0.4 m above the ground, the upper one 2 m above the platform. Whoever climbs it
/// at the origin has it 0.42 m in front of him.
pub fn ladder() -> (Vine, Floor) {
    let rungs = Rungs {
        aside: Vec3::NEG_X,
        step: 0.42,
        half: 0.21,
    };
    let floor = Floor {
        center: Vec3::new(0.0, PLATFORM, -2.4),
        radius: 3.0,
    };
    let anchor = Vec3::new(0.0, PLATFORM + 2.0, -0.42);
    (Vine::ladder(anchor, PLATFORM + 1.6).with_rungs(rungs), floor)
}

/// What a body sees of it whose soles are at this height, and which gets on by `speed` metres per second.
pub fn on_ladder(look: &Look, high: f32, speed: f32) -> Moment {
    let (vine, floor) = ladder();
    let rope = rope_of(&vine, &Transform::from_xyz(0.0, high, 0.0), look, &[floor]);
    let speed = speed / look.size;
    Moment {
        footing: Footing::Climb(rope, speed),
        velocity: Vec3::Y * speed,
        ..walk(0.0, 0.0)
    }
}

/// Up, a rest, and down again.
pub fn climb(seconds: f32) -> Moment {
    let high = 2.0 + 4.0 * (seconds.min(1.2) - (seconds - 2.4).max(0.0));
    let speed = [4.0, 0.0, -4.0][((seconds / 1.2) as usize).min(2)];
    on_ladder(looks().of(HeroId::Iara), high, speed)
}

/// The leap of a power.
pub fn dash(seconds: f32) -> Moment {
    if seconds < 0.42 {
        let footing = Footing::Dash;
        return Moment {
            footing,
            ..deed(Deed::Cast(1), seconds, 28.0)
        };
    }
    deed(Deed::Cast(1), seconds, 0.0)
}
