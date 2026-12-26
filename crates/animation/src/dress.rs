//! Puts a model below every [`Figure`] and every [`Person`] and moves its joints.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;
use ts_collision::{Floor, STEP_SECONDS};
use ts_contracts::{Act, Body, Figure, Harm, Hero, Person, Phase, Realm, Target, Vine, Vines, Way, Wound};
use ts_core::PersonId;

use crate::Wardrobe;
use crate::clips::{Clip, Clips};
use crate::looks::{Look, looks};
use crate::motion::{Footing, HANDS, Motion, Now, Rope, Rungs, recorded, smooth, wrap};
use crate::pose::{COUNT, JOINTS, Pose, Rig, Side};

pub(crate) mod people;

/// The files look along +Z, the game along −Z.
const TURNED: Quat = Quat::from_xyzw(0.0, 1.0, 0.0, 0.0);

/// The model of a figure or a person, on the entity with the [`Figure`] or [`Person`].
#[derive(Component)]
pub(crate) struct Doll {
    who: PersonId,
    model: Entity,
    /// It is the model of somebody else.
    is_borrowed: bool,
    /// What the graphics chip draws of it.
    meshes: Vec<Entity>,
    /// Missing until the entities of the model exist.
    parts: Option<Box<Parts>>,
    /// The model lacks a joint, so it can never be shown.
    is_broken: bool,
}

impl Doll {
    /// Nothing more is to be expected.
    pub(crate) fn is_settled(&self) -> bool {
        self.parts.is_some() || self.is_broken
    }

    #[cfg(test)]
    pub(crate) fn is_ready(&self) -> bool {
        self.parts.is_some()
    }
}

/// Shows a recorded clip at one moment instead of what the body does. For pictures that help to choose the numbers in
/// `assets/data/looks.ron`.
#[derive(Component, Clone, Copy, Debug)]
pub struct Still(pub Clip, pub f32);

#[derive(Component)]
pub(crate) struct Model;

/// Every entity that the clips, the weapons or the cloth move.
#[derive(Component)]
pub(crate) struct Joint;

type Joints<'w, 's> = Query<'w, 's, &'static mut Transform, (With<Joint>, Without<Model>)>;

/// All models with everything in them that moves.
#[derive(SystemParam)]
pub(crate) struct Limbs<'w, 's> {
    commands: Commands<'w, 's>,
    models: Query<'w, 's, (&'static mut Transform, &'static mut Visibility), (With<Model>, Without<Joint>)>,
    joints: Joints<'w, 's>,
}

struct Parts {
    rig: Rig,
    motion: Motion,
    joints: [Entity; COUNT],
    weapons: Vec<Part>,
    string: Option<(Entity, Vec3)>,
    arrow: Option<Entity>,
    /// Front and back cloth: its pieces from above with their turns at rest, seen from outside.
    tails: [Vec<(Entity, Quat)>; 2],
    /// Where the body looked in the frame before, as an angle.
    yaw: Option<f32>,
    feet: Option<Vec3>,
    /// How fast it was before the last step of the rules.
    before: Vec3,
}

/// What there is to be seen of a figure in one picture.
struct Sight<'a> {
    dt: f32,
    /// How far this picture is on the way from the last step of the rules but one to the last one: 1 is there. Places are shown on that
    /// way, and so is whatever follows from the speed or from the time of a deed. Otherwise it would go on in steps on a quick screen.
    share: f32,
    figure: &'a Figure,
    at: &'a Transform,
    body: Option<(&'a Body, &'a Act)>,
    way: Way,
    aim: f32,
    vines: &'a [Vine],
    floors: &'a [Floor],
}

/// Weapon of one hand.
struct Part {
    slot: u8,
    side: Side,
    entity: Entity,
    /// Its place in the hand and on the body.
    grip: Entity,
    wear: Entity,
    is_in_hand: Option<bool>,
    /// Where it was when it changed its place, seen from the new one, and the seconds until it is there.
    left: Isometry3d,
    glides: f32,
}

impl Part {
    /// What it hangs on.
    fn home(&self) -> Entity {
        if self.is_in_hand == Some(true) {
            self.grip
        } else {
            self.wear
        }
    }

    fn home_at(&self, rig: &Rig, pose: &Pose) -> Isometry3d {
        if self.is_in_hand == Some(true) {
            rig.grip_of(pose, self.side)
        } else {
            rig.worn_at(pose, self.slot, self.side).unwrap_or_default()
        }
    }

    /// Its place, seen from what it hangs on.
    fn place(&self) -> Isometry3d {
        let fetch = &looks().fetch;
        // The hand closes round the grip while it is still behind the shoulder. Then it swings the weapon round.
        let apart = smooth(1.0 - (fetch.glide - self.glides) / fetch.grasp);
        let turned = smooth(self.glides / fetch.glide);
        Isometry3d::new(
            self.left.translation * apart,
            Quat::IDENTITY.slerp(self.left.rotation, turned),
        )
    }

    /// Goes on by one frame. A weapon that changes between the hand and the body glides there. Returns whether it hangs on
    /// something else from now on.
    fn follow(&mut self, rig: &Rig, pose: &Pose, is_in_hand: bool, dt: f32) -> bool {
        self.glides = (self.glides - dt).max(0.0);
        if self.is_in_hand == Some(is_in_hand) {
            return false;
        }
        let is_new = self.is_in_hand.is_none();
        let before = self.home_at(rig, pose) * self.place();
        self.is_in_hand = Some(is_in_hand);
        if !is_new {
            self.left = self.home_at(rig, pose).inverse() * before;
            self.glides = looks().fetch.glide;
        }
        true
    }
}

/// Gives every figure and every person a model as soon as the file is there, and another one when the hero changes.
pub(crate) fn dress(
    mut commands: Commands,
    wardrobe: Res<Wardrobe>,
    models: Res<Assets<Gltf>>,
    wearers: Query<(Entity, AnyOf<(&Figure, &Person)>, Option<&Doll>)>,
) {
    for (entity, (figure, person), doll) in &wearers {
        let hero = figure.map(|figure| figure.hero.into());
        let Some(who) = hero.or(person.map(|person| person.id)) else {
            continue;
        };
        if doll.is_some_and(|doll| doll.who == who) {
            continue;
        }
        if let Some(doll) = doll {
            commands.entity(doll.model).despawn();
            commands.entity(entity).remove::<(Doll, people::Facing)>();
        }
        let Some(dress) = wardrobe.dress(&models, who) else {
            continue;
        };
        let look = looks().of(who);
        let model = commands
            .spawn((
                Model,
                WorldAssetRoot(dress.scene),
                Transform::from_rotation(TURNED).with_scale(Vec3::splat(look.size)),
                // Nobody sees it before it has a pose.
                Visibility::Hidden,
                ChildOf(entity),
            ))
            .observe(assemble)
            .id();
        commands.entity(entity).insert(Doll {
            who,
            model,
            is_borrowed: dress.is_borrowed,
            meshes: Vec::new(),
            parts: None,
            is_broken: false,
        });
        if figure.is_none() {
            commands.entity(entity).insert(people::Facing::default());
        }
    }
}

/// Finds the joints of a model as soon as its entities exist.
fn assemble(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<(&Name, &Transform)>,
    meshes: Query<Option<&GltfMaterialName>, With<Mesh3d>>,
    people: Query<(), With<Person>>,
    mut dolls: Query<&mut Doll>,
) {
    let model = ready.entity;
    let Ok(wearer) = parents.get(model).map(ChildOf::parent) else {
        return;
    };
    let Ok(mut doll) = dolls.get_mut(wearer) else {
        return;
    };
    let entities: Vec<Entity> = children.iter_descendants(model).collect();
    doll.meshes = entities
        .iter()
        .copied()
        .filter(|entity| meshes.contains(*entity))
        .collect();
    if people.contains(wearer) {
        let tint = looks().villagers.get(&doll.who).filter(|_| doll.is_borrowed);
        for mesh in &doll.meshes {
            commands.entity(*mesh).queue(people::settle);
            let is_skin = meshes
                .get(*mesh)
                .is_ok_and(|name| name.is_some_and(|name| name.0 == "flesh"));
            if let Some(villager) = tint.filter(|_| !is_skin) {
                commands.entity(*mesh).queue(people::Dye(villager.tint));
            }
        }
    } else {
        for mesh in &doll.meshes {
            // It is always in front of the camera, and its shadow is seen even when it is not.
            commands.entity(*mesh).insert(NoFrustumCulling);
        }
    }
    let find = |wanted: &str| {
        let found = entities
            .iter()
            .find(|entity| names.get(**entity).is_ok_and(|(name, _)| name.as_str() == wanted));
        found.copied()
    };
    let parts = Parts::new(
        find,
        |entity| names.get(entity).map(|(_, place)| *place).unwrap_or_default(),
        |entity| {
            parents
                .get(entity)
                .map(ChildOf::parent)
                .ok()
                .filter(|above| *above != model)
        },
    );
    match parts {
        Ok(parts) => {
            for entity in parts.posed() {
                commands.entity(entity).insert(Joint);
            }
            if let Some(villager) = looks().villagers.get(&doll.who) {
                // Of the weapons of the body that he borrows he shows only the one that he holds.
                let unseen = parts.weapons.iter().filter(|part| Some(part.slot) != villager.holds);
                for part in unseen {
                    commands.entity(part.entity).insert(Transform::from_scale(Vec3::ZERO));
                }
            }
            doll.parts = Some(Box::new(parts));
        }
        Err(missing) => {
            error!("the model of {:?} has no joint {missing}", doll.who);
            doll.is_broken = true;
        }
    }
}

impl Parts {
    /// `find` gives the entity with a name, `place` its place and `above` its parent within the model.
    fn new(
        find: impl Fn(&str) -> Option<Entity>,
        place: impl Fn(Entity) -> Transform,
        above: impl Fn(Entity) -> Option<Entity>,
    ) -> Result<Self, String> {
        let need = |name: &str| find(name).ok_or_else(|| name.to_owned());
        let mut joints = [Entity::PLACEHOLDER; COUNT];
        for (joint, name) in joints.iter_mut().zip(JOINTS) {
            *joint = need(name)?;
        }
        let places = joints.map(&place);
        let mut parents = [0; COUNT];
        for (index, parent) in parents.iter_mut().enumerate().skip(1) {
            let found =
                above(joints[index]).and_then(|parent| joints[..index].iter().position(|joint| *joint == parent));
            *parent = found.ok_or_else(|| format!("above {}", JOINTS[index]))?;
        }
        let mut base = Transform::IDENTITY;
        let mut at = above(joints[0]);
        while let Some(entity) = at {
            base = place(entity) * base;
            at = above(entity);
        }
        let grips = Side::BOTH.map(|side| find(if side == Side::Left { "grip_l" } else { "grip_r" }));
        let rest = Pose {
            hips: places[0].translation,
            turns: places.map(|place| place.rotation),
        };
        let mut rig = Rig::new(
            Isometry3d::new(base.translation, base.rotation),
            parents,
            places.map(|place| place.translation),
            rest,
            grips.map(|grip| {
                let place = grip.map(&place).unwrap_or(Transform::from_xyz(0.0, 0.09, 0.0));
                Isometry3d::new(place.translation, place.rotation)
            }),
        );
        let mut weapons = Vec::new();
        for slot in 0..2 {
            for (side, letter) in [(Side::Left, 'l'), (Side::Right, 'r')] {
                if let Some(entity) = find(&format!("weapon_{slot}_{letter}")) {
                    let wear = need(&format!("wear_{slot}_{letter}"))?;
                    let carrier = above(wear).and_then(|above| joints.iter().position(|joint| *joint == above));
                    let carrier = carrier.ok_or_else(|| format!("above wear_{slot}_{letter}"))?;
                    let at = place(wear);
                    rig.worn[usize::from(slot)][side as usize] =
                        Some((carrier, Isometry3d::new(at.translation, at.rotation)));
                    weapons.push(Part {
                        slot,
                        side,
                        entity,
                        grip: need(&format!("grip_{letter}"))?,
                        wear,
                        is_in_hand: None,
                        left: Isometry3d::IDENTITY,
                        glides: 0.0,
                    });
                }
            }
        }
        let tails = ["front", "back"].map(|name| {
            let mut above = rig.at_rest(0);
            let pieces = (0..3).map_while(|i| find(&format!("tail_{name}_{i}"))).map(|entity| {
                above *= place(entity).rotation;
                (entity, above)
            });
            pieces.collect()
        });
        Ok(Self {
            motion: Motion::new(&rig),
            rig,
            joints,
            weapons,
            string: find("string").map(|entity| (entity, place(entity).translation)),
            arrow: find("arrow"),
            tails,
            yaw: None,
            feet: None,
            before: Vec3::ZERO,
        })
    }

    /// Everything whose place changes with the pose.
    fn posed(&self) -> impl Iterator<Item = Entity> {
        let tails = self.tails.iter().flatten().map(|(entity, _)| *entity);
        let weapons = self.weapons.iter().map(|part| part.entity);
        let string = self.string.map(|(entity, _)| entity);
        self.joints
            .into_iter()
            .chain(tails)
            .chain(weapons)
            .chain(string)
            .chain(self.arrow)
    }
}

/// Remembers how fast the figures are before the next step of the rules.
pub(crate) fn remember(mut figures: Query<(&Body, &mut Doll), With<Figure>>) {
    for (body, mut doll) in &mut figures {
        if let Some(parts) = doll.parts.as_deref_mut() {
            parts.before = body.mover.velocity;
        }
    }
}

/// Poses every figure for this frame.
pub(crate) fn animate(
    (time, fixed): (Res<Time>, Res<Time<Fixed>>),
    phase: Option<Res<State<Phase>>>,
    wardrobe: Res<Wardrobe>,
    clips: Res<Assets<Clips>>,
    (vines, realm): (Res<Vines>, Option<Res<Realm>>),
    target: Res<Target>,
    others: Query<&Body, Without<Figure>>,
    mut wounds: MessageReader<Wound>,
    mut figures: Query<
        (
            &Figure,
            &Transform,
            Option<(&Body, &Act)>,
            Option<&Way>,
            Has<Hero>,
            Option<&Still>,
            &mut Doll,
        ),
        (Without<Model>, Without<Joint>),
    >,
    mut limbs: Limbs,
    mut share: Local<f32>,
) {
    let phase = phase.map(|phase| *phase.get());
    // In a pause everybody stays as he is, in the middle of a leap as well.
    let dt = if phase == Some(Phase::Paused) {
        0.0
    } else {
        *share = fixed.overstep_fraction();
        time.delta_secs().min(0.1)
    };
    let is_going_on = matches!(phase, None | Some(Phase::Running | Phase::Paused));
    for Wound { strike, lost, .. } in wounds.read() {
        let is_blow = *lost > 0.0 && !matches!(strike.harm, Harm::Venom | Harm::Fall);
        if is_blow
            && let Ok((_, at, .., mut doll)) = figures.get_mut(strike.to)
            && let Some(parts) = doll.parts.as_deref_mut()
        {
            let way = if strike.push.with_y(0.0).length() > 0.1 {
                strike.push
            } else {
                at.translation - strike.at
            };
            parts.motion.hurt(TURNED.inverse() * at.rotation.inverse() * way);
        }
    }
    let floors = realm.as_ref().map_or(&[][..], |realm| realm.solids.floors());
    for (figure, at, body, way, is_hero, still, mut doll) in &mut figures {
        let doll = &mut *doll;
        let look = looks().of(doll.who);
        let (Some(parts), Some(clips)) = (doll.parts.as_deref_mut(), clips.get(wardrobe.clips(doll.who))) else {
            continue;
        };
        let aim = target
            .0
            .filter(|_| is_hero)
            .and_then(|enemy| others.get(enemy).ok())
            .map_or(0.0, |enemy| {
                let way = enemy.mover.center() - at.translation - Vec3::Y * 1.35 * look.size;
                way.y.atan2(way.with_y(0.0).length()).clamp(-0.9, 0.9)
            });
        let sight = Sight {
            dt,
            share: *share,
            figure,
            at,
            body,
            way: way.copied().unwrap_or_default(),
            aim,
            vines: &vines.0,
            floors,
        };
        let mut now = parts.now(doll.who, &sight);
        if !is_going_on {
            now.velocity = Vec3::ZERO;
        }
        parts.motion.advance(&parts.rig, clips, &now);
        if let Some(Still(clip, seconds)) = still {
            parts.motion.shown = recorded(clips, *clip, *seconds);
        }
        parts.show(doll.model, look, Quat::IDENTITY, dt, &mut limbs);
    }
}

/// A vine in the frame of the model of a body that is somewhere.
fn rope_of(vine: &Vine, at: &Transform, look: &Look, floors: &[Floor]) -> Rope {
    let turn = TURNED.inverse() * at.rotation.inverse();
    let inside = |place: Vec3| turn * (place - at.translation) / look.size - Vec3::Y * look.soles;
    let end = vine.shown();
    let rungs = vine.rungs.map(|rungs| {
        // The platform to which it leads, as `ts_player` finds it.
        let platforms = floors.iter().map(|floor| (floor.center, floor.radius));
        let above = platforms.filter(|(center, radius)| {
            let is_there = (vine.tip.y + 1.0..vine.anchor.y + 0.5).contains(&center.y);
            is_there && (*center - at.translation).with_y(0.0).length() < radius + 1.0
        });
        let floor = above.map(|(center, _)| center.y).max_by(f32::total_cmp);
        Rungs {
            top: inside(vine.anchor),
            step: rungs.step / look.size,
            // `ts_flora` lets the ropes hang on a little below the end and leaves out the last rung.
            count: (((vine.length + 0.1) / rungs.step) as usize).max(2) - 1,
            aside: turn * rungs.aside,
            half: rungs.half / look.size,
            floor: floor.map(|height| (height - at.translation.y) / look.size),
        }
    });
    Rope {
        end: inside(end),
        up: turn * (vine.anchor - end).normalize_or(Vec3::Y),
        rungs,
    }
}

/// The vine to which somebody in the air flies: the next one on the way of the hands. A ladder is only climbed from the ground, and
/// whoever has let go of one does not want it back.
fn vine_ahead(vines: &[Vine], hands: Vec3, velocity: Vec3) -> Option<usize> {
    /// Nobody stretches out for a vine that is farther away, in metres.
    const FAR: f32 = 4.0;
    let ways = vines
        .iter()
        .enumerate()
        .map(|(index, vine)| (index, vine.shown() - hands));
    ways.filter(|(index, way)| !vines[*index].is_ladder && way.dot(velocity) > 0.0 && way.length() < FAR)
        .min_by(|a, b| a.1.length_squared().total_cmp(&b.1.length_squared()))
        .map(|(index, _)| index)
}

impl Parts {
    /// What the motion has to know about a figure in this picture.
    fn now(&mut self, who: PersonId, sight: &Sight) -> Now {
        let look = looks().of(who);
        let Sight { dt, at, body, .. } = *sight;
        // The frame of the model: turned, sized, with its soles on the ground.
        let turn = TURNED.inverse() * at.rotation.inverse();
        let rope = |index: usize| {
            let vine = sight.vines.get(index)?;
            Some(rope_of(vine, at, look, sight.floors))
        };
        let speed = body.map_or(Vec3::ZERO, |(body, _)| {
            self.before.lerp(body.mover.velocity, sight.share)
        });
        let footing = match (body, sight.way) {
            (None, _) => Footing::Ease,
            (Some(_), Way::Vine(index)) => rope(index).map_or(Footing::Air, Footing::Swing),
            (Some(_), Way::Climb(index, speed)) => {
                rope(index).map_or(Footing::Air, |rope| Footing::Climb(rope, speed / look.size))
            }
            (Some(_), Way::Dash) => Footing::Dash,
            (Some((body, _)), Way::Free) if body.mover.ground.is_some() => Footing::Ground,
            _ => Footing::Air,
        };
        let hands = at.translation + Vec3::Y * HANDS * look.size;
        let ahead = if footing == Footing::Air {
            vine_ahead(sight.vines, hands, speed)
        } else {
            None
        };
        let mut act = body.map_or(Act::default(), |(_, act)| *act);
        act.seconds = (act.seconds - (1.0 - sight.share) * STEP_SECONDS).max(0.0);
        Now {
            dt,
            who,
            hero: sight.figure.hero,
            manner: None,
            held: sight.figure.held,
            footing,
            velocity: turn * speed / look.size,
            moved: turn * self.moved(at.translation, dt) / look.size,
            turning: self.turning(at.rotation, dt),
            act,
            aim: sight.aim,
            ahead: ahead.and_then(rope),
            floor: body
                .and_then(|(body, _)| body.mover.ground)
                .map_or(Vec3::Y, |ground| turn * ground.normal),
            string: self.string.map_or(Vec3::ZERO, |(_, rest)| rest),
        }
    }

    /// Moves the model and everything in it to where the motion has it. `facing` turns the whole body on its place.
    fn show(&mut self, model: Entity, look: &Look, facing: Quat, dt: f32, limbs: &mut Limbs) {
        let shown = &self.motion.shown;
        let turned = facing * TURNED;
        if let Ok((mut model, mut visibility)) = limbs.models.get_mut(model) {
            model.rotation = turned * shown.turn;
            model.translation = turned * shown.place * look.size + Vec3::Y * look.soles * look.size;
            visibility.set_if_neq(Visibility::Inherited);
        }
        let joints = &mut limbs.joints;
        for (joint, turn) in self.joints.iter().zip(&shown.pose.turns) {
            if let Ok(mut place) = joints.get_mut(*joint) {
                place.rotation = *turn;
            }
        }
        if let Ok(mut hips) = joints.get_mut(self.joints[0]) {
            hips.translation = shown.pose.hips;
        }
        let motion = &self.motion;
        for part in &mut self.weapons {
            let is_in_hand = motion.is_armed && part.slot == motion.held;
            if part.follow(&self.rig, &motion.shown.pose, is_in_hand, dt) {
                limbs.commands.entity(part.entity).insert(ChildOf(part.home()));
            }
            if let Ok(mut place) = joints.get_mut(part.entity) {
                let at = part.place();
                (place.translation, place.rotation) = (at.translation.into(), at.rotation);
            }
        }
        self.move_string(joints);
        self.move_tails(joints);
    }

    /// How quickly the body turns to its left. `at` is its turn in the world.
    fn turning(&mut self, at: Quat, dt: f32) -> f32 {
        /// Whoever turns faster has been put there.
        const FASTEST: f32 = 25.0;
        let ahead = at * Vec3::NEG_Z;
        let yaw = (-ahead.x).atan2(-ahead.z);
        let before = self.yaw.replace(yaw).unwrap_or(yaw);
        if dt <= 0.0 {
            return 0.0;
        }
        let turning = wrap(yaw - before) / dt;
        if turning.abs() < FASTEST { turning } else { 0.0 }
    }

    /// How far the body has come since the last frame.
    fn moved(&mut self, feet: Vec3, dt: f32) -> Vec3 {
        /// Whoever is faster has been put there.
        const FASTEST: f32 = 40.0;
        let moved = feet - self.feet.replace(feet).unwrap_or(feet);
        if moved.length() < FASTEST * dt {
            moved
        } else {
            Vec3::ZERO
        }
    }

    /// The string of the bow follows the right hand, and the arrow lies on it: both within the bow.
    fn string_places(&self) -> Option<(Vec3, Vec3)> {
        let (_, rest) = self.string?;
        let [left, right] = Side::BOTH.map(|side| self.rig.grip_of(&self.motion.shown.pose, side));
        let hand = left.rotation.inverse() * Vec3::from(right.translation - left.translation);
        let pulled = rest.lerp(hand, self.motion.drawn);
        Some((pulled, pulled - rest))
    }

    fn move_string(&self, joints: &mut Joints) {
        let (Some((string, _)), Some((pulled, moved))) = (self.string, self.string_places()) else {
            return;
        };
        if let Ok(mut place) = joints.get_mut(string) {
            place.translation = pulled;
        }
        if let Some(Ok(mut place)) = self.arrow.map(|arrow| joints.get_mut(arrow)) {
            place.translation = moved;
            place.scale = Vec3::splat(if self.motion.has_arrow { 1.0 } else { 0.0 });
        }
    }

    /// The pieces of cloth with their turns within whatever they hang on.
    fn tail_turns(&self) -> impl Iterator<Item = (Entity, Quat)> {
        self.tails.iter().zip(&self.motion.tails).flat_map(|(pieces, leans)| {
            let hips = self.rig.turn_of(&self.motion.shown.pose, 0);
            // Cloth follows the hips around, but it does not tip over with them.
            let facing = hips * self.rig.at_rest(0).inverse() * Vec3::Z;
            let around = Quat::from_rotation_y(facing.x.atan2(facing.z));
            let turns = pieces.iter().zip(leans);
            turns.scan(hips, move |above, ((entity, rest), lean)| {
                let turn = around * Quat::from_rotation_x(-lean) * *rest;
                let within = above.inverse() * turn;
                *above = turn;
                Some((*entity, within))
            })
        })
    }

    fn move_tails(&self, joints: &mut Joints) {
        for (entity, turn) in self.tail_turns() {
            if let Ok(mut place) = joints.get_mut(entity) {
                place.rotation = turn;
            }
        }
    }
}

#[cfg(test)]
mod film;
#[cfg(test)]
mod held;
#[cfg(test)]
mod moves;
#[cfg(test)]
mod smooth;
#[cfg(test)]
mod village;
#[cfg(test)]
mod weight;
#[cfg(test)]
mod worn;

#[cfg(test)]
mod tests {
    use bevy::platform::collections::HashSet;
    use serde_json::Value;
    use ts_core::HeroId;

    use super::*;
    use crate::load::{clips_file, model_file};
    use crate::looks::Style;

    pub(super) fn read(file: &str) -> Vec<u8> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/");
        std::fs::read(format!("{path}{file}")).unwrap_or_else(|error| panic!("{file}: {error}"))
    }

    /// The description at the beginning of a binary glTF file.
    pub(super) fn description(bytes: &[u8]) -> Value {
        assert_eq!(&bytes[..4], b"glTF");
        let size = u32::from_le_bytes(bytes[12..16].try_into().expect("four bytes")) as usize;
        serde_json::from_slice(&bytes[20..20 + size]).expect("the description is JSON")
    }

    pub(super) fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
        value[name].as_array().map(Vec::as_slice).unwrap_or_default()
    }

    pub(super) fn numbers<const N: usize>(value: &Value) -> Option<[f32; N]> {
        let numbers: Vec<f32> = value
            .as_array()?
            .iter()
            .filter_map(|number| Some(number.as_f64()? as f32))
            .collect();
        numbers.try_into().ok()
    }

    #[test]
    fn the_hands_stretch_out_for_the_next_vine_but_not_for_a_ladder() {
        let hands = Vec3::Y * HANDS;
        let anchor = |ahead: f32| Vec3::new(0.0, 10.0, ahead);
        let vine = |ahead: f32| Vine::new(anchor(ahead), 8.0);
        let ladder = |ahead: f32| Vine::ladder(anchor(ahead), 8.0);
        for (vines, expected) in [
            (vec![vine(3.0), vine(1.5)], Some(1)),
            (vec![ladder(1.5)], None),
            (vec![ladder(1.5), vine(3.0)], Some(1)),
            (vec![vine(-1.0), vine(6.0)], None),
        ] {
            let flies = Vec3::new(0.0, -3.0, 6.0);
            assert_eq!(vine_ahead(&vines, hands, flies), expected, "{vines:?}");
        }
    }

    #[test]
    fn every_hero_has_the_joints_and_weapons_that_the_code_names() {
        let mut together = 0;
        for hero in HeroId::ALL {
            let bytes = read(&model_file(hero.key()));
            together += bytes.len();
            let file = description(&bytes);
            let nodes = list(&file, "nodes");
            let names: Vec<&str> = nodes
                .iter()
                .map(|node| node["name"].as_str().unwrap_or_default())
                .collect();
            assert_eq!(
                names.iter().collect::<HashSet<_>>().len(),
                names.len(),
                "{hero:?} has a name twice"
            );
            let children = |node: &Value| {
                list(node, "children")
                    .iter()
                    .filter_map(Value::as_u64)
                    .collect::<Vec<_>>()
            };
            let parts = Parts::new(
                |wanted| names.iter().position(|name| *name == wanted).map(entity_at),
                |entity| {
                    let node = &nodes[entity.index_u32() as usize];
                    Transform {
                        translation: numbers(&node["translation"]).map_or(Vec3::ZERO, Vec3::from_array),
                        rotation: numbers(&node["rotation"]).map_or(Quat::IDENTITY, Quat::from_array),
                        ..default()
                    }
                },
                |entity| {
                    let index = u64::from(entity.index_u32());
                    nodes
                        .iter()
                        .position(|node| children(node).contains(&index))
                        .map(entity_at)
                },
            );
            let parts = parts.unwrap_or_else(|missing| panic!("{hero:?} has no joint {missing}"));
            for (slot, weapon) in hero.weapons().into_iter().enumerate() {
                let style = looks().handling(weapon).style;
                let has = |side| {
                    parts
                        .weapons
                        .iter()
                        .any(|part| usize::from(part.slot) == slot && part.side == side)
                };
                // The left hand holds a bow, because the right one draws it.
                assert!(
                    has(if style == Style::Bow { Side::Left } else { Side::Right }),
                    "{weapon:?} is in no hand"
                );
                assert!(
                    style != Style::Bow || parts.string.is_some() && parts.arrow.is_some(),
                    "{weapon:?} has no string"
                );
            }

            assert!(list(&file, "materials").len() <= 3, "{hero:?} has too many materials");
            let accessors = list(&file, "accessors");
            let triangles: u64 = list(&file, "meshes")
                .iter()
                .flat_map(|mesh| list(mesh, "primitives"))
                .map(|part| {
                    accessors[part["indices"].as_u64().expect("indices") as usize]["count"]
                        .as_u64()
                        .expect("a count")
                        / 3
                })
                .sum();
            assert!(
                (10_000..=20_000).contains(&triangles),
                "{hero:?} has {triangles} triangles"
            );
        }
        assert!(together <= 12_000_000, "the heroes have {together} bytes");
    }

    pub(super) fn entity_at(index: usize) -> Entity {
        Entity::from_raw_u32(index as u32).expect("a small number")
    }

    #[test]
    fn both_bodies_have_every_clip_that_the_code_names() {
        for look in looks().heroes.values() {
            let clips =
                Clips::read(&read(&clips_file(&look.body))).unwrap_or_else(|error| panic!("{}: {error}", look.body));
            for clip in Clip::ALL {
                assert!(clips.seconds(*clip) > 0.05, "{clip:?} is too short");
            }
            // A clip that goes round ends as it begins.
            for step in &looks().steps {
                let (first, last) = (clips.at(step.clip, 0.0), clips.at(step.clip, 99.0));
                assert!(first.hips.distance(last.hips) < 0.03, "{:?} jumps", step.clip);
            }
        }
    }
}
