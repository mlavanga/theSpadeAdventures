//! Looks at the people of the village: whether everybody gets a body and does what he is told, turns to the hero with steps, and costs
//! no more than planned.

use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::Duration;

use bevy::camera::CameraProjection;
use bevy::camera::primitives::Aabb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use ts_contracts::{AppState, Does, Hero, MainCamera, Person, Phase};
use ts_core::{HeroId, PersonId};

use super::film::{Model, VILLAGE};
use super::held::{Jumps, grip};
use super::people::room;
use super::{Clips, Doll, Parts, looks};
use crate::Wardrobe;
use crate::clips::Clip;
use crate::load::tests::{Fault, Folder, has_title, play_until, start};
use crate::motion::wrap;
use crate::pose::{Pose, Side};

/// The title without a window, and everybody of the village in a row in front of the camera: 2 m from one to the next, 5 m ahead.
struct Village {
    app: App,
    people: Vec<Entity>,
}

impl Village {
    fn new(folder: &Folder) -> Self {
        let mut app = start(folder);
        assert!(play_until(&mut app, has_title), "the loading screen stays");
        let mut village = Self {
            app,
            people: Vec::new(),
        };
        village.settle();
        village
    }

    fn settle(&mut self) {
        let step = TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / 60);
        self.app.insert_resource(step);
        let people = PersonId::ALL.iter().enumerate().map(|(number, id)| {
            let person = Person {
                id: *id,
                does: Does::Stands,
            };
            (person, Transform::from_xyz(2.0 * number as f32 - 4.0, 0.0, -5.0))
        });
        let people: Vec<_> = people.collect();
        self.people = people
            .into_iter()
            .map(|person| self.app.world_mut().spawn(person).id())
            .collect();
        self.play(0.3);
    }

    fn play(&mut self, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            self.app.update();
        }
    }

    fn go(&mut self, state: AppState) {
        self.app.world_mut().resource_mut::<NextState<AppState>>().set(state);
        self.app.update();
    }

    fn doll(&self, person: PersonId) -> Option<&Doll> {
        self.app.world().get(self.people[person as usize])
    }

    fn parts(&self, person: PersonId) -> &Parts {
        let parts = self.doll(person).and_then(|doll| doll.parts.as_deref());
        parts.unwrap_or_else(|| panic!("{person:?} has no body"))
    }

    fn is_seen(&self, person: PersonId) -> bool {
        let model = self.doll(person).filter(|doll| doll.is_ready()).map(|doll| doll.model);
        let seen = model.and_then(|model| self.app.world().get::<InheritedVisibility>(model));
        seen.is_some_and(|seen| seen.get())
    }

    fn tell(&mut self, does: Does) {
        for person in &self.people {
            self.app.world_mut().get_mut::<Person>(*person).expect("a person").does = does;
        }
    }

    fn put(&mut self, person: PersonId, at: Transform) {
        let person = self.people[person as usize];
        *self.app.world_mut().get_mut(person).expect("a person is somewhere") = at;
    }

    fn come(&mut self, feet: Vec3) -> Entity {
        let hero = Hero {
            id: HeroId::Ambra,
            held: 0,
        };
        self.app
            .world_mut()
            .spawn((hero, Transform::from_translation(feet)))
            .id()
    }

    /// The frame of the model in the world.
    fn frame(&self, person: PersonId) -> Transform {
        let own = *self
            .app
            .world()
            .get::<Transform>(self.people[person as usize])
            .expect("a place");
        let model = self.doll(person).map(|doll| doll.model).expect("a body");
        own * *self.app.world().get::<Transform>(model).expect("a place")
    }

    fn meshes(&mut self, person: PersonId) -> Vec<Entity> {
        self.doll(person).expect("a body").meshes.clone()
    }

    /// Turns the camera round, as the engine does it with a real one.
    fn look(&mut self, turn: Quat) {
        let at = Transform::from_rotation(turn);
        let view = PerspectiveProjection::default().compute_frustum(&at.into());
        let mut cameras = self.app.world_mut().query_filtered::<Entity, With<MainCamera>>();
        let camera = cameras.single(self.app.world()).expect("one camera");
        self.app.world_mut().entity_mut(camera).insert((at, view));
    }

    /// Everybody whose shadow is complete.
    fn shaded(&mut self) -> Vec<PersonId> {
        let throws = |village: &mut Self, person| {
            let meshes = village.meshes(person);
            let world = village.app.world();
            meshes
                .iter()
                .all(|mesh| !world.entity(*mesh).contains::<NotShadowCaster>())
        };
        let people = PersonId::ALL.iter().copied();
        people.filter(|person| throws(self, *person)).collect()
    }
}

fn whole() -> Folder {
    Folder {
        fault: None,
        reads: Arc::default(),
    }
}

/// How far the left arm is from the nearest moment of a clip, as an angle.
fn apart(clips: &Clips, clip: Clip, pose: &Pose) -> f32 {
    let far = |moment: &Pose| {
        let joints = [Side::Left.shoulder(), Side::Left.elbow()].into_iter();
        joints
            .map(|joint| moment.turns[joint].angle_between(pose.turns[joint]))
            .sum::<f32>()
    };
    let moments = (0..120).map(|i| clips.around(clip, i as f32 / 120.0));
    moments.map(|moment| far(&moment)).fold(f32::MAX, f32::min)
}

#[test]
fn everybody_gets_a_body_and_does_what_he_is_told() {
    let mut village = Village::new(&whole());
    for person in PersonId::ALL {
        assert!(village.is_seen(*person), "nobody sees {person:?}");
    }
    let clips_of = [
        (Does::Stands, Clip::Idle),
        (Does::Talks, Clip::Talking),
        (Does::Dances, Clip::Dance),
    ];
    for does in [Does::Talks, Does::Stands, Does::Dances, Does::Talks] {
        village.tell(does);
        village.play(0.6);
        // A dancer raises his arms now and then, but he comes back to the recorded dance.
        let people = &looks().people;
        let seconds = if does == Does::Dances {
            people.dance.round * people.dancing
        } else {
            1.0
        };
        let mut closest = [[f32::MAX; 3]; 5];
        for _ in 0..(seconds * 5.0) as usize {
            village.play(0.2);
            for person in PersonId::ALL {
                let clips = village.app.world().resource::<Assets<Clips>>();
                let clips = clips.get(village.app.world().resource::<Wardrobe>().clips(*person));
                let clips = clips.expect("the movements are there");
                let pose = &village.parts(*person).motion.shown.pose;
                for (closest, (_, clip)) in closest[*person as usize].iter_mut().zip(clips_of) {
                    *closest = closest.min(apart(clips, clip, pose));
                }
            }
        }
        for (person, closest) in PersonId::ALL.iter().zip(closest) {
            for ((what, _), far) in clips_of.into_iter().zip(closest) {
                assert!(
                    (what == does) == (far < 0.1),
                    "{person:?} is told {does:?} and is {far} away from what {what:?}"
                );
            }
        }
    }
}

/// Mirta gets a file of her own, which is the one of Iara under another name.
fn with_own_file(folder: &Folder) -> App {
    let mut app = start(folder);
    let mut wardrobe = app.world_mut().resource_mut::<Wardrobe>();
    wardrobe.later = [(PersonId::Mirta, "mirta".to_owned())].into();
    app
}

fn reads(folder: &Folder) -> usize {
    let reads = folder.reads.lock().expect("nobody panics here");
    reads.iter().filter(|file| *file == "characters/mirta.glb").count()
}

#[test]
fn nobody_asks_for_a_file_of_the_village_before_the_player_leaves_the_title() {
    let folder = Folder {
        fault: Some(("characters/mirta.glb", Fault::Copy("characters/iara.glb"))),
        reads: Arc::default(),
    };
    let mut app = with_own_file(&folder);
    assert!(play_until(&mut app, has_title), "the loading screen stays");
    let people = Vec::new();
    let mut village = Village { app, people };
    village.settle();
    assert_eq!(reads(&folder), 0, "the title has to wait for Mirta");
    assert!(!village.is_seen(PersonId::Mirta), "she wears something else before");
    assert!(village.is_seen(PersonId::Iara));
    village.go(AppState::MainMenu);
    let mirta = village.people[PersonId::Mirta as usize];
    let has_body = |world: &mut World| world.get::<Doll>(mirta).is_some_and(Doll::is_ready);
    assert!(play_until(&mut village.app, has_body), "Mirta stays away");
    village.play(0.5);
    assert!(village.is_seen(PersonId::Mirta));
    assert!(!village.doll(PersonId::Mirta).expect("a body").is_borrowed);
    assert_eq!(reads(&folder), 1);
    assert_eq!(
        crate::load::tests::kept(&village.app),
        0,
        "pictures stay in the main memory"
    );
}

#[test]
fn whoever_has_no_file_wears_the_body_of_a_hero() {
    let folder = whole();
    let mut app = with_own_file(&folder);
    assert!(play_until(&mut app, has_title), "the loading screen stays");
    let people = Vec::new();
    let mut village = Village { app, people };
    village.go(AppState::MainMenu);
    village.settle();
    let mirta = village.people[PersonId::Mirta as usize];
    let has_body = |world: &mut World| world.get::<Doll>(mirta).is_some_and(Doll::is_ready);
    assert!(play_until(&mut village.app, has_body), "Mirta stays away");
    village.play(0.3);
    let doll = village.doll(PersonId::Mirta).expect("a body");
    assert!(doll.is_borrowed && village.is_seen(PersonId::Mirta));
    let sizes = [PersonId::Mirta, PersonId::Iara].map(|person| village.frame(person).scale.y);
    assert!(sizes[0] < 0.95 * sizes[1], "as large as Iara: {sizes:?}");
    // The staff in her hand and nothing else.
    let parts = village.parts(PersonId::Mirta);
    let held: Vec<_> = parts.weapons.iter().map(|part| part.is_in_hand).collect();
    assert_eq!(held, [Some(true), Some(false)]);
    let scythe = parts.weapons[1].entity;
    assert_eq!(
        village.app.world().get::<Transform>(scythe).map(|at| at.scale),
        Some(Vec3::ZERO)
    );
}

/// The way that a body looks, as an angle to the left of −Z.
fn ahead(frame: &Transform) -> f32 {
    let ahead = frame.rotation * Vec3::Z;
    (-ahead.x).atan2(-ahead.z)
}

#[test]
fn everybody_turns_to_a_hero_who_is_near_and_steps_while_he_turns() {
    let mut village = Village::new(&whole());
    village.go(AppState::MainMenu);
    let eyes = Vec3::new(0.0, 0.0, -9.0);
    // Apart from each other, so that all of them stand on another side of the hero, and all of them look away from him.
    for (number, person) in PersonId::ALL.iter().enumerate() {
        let side = Quat::from_rotation_y(number as f32 * TAU / 5.0) * Vec3::Z;
        let at = Transform::from_translation(eyes + 4.0 * side);
        village.put(*person, at.looking_to(side + 0.3 * side.cross(Vec3::Y), Vec3::Y));
    }
    village.play(1.0);
    let before = PersonId::ALL.iter().map(|person| ahead(&village.frame(*person)));
    let before: Vec<f32> = before.collect();
    let hero = village.come(eyes);
    let mut yaws = before.clone();
    let mut fastest = 0.0_f32;
    let mut rests = vec![[None::<Vec3>; 2]; PersonId::ALL.len()];
    for frame in 0..150 {
        village.app.update();
        for (number, person) in PersonId::ALL.iter().enumerate() {
            let at = village.frame(*person);
            let yaw = ahead(&at);
            fastest = fastest.max(wrap(yaw - yaws[number]).abs() * 60.0);
            yaws[number] = yaw;
            let parts = village.parts(*person);
            let motion = &parts.motion;
            assert!(
                motion.feet.iter().any(|foot| foot.step.is_none()),
                "{person:?} hops in frame {frame}"
            );
            for (side, foot) in Side::BOTH.into_iter().zip(&motion.feet) {
                assert!(foot.away.abs() < 1.1, "{person:?} twists a leg by {}", foot.away);
                let rest = &mut rests[number][side as usize];
                if foot.step.is_some() {
                    *rest = None;
                    continue;
                }
                let ankle = at.transform_point(parts.rig.place_of(&motion.shown.pose, side.foot()));
                let slid = ankle.distance(*rest.get_or_insert(ankle));
                assert!(
                    slid < 0.02,
                    "{person:?}: the {side:?} foot slides by {slid} m in frame {frame}"
                );
            }
        }
    }
    let most = looks().people.turn.x;
    assert!((0.6 * most..1.01 * most).contains(&fastest), "they turn with {fastest}");
    for (number, person) in PersonId::ALL.iter().enumerate() {
        let at = village.frame(*person);
        let way = eyes - at.translation;
        let off = wrap(ahead(&at) - (-way.x).atan2(-way.z));
        assert!(off.abs() < 0.12, "{person:?} looks {off} past the hero");
        assert!(
            wrap(before[number] - ahead(&at)).abs() > 1.5,
            "{person:?} stood that way before"
        );
    }
    // He goes away, and they do what they did before.
    *village.app.world_mut().get_mut(hero).expect("the hero is there") = Transform::from_xyz(40.0, 0.0, 0.0);
    village.play(3.0);
    for (number, person) in PersonId::ALL.iter().enumerate() {
        let off = wrap(ahead(&village.frame(*person)) - before[number]);
        assert!(off.abs() < 0.12, "{person:?} does not turn back: {off}");
    }
}

#[test]
fn the_head_alone_follows_a_hero_until_somebody_talks() {
    let mut village = Village::new(&whole());
    let person = PersonId::Zeno;
    let place = village.frame(person).translation;
    // A little to his left.
    village.come(place + Quat::from_rotation_y(0.45) * Vec3::NEG_Z * 3.0);
    village.play(1.5);
    let looks = |village: &Village| {
        let parts = village.parts(person);
        let head = parts.rig.way_from_rest(&parts.motion.shown.pose, crate::pose::HEAD) * Vec3::Z;
        (wrap(ahead(&village.frame(person))), head.x.atan2(head.z))
    };
    let (body, head) = looks(&village);
    assert!(body.abs() < 0.01, "the body turns by {body}");
    assert!((0.2..0.6).contains(&head), "the head turns by {head}");
    village.tell(Does::Talks);
    village.play(1.5);
    let (body, head) = looks(&village);
    assert!((body - 0.45).abs() < 0.1, "whoever talks looks {body} aside");
    assert!(head.abs() < 0.3, "the head turns by {head}");
}

#[test]
fn whoever_is_far_away_costs_little() {
    let mut village = Village::new(&whole());
    let limits = &looks().people;
    let places = [
        3.0,
        6.0,
        0.5 * (limits.sparse + limits.hidden),
        limits.hidden + 2.0,
        12.0,
    ];
    for (person, far) in PersonId::ALL.iter().zip(places) {
        village.put(*person, Transform::from_xyz(0.0, 0.0, -far));
    }
    village.tell(Does::Dances);
    village.play(0.5);
    let mut changes = [0; 5];
    let pose = |village: &Village, person| village.parts(person).motion.shown.pose.turns[Side::Left.elbow()];
    let mut before = PersonId::ALL
        .iter()
        .map(|person| pose(&village, *person))
        .collect::<Vec<_>>();
    for _ in 0..60 {
        village.app.update();
        for (number, person) in PersonId::ALL.iter().enumerate() {
            let now = pose(&village, *person);
            changes[number] += usize::from(now != before[number]);
            before[number] = now;
        }
    }
    assert_eq!(changes, [60, 60, 60 / limits.every, 0, 60]);
    let seen: Vec<bool> = PersonId::ALL.iter().map(|person| village.is_seen(*person)).collect();
    assert_eq!(seen, [true, true, true, false, true]);
    let mut shaded = Vec::new();
    for person in PersonId::ALL {
        for mesh in village.meshes(*person) {
            let world = village.app.world();
            assert!(
                world.get::<Aabb>(mesh).is_some_and(|own| *own == room()),
                "{person:?} has no box"
            );
            assert!(
                !world
                    .entity(mesh)
                    .contains::<bevy::camera::visibility::NoFrustumCulling>()
            );
            if !world.entity(mesh).contains::<NotShadowCaster>() {
                shaded.push(*person);
            }
        }
    }
    let nearest = &PersonId::ALL[..limits.shadows];
    assert!(shaded.len() == 3 * limits.shadows, "{shaded:?} throw a shadow");
    assert!(
        shaded.iter().all(|person| nearest.contains(person)),
        "{shaded:?} throw a shadow"
    );
}

/// There are few shadows, and behind the camera nobody misses one, however near he is.
#[test]
fn whoever_is_in_the_picture_has_a_shadow_first() {
    let mut village = Village::new(&whole());
    let [a, b, c, d, e] = PersonId::ALL else {
        panic!("somebody has moved in");
    };
    for (person, ahead) in [(a, -4.0), (b, 6.0), (c, -5.0), (d, 8.0), (e, 12.0)] {
        village.put(*person, Transform::from_xyz(0.0, 0.0, -ahead));
    }
    assert_eq!(
        looks().people.shadows,
        2,
        "the places of this test belong to two shadows"
    );
    village.look(Quat::IDENTITY);
    village.play(0.1);
    assert_eq!(village.shaded(), [*b, *d]);
    village.look(Quat::from_rotation_y(0.5 * TAU));
    village.play(0.1);
    assert_eq!(village.shaded(), [*a, *c]);
    // Whoever is left over goes to those nearby, whose shadow may be in the picture although they are not.
    village.put(*a, Transform::from_xyz(0.0, 0.0, -20.0));
    village.play(0.1);
    assert_eq!(village.shaded(), [*b, *c]);
}

#[test]
fn nobody_moves_in_a_pause_and_everybody_does_in_a_conversation() {
    let mut village = Village::new(&whole());
    village.tell(Does::Talks);
    village.go(AppState::InGame);
    let pose = |village: &Village| village.parts(PersonId::Toro).motion.shown.pose.turns;
    for (phase, moves) in [(Phase::Paused, false), (Phase::Talking, true), (Phase::Won, true)] {
        village.app.world_mut().resource_mut::<NextState<Phase>>().set(phase);
        village.play(0.1);
        let before = pose(&village);
        village.play(0.3);
        assert_eq!(pose(&village) != before, moves, "{phase:?}");
    }
}

#[test]
fn a_body_has_room_in_its_box_whatever_it_does() {
    let room = room();
    let (low, high) = (Vec3::from(room.min()), Vec3::from(room.max()));
    for person in PersonId::ALL {
        let model = Model::of(*person);
        for scene in VILLAGE {
            let mut frame = 0;
            model.play(scene, 0, |seconds, parts, _| {
                frame += 1;
                if frame % 6 != 0 {
                    return;
                }
                for corner in model.corners(parts) {
                    assert!(
                        corner.cmpge(low).all() && corner.cmple(high).all(),
                        "{person:?}, {}: {corner} after {seconds:.1} s",
                        scene.0
                    );
                }
            });
        }
    }
}

/// How far the soles of both feet are above the ground.
fn heights(parts: &Parts) -> [f32; 2] {
    let rest = |side: Side| parts.rig.place_of(&parts.rig.rest, side.foot()).y;
    Side::BOTH.map(|side| parts.rig.place_of(&parts.motion.shown.pose, side.foot()).y - rest(side))
}

#[test]
fn a_dancer_lifts_his_feet_and_arms_and_turns_around() {
    let mut village = Village::new(&whole());
    village.tell(Does::Dances);
    village.play(1.0);
    // Every eighth of a circle in which somebody has looked.
    let mut seen = [[false; 8]; 5];
    let mut hands = [0.0_f32; 5];
    let mut feet = [[0.0_f32; 2]; 5];
    let mut closest = (f32::MAX, String::new());
    let dance = &looks().people;
    let frames = (dance.dance.round * dance.dancing * 60.0) as usize;
    for frame in 0..frames {
        village.app.update();
        for (number, person) in PersonId::ALL.iter().enumerate() {
            let yaw = ahead(&village.frame(*person)).rem_euclid(TAU);
            seen[number][(yaw / TAU * 7.999) as usize] = true;
            let parts = village.parts(*person);
            let pose = &parts.motion.shown.pose;
            let head = parts.rig.place_of(pose, crate::pose::HEAD);
            let middle = head + parts.rig.way_from_rest(pose, crate::pose::HEAD) * Vec3::new(0.0, 0.1, 0.02);
            for side in Side::BOTH {
                let near = Vec3::from(grip(parts, side).translation).distance(middle);
                if near < closest.0 {
                    closest = (near, format!("{person:?}, {side:?} in frame {frame}"));
                }
            }
            hands[number] = hands[number].max(grip(parts, Side::Left).translation.y - head.y);
            let heights = heights(parts);
            for (most, height) in feet[number].iter_mut().zip(heights) {
                *most = most.max(height);
            }
            assert!(
                heights[0].min(heights[1]) < 0.03,
                "{person:?} hops in frame {frame}: {heights:?}"
            );
        }
    }
    assert!(closest.0 > 0.2, "a hand comes too near to the head: {closest:?}");
    for (number, person) in PersonId::ALL.iter().enumerate() {
        assert_eq!(seen[number], [true; 8], "{person:?} does not turn around");
        assert!(hands[number] > 0.1, "{person:?} raises a hand by {}", hands[number]);
        assert!(
            feet[number].iter().all(|height| *height > 0.06),
            "{person:?} lifts {:?}",
            feet[number]
        );
    }
}

#[test]
fn nothing_jumps_when_somebody_does_something_else() {
    let mut fastest = BTreeMap::<&str, (f32, String)>::new();
    for person in PersonId::ALL {
        let model = Model::of(*person);
        for scene in VILLAGE {
            let mut jumps = Jumps::default();
            model.play(scene, 0, |seconds, parts, _| {
                let mut see = |what: &'static str, side: Side, place: Vec3| {
                    let jump = jumps.see(format!("{what} {side:?}"), place);
                    let most = fastest.entry(what).or_default();
                    if jump > most.0 {
                        *most = (jump, format!("{person:?}, {} at {seconds:.2} s", scene.0));
                    }
                };
                for side in Side::BOTH {
                    see("hand", side, grip(parts, side).translation.into());
                    see("foot", side, parts.rig.place_of(&parts.motion.shown.pose, side.foot()));
                    see("knee", side, parts.rig.place_of(&parts.motion.shown.pose, side.calf()));
                }
            });
        }
    }
    // A hand that is as quick as it can be gains 0.1 m from one frame to the next, and nobody hurries here.
    assert!(fastest.values().all(|(jump, _)| *jump < 0.05), "{fastest:#?}");
}

#[test]
fn nothing_goes_through_the_weapons_of_the_village() {
    const EVERY: usize = 5;
    let mut wrong = BTreeMap::<String, (usize, f32)>::new();
    for person in PersonId::ALL {
        let model = Model::of(*person);
        let villager = looks().villagers.get(person);
        for scene in VILLAGE {
            let mut frame = 0;
            model.play(scene, 0, |seconds, parts, _| {
                frame += 1;
                if frame % EVERY != 0 {
                    return;
                }
                let corners = model.corners(parts);
                for part in &parts.weapons {
                    // Only the weapon that somebody of the village holds is seen, and it goes through the hand that holds it.
                    if villager.is_some_and(|villager| villager.holds != Some(part.slot)) {
                        continue;
                    }
                    for through in model.through(part, &corners, parts) {
                        let is_unseen = villager.is_some() && through.starts_with("weapon_");
                        if !is_unseen {
                            let what = format!("{person:?}, {}: weapon {} goes through {through}", scene.0, part.slot);
                            wrong.entry(what).or_insert((0, seconds)).0 += 1;
                        }
                    }
                }
            });
        }
    }
    let is_hand = |what: &str| what.starts_with("Mirta") && what.ends_with("_r");
    wrong.retain(|what, _| !is_hand(what));
    assert!(wrong.is_empty(), "{wrong:#?}");
}
