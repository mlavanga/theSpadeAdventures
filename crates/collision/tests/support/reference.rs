//! Brute force in double precision. It shares no query code with the crate: only the shapes themselves come from there.

use glam::{DVec3, Vec3};
use parry3d::shape::{Capsule, HeightField};
use ts_collision::Solids;

/// Distance between a point and a segment.
fn point_segment(point: DVec3, [a, b]: [DVec3; 2]) -> f64 {
    let along = b - a;
    let share = (point - a).dot(along) / along.length_squared().max(1e-30);
    (a + along * share.clamp(0.0, 1.0)).distance(point)
}

/// Distance between two segments. Its square is convex over the two positions, so the minimum is the stationary point when
/// that lies on both segments, and otherwise belongs to one of the four ends.
pub fn segment_segment(a: [DVec3; 2], b: [DVec3; 2]) -> f64 {
    let ends = [
        point_segment(a[0], b),
        point_segment(a[1], b),
        point_segment(b[0], a),
        point_segment(b[1], a),
    ];
    let nearest_end = ends.into_iter().fold(f64::INFINITY, f64::min);
    let (u, v, w) = (a[1] - a[0], b[1] - b[0], a[0] - b[0]);
    let (uu, uv, vv, uw, vw) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
    let determinant = uu * vv - uv * uv;
    if determinant <= 1e-12 * uu * vv {
        return nearest_end;
    }
    let s = (uv * vw - vv * uw) / determinant;
    let t = (uu * vw - uv * uw) / determinant;
    if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
        nearest_end.min((w + u * s - v * t).length())
    } else {
        nearest_end
    }
}

/// Distance between a segment and a solid triangle.
pub fn segment_triangle(segment: [DVec3; 2], corners: [DVec3; 3]) -> f64 {
    let [a, b, c] = corners;
    let edges = [[a, b], [b, c], [c, a]];
    let normal = (b - a).cross(c - a).normalize();
    let above_or_below = |point: DVec3| {
        edges
            .iter()
            .all(|[p, q]| (*q - *p).cross(point - *p).dot(normal) >= 0.0)
    };
    let heights = segment.map(|end| (end - a).dot(normal));
    if heights[0] * heights[1] < 0.0 {
        let crossing = segment[0].lerp(segment[1], heights[0] / (heights[0] - heights[1]));
        if above_or_below(crossing) {
            return 0.0;
        }
    }
    let to_edges = edges.map(|edge| segment_segment(segment, edge));
    let to_face = [0, 1].map(|end| {
        if above_or_below(segment[end]) {
            heights[end].abs()
        } else {
            f64::INFINITY
        }
    });
    to_edges.into_iter().chain(to_face).fold(f64::INFINITY, f64::min)
}

/// Terrain farther away than this, in metres, is left out of `clearance`.
const HORIZON: f32 = 2.0;

/// Free space between the surface of a capsule and everything solid, up to the horizon. Negative inside something.
pub fn clearance(solids: &Solids, core: [Vec3; 2], radius: f32) -> f64 {
    let segment = core.map(|end| end.as_dvec3());
    // The balls around both segments show at once which capsules are beyond the horizon anyway.
    let at_least = |axis: [DVec3; 2]| {
        let reach = 0.5 * (segment[0].distance(segment[1]) + axis[0].distance(axis[1]));
        segment[0].midpoint(segment[1]).distance(axis[0].midpoint(axis[1])) - reach
    };
    let to_capsules = solids
        .capsules()
        .iter()
        .filter(|capsule| at_least(axis(capsule)) - f64::from(capsule.radius) < f64::from(HORIZON))
        .map(|capsule| segment_segment(segment, axis(capsule)) - f64::from(capsule.radius));
    let to_terrain =
        triangles_around(solids.terrain(), core[0], HORIZON).map(|corners| segment_triangle(segment, corners));
    to_capsules.chain(to_terrain).fold(f64::from(HORIZON), f64::min) - f64::from(radius)
}

/// Height of a point above the terrain. Negative below it.
pub fn height_above_terrain(solids: &Solids, point: Vec3) -> f64 {
    let point = point.as_dvec3();
    let found = triangles_around(solids.terrain(), point.as_vec3(), 0.5).find_map(|[a, b, c]| {
        let normal = (b - a).cross(c - a);
        let flat = |v: DVec3| DVec3::new(v.x, 0.0, v.z);
        let turn = |p: DVec3, q: DVec3| flat(q - p).cross(flat(point - p)).y * normal.y.signum();
        let inside = turn(a, b) >= -1e-9 && turn(b, c) >= -1e-9 && turn(c, a) >= -1e-9;
        inside.then(|| point.y - (a.y - (normal.x * (point.x - a.x) + normal.z * (point.z - a.z)) / normal.y))
    });
    found.expect("the point is above the tile")
}

/// Triangles of the cells within `margin` of a point, seen from above.
fn triangles_around(terrain: &HeightField, point: Vec3, margin: f32) -> impl Iterator<Item = [DVec3; 3]> + '_ {
    let cells = terrain.nrows() as f32;
    let cell = |value: f32| {
        ((value / terrain.scale().x + 0.5) * cells)
            .floor()
            .clamp(0.0, cells - 1.0) as usize
    };
    let rows = cell(point.z - margin)..=cell(point.z + margin);
    let columns = cell(point.x - margin)..=cell(point.x + margin);
    let pairs = rows.flat_map(move |row| columns.clone().map(move |column| terrain.triangles_at(row, column)));
    pairs
        .flat_map(|(left, right)| [left, right])
        .flatten()
        .map(|triangle| [triangle.a, triangle.b, triangle.c].map(|corner| corner.as_dvec3()))
}

fn axis(capsule: &Capsule) -> [DVec3; 2] {
    [capsule.segment.a.as_dvec3(), capsule.segment.b.as_dvec3()]
}
