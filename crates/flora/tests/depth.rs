//! Crowns and plants have depth: it is dark between the leaves and among the stalks, and bright outside. All of it lies in the colours of the
//! corners, so it costs the graphics card nothing.

use glam::{Vec2, Vec3, vec2};
use ts_flora::{Forest, Geometry, Layer, Parts, STEPS, Tint, Tree};
use ts_worldgen::{Kind, Look, WorldData};

/// The steps that draw the ground, the plants on it, and the leaves.
const GROUND: std::ops::Range<usize> = STEPS - 26..STEPS - 19;
const PLANTS: std::ops::Range<usize> = STEPS - 19..STEPS - 13;
const LEAVES: std::ops::Range<usize> = STEPS - 12..STEPS;

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

/// How bright a colour is for the eye.
fn bright([red, green, blue, _]: Tint) -> f32 {
    (0.2126 * f32::from(red) + 0.7152 * f32::from(green) + 0.0722 * f32::from(blue)) / 255.0
}

fn mean(values: impl Iterator<Item = f32>) -> f32 {
    let (sum, count) = values.fold((0.0, 0), |(sum, count), value| (sum + value, count + 1));
    sum / count.max(1) as f32
}

/// Changes every look of the game.
fn forest_with(change: impl Fn(&mut Look)) -> Forest {
    let mut data = WorldData::of_the_game();
    data.looks.values_mut().for_each(change);
    Forest::grow(data)
}

fn draw(forest: &Forest, cell: usize, steps: std::ops::Range<usize>, level: usize, parts: &mut Parts) {
    parts.clear(Vec3::ZERO);
    steps.for_each(|step| forest.draw(cell, step, level, parts));
}

fn corners(geometry: &Geometry) -> impl Iterator<Item = (Vec3, f32)> {
    let places = geometry.positions.iter().map(|place| Vec3::from(*place));
    places.zip(geometry.colors.iter().map(|color| bright(*color)))
}

/// The leaves of a tree in four parts: at the rim, near the trunk, below, and at the top of the trunk, which is outside again.
const RIM: usize = 0;
const INSIDE: usize = 1;
const BELOW: usize = 2;
const TOP: usize = 3;

/// Adds the light of every corner to the parts of the crown in which it lies.
fn sort(tree: &Tree, leaves: &Geometry, parts: &mut [Vec<f32>; 4]) {
    /// Slices of a crown, in metres.
    const SLICE: f32 = 2.5;
    let beside = |at: Vec3| flat(at - tree.point((at.y - tree.foot.y) / tree.height)).length();
    let slice = |at: Vec3| ((at.y - tree.foot.y).max(0.0) / SLICE) as usize;
    let mut reach = [0.0_f32; 64];
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for (at, _) in corners(leaves) {
        reach[slice(at)] = reach[slice(at)].max(beside(at));
        (low, high) = (low.min(at.y), high.max(at.y));
    }
    for (at, light) in corners(leaves) {
        // How far it is from the trunk, compared with the farthest one of the same height, and how high in the crown.
        let (out, up) = (beside(at) / reach[slice(at)].max(1.0), (at.y - low) / (high - low));
        let is_in = [out > 0.7, out < 0.3 && up < 0.8, up < 0.3, out < 0.6 && up > 0.92];
        let parts = parts.iter_mut().zip(is_in).filter(|(_, is_in)| *is_in);
        parts.for_each(|(part, _)| part.push(light));
    }
}

/// Whoever stands before a tree sees a round crown and not a pile of bright leaves: the light gets lost on its way to the trunk.
#[test]
fn a_crown_is_dark_inside_and_bright_outside() {
    // Without bushes and tree ferns every leaf belongs to a tree.
    let forest = forest_with(|look| {
        look.things.clear();
        look.lianas = 0.0;
    });
    let mut parts = Parts::default();
    for level in 0..3 {
        for is_giant in [false, true] {
            let (mut trees, mut crowns) = (0, <[Vec<f32>; 4]>::default());
            for (index, cell) in forest.cells.iter().enumerate() {
                let green: Vec<&Tree> = cell.trees.iter().filter(|tree| tree.twigs.is_green()).collect();
                let [tree] = green[..] else { continue };
                if tree.is_giant() == is_giant {
                    draw(&forest, index, LEAVES, level, &mut parts);
                    sort(tree, parts.get(Layer::Foliage), &mut crowns);
                    trees += 1;
                }
            }
            let light = crowns.each_ref().map(|part| mean(part.iter().copied()));
            let [inside, below, top] = [INSIDE, BELOW, TOP].map(|part| light[part] / light[RIM]);
            let name = if is_giant { "giants" } else { "small trees" };
            println!(
                "level {level}, {trees} {name}: inside {inside:.2} as bright as at the rim, below {below:.2}, at the top {top:.2}"
            );
            assert!(
                trees > 50 && crowns.iter().all(|part| part.len() > 100),
                "only {trees} {name}"
            );
            assert!(inside <= 0.6, "{name} at level {level}: {inside}");
            assert!(below <= 0.85, "{name} at level {level}: {below}");
            assert!(top >= 0.8, "{name} at level {level}: {top}");
        }
    }
}

/// Leaves that all point to the side make a flat pad. In a round one some point upwards and some hang.
#[test]
fn leafy_branches_are_round() {
    let forest = Forest::grow(WorldData::of_the_game());
    let ways = forest.cells.iter().flat_map(|cell| &cell.trees);
    let ways = ways.flat_map(|tree| &tree.twigs).map(|twig| twig.way.normalize().y);
    let ways: Vec<f32> = ways.collect();
    let share =
        |is_wanted: &dyn Fn(f32) -> bool| ways.iter().filter(|way| is_wanted(**way)).count() as f32 / ways.len() as f32;
    let (up, down) = (share(&|way| way > 0.6), share(&|way| way < -0.3));
    println!("{} shoots, {up:.2} of them rise, {down:.2} hang", ways.len());
    assert!(
        (0.25..0.5).contains(&up) && (0.08..0.25).contains(&down),
        "{up} rise, {down} hang"
    );
}

/// Yellow-green like neon: the shader makes everything still warmer where the sun shines.
#[test]
fn no_leaf_shines_like_neon() {
    for (name, look) in &WorldData::of_the_game().looks {
        for (red, green, blue) in [look.leaves.0, look.leaves.1, look.plants.0, look.plants.1] {
            assert!(
                red <= 0.8 * green + 1e-4,
                "{name}: {red} red and {green} green are yellow"
            );
            assert!(green <= 0.75 && blue < green, "{name}: {green} is too bright");
        }
    }
}

/// Where plants stand on the ground: the lowest corners of their cards.
fn feet(plants: &Geometry) -> Vec<Vec2> {
    let foot = |face: &[u32]| {
        let corners = face.iter().map(|corner| Vec3::from(plants.positions[*corner as usize]));
        corners.min_by(|a, b| a.y.total_cmp(&b.y)).map(flat)
    };
    plants.indices.chunks(3).filter_map(foot).collect()
}

/// Plants stand on the ground because it is dark among their stalks: at the foot of the leaves, and on the ground around them.
#[test]
fn it_is_dark_among_the_stalks() {
    let forest = Forest::grow(WorldData::of_the_game());
    let mut parts = Parts::default();
    let (mut low, mut high) = (Vec::new(), Vec::new());
    for cell in (0..forest.cells.len()).step_by(3) {
        draw(&forest, cell, PLANTS, 0, &mut parts);
        for (at, light) in corners(parts.get(Layer::Foliage)) {
            let above = at.y - forest.land.height(at.x, at.z);
            if above < 0.06 {
                low.push(light);
            } else if above > 0.3 {
                high.push(light);
            }
        }
    }
    let (low, high) = (mean(low.into_iter()), mean(high.into_iter()));
    println!("plants: {low:.3} at the ground, {high:.3} at the tips");
    assert!(low < 0.45 * high, "{low} at the ground, {high} at the tips");
}

/// The light that the plants leave the ground, compared with the places where they stand.
#[test]
fn plants_keep_the_light_from_the_ground_below_them() {
    let forest = Forest::grow(WorldData::of_the_game());
    let grid = forest.land.grid;
    let mut parts = Parts::default();
    let (mut below, mut beside) = (Vec::new(), Vec::new());
    let bushes = forest.cells.iter().flat_map(|cell| &cell.things);
    let bushes = bushes.filter(|thing| thing.kind == Kind::Shrub);
    let bushes = mean(bushes.map(|bush| forest.light_below(bush.place())));
    for cell in (0..forest.cells.len()).step_by(5) {
        let mut stalks = Vec::new();
        for near in grid.around(grid.cell(cell), 1) {
            draw(&forest, near, PLANTS, 0, &mut parts);
            stalks.extend(feet(parts.get(Layer::Foliage)));
        }
        let things: Vec<_> = grid
            .around(grid.cell(cell), 1)
            .flat_map(|near| &forest.cells[near].things)
            .collect();
        let corner = grid.cell_center(grid.cell(cell)) - 7.0;
        for at in (0..15 * 15).map(|i| corner + vec2((i % 15) as f32, (i / 15) as f32)) {
            let light = forest.light_below(at);
            assert!((0.5..=1.0).contains(&light), "{light} at {at}");
            let count = |reach: f32| stalks.iter().filter(|stalk| stalk.distance(at) < reach).count();
            if count(0.7) >= 12 {
                below.push(light);
            } else if count(2.5) == 0 && things.iter().all(|thing| thing.away(at) > 2.0) {
                beside.push(light);
            }
        }
    }
    println!("{} places in thickets, {} bare ones", below.len(), beside.len());
    let (below, beside) = (mean(below.into_iter()), mean(beside.into_iter()));
    println!(
        "light on the ground: {below:.2} below a group of plants, {bushes:.2} below a bush, {beside:.2} beside them"
    );
    assert!(
        below < 0.78 && bushes < 0.7 && beside > 0.97,
        "{below} and {bushes} below, {beside} beside"
    );
}

/// The same for the ground as it is drawn: without its look and its patches of moss the difference is not hidden.
#[test]
fn the_drawn_ground_is_darker_below_a_group_of_plants() {
    let forest = forest_with(|look| {
        (look.ground, look.light) = (((0.7, 0.7, 0.7), (0.7, 0.7, 0.7)), 1.0);
        (look.giants, look.trees) = (0.0, 0.0);
    });
    let mut parts = Parts::default();
    for level in 0..3 {
        let (mut below, mut beside) = (Vec::new(), Vec::new());
        for cell in 0..forest.cells.len() {
            draw(&forest, cell, GROUND, level, &mut parts);
            let ground = parts.get(Layer::Ground);
            for ((at, light), normal) in corners(ground).zip(&ground.normals) {
                // Bare earth on the trails has a colour of its own.
                if normal[1] < 0.9 || forest.routes.trail(flat(at)) < 4.0 || forest.land.shore(flat(at)) < 3.0 {
                    continue;
                }
                match forest.light_below(flat(at)) {
                    light_below if light_below < 0.75 => below.push(light),
                    light_below if light_below > 0.99 => beside.push(light),
                    _ => {}
                }
            }
        }
        let share = mean(below.iter().copied()) / mean(beside.iter().copied());
        println!(
            "level {level}: {} corners below plants are {share:.2} as bright as {} others",
            below.len(),
            beside.len()
        );
        assert!(below.len() > 50 && share < 0.85, "level {level}: {share}");
    }
}

/// Thickets and bare places alternate. If plants were sprinkled evenly, the numbers in equal squares would differ as little as they do by
/// chance.
#[test]
fn thickets_and_bare_places_alternate() {
    /// Side of the squares, in metres.
    const SQUARE: f32 = 3.5;
    let forest = Forest::grow(WorldData::of_the_game());
    let mut parts = Parts::default();
    let mut counts = std::collections::BTreeMap::<[i32; 2], usize>::new();
    let is_inside = |at: Vec2| forest.land.outside(at) < -4.0;
    for cell in 0..forest.cells.len() {
        draw(&forest, cell, PLANTS, 0, &mut parts);
        for foot in feet(parts.get(Layer::Foliage))
            .into_iter()
            .filter(|foot| is_inside(*foot))
        {
            *counts.entry((foot / SQUARE).floor().as_ivec2().to_array()).or_default() += 1;
        }
    }
    let half = (0.5 * forest.land.side() / SQUARE) as i32;
    let squares = (-half..half).flat_map(|x| (-half..half).map(move |z| [x, z]));
    let squares = squares.filter(|[x, z]| is_inside((vec2(*x as f32, *z as f32) + 0.5) * SQUARE));
    let counts: Vec<f32> = squares.map(|at| counts.get(&at).copied().unwrap_or(0) as f32).collect();
    let average = mean(counts.iter().copied());
    let bare = counts.iter().filter(|count| **count < 0.15 * average).count() as f32 / counts.len() as f32;
    let dense = counts.iter().filter(|count| **count > 2.0 * average).count() as f32 / counts.len() as f32;
    println!("{average:.0} faces per square on average, {bare:.2} of the squares are bare, {dense:.2} thickets");
    assert!(bare > 0.3 && dense > 0.12, "{bare} bare, {dense} dense");
}
