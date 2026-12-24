//! The rules of the forest, proved for the one of the game and for a larger one from other data.

use std::collections::VecDeque;

use glam::{IVec2, Vec2, Vec3, ivec2, vec2, vec3};
use ts_collision::{Capsule, Mover, Nearby, Shape, Solids};
use ts_flora::{Cover, Forest, Layer, Parts, STEPS};
use ts_worldgen::{Place, Role, SeedSpot, WorldData};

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

#[test]
fn the_forest_of_the_game_keeps_its_rules() {
    let forest = Forest::grow(WorldData::of_the_game());
    check_swings(&forest);
    check_spots(&forest);
    check_ways(&forest);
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
        ..WorldData::of_the_game()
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
    let first = fingerprint(&Forest::grow(WorldData::of_the_game()));
    assert_eq!(first, fingerprint(&Forest::grow(WorldData::of_the_game())));
    let other = WorldData {
        seed: 1,
        ..WorldData::of_the_game()
    };
    assert_ne!(first, fingerprint(&Forest::grow(other)));
}

#[test]
fn coarser_levels_cost_less_and_every_mesh_is_whole() {
    let forest = Forest::grow(WorldData::of_the_game());
    let mut parts = Parts::default();
    let mut triangles = [0; 3];
    for cell in 0..forest.cells.len() {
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
    let each = triangles.map(|triangles| triangles / forest.cells.len());
    println!("triangles per cell: {each:?}");
    assert!(each[1] * 10 < each[0] * 7 && each[2] * 10 < each[1] * 7, "{each:?}");
}

#[test]
fn what_is_opaque_is_seen_from_outside() {
    let forest = Forest::grow(WorldData::of_the_game());
    let mut parts = Parts::default();
    for cell in 0..forest.cells.len() {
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

/// The hero stands sixteen metres from where the first level of detail ends. Not a single plant may change there, and all of them
/// throw their own shade.
#[test]
fn plants_are_the_same_at_both_near_levels() {
    let forest = Forest::grow(WorldData::of_the_game());
    let mut plants = 0;
    let [mut near, mut next] = [Parts::default(), Parts::default()];
    for cell in 0..forest.cells.len() {
        for step in 0..STEPS {
            for (level, parts) in [&mut near, &mut next].into_iter().enumerate() {
                parts.clear(Vec3::ZERO);
                forest.draw(cell, step, level, parts);
            }
            let shade = next.cover(Cover::Plants);
            if shade.triangles() == 0 {
                continue;
            }
            plants += shade.triangles();
            let [near, next] = [&near, &next].map(|parts| parts.get(Layer::Foliage));
            assert_eq!((&near.positions, &near.uvs), (&next.positions, &next.uvs));
            assert_eq!((&near.colors, &near.indices), (&next.colors, &next.indices));
            // Those on the branches come after them and throw no shade.
            assert!(next.positions.starts_with(&shade.positions));
            assert!(next.indices.starts_with(&shade.indices));
        }
    }
    assert!(plants > 100 * forest.cells.len(), "{plants} triangles of plants");
}
