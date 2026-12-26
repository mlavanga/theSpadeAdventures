//! The people of the village: they look at a hero who comes near and turn to him, and they cost little when nobody is near them.

use std::f32::consts::TAU;

use bevy::camera::primitives::{Aabb, Frustum, Sphere};
use bevy::camera::visibility::{DynamicSkinnedMeshBounds, NoAutoAabb};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use ts_contracts::{Act, Does, Figure, Hero, MainCamera, Person, Phase, Realm};
use ts_core::HeroId;

use super::{Doll, Joint, Limbs, Model, TURNED};
use crate::Wardrobe;
use crate::clips::Clips;
use crate::looks::looks;
use crate::motion::{Footing, Manner, Now, spin, wrap};

/// Which way somebody stands, compared to how the village has placed him.
#[derive(Component, Clone, Copy, Debug, Default)]
pub(crate) struct Facing {
    /// Angle to the left, and its change per second.
    yaw: f32,
    speed: f32,
    /// He has noticed the hero, and his body is on its way.
    sees: bool,
    turns: bool,
    /// Seconds since the hero has left.
    alone: f32,
    /// Seconds that have passed since his last pose.
    late: f32,
    /// Upwards from the ground on which he stands.
    floor: Option<Vec3>,
    /// What he had in the picture before: whether he was seen, and whether he had a shadow.
    hidden: bool,
    shaded: bool,
}

impl Facing {
    /// Turns around with the dance, which wants it to go on by this angle. Returns whether it does.
    fn spin(&mut self, angle: f32, dt: f32) -> bool {
        if angle.abs() < 1e-4 || dt <= 0.0 {
            return false;
        }
        let gain = looks().people.turn.y * dt;
        self.speed += (angle / dt - self.speed).clamp(-gain, gain);
        self.yaw = wrap(self.yaw + self.speed * dt);
        true
    }

    /// Goes on for `dt` seconds. `hero` is the angle at which the hero stands, compared like the own one.
    fn turn(&mut self, hero: Option<f32>, does: Does, dt: f32) {
        /// Nearer than this is near enough.
        const NEARLY: f32 = 0.02;
        if dt <= 0.0 {
            return;
        }
        let people = &looks().people;
        let [most, gain] = people.turn.to_array();
        self.alone = if hero.is_some() { 0.0 } else { self.alone + dt };
        let goal = match hero {
            Some(angle) => angle,
            None if self.alone < people.waits => self.yaw,
            None => 0.0,
        };
        let mut off = wrap(goal - self.yaw);
        // Whoever turns goes on in his direction when the hero passes behind him.
        if off * self.speed < 0.0 && off.abs() > 2.4 {
            off += TAU * self.speed.signum();
        }
        let patience = if hero.is_some() && does != Does::Talks {
            people.patience
        } else {
            3.0 * NEARLY
        };
        self.turns = off.abs() > if self.turns { NEARLY } else { patience };
        let wish = if self.turns {
            // It becomes slower in time to stop there.
            off.signum() * (1.4 * gain * off.abs()).sqrt().min(most)
        } else {
            0.0
        };
        self.speed += (wish - self.speed).clamp(-gain * dt, gain * dt);
        self.yaw = wrap(self.yaw + self.speed * dt);
    }
}

/// The box around somebody of the village, in the frame of the model. The engine would measure a new one for every pose.
pub(super) fn room() -> Aabb {
    let [wide, high] = looks().people.room.to_array();
    Aabb::from_min_max(Vec3::new(-wide, -0.4, -wide), Vec3::new(wide, high, wide))
}

/// Prepares a mesh of somebody of the village.
pub(super) fn settle(mut mesh: EntityWorldMut) {
    mesh.remove::<DynamicSkinnedMeshBounds>();
    mesh.insert((room(), NoAutoAabb, NotShadowCaster));
}

/// Gives a mesh its material in another colour.
pub(super) struct Dye(pub Vec3);

impl EntityCommand for Dye {
    type Out = ();

    fn apply(self, mut mesh: EntityWorldMut) {
        let Some(MeshMaterial3d(material)) = mesh.get::<MeshMaterial3d<StandardMaterial>>().cloned() else {
            return;
        };
        let dyed = mesh.resource_scope(|_, mut materials: Mut<Assets<StandardMaterial>>| {
            let mut dyed = materials.get(&material)?.clone();
            let colour = dyed.base_color.to_linear().to_vec3() * self.0;
            dyed.base_color = LinearRgba::from_vec3(colour).into();
            Some(materials.add(dyed))
        });
        if let Some(dyed) = dyed {
            mesh.insert(MeshMaterial3d(dyed));
        }
    }
}

/// Upwards from the ground below somebody who stands on it, and straight up for everybody else.
fn floor(realm: &Realm, feet: Vec3) -> Vec3 {
    /// Half the way between the places that are compared, in metres: a little more than the feet are apart.
    const REACH: f32 = 0.3;
    let ground = |x: f32, z: f32| realm.solids.ground(feet.x + x, feet.z + z);
    if (ground(0.0, 0.0) - feet.y).abs() > 0.2 {
        return Vec3::Y;
    }
    let slope = |a: f32, b: f32| ((a - b) / (2.0 * REACH)).clamp(-0.7, 0.7);
    let across = slope(ground(REACH, 0.0), ground(-REACH, 0.0));
    let along = slope(ground(0.0, REACH), ground(0.0, -REACH));
    Vec3::new(-across, 1.0, -along).normalize()
}

/// Whether somebody who stands there is in the picture of the camera, or only just beside it.
fn is_in_picture(view: Option<&Frustum>, feet: Vec3) -> bool {
    let half = 0.5 * looks().people.room.y;
    let body = Sphere {
        center: (feet + Vec3::Y * half).into(),
        radius: half,
    };
    view.is_none_or(|view| view.intersects_sphere(&body, false))
}

/// Turns and poses everybody of the village for this frame.
pub(crate) fn behave(
    time: Res<Time>,
    phase: Option<Res<State<Phase>>>,
    wardrobe: Res<Wardrobe>,
    clips: Res<Assets<Clips>>,
    realm: Option<Res<Realm>>,
    camera: Query<(&GlobalTransform, Option<&Frustum>), With<MainCamera>>,
    heroes: Query<&Transform, (With<Hero>, Without<Model>, Without<Joint>)>,
    mut people: Query<
        (Entity, &Person, Ref<Transform>, &mut Doll, &mut Facing),
        (Without<Figure>, Without<Model>, Without<Joint>),
    >,
    mut limbs: Limbs,
    mut clock: Local<f32>,
    mut picture: Local<usize>,
    mut nearest: Local<Vec<(f32, Entity)>>,
) {
    let limits = &looks().people;
    let is_paused = phase.is_some_and(|phase| *phase.get() == Phase::Paused);
    let dt = if is_paused { 0.0 } else { time.delta_secs().min(0.1) };
    *clock += dt;
    *picture = (*picture + 1) % limits.every;
    nearest.clear();
    let (eye, view) = camera.single().ok().unzip();
    let eye = eye.map(GlobalTransform::translation);
    let hero = heroes.iter().next().map(|at| at.translation);
    for (entity, person, at, mut doll, mut facing) in &mut people {
        let (doll, facing) = (&mut *doll, &mut *facing);
        let look = looks().of(doll.who);
        let (Some(parts), Some(clips)) = (doll.parts.as_deref_mut(), clips.get(wardrobe.clips(doll.who))) else {
            continue;
        };
        let far = eye.map_or(0.0, |eye| eye.distance(at.translation));
        facing.hidden = far > limits.hidden - if facing.hidden { 1.0 } else { 0.0 };
        if facing.hidden {
            if let Ok((_, mut visibility)) = limbs.models.get_mut(doll.model) {
                visibility.set_if_neq(Visibility::Hidden);
            }
            continue;
        }
        // Whoever has a shadow keeps it until somebody else is clearly nearer. Those who are not in the picture come last.
        let keeps = if facing.shaded { 0.5 } else { 0.0 };
        let unseen = if is_in_picture(view.flatten(), at.translation) {
            0.0
        } else {
            limits.hidden
        };
        nearest.push((far - keeps + unseen, entity));
        facing.late += dt;
        let number = doll.who as usize;
        let is_new = parts.motion.clock == 0.0;
        if far > limits.sparse && !(*picture + number).is_multiple_of(limits.every) && !is_new {
            continue;
        }
        let dt = std::mem::take(&mut facing.late).min(0.1);

        let ahead = at.rotation * Vec3::NEG_Z;
        let own = (-ahead.x).atan2(-ahead.z);
        let way = hero.map(|hero| hero - at.translation);
        let near = if facing.sees { limits.forgets } else { limits.sees };
        let way = way.filter(|way| way.length() < near);
        facing.sees = way.is_some();
        // Somebody who stands in the same place is nowhere to be seen.
        let level = way.map(|way| way.with_y(0.0)).filter(|way| way.length() > 0.2);
        let angle = level.map(|way| wrap((-way.x).atan2(-way.z) - own));
        // Everybody dances to the same beat, half of them on the other foot, and nobody breathes together with his neighbour.
        let beat = *clock + 0.5 * limits.dancing * (number + 1) as f32;
        let is_dancing = person.does == Does::Dances;
        if !(is_dancing && facing.spin(spin(doll.who, beat, dt), dt)) {
            facing.turn(angle.or(way.map(|_| facing.yaw)), person.does, dt);
        }
        let sees = angle.zip(way).map(|(angle, way)| {
            // The eyes of a hero are about as high as those of a body of size 1.
            let up = way.y + limits.eyes * (1.0 - look.size);
            let up = up.atan2(way.with_y(0.0).length());
            Vec2::new(wrap(angle - facing.yaw), up).clamp(-limits.widest, limits.widest)
        });

        if facing.floor.is_none() || at.is_changed() || realm.as_ref().is_some_and(|realm| realm.is_changed()) {
            facing.floor = realm.as_ref().map(|realm| floor(realm, at.translation));
        }
        let turned = Quat::from_rotation_y(facing.yaw);
        let inside = TURNED.inverse() * (at.rotation * turned).inverse();
        let villager = looks().villagers.get(&doll.who);
        let holds = villager.and_then(|villager| villager.holds);
        let holds = holds.filter(|slot| parts.weapons.iter().any(|part| part.slot == *slot));
        parts.motion.clock = beat - dt;
        if is_new {
            parts.motion.held = holds.unwrap_or(0);
        }
        let now = Now {
            dt,
            who: doll.who,
            hero: villager.map_or_else(|| doll.who.hero().unwrap_or(HeroId::Ambra), |villager| villager.instead),
            manner: Some(Manner {
                does: person.does,
                is_armed: holds.is_some(),
                sees,
            }),
            held: holds.unwrap_or(0),
            footing: Footing::Ease,
            velocity: Vec3::ZERO,
            moved: Vec3::ZERO,
            turning: facing.speed,
            act: Act::default(),
            aim: 0.0,
            ahead: None,
            floor: facing.floor.map_or(Vec3::Y, |floor| inside * floor),
            string: Vec3::ZERO,
        };
        parts.motion.advance(&parts.rig, clips, &now);
        parts.show(doll.model, look, turned, dt, &mut limbs);
    }
    // Only the nearest ones have a shadow: it costs as much as they do.
    nearest.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    for (entity, .., doll, mut facing) in &mut people {
        let is_shaded = nearest.iter().take(limits.shadows).any(|(_, near)| *near == entity);
        if is_shaded == facing.shaded {
            continue;
        }
        facing.shaded = is_shaded;
        for mesh in &doll.meshes {
            let mut mesh = limbs.commands.entity(*mesh);
            if is_shaded {
                mesh.remove::<NotShadowCaster>();
            } else {
                mesh.insert(NotShadowCaster);
            }
        }
    }
}
