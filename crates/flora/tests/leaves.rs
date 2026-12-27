//! Leaves unfold when somebody looks at them for the first time. Nobody can tell: they are the same whoever asks and when, and no leaf
//! and no branch grows into a way.

use glam::{Vec2, Vec3, vec2};
use ts_core::Rng;
use ts_flora::{Forest, Layer, Parts, STEPS, Thing, Tree};
use ts_worldgen::{Kind, WorldData};

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

fn trees(forest: &Forest) -> impl Iterator<Item = &Tree> {
    forest.cells.iter().flat_map(|cell| &cell.trees)
}

/// What each step draws in a cell at a level of detail.
fn drawn(forest: &Forest, cell: usize, level: usize, steps: impl Iterator<Item = usize>) -> Vec<(usize, u64)> {
    let mut parts = Parts::default();
    let mut hashes: Vec<(usize, u64)> = steps
        .map(|step| {
            parts.clear(Vec3::ZERO);
            forest.draw(cell, step, level, &mut parts);
            (step, parts.hash())
        })
        .collect();
    hashes.sort_unstable();
    hashes
}

#[test]
fn the_leaves_of_a_cell_are_the_same_in_every_order_of_drawing() {
    for data in [WorldData::small(), WorldData::of_the_game()] {
        let (first, second, third) = (
            Forest::grow(data.clone()),
            Forest::grow(data.clone()),
            Forest::grow(data),
        );
        let cells: Vec<usize> = (0..first.cells.len()).step_by(first.cells.len() / 150).collect();
        // The first one is drawn as the game does it.
        let expected: Vec<_> = cells
            .iter()
            .map(|cell| [2, 1, 0].map(|level| drawn(&first, *cell, level, 0..STEPS)))
            .collect();
        // The second one backwards: the last cell, the nearest level and the last step first.
        for (cell, expected) in cells.iter().zip(&expected).rev() {
            for level in 0..3 {
                assert_eq!(
                    drawn(&second, *cell, level, (0..STEPS).rev()),
                    expected[2 - level],
                    "cell {cell} at level {level}"
                );
            }
        }
        // And in the third one somebody jumps about, and asks for amounts and for leaves before anything is drawn.
        let mut rng = Rng::new(5, "order");
        for _ in 0..cells.len() {
            let index = rng.below(cells.len());
            let (cell, level) = (cells[index], rng.below(3));
            match rng.below(3) {
                0 => third.leaf_out(cell),
                1 => assert!((0..STEPS).map(|step| third.amount(cell, step, level)).sum::<usize>() > 0),
                _ => {}
            }
            assert_eq!(drawn(&third, cell, level, 0..STEPS), expected[index][2 - level]);
        }
    }
}

/// Leaves thin out right before the eye. The stem of a tree fern that did not do so stood in the middle of the picture as a black slab.
#[test]
fn nearby_the_stem_of_a_tree_fern_is_made_like_its_crown() {
    /// The step that draws the things of a cell, and the first one with leaves.
    const THINGS: usize = STEPS - 29;
    const LEAVES: usize = STEPS - 12;
    let forest = Forest::grow(WorldData::of_the_game());
    let mut parts = Parts::default();
    let mut count = [0; 3];
    for (index, cell) in forest.cells.iter().enumerate().step_by(5) {
        // Shrubs have no stem at all, and other things are made of wood or carry plants.
        let ferns = cell.things.iter().filter(|thing| thing.kind == Kind::TreeFern).count();
        let is_green = |thing: &Thing| matches!(thing.kind, Kind::TreeFern | Kind::Shrub);
        if ferns == 0 || !cell.things.iter().all(is_green) {
            continue;
        }
        for (level, count) in count.iter_mut().enumerate() {
            parts.clear(Vec3::ZERO);
            forest.draw(index, THINGS, level, &mut parts);
            let wood = parts.get(Layer::Wood).positions.len();
            (LEAVES..STEPS).for_each(|step| forest.draw(index, step, level, &mut parts));
            // From this number of a picture on it has a colour of its own.
            let colors = parts.get(Layer::Foliage).colors.iter();
            let stems = colors.filter(|color| color[3] >= 32).count();
            assert_eq!(
                (wood > 0, stems > 0),
                (level == 2, level < 2),
                "level {level} of cell {index}"
            );
            *count += ferns;
        }
    }
    assert!(count[0] > 50, "{count:?}");
}

/// Growing the forest does not unfold a single leaf of a branch, drawing a cell unfolds its own and no others, and what is to be done is
/// known beforehand.
#[test]
fn leaves_unfold_when_their_cell_is_drawn() {
    let forest = Forest::grow(WorldData::small());
    let out = |cell: usize| {
        forest.cells[cell]
            .trees
            .iter()
            .filter(|tree| tree.twigs.are_out())
            .count()
    };
    let all = |cells: &mut dyn Iterator<Item = usize>| cells.map(out).sum::<usize>();
    assert_eq!(all(&mut (0..forest.cells.len())), 0, "nobody has seen a leaf yet");
    let leafy = (0..forest.cells.len()).max_by_key(|cell| forest.cells[*cell].trees.len());
    let cell = leafy.expect("a cell");
    // Exactly one step has the leaves to unfold, and it is the last one before those that draw them.
    let unfolds = STEPS - 13;
    let expected = forest.amount(cell, unfolds, 2);
    drawn(&forest, cell, 2, 0..unfolds);
    assert_eq!(out(cell), 0, "wood and ground need no leaves");
    drawn(&forest, cell, 2, unfolds..unfolds + 1);
    assert_eq!(out(cell), forest.cells[cell].trees.len());
    assert_eq!(all(&mut (0..forest.cells.len())), out(cell), "only those of this cell");
    let twigs: usize = forest.cells[cell].trees.iter().map(|tree| tree.twigs.len()).sum();
    assert!(
        (twigs..twigs + twigs / 2).contains(&expected),
        "{expected} shoots were announced, {twigs} came"
    );
    assert_eq!(forest.amount(cell, unfolds, 0), 0, "the next level finds them");
}

/// Whoever wants to know how high the leaves are does not have to unfold them.
#[test]
fn the_top_of_a_cell_is_known_without_its_leaves() {
    let forest = Forest::grow(WorldData::small());
    let (mut most, mut sum, mut count) = (0.0f32, 0.0, 0);
    for (index, cell) in forest.cells.iter().enumerate() {
        let top = forest.top(index);
        assert!(cell.trees.iter().all(|tree| !tree.twigs.are_out()));
        let tips = cell.trees.iter().flat_map(|tree| &tree.twigs);
        let highest = tips
            .map(|twig| twig.from.y + twig.way.length())
            .fold(f32::MIN, f32::max);
        assert!(top >= highest, "a leaf at {highest} above {top}");
        if highest > f32::MIN {
            (most, sum, count) = (most.max(top - highest), sum + top - highest, count + 1);
        }
    }
    println!("{} m too high on average, {most} m at most", sum / count as f32);
    assert!(sum / (count as f32) < 2.0, "that is no measure any more");
}

/// A test against all ways one by one, without the lists with which the forest grows.
#[test]
fn no_leaf_and_no_branch_grows_into_a_way() {
    /// Nothing of a tree is farther from its foot, except of the great one.
    const REACH: f32 = 26.0;
    for data in [WorldData::small(), WorldData::of_the_game()] {
        let forest = Forest::grow(data);
        let routes = &forest.routes;
        let near = |at: Vec3, reach: f32| {
            trees(&forest).filter(move |tree| {
                flat(tree.foot).distance(flat(at)) < reach + if tree.is_walled { 2.0 * REACH } else { REACH }
            })
        };
        let (mut close, mut least, mut held) = (0, f32::MAX, 0);
        // Checks everything around a way, given by its distances from a body and from the vine.
        let mut check = |at: Vec3, reach: f32, body: &dyn Fn(Vec3) -> f32, vine: &dyn Fn(Vec3) -> f32| {
            for tree in near(at, reach) {
                for branch in &*tree.branches {
                    // Those that hold a vine are straight, and it hangs from them.
                    let holds = branch.winding == Vec2::ZERO;
                    for step in 0..=10 {
                        let (point, radius) = (branch.point(step as f32 / 10.0), branch.radius_at(step as f32 / 10.0));
                        assert!(
                            body(point) > 1.4 + radius || holds,
                            "a branch is {} m from a way at {point}",
                            body(point)
                        );
                    }
                }
                for twig in &tree.twigs {
                    let (middle, radius) = (twig.from + twig.way * 0.55, 0.55 * twig.way.length());
                    let gap = body(middle) - radius;
                    assert!(gap > 0.99, "leaves {gap} m from a way at {middle}");
                    (least, close) = (least.min(gap), close + usize::from(gap < 4.0));
                    if vine(middle) - radius <= 0.29 {
                        // Only the leaves on the branch that holds the vine are so close to it, and they are above it.
                        assert!(middle.y > at.y - 0.2, "leaves in the vine at {middle}");
                        held += 1;
                    }
                }
            }
        };
        let never = |_: Vec3| f32::MAX;
        for swing in &routes.swings {
            let vine = |point: Vec3| swing.rope_clearance(point);
            check(swing.anchor, swing.half, &|point| swing.clearance(point), &vine);
        }
        for stop in &routes.stops {
            check(stop.center, stop.radius, &|point| stop.clearance(point), &never);
        }
        for ladder in &routes.ladders {
            check(ladder.anchor, 0.0, &|point| ladder.clearance(point), &never);
        }
        println!(
            "{close} shoots within 4 m of a way, the nearest {least} m away, {held} at the vines they hold, {} m",
            forest.land.data.side
        );
        assert!(close > 1000, "only {close} shoots near ways: is that a test?");
    }
}
