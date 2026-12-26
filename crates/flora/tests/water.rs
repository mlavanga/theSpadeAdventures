//! The surface of floods and streams, as it is drawn and as bodies feel it.

use std::collections::BTreeMap;

use glam::{IVec2, Vec2, Vec3, ivec2, vec2};
use ts_core::Rng;
use ts_flora::{Forest, Layer, Parts, STEPS};
use ts_worldgen::{CELL, WorldData};

type Triangle = [Vec3; 3];

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

/// The triangles of a layer in a cell.
fn triangles(forest: &Forest, cell: usize, level: usize, layer: Layer, parts: &mut Parts) -> Vec<Triangle> {
    parts.clear(Vec3::ZERO);
    (0..STEPS - 13).for_each(|step| forest.draw(cell, step, level, parts));
    let geometry = parts.get(layer);
    let corner = |index: u32| Vec3::from(geometry.positions[index as usize]);
    geometry
        .indices
        .chunks(3)
        .map(|c| [corner(c[0]), corner(c[1]), corner(c[2])])
        .collect()
}

/// Height of the triangles above a place, the highest one.
fn height_at(triangles: &[Triangle], at: Vec2) -> Option<f32> {
    let heights = triangles.iter().filter_map(|[a, b, c]| {
        let [a2, b2, c2] = [a, b, c].map(|corner| vec2(corner.x, corner.z));
        let area = (b2 - a2).perp_dot(c2 - a2);
        if area.abs() < 1e-6 {
            return None;
        }
        let shares = [
            (b2 - at).perp_dot(c2 - at) / area,
            (c2 - at).perp_dot(a2 - at) / area,
            (a2 - at).perp_dot(b2 - at) / area,
        ];
        let is_inside = shares.iter().all(|share| *share > -1e-4);
        is_inside.then(|| a.y * shares[0] + b.y * shares[1] + c.y * shares[2])
    });
    heights.reduce(f32::max)
}

/// The cells of a forest that have water, with those around them.
fn wet_cells(forest: &Forest) -> Vec<usize> {
    let grid = forest.land.grid;
    let cells = 0..grid.cell_count();
    let is_wet = |cell: &usize| {
        let center = grid.cell_center(grid.cell(*cell));
        (0..29 * 29).any(|i| {
            let at = center + (vec2((i % 29) as f32, (i / 29) as f32) - 14.0) * (CELL / 28.0);
            forest.land.water(at).is_some_and(|water| water.depth > 0.0)
        })
    };
    cells.filter(is_wet).collect()
}

/// The surface ends inside of the ground, at every level of detail: nobody sees its edge or looks below it.
#[test]
fn the_water_ends_below_its_shore() {
    let forest = Forest::grow(WorldData::of_the_game());
    let grid = forest.land.grid;
    let cells = wet_cells(&forest);
    assert!(cells.len() > 100, "{} cells with water", cells.len());
    let is_pool = |triangle: &Triangle| {
        let middle = (triangle[0] + triangle[1] + triangle[2]) / 3.0;
        let mut pools = forest.land.pools.iter();
        pools.any(|pool| pool.center.distance(flat(middle)) < pool.radius + 1.4)
    };
    let mut parts = Parts::default();
    for level in 0..3 {
        // What is drawn in these cells and in those around them: the ground, and the water.
        let mut drawn: BTreeMap<usize, [Vec<Triangle>; 2]> = BTreeMap::new();
        for cell in cells.iter().flat_map(|cell| grid.around(grid.cell(*cell), 1)) {
            drawn.entry(cell).or_insert_with(|| {
                let ground = triangles(&forest, cell, level, Layer::Ground, &mut parts);
                let mut water = triangles(&forest, cell, level, Layer::Mud, &mut parts);
                water.retain(|triangle| !is_pool(triangle));
                [ground, water]
            });
        }
        // Edges of the surface by their two ends, in centimetres. What belongs to one triangle only is its border, unless the next cell goes
        // on there with larger or smaller squares.
        let mut edges: BTreeMap<[[i32; 2]; 2], (u32, [Vec3; 2])> = BTreeMap::new();
        let key = |point: Vec3| [point.x, point.z].map(|value| (value * 100.0).round() as i32);
        for triangle in drawn.values().flat_map(|[_, water]| water) {
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                let mut ends = [triangle[from], triangle[to]];
                ends.sort_by_key(|end| key(*end));
                edges.entry(ends.map(key)).or_insert((0, ends)).0 += 1;
            }
        }
        let (mut borders, mut highest) = (0, f32::MIN);
        for (_, ends) in edges.values().filter(|(count, _)| *count == 1) {
            borders += 1;
            for share in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let point = ends[0].lerp(ends[1], share);
                for (x, z) in [(-0.01, -0.01), (0.01, -0.01), (-0.01, 0.01), (0.01, 0.01)] {
                    let at = flat(point) + vec2(x, z);
                    let cell = grid.index(grid.cell_at(at)).expect("a cell");
                    let [ground, water] = &drawn[&cell];
                    let goes_on = height_at(water, at).is_some_and(|height| (height - point.y).abs() < 0.03);
                    let above = point.y - height_at(ground, at).expect("there is ground everywhere");
                    if !goes_on {
                        highest = highest.max(above);
                        assert!(
                            above < 0.0,
                            "the water ends {above} m above the ground at {point}, level {level}"
                        );
                    }
                }
            }
        }
        println!("level {level}: {borders} edges on the shore, the highest {highest} m above the ground");
        assert!(borders > 100);
    }
}

/// Every place under water has a surface over it, exactly at its level, and no dry place has one.
#[test]
fn water_is_drawn_where_it_is_and_nowhere_else() {
    /// Nobody sees a difference of so many metres.
    const HAIR: f32 = 0.005;
    let forest = Forest::grow(WorldData::of_the_game());
    let grid = forest.land.grid;
    let mut parts = Parts::default();
    let mut rng = Rng::new(3, "places");
    let (mut wet, mut dry) = (0, 0);
    for cell in wet_cells(&forest) {
        let surface = triangles(&forest, cell, 0, Layer::Mud, &mut parts);
        for _ in 0..60 {
            let at = grid.cell_center(grid.cell(cell)) + vec2(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5)) * CELL;
            if forest
                .land
                .pools
                .iter()
                .any(|pool| pool.center.distance(at) < pool.radius + 2.0)
            {
                continue;
            }
            let (ground, drawn) = (forest.land.height(at.x, at.y), height_at(&surface, at));
            match forest.land.water(at) {
                Some(water) if water.depth > HAIR => {
                    let drawn = drawn.unwrap_or_else(|| panic!("no water at {at}"));
                    assert!(
                        (drawn - water.level).abs() < HAIR,
                        "{drawn} instead of {} at {at}",
                        water.level
                    );
                    wet += 1;
                }
                water if water.is_none_or(|water| water.depth < -HAIR) => {
                    assert!(drawn.is_none_or(|drawn| drawn < ground), "{at} is not dry");
                    dry += 1;
                }
                _ => {}
            }
        }
    }
    assert!(wet > 1000 && dry > 1000, "{wet} wet and {dry} dry places");
}

/// Whoever wades is as deep in the water as it is.
#[test]
fn the_solid_world_knows_how_deep_the_water_is() {
    let forest = Forest::grow(WorldData::of_the_game());
    let solids = forest.solids();
    let half = 0.5 * forest.land.data.side as i32 as f32;
    let depth = |at: Vec2| solids.water(at.x, at.y).map(|level| level - solids.ground(at.x, at.y));
    let (mut deepest, mut wet) = (0.0f32, 0);
    for at in (0..700 * 700).map(|i| ivec2(i % 700, i / 700).as_vec2() - half) {
        let in_mud = forest
            .land
            .pools
            .iter()
            .any(|pool| pool.center.distance(at) < pool.radius + 2.0);
        let expected = forest.land.water(at).map(|water| water.depth);
        if in_mud {
            continue;
        }
        match (expected, depth(at)) {
            (Some(expected), Some(depth)) => {
                assert!((expected - depth).abs() < 0.01, "{depth}, not {expected} at {at}")
            }
            (expected, depth) => assert_eq!(expected.is_some(), depth.is_some(), "at {at}"),
        }
        let deep = expected.unwrap_or(0.0).max(0.0);
        (deepest, wet) = (deepest.max(deep), wet + i32::from(deep > 0.35));
    }
    println!("{wet} square metres in which one wades, at most {deepest} m deep");
    assert!(
        (0.6..=WorldData::DEEPEST + 1e-3).contains(&deepest) && wet > 5_000,
        "{wet}, {deepest}"
    );
    // Where somebody has to stand, he stands dry.
    for (index, site) in forest.land.sites.iter().enumerate() {
        let spots = [site.altar, site.spot, site.seed].into_iter().flatten();
        for spot in spots.chain(forest.seed(index).map(|seed| vec2(seed.x, seed.z))) {
            let is_on_a_platform = site.seed.is_none() && site.altar != Some(spot) && site.spot != Some(spot);
            assert!(
                is_on_a_platform || depth(spot).is_none_or(|depth| depth < 0.0),
                "{spot} is wet"
            );
        }
    }
}

/// The mud pools of the places are deep enough to be felt.
#[test]
fn one_wades_through_the_mud_pools_too() {
    for data in [WorldData::small(), WorldData::of_the_game()] {
        let forest = Forest::grow(data);
        let solids = forest.solids();
        for pool in &forest.land.pools {
            let depth = |at: Vec2| solids.water(at.x, at.y).map(|level| level - solids.ground(at.x, at.y));
            let middle = depth(pool.center).expect("mud");
            assert!((0.2..0.6).contains(&middle), "{middle} m of mud at {}", pool.center);
            for step in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
                let beside = depth(pool.center + step.as_vec2() * (pool.radius + 2.2));
                assert!(
                    beside.is_none_or(|depth| depth < 0.0),
                    "mud beside the pool at {}",
                    pool.center
                );
            }
        }
        assert!(forest.land.pools.len() >= 6);
    }
}

/// The water lies in the squares of the ground, so it never costs more triangles than that.
#[test]
fn the_water_costs_no_more_than_the_ground_below_it() {
    let forest = Forest::grow(WorldData::of_the_game());
    let mut parts = Parts::default();
    let mut most = [0; 3];
    let cells = wet_cells(&forest);
    // A pool of mud lies in the same mesh.
    let has_pool = |cell: &usize| {
        let mut pools = forest.land.pools.iter();
        pools.any(|pool| forest.land.grid.cell_at(pool.center) == forest.land.grid.cell(*cell))
    };
    for cell in cells.into_iter().filter(|cell| !has_pool(cell)) {
        for (level, most) in most.iter_mut().enumerate() {
            let water = triangles(&forest, cell, level, Layer::Mud, &mut parts).len();
            let ground = triangles(&forest, cell, level, Layer::Ground, &mut parts).len();
            assert!(water < ground, "{water} triangles of water over {ground} of the ground");
            *most = (*most).max(water);
        }
    }
    println!("at most {most:?} triangles of water per cell");
    assert!(
        most[0] <= 2 * 14 * 14 && most[1] <= 2 * 7 * 7 && most[2] <= 2 * 7 * 7,
        "{most:?}"
    );
}

/// Solid surfaces carry in the alpha of their colours how dry they are: wet in the water and beside it, dry some steps away and half a metre
/// above it. Both sides of a border say the same. A forest without floods and streams is dry everywhere.
#[test]
fn what_is_solid_says_how_dry_it_is() {
    let solid = [Layer::Ground, Layer::Wood, Layer::Stone, Layer::Metal, Layer::Planks];
    let draw = |forest: &Forest, cell: usize, level: usize, parts: &mut Parts| {
        parts.clear(Vec3::ZERO);
        (0..STEPS - 13).for_each(|step| forest.draw(cell, step, level, parts));
    };
    let mut parts = Parts::default();
    let without = Forest::grow(WorldData::small());
    for cell in 0..without.cells.len() {
        draw(&without, cell, 1, &mut parts);
        for layer in solid {
            let is_dry = parts.get(layer).colors.iter().all(|color| color[3] == 255);
            assert!(is_dry, "{layer:?} in cell {cell} of a forest without floods is wet");
        }
    }

    let forest = Forest::grow(WorldData::of_the_game());
    let (land, grid) = (&forest.land, forest.land.grid);
    let mut cells = wet_cells(&forest);
    let around = |cell: &usize| grid.around(grid.cell(*cell), 1);
    cells = cells.iter().flat_map(around).collect();
    cells.sort_unstable();
    cells.dedup();
    let (mut wet, mut dry, mut between) = ([0; 5], [0; 5], 0);
    for level in 0..3 {
        // The ground at the borders of the cells.
        let mut known = BTreeMap::new();
        for cell in &cells {
            draw(&forest, *cell, level, &mut parts);
            for (index, layer) in solid.into_iter().enumerate() {
                let geometry = parts.get(layer);
                for (position, color) in geometry.positions.iter().zip(&geometry.colors) {
                    let (at, alpha) = (Vec3::from(*position), color[3]);
                    let away = land.shore(flat(at));
                    let level = land.water(flat(at)).map_or(f32::MIN, |water| water.level);
                    let base = level.max(land.height(at.x, at.z));
                    let in_mud = land
                        .pools
                        .iter()
                        .any(|pool| pool.center.distance(flat(at)) < 6.0 + pool.radius);
                    if away < 0.0 && !in_mud && at.y < base {
                        assert_eq!(alpha, 0, "{layer:?} in the water at {at} is not wet");
                        wet[index] += 1;
                    }
                    if away > 2.5 || at.y > base + 0.55 {
                        assert_eq!(alpha, 255, "{layer:?} at {at} is wet, {away} m from the water");
                        dry[index] += 1;
                    }
                    between += usize::from((1..255).contains(&alpha));
                    if layer == Layer::Ground {
                        let key = [at.x, at.z].map(|value| (value * 100.0).round() as i32);
                        let before = known.insert(key, alpha).unwrap_or(alpha);
                        assert!(alpha.abs_diff(before) <= 2, "{before} and {alpha} at {at}");
                    }
                }
            }
        }
    }
    println!("ground, wood, stone, metal, planks: {wet:?} wet and {dry:?} dry corners, {between} between");
    assert!(wet[..3].iter().all(|count| *count > 50), "{wet:?}");
    assert!(
        dry[..3].iter().all(|count| *count > 1000) && between > 1000,
        "{dry:?} {between}"
    );
}
