//! Sweeps of an upright capsule against the solids near it.
//!
//! parry3d supplies the shapes and the closest points between them. The sweep itself works on the *cores*, the axes of the
//! capsules, and treats the radii as a distance to keep. The closest points of two segments, or of a point and a triangle,
//! have closed solutions, so a sweep costs a few of them, and an overlap smaller than the radius stays well defined.

use glam::Vec3;
use parry3d::bounding_volume::{Aabb, BoundingVolume};
use parry3d::query::PointQuery;
use parry3d::query::details::closest_points_segment_segment_with_locations_nD;
use parry3d::shape::{Capsule, Segment, Triangle};

use crate::contacts::{Contact, Contacts};
use crate::solids::Floor;

/// Two surfaces closer than this touch. A body that goes on beside one may come closer by as much before that stops it.
pub const TOUCH: f32 = 1e-4;
/// How much too close to something a free path may end.
pub(crate) const TOLERANCE: f32 = 2.0 * TOUCH;
/// Solids this near are contacts of a place. A sweep stops within `TOUCH`, so none that stops the body is missing. A larger
/// value brings in surfaces that do not touch yet, and the body turns too early.
const NEAR: f32 = 2.0 * TOUCH;
/// A body whose lowest point is at most this far below a floor is on it, and further down it is on its way through from below.
const SUNK: f32 = 5.0 * TOUCH;
/// More than enough for a head-on contact (2 to 4) and for a grazing one, which gains two bits of time per round.
const MAX_ROUNDS: u32 = 24;

/// The first contact on a path.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    /// Share of the path that is free, from 0 to 1.
    pub time: f32,
    /// Points from the obstacle to the moving body.
    pub normal: Vec3,
    /// Index of the capsule that was hit, or `None` for the terrain and the floors.
    pub capsule: Option<u32>,
}

/// A triangle of the terrain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Face {
    triangle: Triangle,
    /// Points up.
    normal: Vec3,
    /// Most of the triangles around a body are too far from it to matter for a sweep, and this shows it at once.
    bounds: Aabb,
}

impl Face {
    pub fn new(triangle: Triangle) -> Self {
        let normal = triangle.scaled_normal().normalize_or(Vec3::Y);
        Self {
            triangle,
            normal: normal * normal.y.signum(),
            bounds: triangle.local_aabb(),
        }
    }

    /// Whether a place is within its bounds, seen from above.
    pub fn is_around(&self, place: Vec3) -> bool {
        let Aabb { mins, maxs } = self.bounds;
        (mins.x..=maxs.x).contains(&place.x) && (mins.z..=maxs.z).contains(&place.z)
    }

    /// Height of a point above the plane of the triangle.
    fn height(&self, point: Vec3) -> f32 {
        (point - self.triangle.a).dot(self.normal)
    }
}

/// Whether a body is above the plane of a triangle, except for rounding, when its core has this height. A hit then has the
/// normal of the plane. The way from the nearest point will not do: near a border it is not the slope that the body stands on.
fn is_above(height: f32, reach: f32) -> bool {
    height >= reach - TOLERANCE
}

/// Everything solid near one moving body during one step. Reused from step to step, so it allocates only while it grows.
#[derive(Debug)]
pub struct Nearby {
    pub(crate) bounds: Aabb,
    pub(crate) capsules: Vec<(u32, Capsule)>,
    pub(crate) faces: Vec<Face>,
    pub(crate) floors: Vec<Floor>,
}

impl Default for Nearby {
    fn default() -> Self {
        Self {
            bounds: Aabb::new_invalid(),
            capsules: Vec::with_capacity(64),
            faces: Vec::with_capacity(512),
            floors: Vec::with_capacity(8),
        }
    }
}

impl Nearby {
    /// First contact of a body that moves by `delta`. The body is everything within `reach` of its core, a vertical segment
    /// given from bottom to top, or a point given twice for a ball.
    pub fn sweep(&self, core: [Vec3; 2], reach: f32, delta: Vec3) -> Option<Hit> {
        debug_assert!(
            self.bounds.contains(&swept(core, reach, delta)),
            "swept past the gathered solids"
        );
        let mut first: Option<Hit> = None;
        let mut keep = |found: Option<(f32, Vec3)>, capsule| {
            if let Some((time, normal)) = found
                // Of two contacts at the same time the one that carries the body comes first.
                && first.is_none_or(|hit| time < hit.time || (time == hit.time && normal.y > hit.normal.y))
            {
                first = Some(Hit { time, normal, capsule });
            }
            first.map_or(1.0, |hit| hit.time)
        };
        let mut limit = 1.0;
        // A heightfield has no overhangs, so nothing of an upright core is nearer to it than the lower end.
        let way = Aabb::from_points([core[0], core[0] + delta]).loosened(reach + TOUCH);
        for face in self.faces.iter().filter(|face| face.bounds.intersects(&way)) {
            // Nothing of a triangle is nearer than its plane, so a motion that keeps clear of the plane cannot hit it. Besides
            // being fast, this rule keeps the body from catching on the border between two triangles that it slides over.
            let (height, approach) = (face.height(core[0]), -delta.dot(face.normal));
            let above = is_above(height, reach);
            if above && (approach <= 0.0 || height - (reach - TOUCH) > approach * limit) {
                continue;
            }
            let start = if above {
                ((height - reach) / approach).max(0.0)
            } else {
                0.0
            };
            let gap = |offset| {
                let end = core[0] + offset;
                end - face.triangle.project_local_point(end, false).point
            };
            let found = advance(gap, reach, delta, start, limit).map(|(time, normal)| {
                let above = is_above(face.height(core[0] + delta * time), reach);
                (time, if above { face.normal } else { normal })
            });
            limit = keep(found, None);
        }
        for floor in &self.floors {
            limit = keep(floor.stop(core[0], reach, delta, limit), None);
        }
        for (id, capsule) in &self.capsules {
            let gap = |offset| gap_between_segments(core.map(|end| end + offset), &capsule.segment);
            limit = keep(advance(gap, reach + capsule.radius, delta, 0.0, limit), Some(*id));
        }
        first
    }

    /// Everything that touches a body.
    pub(crate) fn touching(&self, core: [Vec3; 2], reach: f32) -> Contacts {
        let mut found = Contacts::default();
        let mut keep = |gap: Vec3, reach: f32, capsule| {
            let distance = gap.length();
            // Cores that meet have no direction.
            if (f32::EPSILON..=reach + NEAR).contains(&distance) {
                found.push(Contact {
                    normal: gap / distance,
                    depth: reach - distance,
                    capsule,
                });
            }
        };
        for face in &self.faces {
            // Boxes and planes tell much faster than closest points which of them are too far away.
            let to_box = face.bounds.distance_to_local_point(core[0], true);
            if face.height(core[0]).max(to_box) <= reach + NEAR {
                let nearest = face.triangle.project_local_point(core[0], false).point;
                keep(core[0] - nearest, reach, None);
            }
        }
        for (id, capsule) in &self.capsules {
            let gap = gap_between_segments(core, &capsule.segment);
            keep(gap, reach + capsule.radius, Some(*id));
        }
        for floor in &self.floors {
            let height = floor.height(core[0], reach);
            if (-SUNK..=NEAR).contains(&height) && floor.is_around(core[0]) {
                found.push(Contact {
                    normal: Vec3::Y,
                    depth: -height,
                    capsule: None,
                });
            }
        }
        found
    }

    /// How far a body has to rise to stand on the highest floor around its lower end, if that is at most `most`.
    pub(crate) fn rise_onto_floor(&self, core: [Vec3; 2], reach: f32, most: f32) -> Option<f32> {
        let around = self.floors.iter().filter(|floor| floor.is_around(core[0]));
        let rises = around.map(|floor| -floor.height(core[0], reach));
        rises.filter(|rise| (SUNK..=most).contains(rise)).max_by(f32::total_cmp)
    }
}

impl Floor {
    /// Height of the lowest point of a body above the floor.
    fn height(&self, end: Vec3, reach: f32) -> f32 {
        end.y - self.center.y - reach
    }

    /// Whether the lower end of a body is over or under its area.
    fn is_around(&self, end: Vec3) -> bool {
        let aside = end - self.center;
        aside.x * aside.x + aside.z * aside.z <= self.radius * self.radius
    }

    /// When the lower end of a body comes down on it. Whoever is not above it from the start passes through.
    fn stop(&self, end: Vec3, reach: f32, delta: Vec3, limit: f32) -> Option<(f32, Vec3)> {
        let (height, approach) = (self.height(end, reach), -delta.y);
        if height < -SUNK || approach <= 0.0 || height + TOUCH > approach * limit {
            return None;
        }
        let time = (height / approach).max(0.0);
        self.is_around(end + delta * time).then_some((time, Vec3::Y))
    }
}

/// Bounds of a body and its path.
pub fn swept(core: [Vec3; 2], reach: f32, delta: Vec3) -> Aabb {
    let ends = [core[0], core[1], core[0] + delta, core[1] + delta];
    Aabb::from_points(ends).loosened(reach)
}

/// Whether something thin that flies along `path` comes within `reach` of a body's core, given from bottom to top. Returns the
/// share of the path after which it is nearest. For arrows, bolts and the pointer.
pub fn graze(core: [Vec3; 2], reach: f32, from: Vec3, path: Vec3) -> Option<f32> {
    let to = from + path;
    let (on_way, on_core) = closest_points_segment_segment_with_locations_nD((&from, &to), (&core[0], &core[1]));
    let nearest = Segment::new(from, to).point_at(&on_way);
    let apart = nearest.distance(Segment::new(core[0], core[1]).point_at(&on_core));
    (apart <= reach).then(|| nearest.distance(from) / path.length().max(f32::MIN_POSITIVE))
}

/// From the nearest point of `obstacle` to the nearest point of `core`.
fn gap_between_segments(core: [Vec3; 2], obstacle: &Segment) -> Vec3 {
    let (on_core, on_obstacle) =
        closest_points_segment_segment_with_locations_nD((&core[0], &core[1]), (&obstacle.a, &obstacle.b));
    Segment::new(core[0], core[1]).point_at(&on_core) - obstacle.point_at(&on_obstacle)
}

/// Moves a convex core by `delta` until it is `reach` away from a convex obstacle. Returns the share of the path and the
/// direction from the obstacle to the core, or nothing when there is no contact before `limit`. The path up to `start` is
/// known to be free.
///
/// `gap` is the vector between the closest points after a displacement. Along that direction the distance shrinks exactly as
/// fast as the motion says, and the true distance is never smaller. Going on until *it* reaches the target therefore never
/// passes the contact, and the rounds converge like Newton's method. A body that starts too close is stopped only when it
/// moves closer still, so it can always leave.
///
/// A body that slides along a surface touches it all the way, and rounding takes it a little closer. So a path is stopped only
/// by a surface that it would enter by `TOUCH`, and then where the two began to touch.
fn advance(gap: impl Fn(Vec3) -> Vec3, reach: f32, delta: Vec3, start: f32, limit: f32) -> Option<(f32, Vec3)> {
    let mut time = start;
    let mut contact = None;
    let mut last = None;
    for _ in 0..MAX_ROUNDS {
        let gap = gap(delta * time);
        let distance = gap.length();
        if distance < f32::EPSILON {
            // The cores meet, which takes an overlap as deep as the radius. No direction leads out: stay.
            return contact.or(Some((time, -delta.normalize_or_zero())));
        }
        let normal = gap / distance;
        let approach = -delta.dot(normal);
        if approach <= 0.0 {
            return None;
        }
        last = Some((time, normal));
        let mut goal = reach;
        if distance <= reach + TOUCH {
            contact = contact.or(last);
            if distance <= reach - TOUCH {
                return contact;
            }
            // Beyond the limit, or the rounds would only creep up to it.
            goal = reach - TOLERANCE;
        }
        time += (distance - goal) / approach;
        if time > limit {
            return None;
        }
    }
    // Every position on the way was free, so the last one is a safe place to stop.
    contact.or(last)
}
