//! Branches grow out of the bark: nobody sees the open end of one, and they look like one piece of wood with the trunk.

use glam::{Vec2, Vec3};
use ts_flora::{Branch, Forest, Geometry, Tree};
use ts_worldgen::{Level, WorldData};

fn corners(mesh: &Geometry) -> impl Iterator<Item = [Vec3; 3]> {
    let corner = |index: u32| mesh.origin + Vec3::from(mesh.positions[index as usize]);
    mesh.indices
        .chunks(3)
        .map(move |face| [corner(face[0]), corner(face[1]), corner(face[2])])
}

/// Where a line meets the surface of something, as distances from its start.
fn crossings(mesh: &Geometry, point: Vec3, way: Vec3) -> impl Iterator<Item = f32> {
    corners(mesh).filter_map(move |[a, b, c]| {
        let (ab, ac, from) = (b - a, c - a, point - a);
        let across = way.cross(ac);
        let size = ab.dot(across);
        if size.abs() < 1e-9 {
            return None;
        }
        let side = from.cross(ab);
        let (u, v) = (from.dot(across) / size, way.dot(side) / size);
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| ac.dot(side) / size)
    })
}

/// Whether a point is inside of a piece of wood: then a line across it crosses its bark an odd number of times.
fn is_inside(wood: &Geometry, point: Vec3, across: Vec3) -> bool {
    crossings(wood, point, across).filter(|far| *far > 0.0).count() % 2 == 1
}

fn to_line(point: Vec3, a: Vec3, b: Vec3) -> f32 {
    let share = (point - a).dot(b - a) / a.distance_squared(b).max(1e-9);
    point.distance(a.lerp(b, share.clamp(0.0, 1.0)))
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
    [(a, b), (b, c), (c, a)]
        .into_iter()
        .map(|(a, b)| to_line(point, a, b))
        .fold(f32::MAX, f32::min)
}

fn drawn(tree: &Tree, branch: &Branch, level: &Level) -> Geometry {
    let mut wood = Geometry::default();
    tree.draw_branch(branch, &mut wood, (Vec3::ONE, 0.0), |_| 1.0, level);
    wood
}

/// The corners of a branch, ring by ring.
fn rings(wood: &Geometry) -> Vec<Vec<Vec3>> {
    let all: Vec<Vec3> = wood.positions.iter().map(|place| Vec3::from(*place)).collect();
    // The last corner of a ring repeats the first one.
    let sides = 1 + all[1..]
        .iter()
        .position(|at| at.distance(all[0]) < 1e-4)
        .expect("a ring");
    all.chunks(sides + 1).map(|ring| ring[..sides].to_vec()).collect()
}

/// Across every trunk.
const ACROSS: Vec3 = Vec3::new(0.837, 0.0, 0.547);

/// How far the cut end of a branch stands out of the wood below it, in metres, and how large a part of it does. With every piece of that
/// wood comes a direction across it.
fn stands_out(tree: &Tree, below: &[(&Geometry, Vec3)], branch: &Branch, level: &Level) -> (f32, f32) {
    let ring = &rings(&drawn(tree, branch, level))[0];
    let is_hidden = |at: &Vec3| below.iter().any(|(wood, across)| is_inside(wood, *at, *across));
    let outside = ring.iter().filter(|at| !is_hidden(at));
    let far = outside.clone().map(|at| {
        let faces = below.iter().flat_map(|(wood, _)| corners(wood));
        faces.map(|face| to_triangle(*at, face)).fold(f32::MAX, f32::min)
    });
    (far.fold(0.0, f32::max), outside.count() as f32 / ring.len() as f32)
}

/// All trees that anybody comes close to.
fn trees(forest: &Forest) -> impl Iterator<Item = &Tree> {
    // Behind the ridge nobody does.
    let all = forest.cells.iter().flat_map(|cell| &cell.trees);
    all.filter(|tree| forest.land.outside(Vec2::new(tree.foot.x, tree.foot.z)) <= 0.0)
}

/// Thin ones are not drawn far away.
fn is_drawn(branch: &Branch, level: usize) -> bool {
    level < 2 || branch.radius > 0.1
}

/// Whoever swings through the crowns sees every branch from close by. So its cut end has to lie inside of the trunk from which it grows,
/// at every level of detail.
#[test]
fn no_branch_shows_its_cut_end() {
    /// So much of it may stand out, in metres.
    const HIDDEN: f32 = 0.03;
    let forest = Forest::grow(WorldData::small());
    let mut report = Vec::new();
    let mut trunk = Geometry::default();
    for (number, level) in forest.land.data.levels.iter().enumerate() {
        for is_giant in [true, false] {
            let (mut all, mut bare, mut worst) = (0, 0, (0.0_f32, String::new()));
            for tree in trees(&forest).filter(|tree| tree.is_giant() == is_giant) {
                trunk.clear(Vec3::ZERO);
                tree.draw_trunk(&mut trunk, &forest.land, (Vec3::ONE, 0.0), |_| 1.0, level);
                for branch in tree.branches.iter() {
                    let above = branch.from.y - tree.foot.y;
                    let is_on_trunk = tree.point(above / tree.height).distance(branch.from) < 0.01;
                    if !is_on_trunk || !is_drawn(branch, number) {
                        continue;
                    }
                    all += 1;
                    let (far, share) = stands_out(tree, &[(&trunk, ACROSS)], branch, level);
                    bare += usize::from(far > HIDDEN);
                    if far > worst.0 {
                        let end = format!(
                            "{:.0} % of an end of {:.2} m, {above:.1} m up at {:.1}",
                            100.0 * share,
                            2.8 * branch.radius,
                            branch.from
                        );
                        worst = (far, end);
                    }
                }
            }
            let name = if is_giant { "giants" } else { "small trees" };
            // Whoever lets branches begin somewhere else has to change how this test finds them.
            assert!(all > 50, "level {number}: only {all} branches of {name} found");
            println!(
                "level {number}, {name}: {bare} of {all} cut ends stand out by more than {HIDDEN} m, at most {:.2} m: {}",
                worst.0, worst.1
            );
            if bare > 0 {
                report.push(format!("level {number}, {name}: {bare} of {all}"));
            }
        }
    }
    assert!(report.is_empty(), "cut ends in view:\n{}", report.join("\n"));
}

/// The same for all branches that grow out of another one.
#[test]
fn no_side_branch_shows_its_cut_end() {
    /// So much of it may stand out, in metres.
    const HIDDEN: f32 = 0.03;
    let forest = Forest::grow(WorldData::small());
    let mut trunk = Geometry::default();
    for (number, level) in forest.land.data.levels.iter().enumerate() {
        let (mut all, mut worst) = (0, 0.0_f32);
        for tree in trees(&forest) {
            trunk.clear(Vec3::ZERO);
            tree.draw_trunk(&mut trunk, &forest.land, (Vec3::ONE, 0.0), |_| 1.0, level);
            for branch in tree.branches.iter().filter(|branch| is_drawn(branch, number)) {
                let Some((below, share)) = branch.on else {
                    continue;
                };
                let parent = &tree.branches[below];
                assert!(parent.point(share).distance(branch.from) < 0.01, "it grows elsewhere");
                assert!(is_drawn(parent, number), "it hangs in the air");
                let across = parent.direction.cross(Vec3::Y).normalize();
                // The first ones of a short branch still come out of the trunk.
                let wood = [(&drawn(tree, parent, level), across), (&trunk, ACROSS)];
                let (far, _) = stands_out(tree, &wood, branch, level);
                (all, worst) = (all + 1, worst.max(far));
            }
        }
        println!("level {number}: {all} side branches, their cut ends stand out by {worst:.3} m at most");
        assert!(all > 500, "level {number}: only {all} side branches found");
        assert!(
            worst <= HIDDEN,
            "level {number}: the cut end of a side branch stands out by {worst} m"
        );
    }
}

/// A branch is one piece with its trunk: thinner than that one, widest where it leaves the bark, and there it has the same colour.
#[test]
fn branches_run_out_into_the_bark() {
    let forest = Forest::grow(WorldData::small());
    let moss = (Vec3::new(0.1, 0.9, 0.2), 0.5);
    let mut trunk = Geometry::default();
    for (number, level) in forest.land.data.levels.iter().enumerate() {
        let (mut all, mut thickest, mut narrowest) = (0, 0.0_f32, f32::MAX);
        for tree in trees(&forest) {
            trunk.clear(Vec3::ZERO);
            tree.draw_trunk(&mut trunk, &forest.land, moss, |_| 1.0, level);
            for branch in tree.branches.iter().filter(|branch| is_drawn(branch, number)) {
                let mut wood = Geometry::default();
                tree.draw_branch(branch, &mut wood, moss, |_| 1.0, level);
                let rings = rings(&wood);
                let across = branch.direction.cross(Vec3::Y).normalize();
                let wide = |ring: &[Vec3], way: Vec3| {
                    let far = ring.iter().map(|at| at.dot(way));
                    far.clone().fold(f32::MIN, f32::max) - far.fold(f32::MAX, f32::min)
                };
                // Where the collar has ended. Far away all of a branch is one or two pieces.
                let free = &rings[3.min(rings.len() - 2)];
                let middle = free.iter().sum::<Vec3>() / free.len() as f32;
                let thick = 2.0 * free.iter().map(|at| at.distance(middle)).fold(0.0, f32::max);
                narrowest = narrowest.min(wide(&rings[0], across).max(wide(&rings[0], Vec3::Y)) / thick);
                if branch.on.is_some() {
                    continue;
                }
                all += 1;
                let base = rings[0].iter().sum::<Vec3>() / rings[0].len() as f32;
                // The drawn trunk behind it, from one side to the other.
                let inside = base - branch.direction * (0.4 * tree.radius_at((base.y - tree.foot.y) / tree.height));
                let bark = crossings(&trunk, inside, across);
                let bark = bark.fold((0.0_f32, 0.0_f32), |(low, high), far| (low.min(far), high.max(far)));
                thickest = thickest.max(thick / (bark.1 - bark.0));
                // The bark of the trunk at that height.
                let near = |place: &Vec3| (place.y - base.y).abs();
                let place = |index: usize| Vec3::from(trunk.positions[index]);
                let nearest = (0..trunk.positions.len()).min_by(|a, b| near(&place(*a)).total_cmp(&near(&place(*b))));
                let nearest = nearest.expect("a trunk has corners");
                if near(&place(nearest)) < 0.5 {
                    let (own, below) = (wood.colors[0], trunk.colors[nearest]);
                    let differs = (0..3).map(|i| own[i].abs_diff(below[i])).max();
                    assert!(differs < Some(12), "level {number}: {own:?} on a trunk with {below:?}");
                }
            }
        }
        println!(
            "level {number}: {all} branches, at most {:.0} % as thick as their trunk, {narrowest:.2} times as wide at the bark",
            100.0 * thickest
        );
        assert!(
            thickest < 0.75,
            "level {number}: a branch is {thickest} times as thick as its trunk"
        );
        assert!(narrowest > 1.15, "level {number}: a branch has no collar: {narrowest}");
    }
}

/// Where the axis of a branch is nearest to a point: how far away, how thick the branch is there, and how many rings before.
fn beside(axis: &[(Vec3, f32)], point: Vec3) -> (f32, f32, f32) {
    let pieces = axis.windows(2).enumerate().map(|(index, ends)| {
        let [(from, wide), (to, narrow)] = [ends[0], ends[1]];
        let share = ((point - from).dot(to - from) / from.distance_squared(to).max(1e-9)).clamp(0.0, 1.0);
        let far = from.lerp(to, share).distance(point);
        (far, wide + (narrow - wide) * share, index as f32 + share)
    });
    pieces.min_by(|a, b| a.0.total_cmp(&b.0)).expect("a branch has pieces")
}

/// A branch throws its shade from a stem with few sides. If that stood out of the drawn wood, the sunny side of the branch would lie in its own
/// shade, and if it were much thinner or elsewhere, the shade on the ground would not fit the branch above.
#[test]
fn a_branch_throws_its_shade_from_where_it_is_drawn() {
    /// The light is looked up so far away from what it falls on: 1.8 points of 8 cm, the usual distance of the engine.
    const LIFTED: f32 = 0.14;
    let forest = Forest::grow(WorldData::small());
    let axis = |rings: &[Vec<Vec3>]| -> Vec<(Vec3, f32)> {
        let middle = |ring: &Vec<Vec3>| ring.iter().sum::<Vec3>() / ring.len() as f32;
        rings
            .iter()
            .map(|ring| (middle(ring), ring[0].distance(middle(ring))))
            .collect()
    };
    for (number, level) in forest.land.data.levels.iter().enumerate().take(2) {
        let (mut all, mut without, mut outside, mut thinner) = (0, 0, Vec::new(), Vec::new());
        let (mut stems, mut branches) = (0, 0);
        for tree in trees(&forest) {
            for branch in tree.branches.iter() {
                let mut stem = Geometry::default();
                tree.throw_branch(branch, &mut stem);
                let wood = drawn(tree, branch, level);
                (stems, branches) = (stems + stem.triangles(), branches + wood.triangles());
                assert!(stem.normals.is_empty() && stem.colors.is_empty(), "nobody sees it");
                all += 1;
                if stem.indices.is_empty() {
                    without += 1;
                    assert!(branch.radius < 0.2, "a branch of {} m has no shade", branch.radius);
                    continue;
                }
                // Three or four corners to a ring, and two triangles to every side of a piece.
                let corners: Vec<Vec3> = stem.positions.iter().map(|place| Vec3::from(*place)).collect();
                let sides = corners.len() - stem.triangles() / 2;
                let stem = axis(&corners.chunks(sides).map(<[Vec3]>::to_vec).collect::<Vec<_>>());
                let drawn = axis(&rings(&wood));
                for step in 0..=20 {
                    let along = (stem.len() - 1) as f32 * step as f32 / 20.0;
                    let piece = (along as usize).min(stem.len() - 2);
                    let share = along - piece as f32;
                    let place = stem[piece].0.lerp(stem[piece + 1].0, share);
                    let radius = stem[piece].1 + (stem[piece + 1].1 - stem[piece].1) * share;
                    let (far, thick, ring) = beside(&drawn, place);
                    // Up to there it is inside of the wood below, or in the collar.
                    if ring > if drawn.len() > 5 { 3.0 } else { 1.0 } {
                        outside.push(far + radius - thick);
                        thinner.push(thick - radius);
                    }
                }
            }
        }
        for list in [&mut outside, &mut thinner] {
            list.sort_by(f32::total_cmp);
        }
        let most = |list: &[f32], share: f32| list[((list.len() - 1) as f32 * share) as usize];
        println!(
            "level {number}: {stems} triangles for the shade of {branches}, {without} of {all} branches are too thin for it; corners outside of \
             the drawn wood: half {:.3} m, 95 % {:.3} m, at most {:.3} m; thinner than it: 95 % {:.3} m",
            most(&outside, 0.5),
            most(&outside, 0.95),
            most(&outside, 1.0),
            most(&thinner, 0.95),
        );
        assert!(3 * without < 2 * all, "{without} of {all} branches throw no shade");
        assert!(most(&outside, 0.95) < LIFTED, "branches lie in their own shade");
        assert!(
            most(&thinner, 0.95) < 0.04,
            "the shade is thinner than the branch by a point of the shadow map"
        );
        assert!(
            stems < branches * [1, 3][number] / [3, 5][number],
            "{stems} triangles for the shade of {branches}"
        );
    }
}
