//! What the pointer shows: an enemy, a vine, or a place to run to.

use bevy::prelude::*;
use ts_collision::{Nearby, Solids, graze};
use ts_contracts::{Body, Vines, pick};
use ts_traversal::flat;

/// How far a click reaches in metres.
const REACH: f32 = 90.0;
/// Where somebody wants to go who points at the sky, or at something that hides the ground.
const AHEAD: f32 = 25.0;
/// An enemy or a vine this far behind a trunk still counts, because parts of it can be seen.
const HIDDEN: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// The fights take care of it.
    Enemy,
    Vine(usize),
    Place(Vec3),
}

/// What a ray meets first, apart from enemies and vines.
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
    let Shown { place, distance, .. } = place(ray, solids, nearby);
    if pick(ray, enemies).is_some_and(|(_, enemy)| enemy < distance + HIDDEN) {
        return Spot::Enemy;
    }
    match vine(ray, vines, distance + HIDDEN, ease) {
        Some((vine, _)) => Spot::Vine(vine),
        None => Spot::Place(place),
    }
}

/// What a ray shows, and the place that belongs to it.
pub fn place(ray: Ray3d, solids: &Solids, nearby: &mut Nearby) -> Shown {
    /// The pointer as a ball: a ray without any width slips through.
    const WIDTH: f32 = 0.03;
    let path = ray.direction * REACH;
    let hit = solids.cast(nearby, ray.origin, path, WIDTH);
    let distance = hit.map_or(REACH, |hit| hit.time * REACH);
    if let Some((place, distance)) = underside(ray, solids, distance) {
        let met = Met::Ground;
        return Shown { met, place, distance };
    }
    let (met, end) = match hit {
        Some(hit) => (hit.capsule.map_or(Met::Ground, Met::Trunk), ray.direction * distance),
        None => (Met::Sky, flat(*ray.direction).normalize_or_zero() * AHEAD),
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
    let farthest = (((soles - eye).dot(ahead) + AHEAD) / flat(way).length().max(STEEP)).clamp(0.0, REACH);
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
    /// Only who points right at the vine means it, and not what lies behind it.
    const EASE: f32 = 0.3;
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
            let ease = |index| if index == climbed { EASE } else { 0.0 };
            vine(ray, vines, shown.distance + HIDDEN, ease)?.1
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
fn below(solids: &Solids, place: Vec3) -> Vec3 {
    /// What lies this much higher still counts as below: the ray stopped a little under the surface or at a step.
    const ABOVE: f32 = 0.3;
    let floors = solids.floors().iter().filter(|floor| {
        floor.center.y <= place.y + ABOVE && flat(floor.center - place).length_squared() <= floor.radius * floor.radius
    });
    let ground = solids.ground(place.x, place.z);
    place.with_y(floors.map(|floor| floor.center.y).fold(ground, f32::max))
}

/// The vine that a ray passes first, and how far from its origin that is.
fn vine(ray: Ray3d, vines: &Vines, farthest: f32, ease: impl Fn(usize) -> f32) -> Option<(usize, f32)> {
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
    shown.min_by(|a, b| a.1.total_cmp(&b.1))
}
