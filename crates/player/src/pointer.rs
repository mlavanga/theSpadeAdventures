//! What the pointer shows: an enemy, a vine, or a place to run to.

use bevy::prelude::*;
use ts_collision::{Nearby, Solids, graze};
use ts_contracts::{Body, Vines, pick};
use ts_traversal::flat;

/// How far a click reaches in metres.
const REACH: f32 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// The fights take care of it.
    Enemy,
    Vine(usize),
    Place(Vec3),
}

/// `ease` tells how easily a vine is met: 1 as a rule, less for one that a click is seldom meant for, 0 for one that is out of
/// reach and only hangs in front of what the player wants to click.
pub fn look<'a>(
    ray: Ray3d,
    solids: &Solids,
    nearby: &mut Nearby,
    enemies: impl IntoIterator<Item = (Entity, &'a Body)>,
    vines: &Vines,
    ease: impl Fn(usize) -> f32,
) -> Spot {
    /// An enemy or a vine this far behind a trunk still counts, because parts of it can be seen.
    const HIDDEN: f32 = 1.5;
    let (place, distance) = place(ray, solids, nearby);
    if pick(ray, enemies).is_some_and(|(_, enemy)| enemy < distance + HIDDEN) {
        return Spot::Enemy;
    }
    match vine(ray, vines, distance + HIDDEN, ease) {
        Some(vine) => Spot::Vine(vine),
        None => Spot::Place(place),
    }
}

/// The place on the ground or on a platform that belongs to a ray, and the distance to what the ray met.
pub fn place(ray: Ray3d, solids: &Solids, nearby: &mut Nearby) -> (Vec3, f32) {
    /// The pointer as a ball: a ray without any width slips through.
    const WIDTH: f32 = 0.03;
    /// Where somebody wants to go who points at the sky.
    const AHEAD: f32 = 25.0;
    let path = ray.direction * REACH;
    let hit = solids.cast(nearby, ray.origin, path, WIDTH);
    let distance = hit.map_or(REACH, |hit| hit.time * REACH);
    if let Some(above) = underside(ray, solids, distance) {
        return above;
    }
    let met = match hit {
        Some(_) => ray.origin + ray.direction * distance,
        None => ray.origin + flat(*ray.direction).normalize_or_zero() * AHEAD,
    };
    (below(solids, met), distance)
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
fn below(solids: &Solids, place: Vec3) -> Vec3 {
    /// What lies this much higher still counts as below: the ray stopped a little under the surface or at a step.
    const ABOVE: f32 = 0.3;
    let floors = solids.floors().iter().filter(|floor| {
        floor.center.y <= place.y + ABOVE && flat(floor.center - place).length_squared() <= floor.radius * floor.radius
    });
    let ground = solids.ground(place.x, place.z);
    place.with_y(floors.map(|floor| floor.center.y).fold(ground, f32::max))
}

/// The vine that a ray passes most closely, seen from its origin.
fn vine(ray: Ray3d, vines: &Vines, farthest: f32, ease: impl Fn(usize) -> f32) -> Option<usize> {
    /// Part of a vine above its end that belongs to its grip for the pointer.
    const GRIP: f32 = 7.0;
    /// Width of a vine for the pointer: at its place, and per metre of distance, about 2 degrees.
    const WIDTH: f32 = 0.3;
    const SPREAD: f32 = 0.03;
    let shown = vines.0.iter().enumerate().filter_map(|(index, vine)| {
        let ease = ease(index);
        if ease <= 0.0 {
            return None;
        }
        let up = (vine.anchor - vine.tip).normalize_or(Vec3::Y);
        let part = if vine.is_ladder {
            vine.length
        } else {
            vine.length.min(GRIP)
        };
        let core = [vine.tip, vine.tip + up * part];
        // First with the largest width anywhere on the way, which most vines miss.
        let widest = (WIDTH + SPREAD * farthest) * ease;
        let along = farthest * graze(core, widest, ray.origin, ray.direction * farthest)?;
        let width = (WIDTH + SPREAD * along) * ease;
        graze(core, width, ray.origin, ray.direction * farthest)?;
        Some((index, along))
    });
    shown.min_by(|a, b| a.1.total_cmp(&b.1)).map(|best| best.0)
}
