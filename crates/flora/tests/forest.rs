//! The rules of the forest, proved for the one of the game, for a small one, and for a larger one from other data.

use std::collections::VecDeque;

use glam::{IVec2, Vec2, Vec3, ivec2, vec2, vec3};
use ts_collision::{Capsule, Mover, Nearby, Shape, Solids};
use ts_flora::{Cover, Forest, Layer, Parts, STEPS};
use ts_worldgen::{Place, Role, SeedSpot, WorldData};

/// The steps that draw the ground, with the water on it.
const GROUND: std::ops::Range<usize> = STEPS - 26..STEPS - 19;

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

/// Distance between an upright line and the surface of a capsule.
fn gap(capsule: &Capsule, low: Vec3, height: f32) -> f32 {
    let (from, to) = (capsule.segment.a, capsule.segment.b);
    let away = |share: f32| {
        let point = from.lerp(to, share);
        point.distance(low.with_y(point.y.clamp(low.y, low.y + height)))
    };
    // The distance to a line is convex, so halving the range finds the nearest point.
    let (mut start, mut end) = (0.0, 1.0);
    for _ in 0..24 {
        let (a, b) = (start + (end - start) / 3.0, end - (end - start) / 3.0);
        if away(a) < away(b) { end = b } else { start = a }
    }
    away(start).min(away(0.0)).min(away(1.0)) - capsule.radius
}

/// Fails if anything solid is closer to the way of a swing than 1.2 m.
fn check_swings(forest: &Forest) {
    let capsules = forest.capsules();
    for swing in &forest.routes.swings {
        let reach = swing.half + 4.0;
        let near: Vec<&Capsule> = capsules
            .iter()
            .filter(|capsule| {
                let bounds = [capsule.segment.a, capsule.segment.b];
                let low = bounds[0].min(bounds[1]) - capsule.radius - reach;
                let high = bounds[0].max(bounds[1]) + capsule.radius + reach;
                (low.x..high.x).contains(&swing.anchor.x) && (low.z..high.z).contains(&swing.anchor.z)
            })
            .collect();
        for step in -20..=20 {
            let along = swing.half * step as f32 / 20.0;
            let hands = swing.anchor.y - (swing.length * swing.length - along * along).sqrt();
            let feet = (swing.anchor + vec3(swing.along.x, 0.0, swing.along.y) * along).with_y(hands - 1.9);
            for capsule in &near {
                let gap = gap(capsule, feet, 1.9);
                assert!(gap >= 1.2, "{gap} m from {feet} on {swing:?} to {capsule:?}");
            }
        }
    }
}

/// Fails if start, altars or seeds are not free.
fn check_spots(forest: &Forest) {
    let land = &forest.land;
    let capsules = forest.capsules();
    let mut spots = Vec::new();
    for (index, site) in land.sites.iter().enumerate() {
        spots.extend([site.altar, site.spot].into_iter().flatten().map(|at| land.on(at)));
        spots.extend(forest.seed(index));
    }
    assert!(
        spots.len() >= land.data.places.len(),
        "every place has something to find"
    );
    for spot in spots {
        assert!(land.shore(flat(spot)) > 1.0, "{spot} is wet");
        for capsule in &capsules {
            let gap = gap(capsule, spot, 1.8);
            assert!(gap > 0.9, "{gap} m from {spot} to {capsule:?}");
        }
    }
}

/// The ways of a hero on foot who starts in one spot.
struct Hike<'a> {
    forest: &'a Forest,
    solids: Solids,
    side: i32,
    /// From where every square was reached.
    from: Vec<Option<IVec2>>,
}

/// Size of the squares in which ways are searched.
const SQUARE: f32 = 0.5;

impl<'a> Hike<'a> {
    fn new(forest: &'a Forest, start: Vec2) -> Self {
        let side = (forest.land.side() / SQUARE) as i32;
        let mut hike = Self {
            forest,
            solids: forest.solids(),
            side,
            from: vec![None; (side * side) as usize],
        };
        let mut is_free: Vec<bool> = (0..side * side)
            .map(|index| {
                let at = hike.middle(ivec2(index % side, index / side));
                forest.land.normal(at.x, at.y).y > 0.72
            })
            .collect();
        for capsule in hike.solids.capsules() {
            let (a, b) = (capsule.segment.a, capsule.segment.b);
            let reach = capsule.radius + 0.55;
            let low = hike.square(flat(a.min(b)) - reach).max(IVec2::ZERO);
            let high = hike.square(flat(a.max(b)) + reach).min(IVec2::splat(side - 1));
            for z in low.y..=high.y {
                for x in low.x..=high.x {
                    let ground = forest.land.on(hike.middle(ivec2(x, z)));
                    if gap(capsule, ground + Vec3::Y * 0.35, 1.45) < 0.5 {
                        is_free[(z * side + x) as usize] = false;
                    }
                }
            }
        }
        let start = hike.square(start);
        let mut next = VecDeque::from([start]);
        let first = hike.index(start);
        hike.from[first] = Some(start);
        while let Some(square) = next.pop_front() {
            for step in [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y] {
                let other = square + step;
                if other.min_element() < 0 || other.max_element() >= side {
                    continue;
                }
                let index = hike.index(other);
                if is_free[index] && hike.from[index].is_none() {
                    hike.from[index] = Some(square);
                    next.push_back(other);
                }
            }
        }
        hike
    }

    fn middle(&self, square: IVec2) -> Vec2 {
        (square.as_vec2() + 0.5) * SQUARE - 0.5 * self.forest.land.side()
    }

    fn square(&self, at: Vec2) -> IVec2 {
        ((at + 0.5 * self.forest.land.side()) / SQUARE).floor().as_ivec2()
    }

    fn index(&self, square: IVec2) -> usize {
        (square.y * self.side + square.x) as usize
    }

    /// Walks to a spot with the body of the hero. Returns how far away he stops.
    fn walk(&self, to: Vec2) -> f32 {
        let mut way = vec![self.square(to)];
        while let Some(before) = self.from[self.index(way[way.len() - 1])] {
            if before == way[way.len() - 1] {
                break;
            }
            way.push(before);
        }
        let mut hero = Mover::at(
            Shape::HERO,
            self.forest.land.on(self.middle(way[way.len() - 1])) + Vec3::Y * 0.1,
        );
        let mut nearby = Nearby::default();
        let mut patience = 0;
        while let Some(next) = way.last() {
            let toward = self.middle(*next) - flat(hero.feet);
            if toward.length() < 0.6 {
                way.pop();
                patience = 0;
                continue;
            }
            patience += 1;
            if patience > 240 {
                break;
            }
            let wish = toward.normalize() * 6.0;
            hero.walk(&self.solids, &mut nearby, vec3(wish.x, 0.0, wish.y));
        }
        flat(hero.feet).distance(to)
    }
}

/// Fails if a place cannot be reached from the start, by vine and on foot.
fn check_ways(forest: &Forest) {
    let (land, routes) = (&forest.land, &forest.routes);
    let start = land.data.start();
    let is_reached = routes.reachable(routes.stop_of(start));
    let spot = land.sites[start].spot.expect("the start is a spot");
    let hike = Hike::new(forest, spot);
    for (index, place) in land.data.places.iter().enumerate() {
        let stop = routes.stop_of(index);
        assert_eq!(routes.stops[stop].place, Some(index));
        assert!(is_reached[stop], "no vines lead to {}", place.name);
        let ladder = routes
            .ladders
            .iter()
            .find(|ladder| ladder.stop == stop)
            .expect("a ladder at every place");
        let foot = flat(ladder.anchor);
        // Whoever stands before the ladder can grab it.
        let left = hike.walk(foot + ladder.out * 0.6);
        assert!(left < 1.0, "{left} m from the ladder of {}", place.name);
        for goal in [land.sites[index].altar, land.sites[index].spot].into_iter().flatten() {
            let left = hike.walk(goal);
            assert!(left < 1.0, "{left} m from {goal} in {}", place.name);
        }
        let Role::Seed(spot) = place.role else {
            continue;
        };
        let seed = forest.seed(index).expect("a seed");
        match spot {
            SeedSpot::Ground => {
                let left = hike.walk(flat(seed));
                assert!(left < 1.0, "{left} m from the seed of {}", place.name);
            }
            // The ladder leads up to it.
            SeedSpot::Platform => assert!(seed.distance(routes.stops[stop].center) < routes.stops[stop].radius),
        }
    }
}

/// Fails if a web hangs where the camera looks at the hero, or where he runs.
fn check_webs(forest: &Forest) {
    /// Height of the eye of the camera above the ground, and a hand more.
    const EYE: f32 = 3.3;
    for [middle, wide, tall] in forest.cells.iter().flat_map(|cell| &cell.webs) {
        for step in -4..=4 {
            let at = *middle + *wide * (0.25 * step as f32);
            let free = at.y - tall.y - forest.land.height(at.x, at.z);
            assert!(free > EYE, "only {free} m below the web at {at}");
        }
    }
}

/// Zones, water, arenas and things that somebody has put down take nothing away from anybody.
#[test]
fn the_forest_of_the_game_keeps_its_rules() {
    let forest = Forest::grow(WorldData::of_the_game());
    assert!(forest.cells.len() > 2500, "{} cells", forest.cells.len());
    check_swings(&forest);
    check_spots(&forest);
    check_ways(&forest);
    check_webs(&forest);
    let webs: usize = forest.cells.iter().map(|cell| cell.webs.len()).sum();
    assert!(webs > 30, "only {webs} webs");
}

#[test]
fn a_small_forest_keeps_the_same_rules() {
    let forest = Forest::grow(WorldData::small());
    check_swings(&forest);
    check_spots(&forest);
    check_ways(&forest);
    check_webs(&forest);
}

/// Where the seeds are planted, nobody may stand in the wood of the great tree, whatever forest grows around it.
#[test]
fn the_spot_of_the_finale_is_free_in_every_forest() {
    let sight = |at: (f32, f32)| Place {
        name: "vista".into(),
        at,
        radius: 18.0,
        role: Role::Sight,
        look: "selva".into(),
    };
    let (small, game) = (WorldData::small(), WorldData::of_the_game());
    let others = (0..24).map(|seed| WorldData { seed, ..small.clone() });
    let with_more = [(-80.0, 84.0), (0.0, 45.0)].map(|at| {
        let mut data = small.clone();
        data.places.push(sight(at));
        data
    });
    // Each of these is six times as large.
    let of_the_game = (0..8).map(|more| WorldData {
        seed: game.seed + more,
        ..game.clone()
    });
    for data in others.chain(with_more).chain(of_the_game) {
        let (seed, side) = (data.seed, data.side);
        let forest = Forest::grow(data);
        check_spots(&forest);
        let heart = forest.routes.stop_of(forest.land.data.heart());
        let ladder = forest
            .routes
            .ladders
            .iter()
            .find(|ladder| ladder.stop == heart)
            .expect("a ladder");
        let foot = ladder.anchor - Vec3::Y * (ladder.length - 0.5);
        let gap = forest
            .capsules()
            .iter()
            .map(|capsule| gap(capsule, foot, 1.0))
            .fold(f32::MAX, f32::min);
        assert!(
            (0.3..1.0).contains(&gap),
            "{gap} m from the ladder of the great tree to the wood, seed {seed}, {side} m"
        );
    }
}

#[test]
fn a_square_kilometre_with_ten_places_keeps_the_same_rules() {
    let place = |name: &str, x: f32, z: f32, role: Role, look: &str| Place {
        name: name.into(),
        at: (x, z),
        radius: 26.0,
        role,
        look: look.into(),
    };
    let data = WorldData {
        seed: 4711,
        side: 1000.0,
        places: vec![
            place("campo", -380.0, 390.0, Role::Start, "villaggio"),
            place("palude", -300.0, 40.0, Role::Seed(SeedSpot::Ground), "fangaia"),
            place("officina", 330.0, 260.0, Role::Seed(SeedSpot::Platform), "cantiere"),
            place("grotta", 60.0, -420.0, Role::Seed(SeedSpot::Ground), "tana"),
            place("madre", 20.0, 20.0, Role::Heart(5.0, 80.0), "ceiba"),
            place("guado", -60.0, 280.0, Role::Sight, "selva"),
            place("radura", 180.0, -150.0, Role::Sight, "villaggio"),
            place("cava", 420.0, -380.0, Role::Sight, "cantiere"),
            place("nido", -400.0, -330.0, Role::Sight, "tana"),
            place("stagno", 400.0, 0.0, Role::Sight, "fangaia"),
        ],
        ..WorldData::of_the_game().bare()
    };
    let forest = Forest::grow(data);
    assert!(forest.cells.len() > 4900, "{} cells", forest.cells.len());
    assert!(
        forest.routes.stops.len() > 100,
        "{} platforms",
        forest.routes.stops.len()
    );
    check_swings(&forest);
    check_spots(&forest);
    check_ways(&forest);
}

#[test]
fn nobody_passes_the_ridge() {
    let forest = Forest::grow(WorldData::of_the_game());
    let solids = forest.solids();
    let mut nearby = Nearby::default();
    for i in 0..48 {
        let out = Vec2::from_angle(std::f32::consts::TAU * i as f32 / 48.0);
        // From the foot of the ridge, running and jumping outwards.
        let at = out * ((0.5 * forest.land.data.side - 22.0) / out.abs().max_element());
        let mut hero = Mover::at(Shape::HERO, forest.land.on(at) + Vec3::Y * 2.0);
        for step in 0..1200 {
            if step % 40 == 0 && hero.ground.is_some() {
                hero.launch(hero.velocity + Vec3::Y * 6.0);
            }
            let aside = 0.5 * (step as f32 / 90.0).sin();
            let wish = (out + out.perp() * aside).normalize() * 6.5;
            hero.walk(&solids, &mut nearby, vec3(wish.x, 0.0, wish.y));
            let away = flat(hero.feet).abs().max_element();
            assert!(away < 0.5 * forest.land.data.side, "{} is on the crest", hero.feet);
        }
    }
}

#[test]
fn the_same_seed_gives_the_same_forest() {
    fn fingerprint(forest: &Forest) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut add = |bits: u64| hash = (hash ^ bits).wrapping_mul(0x0100_0000_01b3);
        for capsule in forest.capsules() {
            let numbers = capsule
                .segment
                .a
                .to_array()
                .into_iter()
                .chain(capsule.segment.b.to_array());
            numbers
                .chain([capsule.radius])
                .for_each(|number| add(u64::from(number.to_bits())));
        }
        let mut parts = Parts::default();
        for cell in (0..forest.cells.len()).step_by(37) {
            for level in 0..3 {
                parts.clear(Vec3::ZERO);
                (0..STEPS).for_each(|step| forest.draw(cell, step, level, &mut parts));
                add(parts.hash());
            }
        }
        hash
    }
    let first = fingerprint(&Forest::grow(WorldData::small()));
    assert_eq!(first, fingerprint(&Forest::grow(WorldData::small())));
    let other = WorldData {
        seed: 1,
        ..WorldData::small()
    };
    assert_ne!(first, fingerprint(&Forest::grow(other)));
}

/// A small forest with all of its cells, and the one of the game with those that have what the other one does not know: water, and things
/// that somebody has put down.
fn scenes() -> [(Forest, Vec<usize>); 2] {
    let small = Forest::grow(WorldData::small());
    let all = (0..small.cells.len()).collect();
    let game = Forest::grow(WorldData::of_the_game());
    let grid = game.land.grid;
    let is_special = |cell: &usize| {
        let at = |place: Vec2| grid.index(grid.cell_at(place)) == Some(*cell);
        let corner = grid.cell_center(grid.cell(*cell)) - 7.0;
        let mut places = (0..15 * 15).map(|i| corner + vec2((i % 15) as f32, (i / 15) as f32));
        game.land.pieces.iter().any(|piece| at(piece.at.into())) || places.any(|at| game.land.water(at).is_some())
    };
    let special: Vec<usize> = (0..game.cells.len()).filter(is_special).collect();
    assert!(special.len() > 150, "{} special cells", special.len());
    [(small, all), (game, special)]
}

#[test]
fn coarser_levels_cost_less_and_every_mesh_is_whole() {
    for (forest, cells) in scenes() {
        check_meshes(&forest, &cells);
    }
}

fn check_meshes(forest: &Forest, cells: &[usize]) {
    let mut parts = Parts::default();
    let mut triangles = [0; 3];
    for cell in cells.iter().copied() {
        for (level, triangles) in triangles.iter_mut().enumerate() {
            parts.clear(Vec3::ZERO);
            for step in 0..STEPS {
                forest.draw(cell, step, level, &mut parts);
            }
            *triangles += parts.triangles();
            for layer in ts_flora::Layer::ALL {
                let geometry = parts.get(layer);
                let count = geometry.positions.len();
                assert!(
                    geometry.normals.len() == count && geometry.uvs.len() == count && geometry.colors.len() == count
                );
                assert!(
                    geometry.indices.iter().all(|index| (*index as usize) < count),
                    "{layer:?} in cell {cell}"
                );
                let is_finite = |values: &[f32]| values.iter().all(|value| value.is_finite());
                assert!(
                    geometry.positions.iter().all(|position| is_finite(position)),
                    "{layer:?} in cell {cell}"
                );
                let is_unit = |normal: &[f32; 3]| (Vec3::from(*normal).length() - 1.0).abs() < 0.01;
                assert!(
                    geometry.normals.iter().all(is_unit),
                    "{layer:?} in cell {cell} at level {level}"
                );
            }
        }
    }
    let each = triangles.map(|triangles| triangles / cells.len());
    println!("triangles per cell: {each:?}");
    assert!(each[1] * 10 < each[0] * 7 && each[2] * 10 < each[1] * 7, "{each:?}");
}

#[test]
fn what_is_opaque_is_seen_from_outside() {
    for (forest, cells) in scenes() {
        check_faces(&forest, &cells);
    }
}

fn check_faces(forest: &Forest, cells: &[usize]) {
    let mut parts = Parts::default();
    for cell in cells.iter().copied() {
        for level in 0..3 {
            parts.clear(Vec3::ZERO);
            for step in 0..STEPS {
                forest.draw(cell, step, level, &mut parts);
            }
            for layer in ts_flora::Layer::ALL {
                if layer == ts_flora::Layer::Foliage {
                    continue;
                }
                let geometry = parts.get(layer);
                let mut wrong = 0;
                for corners in geometry.indices.chunks(3) {
                    let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(geometry.positions[corners[i] as usize]));
                    let lit: Vec3 = corners
                        .iter()
                        .map(|index| Vec3::from(geometry.normals[*index as usize]))
                        .sum();
                    let face = (b - a).cross(c - a).normalize_or_zero();
                    // The skirts below the ground are upright, but lit like the ground.
                    let is_skirt = layer == ts_flora::Layer::Ground && face.y.abs() < 0.01;
                    wrong += usize::from(!is_skirt && face.dot(lit.normalize_or_zero()) < -0.2);
                }
                let all = geometry.triangles();
                // Coarse stones have a few dents.
                assert!(
                    wrong * 10 <= all,
                    "{wrong} of {all} faces of {layer:?} in cell {cell} at level {level}"
                );
            }
        }
    }
}

/// A tree has leaves of one kind, on shoots that grow out of its wood, and sky between them.
#[test]
fn leaves_grow_on_the_branches_and_are_of_one_kind() {
    let forest = Forest::grow(WorldData::small());
    let mut trees = 0;
    for tree in forest
        .cells
        .iter()
        .flat_map(|cell| &cell.trees)
        .filter(|tree| !tree.twigs.is_empty())
    {
        trees += 1;
        for twig in &tree.twigs {
            let trunk = (0..=80).map(|i| tree.point(i as f32 / 80.0));
            let branches = tree
                .branches
                .iter()
                .flat_map(|branch| (0..=40).map(|i| branch.point(i as f32 / 40.0)));
            let away = trunk
                .chain(branches)
                .map(|wood| wood.distance(twig.from))
                .fold(f32::MAX, f32::min);
            assert!(away < 0.6, "a shoot of {:.1} m in the air at {:.1}", away, twig.from);
        }
        // Nowhere do so many shoots begin in one spot that they look like a ball.
        for twig in &tree.twigs {
            let near = tree
                .twigs
                .iter()
                .filter(|other| other.from.distance(twig.from) < 0.4 * twig.way.length());
            assert!(near.count() <= 9, "a ball of leaves at {:.1}", twig.from);
        }
        let look = forest.land.look(vec2(tree.foot.x, tree.foot.z));
        assert!(look.twigs.contains(&tree.leaf), "{:?} does not grow here", tree.leaf);
    }
    assert!(trees > 600, "{trees} trees with leaves");
}

/// Whoever walks straight on slides past a tree. Only who walks at its middle is stopped, and nobody is caught between two roots.
/// The great tree is different: between its roots are rooms.
#[test]
fn nobody_is_caught_between_the_roots_of_a_tree() {
    let forest = Forest::grow(WorldData::of_the_game());
    let solids = forest.solids();
    let mut nearby = Nearby::default();
    let mut caught = Vec::new();
    // Behind the foot of the ridge the slope stops everybody, with or without trees.
    let is_inside = |tree: &&ts_flora::Tree| forest.land.outside(flat(tree.foot)) < -3.0;
    let trees = forest.cells.iter().flat_map(|cell| &cell.trees).filter(is_inside);
    let mut runs = 0;
    for tree in trees.filter(|tree| tree.is_giant() && !tree.is_walled).step_by(17) {
        for i in 0..12 {
            let way = Vec2::from_angle(std::f32::consts::TAU * i as f32 / 12.0);
            for aside in [-0.75, -0.4, 0.4, 0.75] {
                let from = flat(tree.foot) - way * (tree.radius + 2.6) + way.perp() * (aside * tree.radius);
                let mut hero = Mover::at(Shape::HERO, forest.land.on(from) + Vec3::Y * 0.05);
                let (mut still, mut before) = (0, hero.feet);
                for _ in 0..150 {
                    hero.walk(&solids, &mut nearby, vec3(way.x, 0.0, way.y) * 6.0);
                    still = if hero.feet.distance(before) < 0.006 {
                        still + 1
                    } else {
                        0
                    };
                    before = hero.feet;
                }
                runs += 1;
                let offset = flat(hero.feet) - flat(tree.foot);
                let at_the_trunk = offset.length() < tree.radius + 1.2;
                if still > 40 && at_the_trunk && offset.dot(way) < 0.0 {
                    caught.push(format!("{:.1} towards {way:.2}, {aside} beside the middle", hero.feet));
                }
            }
        }
    }
    assert!(
        caught.is_empty(),
        "caught in {} of {runs} runs:\n{}",
        caught.len(),
        caught.join("\n")
    );
}

/// Feet stand on the ground, so the stones of an altar must not lie higher.
#[test]
fn the_floor_of_an_altar_carries_the_feet() {
    let forest = Forest::grow(WorldData::of_the_game());
    let mut parts = Parts::default();
    for (index, cell) in forest.cells.iter().enumerate() {
        for altar in &cell.altars {
            for level in 0..3 {
                parts.clear(Vec3::ZERO);
                (0..STEPS).for_each(|step| forest.draw(index, step, level, &mut parts));
                let stone = parts.get(Layer::Stone);
                let floor = stone.positions.iter().zip(&stone.normals).filter(|(place, normal)| {
                    let place = Vec3::from(**place);
                    normal[1] > 0.99 && flat(place).distance(flat(*altar)) < 1.7 && (place.y - altar.y).abs() < 0.4
                });
                let mut seen = 0;
                for (place, _) in floor {
                    let above = place[1] - forest.land.height(place[0], place[2]);
                    assert!((0.0..0.025).contains(&above), "{above} m above the ground at {place:?}");
                    seen += 1;
                }
                assert!(seen > 20, "no floor at {altar}");
            }
        }
    }
}

/// From below nobody sees the sky through a platform, and its joints are not wide enough to flicker.
#[test]
fn platforms_are_closed_from_below() {
    let forest = Forest::grow(WorldData::small());
    let mut parts = Parts::default();
    for (index, cell) in forest.cells.iter().enumerate() {
        for stop in cell.stops.iter().map(|stop| forest.routes.stops[*stop]) {
            let ladder = forest.routes.ladders.iter().find(|ladder| {
                flat(ladder.anchor).distance(flat(stop.center)) < stop.radius
                    && (ladder.anchor.y - stop.center.y).abs() < 4.0
            });
            for level in 0..2 {
                parts.clear(Vec3::ZERO);
                (0..STEPS).for_each(|step| forest.draw(index, step, level, &mut parts));
                let planks = parts.get(Layer::Planks);
                let corner = |index: u32| Vec3::from(planks.positions[index as usize]);
                // Faces that are seen from below, close under the feet.
                let faces: Vec<[Vec2; 3]> = planks
                    .indices
                    .chunks(3)
                    .map(|face| [corner(face[0]), corner(face[1]), corner(face[2])])
                    .filter(|[a, b, c]| {
                        (b - a).cross(c - a).y < -1e-5 && [a, b, c].iter().all(|at| (at.y - stop.center.y).abs() < 0.12)
                    })
                    .map(|face| face.map(flat))
                    .collect();
                for i in 0..720 {
                    let away = stop.trunk + (stop.radius - 0.12 - stop.trunk) * ((i * 7 % 60) as f32 / 60.0);
                    let at = flat(stop.center) + Vec2::from_angle(std::f32::consts::TAU * i as f32 / 720.0) * away;
                    if ladder.is_some_and(|ladder| flat(ladder.anchor).distance(at) < 0.9) {
                        continue;
                    }
                    assert!(
                        is_covered(&faces, at),
                        "sky through the platform at {at} at level {level}"
                    );
                }
            }
        }
    }
}

/// Whether one of these triangles lies over a point, both seen from above.
fn is_covered(faces: &[[Vec2; 3]], at: Vec2) -> bool {
    faces.iter().any(|[a, b, c]| {
        let side = |from: Vec2, to: Vec2| (to - from).perp_dot(at - from);
        let sides = [side(*a, *b), side(*b, *c), side(*c, *a)];
        sides.iter().all(|side| *side <= 1e-4) || sides.iter().all(|side| *side >= -1e-4)
    })
}

/// A gap between two boards breaks up into black dots from a few metres away. The joints belong to the picture, where they blend with
/// distance, and nobody may see the floor change while he comes closer.
#[test]
fn the_boards_of_a_platform_lie_close_together_and_stay_the_same() {
    let forest = Forest::grow(WorldData::small());
    let mut parts = Parts::default();
    let mut floors = 0;
    for (index, cell) in forest.cells.iter().enumerate() {
        for stop in cell.stops.iter().map(|stop| forest.routes.stops[*stop]) {
            let center = flat(stop.center);
            // What the hero walks on: places, places in the picture and colours.
            let [near, next] = [0, 1].map(|level| {
                parts.clear(Vec3::ZERO);
                (0..STEPS).for_each(|step| forest.draw(index, step, level, &mut parts));
                let planks = parts.get(Layer::Planks);
                let is_floor = |corner: &u32| {
                    let place = Vec3::from(planks.positions[*corner as usize]);
                    planks.normals[*corner as usize][1] > 0.99
                        && (place.y - stop.center.y).abs() < 1e-3
                        && flat(place).distance(center) < stop.radius + 0.3
                };
                let faces = planks.indices.chunks(3).filter(|face| face.iter().all(is_floor));
                faces
                    .flatten()
                    .map(|corner| *corner as usize)
                    .map(|corner| (planks.positions[corner], planks.uvs[corner], planks.colors[corner]))
                    .collect::<Vec<_>>()
            });
            assert!(near == next, "the floor at {} changes with the distance", stop.center);
            let faces: Vec<[Vec2; 3]> = near
                .chunks(3)
                .map(|face| [0, 1, 2].map(|corner| flat(face[corner].0.into())))
                .collect();
            let ladder =
                forest.routes.ladders.iter().map(|ladder| ladder.anchor).find(|anchor| {
                    flat(*anchor).distance(center) < stop.radius && (anchor.y - stop.center.y).abs() < 4.0
                });
            for share in [0.1, 0.5, 0.9] {
                let away = stop.trunk + (stop.radius - 0.12 - stop.trunk) * share;
                // Every four millimetres.
                let places = (std::f32::consts::TAU * away / 0.004) as usize;
                for i in 0..places {
                    let at = center + Vec2::from_angle(std::f32::consts::TAU * i as f32 / places as f32) * away;
                    if ladder.is_none_or(|ladder| flat(ladder).distance(at) > 0.9) {
                        assert!(
                            is_covered(&faces, at),
                            "a gap in the floor at {at}, {away} m from the middle"
                        );
                    }
                }
            }
            floors += 1;
        }
    }
    assert!(floors > 20, "{floors} platforms");
}

/// While somebody runs through the forest, no step may take so long that a frame waits for it.
#[test]
fn no_step_of_drawing_is_much_larger_than_the_others() {
    for (forest, cells) in scenes() {
        check_steps(&forest, &cells);
    }
}

fn check_steps(forest: &Forest, cells: &[usize]) {
    let mut parts = Parts::default();
    let mut largest = (0, 0, 0, 0);
    for cell in cells.iter().copied() {
        for level in 0..2 {
            for step in 0..STEPS {
                parts.clear(Vec3::ZERO);
                forest.draw(cell, step, level, &mut parts);
                let covers: usize = Cover::ALL.map(|cover| parts.cover(cover).positions.len()).iter().sum();
                let corners = Layer::ALL
                    .map(|layer| parts.get(layer).positions.len())
                    .iter()
                    .sum::<usize>()
                    + covers;
                largest = largest.max((corners, cell, level, step));
            }
        }
    }
    let (corners, cell, level, step) = largest;
    assert!(
        corners < 5000,
        "{corners} corners in cell {cell} at level {level} in step {step}"
    );
}

/// From how long a step took elsewhere the game tells whether it still fits into a frame. For that the amount of work has to be known, also
/// for the great tree, which has six times as many corners as the others.
#[test]
fn the_amount_of_a_step_is_known_before_it_is_drawn() {
    for (forest, cells) in scenes() {
        check_amounts(&forest, &cells);
    }
}

fn check_amounts(forest: &Forest, cells: &[usize]) {
    let mut parts = Parts::default();
    for (step, level) in (0..STEPS).flat_map(|step| (0..3).map(move |level| (step, level))) {
        let (mut all, mut most, mut count) = (0.0, (0.0, 0), 0);
        for cell in cells.iter().copied() {
            parts.clear(Vec3::ZERO);
            forest.draw(cell, step, level, &mut parts);
            let layers = Layer::ALL.iter().map(|layer| parts.get(*layer));
            let corners: usize = layers
                .chain(Cover::ALL.iter().map(|cover| parts.cover(*cover)))
                .map(|geometry| geometry.positions.len())
                .sum();
            let amount = forest.amount(cell, step, level);
            assert!(
                amount > 0 || corners == 0,
                "{corners} corners from nothing in cell {cell} in step {step}"
            );
            if corners > 0 {
                let each = corners as f32 / amount as f32;
                all += each;
                count += 1;
                if each > most.0 {
                    most = (each, cell);
                }
            }
        }
        let mean = all / count.max(1) as f32;
        println!(
            "step {step}, level {level}: {count} cells, {mean:.1} corners for each on average, {most:.1?} at most"
        );
        // Of branches and shoots there are most.
        if (1..8).contains(&step) {
            assert_eq!(most.0, 1.0, "corners of the branches in step {step} at level {level}");
        } else if GROUND.contains(&step) || step >= STEPS - 12 {
            assert!(
                most.0 <= 2.5 * mean,
                "{most:?} in step {step} at level {level}, on average {mean}"
            );
        }
    }
}

/// The hero stands sixteen metres from where the first level of detail ends. Not a single plant may change there, and all of them
/// throw their own shade.
#[test]
fn plants_are_the_same_at_both_near_levels() {
    let forest = Forest::grow(WorldData::small());
    let mut plants = 0;
    let [mut near, mut next] = [Parts::default(), Parts::default()];
    // Steps that draw leaves without shade, and whether they are the same in every cell.
    let mut leaves = [None::<bool>; STEPS];
    for cell in 0..forest.cells.len() {
        for (step, leaves) in leaves.iter_mut().enumerate() {
            for (level, parts) in [&mut near, &mut next].into_iter().enumerate() {
                parts.clear(Vec3::ZERO);
                forest.draw(cell, step, level, parts);
            }
            let shade = next.cover(Cover::Plants);
            let [near, next] = [&near, &next].map(|parts| parts.get(Layer::Foliage));
            let is_same = (&near.positions, &near.uvs, &near.colors, &near.indices)
                == (&next.positions, &next.uvs, &next.colors, &next.indices);
            if near.triangles() + next.triangles() > 0 && shade.triangles() == 0 {
                *leaves = Some(is_same && *leaves != Some(false));
            }
            if shade.triangles() > 0 {
                assert!(is_same);
                plants += shade.triangles();
                assert_eq!((&next.positions, &next.indices), (&shade.positions, &shade.indices));
            }
        }
    }
    assert!(plants > 100 * forest.cells.len(), "{plants} triangles of plants");
    let same = leaves.iter().filter(|is_same| **is_same == Some(true)).count();
    assert_eq!(same, 2, "what grows on the trees, and on the platforms: {leaves:?}");
}
