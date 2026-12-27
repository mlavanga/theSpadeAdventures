//! The forest of the game with its zones, waters and arenas: where one has to stand it is dry and level, nobody drowns, and no stream runs
//! uphill.

use std::collections::BTreeSet;
use std::time::Instant;

use glam::{Vec2, vec2};
use ts_worldgen::{Flood, Kind, Land, Place, Role, WorldData, Zone};

/// The map, and the same one on eleven other grounds: a seed is chosen for its trees, and whoever does that shall not have to care for the
/// water.
fn lands() -> impl Iterator<Item = Land> {
    let data = WorldData::of_the_game();
    (0..12).map(move |more| {
        Land::new(WorldData {
            seed: data.seed + more,
            ..data.clone()
        })
    })
}

/// Places in a square, so many metres apart.
fn square(center: Vec2, half: f32, apart: f32) -> impl Iterator<Item = Vec2> + Clone {
    let steps = (half / apart) as i32;
    (-steps..=steps).flat_map(move |z| (-steps..=steps).map(move |x| center + vec2(x as f32, z as f32) * apart))
}

fn disc(center: Vec2, radius: f32) -> impl Iterator<Item = Vec2> + Clone {
    square(center, radius, 0.5).filter(move |at| at.distance(center) <= radius)
}

/// In every triangle of the ground one place.
fn triangles(land: &Land) -> impl Iterator<Item = Vec2> {
    let corners = square(Vec2::ZERO, 0.5 * land.side() - 1.0, 1.0);
    corners.flat_map(|corner| [corner + 0.3, corner + 0.7])
}

/// Where somebody has to stand, and how much room he needs there.
fn spots(land: &Land) -> Vec<(String, Vec2, f32)> {
    let sites = land.sites.iter().zip(&land.data.places);
    let spots = sites.flat_map(|(site, place)| {
        let spot = match place.role {
            Role::Start => 10.0,
            Role::Arena => Place::ARENA,
            _ => 2.0,
        };
        [
            ("altar", site.altar, 2.0),
            ("seed", site.seed, 2.0),
            ("spot", site.spot, spot),
        ]
        .map(|(what, at, room)| (format!("{what} of {:?} {}", place.role, place.name), at, room))
    });
    spots.filter_map(|(what, at, room)| Some((what, at?, room))).collect()
}

#[test]
fn seeds_altars_and_arenas_are_dry_and_level() {
    let (mut uneven, mut asked) = (0.0f32, 0);
    for land in lands() {
        let seed = land.data.seed;
        let spots = spots(&land);
        assert_eq!(
            spots.len(),
            16 + 2 + 5,
            "altars, seeds on the ground, and the middles of start, heart and arenas"
        );
        for (what, center, room) in spots {
            let heights = disc(center, room).map(|at| land.height(at.x, at.y));
            let (low, high) = heights.fold((f32::MAX, f32::MIN), |(low, high), height| {
                (low.min(height), high.max(height))
            });
            uneven = uneven.max(high - low);
            assert!(
                high - low < 0.1,
                "{what} is uneven by {} m with seed {seed}",
                high - low
            );
            for at in disc(center, room) {
                let water = land.water(at);
                assert!(
                    water.is_none_or(|water| water.depth < -0.2),
                    "{what} is wet with seed {seed}: {water:?}"
                );
                assert!(
                    land.shore(at) > 0.8,
                    "{what} is {} m from the shore with seed {seed}",
                    land.shore(at)
                );
                asked += 1;
            }
        }
    }
    println!("{asked} places, at most {uneven:.3} m uneven");
}

/// Only the trees of two sights stand in the water, and nothing else grows in the bed of a stream.
#[test]
fn no_stream_runs_into_a_trunk() {
    for land in lands() {
        let seed = land.data.seed;
        let places = land.sites.iter().zip(&land.data.places);
        let (wet, dry): (Vec<_>, Vec<_>) = places.partition(|(site, _)| land.shore(site.stop) < 3.0);
        assert!(
            dry.iter()
                .all(|(site, _)| land.water(site.stop).is_none_or(|water| water.depth < 0.0))
        );
        let names: Vec<&str> = wet.iter().map(|(_, place)| place.name.as_str()).collect();
        assert_eq!(names, ["luogo-ninfee", "luogo-sommerso"], "with seed {seed}");
        for (site, _) in wet {
            let water = land.water(site.stop).unwrap();
            assert!(
                water.depth > 0.25 && water.flow == Vec2::ZERO,
                "{water:?} with seed {seed}"
            );
        }
        for at in square(Vec2::ZERO, 0.5 * land.side() - 1.0, 1.0) {
            let is_middle = land
                .water(at)
                .is_some_and(|water| water.flow.length() > 0.3 && water.depth > 0.3);
            assert!(
                !is_middle || land.room(at) < 0.4,
                "something could grow in the stream at {at} with seed {seed}"
            );
        }
    }
}

#[test]
fn nobody_drowns_and_every_flood_has_its_islands() {
    for land in lands() {
        let seed = land.data.seed;
        let mut deepest = 0.0f32;
        // Between the samples of the ground nothing is deeper than at them.
        for at in square(Vec2::ZERO, 0.5 * land.side(), 1.0) {
            deepest = land.water(at).map_or(deepest, |water| deepest.max(water.depth));
        }
        assert!(
            (0.8..=WorldData::DEEPEST).contains(&deepest),
            "{deepest} m with seed {seed}"
        );
        for flood in &land.data.floods {
            // Without the slope at its rim.
            let inside = disc(flood.at.into(), (flood.radius - 20.0).max(0.5 * flood.radius));
            let depths = inside.map(|at| land.water(at).map_or(-1.0, |water| water.depth));
            let mut depths: Vec<f32> = depths.collect();
            depths.sort_by(f32::total_cmp);
            let dry = depths.iter().filter(|depth| **depth <= 0.0).count() as f32 / depths.len() as f32;
            let deep = depths[depths.len() * 97 / 100];
            println!(
                "seed {seed}, flood at {:?}: {:.0} % dry, {deep:.2} m deep",
                flood.at,
                100.0 * dry
            );
            assert!(
                deep > 0.85 * flood.deepest && deep <= flood.deepest + 0.01,
                "{deep} m with seed {seed}"
            );
            // One place with a seed needs more dry ground than the data ask for.
            let most = if flood.islands > 0.0 { flood.islands + 0.25 } else { 0.0 };
            assert!(
                (flood.islands - 0.1..=most).contains(&dry),
                "{dry} of it is dry with seed {seed}"
            );
        }
    }
}

#[test]
fn a_stream_never_runs_uphill_and_arrives_in_its_flood() {
    for land in lands() {
        let seed = land.data.seed;
        let samples = || square(Vec2::ZERO, 0.5 * land.side() - 2.0, 1.0);
        let mut runs = 0;
        for at in samples() {
            let Some(water) = land.water(at).filter(|water| water.flow.length() > 0.02) else {
                continue;
            };
            let below = land.water(at + water.flow.normalize());
            assert!(
                below.is_none_or(|below| below.level <= water.level + 1e-4),
                "uphill at {at} with seed {seed}: {water:?}, then {below:?}"
            );
            assert!(water.flow.length() < 1.5, "nobody could stand in {water:?}");
            runs += usize::from(water.depth > 0.0);
        }
        assert!(runs > 500, "{runs} m² of running water");
        for course in &land.data.streams {
            // Whoever wades from its spring from metre to metre comes to the open water of the flood without leaving the water.
            let is_wet = |at: Vec2| land.water(at).is_some_and(|water| water.depth > 0.25);
            let spring = Vec2::from(course.points[0]).round();
            let level = |at: Vec2| land.water(at).map(|water| water.level);
            let (mut seen, mut next) = (BTreeSet::new(), vec![spring.as_ivec2().to_array()]);
            while let Some(at) = next.pop() {
                let [x, z] = at;
                if is_wet(vec2(x as f32, z as f32)) && seen.insert(at) {
                    next.extend([[x + 1, z], [x - 1, z], [x, z + 1], [x, z - 1]]);
                }
            }
            let flood = land.data.floods.iter().find(|flood| {
                let center = Vec2::from(flood.at);
                let is_open = |[x, z]: &[i32; 2]| center.distance(vec2(*x as f32, *z as f32)) < flood.radius - 20.0;
                seen.iter().any(is_open)
            });
            assert!(
                flood.is_some(),
                "with seed {seed} the stream ends after {} m²",
                seen.len()
            );
            let end = seen.iter().filter_map(|[x, z]| level(vec2(*x as f32, *z as f32)));
            let fall = level(spring).unwrap() - end.fold(f32::MAX, f32::min);
            println!("seed {seed}: it falls by {fall:.2} m");
            assert!((0.3..12.0).contains(&fall), "it falls by {fall} m with seed {seed}");
        }
    }
}

/// Whoever draws the water needs a level until it has gone into its banks. Otherwise one would see its edge hang in the air.
#[test]
fn the_surface_ends_inside_of_its_banks() {
    for land in lands() {
        let mut wet = 0;
        for at in triangles(&land) {
            let Some(water) = land.water(at).filter(|water| water.depth > 0.0) else {
                continue;
            };
            wet += 1;
            let ground = land.height(at.x, at.y);
            assert!(
                (water.level - water.depth - ground).abs() < 1e-3,
                "{water:?} above {ground} at {at}"
            );
            assert!(water.shore <= 0.0 && land.shore(at) <= 0.0, "{water:?} at {at}");
            for aside in [vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0), vec2(0.0, -1.0)] {
                let beside = land.water(at + aside);
                assert!(
                    beside.is_some(),
                    "with seed {} it ends in the air at {at}",
                    land.data.seed
                );
                let step = beside.map_or(0.0, |beside| (beside.level - water.level).abs());
                assert!(step < 0.15, "a step of {step} m at {at} with seed {}", land.data.seed);
            }
        }
        assert!(wet > 20_000, "{} m² of water", wet / 2);
    }
}

/// The banks of a pond that is only a few steps wide are so steep that the ground rises out of the water between two samples.
#[test]
fn a_small_pond_ends_inside_of_its_banks_too() {
    for seed in 0..6 {
        let ponds = (0..24).map(|index| Flood {
            at: ((index % 6) as f32 * 40.0 - 100.0, (index / 6) as f32 * 40.0 - 30.0),
            radius: 3.0 + 0.5 * index as f32,
            deepest: 0.2 + 0.03 * index as f32,
            islands: 0.0,
        });
        let small = WorldData::small();
        let land = Land::new(WorldData {
            seed,
            side: 400.0,
            floods: ponds.collect(),
            places: small
                .places
                .iter()
                .map(|place| Place {
                    at: (place.at.0, place.at.1 - 100.0),
                    ..place.clone()
                })
                .collect(),
            ..small
        });
        for flood in &land.data.floods {
            let mut wet = 0;
            for at in square(flood.at.into(), flood.radius + 4.0, 0.25) {
                if land.water(at).is_none_or(|water| water.depth <= 0.0) {
                    continue;
                }
                wet += 1;
                for aside in [vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0), vec2(0.0, -1.0)] {
                    assert!(
                        land.water(at + aside).is_some(),
                        "the pond of {} m ends in the air at {at} with seed {seed}",
                        flood.radius
                    );
                }
            }
            assert!(wet > 16, "a pond of {} m has no water with seed {seed}", flood.radius);
        }
    }
}

/// Somebody who runs along its shore sees headlands and bays, and nowhere is it far from round: all of the seed's place is dry.
#[test]
fn the_island_of_the_first_seed_is_no_circle() {
    for land in lands() {
        let island = land
            .data
            .places
            .iter()
            .find(|place| place.name == "luogo-isola")
            .unwrap();
        let shore: Vec<f32> = (0..72)
            .map(|step| {
                let way = Vec2::from_angle(std::f32::consts::TAU * step as f32 / 72.0);
                let is_wet = |away: &f32| {
                    let water = land.water(island.center() + way * *away);
                    water.is_some_and(|water| water.depth > 0.0)
                };
                let steps = (0..200).map(|step| 0.25 * step as f32);
                steps.clone().find(is_wet).unwrap_or(50.0)
            })
            .collect();
        let least = shore.iter().copied().fold(f32::MAX, f32::min);
        let mean = shore.iter().sum::<f32>() / shore.len() as f32;
        let strays = shore.iter().map(|away| (away - mean).abs()).sum::<f32>() / shore.len() as f32;
        println!(
            "seed {}: {least} m at least, {mean:.1} m on average, {strays:.1} m beside that",
            land.data.seed
        );
        assert!(
            least > island.radius,
            "wet {least} m from the middle with seed {}",
            land.data.seed
        );
        assert!(
            strays > 1.2 && mean < 45.0,
            "{strays} m, {mean} m with seed {}",
            land.data.seed
        );
    }
}

/// Everything solid is wet in the water and beside it, and dry a few steps away or half a metre above it.
#[test]
fn only_what_is_close_to_the_water_is_wet() {
    for land in lands().take(3) {
        let (mut wet, mut dry, mut between) = (0, 0, 0);
        for at in triangles(&land) {
            let ground = land.on(at);
            let level = land.water(at).map_or(f32::MIN, |water| water.level);
            let (base, away) = (ground.y.max(level), land.shore(at));
            let share = land.dryness(ground);
            assert!((0.0..=1.0).contains(&share));
            assert_eq!(
                land.dryness(ground.with_y(base + 0.51)),
                1.0,
                "half a metre above the water at {at}"
            );
            // The pools of mud have a shore as well.
            let is_mud = land
                .pools
                .iter()
                .any(|pool| pool.center.distance(at) < pool.radius + 4.0);
            if land.water(at).is_some_and(|water| water.depth > 0.0) {
                assert_eq!(
                    (share, land.dryness(ground.with_y(base))),
                    (0.0, 0.0),
                    "in the water at {at}"
                );
                wet += 1;
            } else if away > 2.2 {
                assert_eq!(share, 1.0, "{away} m from the water at {at}");
                dry += 1;
            } else if !is_mud {
                between += usize::from(share > 0.0 && share < 1.0);
            }
            if away < 3.0 {
                // It never jumps.
                let near = land.dryness(land.on(at + vec2(0.01, 0.01)));
                assert!((near - share).abs() < 0.05, "from {share} to {near} at {at}");
            }
        }
        assert!(
            wet > 20_000 && dry > 500_000 && between > 2_000,
            "{wet} {dry} {between}"
        );
    }
}

/// Every block knows only what is near it. If it had forgotten something, the answers would jump where one block ends.
#[test]
fn no_answer_jumps_at_the_border_of_a_block() {
    for land in lands().take(3) {
        let half = 0.5 * land.side() - 1.0;
        let borders = (1..land.grid.blocks).map(|block| block as f32 * ts_worldgen::BLOCK - 0.5 * land.side());
        for border in borders {
            for step in 0..(4.0 * half) as usize {
                let along = 0.5 * step as f32 - half;
                for [here, there] in [
                    [vec2(border - 0.002, along), vec2(border + 0.002, along)],
                    [vec2(along, border - 0.002), vec2(along, border + 0.002)],
                ] {
                    let jump = |of: &dyn Fn(Vec2) -> f32| (of(here) - of(there)).abs();
                    assert!(jump(&|at| land.height(at.x, at.y)) < 0.02, "the ground at {here}");
                    assert!(jump(&|at| land.room(at).min(8.0)) < 0.02, "the room at {here}");
                    assert!(jump(&|at| land.shore(at).min(4.0)) < 0.02, "the shore at {here}");
                    let light = |at: Vec2| land.blend(at, |look| glam::Vec3::splat(look.light)).x;
                    assert!(jump(&light) < 0.01, "the light at {here}");
                    match [land.water(here), land.water(there)] {
                        [Some(here), Some(there)] => {
                            let levels = (here.level - there.level).abs();
                            assert!(
                                levels < 0.01 && here.flow.distance(there.flow) < 0.05,
                                "{here:?}, {there:?}"
                            );
                        }
                        // The surface ends in its bank.
                        [one, other] => assert!(
                            one.or(other).is_none_or(|water| water.depth < 0.0),
                            "the water at {here}"
                        ),
                    }
                }
            }
        }
    }
}

#[test]
fn zones_lie_under_their_places_and_wild_forest_between_them() {
    let land = Land::new(WorldData::of_the_game());
    let data = &land.data;
    let is = |at: Vec2, look: &str| std::ptr::eq(land.look(at), data.look(look));
    for place in &data.places {
        assert!(is(place.center(), &place.look), "{} has another look", place.name);
    }
    let away = |at: Vec2| {
        let places = data
            .places
            .iter()
            .map(|place| place.center().distance(at) - place.radius);
        places.fold(f32::MAX, f32::min)
    };
    let (mut inside, mut wild) = (0, 0);
    for at in square(Vec2::ZERO, 0.5 * data.side, 4.0).filter(|at| away(*at) > 9.0 && land.outside(*at) < -9.0) {
        let border = |zone: &Zone| zone.center().distance(at) - zone.radius;
        let nearest = data
            .zones
            .iter()
            .min_by(|a, b| border(a).total_cmp(&border(b)))
            .unwrap();
        if border(nearest) < -26.0 {
            assert!(is(at, &nearest.look), "{at} does not look like {}", nearest.name);
            inside += 1;
        } else if border(nearest) > 26.0 {
            assert!(is(at, &data.wild), "{at} is not wild");
            wild += 1;
        }
    }
    assert!(inside > 2000 && wild > 4000, "{inside} in zones, {wild} between them");
}

#[test]
fn nobody_waits_long_for_an_altar() {
    let land = Land::new(WorldData::of_the_game());
    let altars: Vec<Vec2> = land.sites.iter().filter_map(|site| site.altar).collect();
    let nearest = |at: Vec2| altars.iter().map(|altar| altar.distance(at)).fold(f32::MAX, f32::min);
    assert_eq!(altars.len(), 16);
    for at in square(Vec2::ZERO, 0.5 * land.side(), 5.0).filter(|at| land.outside(*at) < 0.0) {
        assert!(nearest(at) <= 180.0, "from {at} it is {} m", nearest(at));
    }
    for place in &land.data.places {
        if matches!(place.role, Role::Seed(_) | Role::Arena) {
            assert!(
                nearest(place.center()) <= 45.0,
                "{} m from {}",
                nearest(place.center()),
                place.name
            );
        }
    }
}

#[test]
fn an_arena_holds_nothing_but_five_pillars() {
    let land = Land::new(WorldData::of_the_game());
    let heart = land.data.places[land.data.heart()].center();
    let arenas: Vec<Vec2> = land.arenas().collect();
    assert_eq!(arenas.len(), 3);
    for (place, site) in land
        .data
        .places
        .iter()
        .zip(&land.sites)
        .filter(|(place, _)| place.role == Role::Arena)
    {
        let center = place.center();
        assert!(arenas.contains(&center) && place.reach() == 18.0);
        for (spot, away) in [(Some(site.stop), 28.0), (site.altar, 40.0)] {
            let spot = spot.unwrap();
            assert!((spot.distance(center) - away).abs() < 0.01, "{}", place.name);
            assert!(
                spot.distance(heart) < center.distance(heart),
                "it lies behind {}",
                place.name
            );
        }
        assert!(
            land.pools
                .iter()
                .all(|pool| pool.center.distance(center) > pool.radius + 22.0)
        );
        assert!(disc(center, 17.0).all(|at| land.room(at) < -0.9), "trees keep away");
        let inside = land
            .pieces
            .iter()
            .filter(|piece| center.distance(piece.at.into()) < Place::ARENA);
        let pillars: Vec<Vec2> = inside
            .inspect(|piece| assert_eq!(piece.kind, Kind::Pillar))
            .map(|piece| piece.at.into())
            .collect();
        assert_eq!(pillars.len(), 5, "{}", place.name);
        for (index, pillar) in pillars.iter().enumerate() {
            assert!((pillar.distance(center) - 10.0).abs() < 0.01);
            assert!(pillars[..index].iter().all(|other| other.distance(*pillar) > 11.0));
            // The way from the platform into the circle is free.
            let way = (site.stop - center).normalize();
            assert!((*pillar - center).dot(way) < 0.0 || (*pillar - center).perp_dot(way).abs() > 5.0);
        }
        let seeds = land
            .data
            .places
            .iter()
            .filter(|other| matches!(other.role, Role::Seed(_)));
        let nearest = seeds
            .map(|seed| seed.center().distance(center))
            .fold(f32::MAX, f32::min);
        assert!(
            nearest > 90.0,
            "the guards of the seed would come to {}, {nearest} m away",
            place.name
        );
    }
    let pillar = land.pieces.iter().find(|piece| piece.kind == Kind::Pillar).unwrap();
    assert_eq!(land.data.sizes[&Kind::Pillar].of(pillar), (0.7, 5.5));
}

#[test]
fn what_was_put_down_by_hand_blocks_nothing() {
    let land = Land::new(WorldData::of_the_game());
    let given: usize = land.data.pieces.values().map(Vec::len).sum();
    assert_eq!(land.pieces.len(), given + 15);
    let mut in_water = 0;
    for piece in &land.pieces {
        let at = Vec2::from(piece.at);
        let place = land
            .data
            .places
            .iter()
            .find(|place| place.center().distance(at) <= place.radius);
        assert!(place.is_some(), "{piece:?} lies in no place");
        let (size, length) = land.data.sizes[&piece.kind].of(piece);
        let reach = match piece.kind {
            Kind::Pile | Kind::Pipe | Kind::Log => 0.5 * length,
            _ => size,
        };
        for site in &land.sites {
            let spots = [(Some(site.stop), 1.6), (site.altar, 2.0), (site.seed, 2.0)];
            for (spot, room) in spots.into_iter().filter_map(|(spot, room)| Some((spot?, room))) {
                assert!(spot.distance(at) > reach + room, "{piece:?} is too close to {spot}");
            }
        }
        let is_wet = land.water(at).is_some_and(|water| water.depth > 0.0);
        if piece.kind == Kind::WaterLily {
            assert!(is_wet, "{piece:?} has no water to float on");
        } else {
            in_water += usize::from(is_wet);
        }
    }
    assert!(
        (2..=4).contains(&in_water),
        "beside water lilies only the stones of the ford lie in water, and {in_water} do"
    );
}

/// Indicative, because the machine does other things as well. The prototype of `docs/design/world.md`, section 2, took 101 to 110 ms with
/// such lists, and 1 438 ms without them.
#[test]
fn the_time_for_planning_the_ground() {
    for (what, data) in [("280 m", WorldData::small()), ("700 m", WorldData::of_the_game())] {
        let times = (0..5).map(|_| {
            let begin = Instant::now();
            let land = Land::new(data.clone());
            assert!(land.samples > 200);
            begin.elapsed().as_secs_f32() * 1000.0
        });
        println!("{what}: {:.0} ms", times.fold(f32::MAX, f32::min));
    }
}
