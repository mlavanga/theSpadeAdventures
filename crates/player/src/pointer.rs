//! What the pointer shows: an enemy, a person, a vine, or a place to run to.

use bevy::prelude::*;
use ts_collision::{Nearby, Solids, graze};
use ts_contracts::{Body, Vines, pick};
use ts_traversal::{flat, tuning};

use crate::people;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// The fights aim at it, and whoever fights hand to hand runs there.
    Enemy(Entity),
    /// Somebody of the village: the hero runs there, to talk.
    Person(Entity),
    Vine(usize),
    Place(Vec3),
}

/// What a ray meets first, apart from enemies, people and vines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Met {
    /// The ground or a platform.
    Ground,
    /// A trunk, a root or a branch, by its index.
    Trunk(u32),
    Sky,
}

#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub met: Met,
    /// The place on the ground or on a platform that belongs to it. For a trunk it is its foot.
    pub place: Vec3,
    /// From the eye to what the ray met.
    pub distance: f32,
}

/// What the pointer means for a hero whose middle is at `hero`. `ease` tells how easily a vine is met: 1 as a rule, less for one that
/// a click is seldom meant for, 0 for one that is out of reach and only hangs in front of what the player wants to click.
pub fn look<'a>(
    ray: Ray3d,
    solids: &Solids,
    nearby: &mut Nearby,
    hero: Vec3,
    enemies: impl IntoIterator<Item = (Entity, &'a Body)>,
    people: impl IntoIterator<Item = (Entity, Vec3)>,
    vines: &Vines,
    ease: impl Fn(usize) -> f32,
) -> Spot {
    let Shown { place, distance, .. } = place(ray, solids, nearby);
    // Parts of what stands a little behind a trunk can be seen.
    let farthest = distance + tuning().pointer.hidden;
    if let Some((enemy, _)) = pick(ray, enemies).filter(|(_, enemy)| *enemy < farthest) {
        return Spot::Enemy(enemy);
    }
    if let Some((person, _)) = people::shown(ray, people).filter(|(_, person)| *person < farthest) {
        return Spot::Person(person);
    }
    match vine(ray, vines, farthest, Some(hero), ease) {
        Some((vine, _)) => Spot::Vine(vine),
        None => Spot::Place(place),
    }
}

/// The enemy that a ray shows. Cheaper than [`look`] when it passes nobody.
pub fn enemy<'a>(
    ray: Ray3d,
    solids: &Solids,
    nearby: &mut Nearby,
    enemies: impl IntoIterator<Item = (Entity, &'a Body)>,
) -> Option<Entity> {
    let (enemy, distance) = pick(ray, enemies)?;
    let farthest = place(ray, solids, nearby).distance + tuning().pointer.hidden;
    (distance < farthest).then_some(enemy)
}

/// What a ray shows, and the place that belongs to it.
pub fn place(ray: Ray3d, solids: &Solids, nearby: &mut Nearby) -> Shown {
    /// The pointer as a ball: a ray without any width slips through.
    const WIDTH: f32 = 0.03;
    let pointer = &tuning().pointer;
    let path = ray.direction * pointer.reach;
    let mut hit = solids.cast(nearby, ray.origin, path, WIDTH);
    if hit.is_some_and(|hit| hit.capsule.is_some()) {
        // Close beside the bark of a trunk one sees what lies behind it.
        hit = solids.cast(nearby, ray.origin, path, 0.0).or(hit);
    }
    let distance = hit.map_or(1.0, |hit| hit.time) * pointer.reach;
    if let Some((place, distance)) = underside(ray, solids, distance) {
        let met = Met::Ground;
        return Shown { met, place, distance };
    }
    let (met, end) = match hit {
        Some(hit) => (hit.capsule.map_or(Met::Ground, Met::Trunk), ray.direction * distance),
        None => (Met::Sky, flat(*ray.direction).normalize_or_zero() * pointer.ahead),
    };
    let place = below(solids, ray.origin + end);
    Shown { met, place, distance }
}

/// Where a ray comes down on the ground or on a platform, whatever trunks stand in front of it. Not farther from the hero than
/// somebody goes who points at the sky.
pub fn behind_trunks(ray: Ray3d, solids: &Solids, soles: Vec3) -> Vec3 {
    const PIECE: f32 = 0.5;
    /// Slower than this over the ground, a ray leads down and not away.
    const STEEP: f32 = 0.05;
    let (eye, way) = (ray.origin, *ray.direction);
    let ahead = flat(way).normalize_or_zero();
    let pointer = &tuning().pointer;
    let farthest = ((soles - eye).dot(ahead) + pointer.ahead) / flat(way).length().max(STEEP);
    let farthest = farthest.clamp(0.0, pointer.reach);
    let above_ground = |distance: f32| {
        let point = eye + way * distance;
        point.y - solids.ground(point.x, point.z)
    };
    let (mut height, mut end) = (above_ground(0.0), farthest);
    for piece in 1..=(farthest / PIECE) as u32 {
        let distance = piece as f32 * PIECE;
        let next = above_ground(distance);
        if next <= 0.0 {
            // Where exactly between the two. So the place moves as smoothly as the pointer.
            end = distance - PIECE * (next / (next - height.max(f32::EPSILON)));
            break;
        }
        height = next;
    }
    // A platform on the way. From below it does not stop anybody.
    let platforms = solids.floors().iter().filter_map(|floor| {
        let distance = (floor.center.y - eye.y) / way.y;
        let is_met = way.y < 0.0 && (0.0..end).contains(&distance);
        (is_met && flat(eye + way * distance - floor.center).length() <= floor.radius).then_some(distance)
    });
    below(solids, eye + way * platforms.fold(end, f32::min))
}

/// How high the pointer rests on a vine that is climbed, or on the trunk along which it leads. The sky is higher than everything.
/// Nothing if the pointer shows something else.
pub fn height_on(climbed: usize, ray: Ray3d, shown: Shown, solids: &Solids, vines: &Vines) -> Option<f32> {
    /// The trunk that is so close to a vine carries it. It consists of several pieces.
    const BESIDE: f32 = 2.0;
    let rope = vines.0[climbed];
    let is_its_trunk = |index: u32| {
        let trunk = solids.capsules()[index as usize];
        let (from, to) = (trunk.segment.a, trunk.segment.b);
        graze([rope.tip, rope.anchor], trunk.radius + BESIDE, from, to - from).is_some()
    };
    let distance = match shown.met {
        Met::Sky if ray.direction.y > 0.0 => return Some(f32::MAX),
        Met::Trunk(index) if is_its_trunk(index) => shown.distance,
        _ => {
            let ease = |index| {
                if index == climbed {
                    tuning().pointer.right_on
                } else {
                    0.0
                }
            };
            vine(ray, vines, shown.distance + tuning().pointer.hidden, None, ease)?.1
        }
    };
    Some(ray.origin.y + ray.direction.y * distance)
}

/// The platform that the player sees from below. It lets bodies and rays through from there, but he means it.
fn underside(ray: Ray3d, solids: &Solids, farthest: f32) -> Option<(Vec3, f32)> {
    if ray.direction.y <= 0.0 {
        return None;
    }
    let met = solids.floors().iter().filter_map(|floor| {
        let distance = (floor.center.y - ray.origin.y) / ray.direction.y;
        let place = ray.origin + ray.direction * distance;
        let is_met = (0.0..farthest).contains(&distance) && flat(place - floor.center).length() <= floor.radius;
        is_met.then_some((place.with_y(floor.center.y), distance))
    });
    met.min_by(|one, other| one.1.total_cmp(&other.1))
}

/// The highest ground or platform below a place.
pub fn below(solids: &Solids, place: Vec3) -> Vec3 {
    /// What lies this much higher still counts as below: the ray stopped a little under the surface or at a step.
    const ABOVE: f32 = 0.3;
    let floors = solids.floors().iter().filter(|floor| {
        floor.center.y <= place.y + ABOVE && flat(floor.center - place).length_squared() <= floor.radius * floor.radius
    });
    let ground = solids.ground(place.x, place.z);
    place.with_y(floors.map(|floor| floor.center.y).fold(ground, f32::max))
}

/// The vine that a ray passes first, and how far from its origin that is. One that hangs between the eye and the hero is only in
/// the way of the view, unless the ray leads right on it.
fn vine(
    ray: Ray3d,
    vines: &Vines,
    farthest: f32,
    hero: Option<Vec3>,
    ease: impl Fn(usize) -> f32,
) -> Option<(usize, f32)> {
    /// A vine this far before the hero hangs beside him.
    const BESIDE: f32 = 1.0;
    let (grip, (width, spread)) = (tuning().pointer.grip, tuning().pointer.width);
    let before_him = hero.map_or(0.0, |hero| (hero - ray.origin).dot(*ray.direction) - BESIDE);
    let shown = vines.0.iter().enumerate().filter_map(|(index, vine)| {
        let ease = ease(index);
        if ease <= 0.0 {
            return None;
        }
        let up = (vine.anchor - vine.tip).normalize_or(Vec3::Y);
        let part = if vine.is_ladder {
            vine.length
        } else {
            vine.length.min(grip)
        };
        let core = [vine.tip, vine.tip + up * part];
        // First with the largest width anywhere on the way, which most vines miss.
        let widest = (width + spread * farthest) * ease;
        let along = farthest * graze(core, widest, ray.origin, ray.direction * farthest)?;
        let ease = if along < before_him {
            ease * tuning().pointer.right_on
        } else {
            ease
        };
        graze(
            core,
            (width + spread * along) * ease,
            ray.origin,
            ray.direction * farthest,
        )?;
        Some((index, along))
    });
    shown.min_by(|a, b| a.1.total_cmp(&b.1))
}
