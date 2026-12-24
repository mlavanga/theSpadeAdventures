//! What looks like wood stops whoever runs against it.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec3};
use ts_collision::{Capsule, Mover, Nearby, Shape};
use ts_flora::{Forest, Geometry};
use ts_worldgen::WorldData;

/// How far the drawn trunk reaches from a point of its axis in a horizontal direction.
fn drawn_radius(trunk: &Geometry, axis: Vec3, way: Vec3) -> f32 {
    let mut radius = 0.0_f32;
    for corners in trunk.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|i| trunk.origin + Vec3::from(trunk.positions[corners[i] as usize]));
        // Where the line from the axis meets the triangle.
        let (ab, ac, from) = (b - a, c - a, axis - a);
        let across = way.cross(ac);
        let size = ab.dot(across);
        if size.abs() < 1e-9 {
            continue;
        }
        let side = from.cross(ab);
        let (u, v) = (from.dot(across) / size, way.dot(side) / size);
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
            radius = radius.max(ac.dot(side) / size);
        }
    }
    radius
}

/// The hero runs from 24 sides against the great tree and against every tree with a platform.
#[test]
fn nobody_runs_into_the_wood_of_a_trunk() {
    let forest = Forest::grow(WorldData::of_the_game());
    let solids = forest.solids();
    let level = forest.land.data.levels[0];
    let heart = forest.routes.stop_of(forest.land.data.heart());
    let mut nearby = Nearby::default();
    let mut report = Vec::new();
    for (index, stop) in forest.routes.stops.iter().enumerate() {
        let trees = forest.cells.iter().flat_map(|cell| &cell.trees);
        let tree = trees
            .min_by(|a, b| a.foot.distance(stop.foot).total_cmp(&b.foot.distance(stop.foot)))
            .expect("a tree carries the platform");
        let mut trunk = Geometry::default();
        tree.draw_trunk(&mut trunk, &forest.land, (Vec3::ONE, 0.0), |_| 1.0, &level);
        let (mut inside, mut deepest, mut at) = (0, 0.0_f32, Vec3::ZERO);
        for i in 0..24 {
            let out = Vec2::from_angle(TAU * i as f32 / 24.0);
            let out = vec3(out.x, 0.0, out.y);
            let from = tree.foot + out * (2.2 * tree.radius + 2.2);
            let mut hero = Mover::at(Shape::HERO, forest.land.on(Vec2::new(from.x, from.z)) + Vec3::Y * 0.05);
            for _ in 0..180 {
                hero.walk(&solids, &mut nearby, out * -6.0);
            }
            // From the knees to the chest: how far the wood reaches beyond the middle of the body.
            let depth = [0.5, 0.9, 1.3].map(|up| {
                let middle = hero.feet + Vec3::Y * up;
                let axis = tree.point((middle.y - tree.foot.y) / tree.height).with_y(middle.y);
                let away = middle - axis;
                drawn_radius(&trunk, axis, away.normalize()) - away.length()
            });
            let depth = depth.into_iter().fold(f32::MIN, f32::max);
            inside += usize::from(depth > 0.0);
            if depth > deepest {
                (deepest, at) = (depth, hero.feet);
            }
        }
        if inside > 0 {
            let name = if index == heart { "the great tree" } else { "a tree" };
            report.push(format!(
                "{name} at {:.1}: middle of the hero in the wood in {inside} of 24 runs, {deepest:.2} m deep with his feet at {at:.2}",
                tree.foot
            ));
        }
    }
    assert!(report.is_empty(), "{}", report.join("\n"));
}

/// Distance from a point to a triangle.
fn to_triangle(point: Vec3, [a, b, c]: [Vec3; 3]) -> f32 {
    let normal = (b - a).cross(c - a);
    let size = normal.length_squared();
    let v = (point - a).cross(c - a).dot(normal) / size;
    let w = (b - a).cross(point - a).dot(normal) / size;
    if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
        return ((point - a).dot(normal) / size.sqrt()).abs();
    }
    let sides = [(a, b), (b, c), (c, a)].map(|(a, b)| to_line(point, a, b));
    sides.into_iter().fold(f32::MAX, f32::min)
}

fn to_line(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let share = (point - a).dot(b - a) / a.distance_squared(b).max(1e-9);
    point.distance(a.lerp(b, share.clamp(0.0, 1.0)))
}

/// Height of a point above the solid surface, negative inside.
fn above(solids: &[Capsule], point: Vec3) -> f32 {
    let gaps = solids
        .iter()
        .map(|capsule| to_line(point, capsule.segment.a, capsule.segment.b) - capsule.radius);
    gaps.fold(f32::MAX, f32::min)
}

/// Around every tree, from the feet to the head of whoever stands there: no wood that is not solid and no wall that is not seen.
#[test]
fn the_solid_wood_lies_where_the_wood_is_drawn() {
    let forest = Forest::grow(WorldData::of_the_game());
    let level = forest.land.data.levels[0];
    let (mut bare, mut unseen) = ((0.0_f32, Vec3::ZERO), (0.0_f32, Vec3::ZERO));
    let mut trunk = Geometry::default();
    for tree in forest.cells.iter().flat_map(|cell| &cell.trees) {
        let mut solids = Vec::new();
        tree.solids(&forest.land, &mut solids);
        trunk.clear(Vec3::ZERO);
        tree.draw_trunk(&mut trunk, &forest.land, (Vec3::ONE, 0.0), |_| 1.0, &level);
        // Lower than the first of these heights are roots over which everybody steps. The great tree has walls instead.
        let lowest = if tree.is_walled { 0.1 } else { 0.2 };
        for up in [lowest, 0.5, 0.9, 1.3, 1.8] {
            for i in 0..32 {
                let out = Vec2::from_angle(TAU * i as f32 / 32.0);
                let out = vec3(out.x, 0.0, out.y);
                // The height counts from the ground on which somebody stands before the bark: it rises and falls around a tree, and
                // low roots follow it. The walls of the great tree begin at one height.
                let bark_at = |height: f32| {
                    let axis = tree.point((height - tree.foot.y) / tree.height).with_y(height);
                    axis + out * drawn_radius(&trunk, axis, out)
                };
                let mut height = tree.foot.y + up;
                let mut bark = bark_at(height);
                if !tree.is_walled {
                    // The lowest bark that is so high above the ground.
                    let mut step = 0.8;
                    for _ in 0..9 {
                        let at = bark_at(height);
                        let is_high = at.y - forest.land.height(at.x, at.z) >= up;
                        if is_high {
                            bark = at;
                        }
                        height += if is_high { -step } else { step };
                        step *= 0.5;
                    }
                }
                // Nobody walks up the ridge.
                if forest.land.outside(Vec2::new(bark.x, bark.z)) > 0.0 {
                    continue;
                }
                let gap = above(&solids, bark);
                if gap > bare.0 {
                    bare = (gap, bark);
                }
                // Outwards to where the solid wood ends.
                let steps = (0..60).map(|step| bark + out * (0.02 * step as f32));
                if let Some(wall) = steps.take_while(|at| above(&solids, *at) < 0.0).last() {
                    let corners = trunk.indices.chunks(3).map(|corners| {
                        [0, 1, 2].map(|i| trunk.origin + Vec3::from(trunk.positions[corners[i] as usize]))
                    });
                    let away = corners
                        .map(|corners| to_triangle(wall, corners))
                        .fold(f32::MAX, f32::min);
                    if away > unseen.0 {
                        unseen = (away, wall);
                    }
                }
            }
        }
    }
    println!("{:.2} m of wood without a solid at {:.1}", bare.0, bare.1);
    println!("{:.2} m of a solid without wood at {:.1}", unseen.0, unseen.1);
    assert!(bare.0 < 0.2, "{} m of wood are not solid at {}", bare.0, bare.1);
    assert!(
        unseen.0 < 0.25,
        "{} m of a solid are not seen at {}",
        unseen.0,
        unseen.1
    );
}

/// Whoever climbs keeps away from the solid that is nearest to the ladder. So this has to be the trunk right behind it.
#[test]
fn behind_every_ladder_is_the_trunk() {
    let forest = Forest::grow(WorldData::of_the_game());
    let solids = forest.capsules();
    for ladder in &forest.routes.ladders {
        let middle = ladder.anchor - Vec3::Y * (0.5 * ladder.length);
        let away = |capsule: &Capsule| {
            let (a, b) = (capsule.segment.a, capsule.segment.b);
            let share = (middle - a).dot(b - a) / a.distance_squared(b).max(1e-9);
            middle - a.lerp(b, share.clamp(0.0, 1.0))
        };
        let gap = |capsule: &&Capsule| away(capsule).length() - capsule.radius;
        let nearest = solids.iter().min_by(|a, b| gap(a).total_cmp(&gap(b)));
        let side = away(nearest.expect("there are solids")).with_y(0.0).normalize();
        let turned = side.angle_between(vec3(ladder.out.x, 0.0, ladder.out.y)).to_degrees();
        assert!(
            turned < 5.0,
            "at the ladder at {middle:.1} the trunk is {turned:.0} degrees aside"
        );
    }
}
