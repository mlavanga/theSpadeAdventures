//! The ways of the forest of the game: vines lead everywhere, over no arena, and around whatever is in the way.

use glam::{Vec2, Vec3, vec2};
use ts_core::Rng;
use ts_routes::{Routes, Rule, Swing};
use ts_worldgen::{Land, Place, Role, WorldData};

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

/// Least distance from a point to somebody on this vine, seen from above.
fn beside(swing: &Swing, at: Vec2) -> f32 {
    let steps = (-40..=40).map(|step| flat(swing.anchor) + swing.along * ((swing.half + 0.4) * step as f32 / 40.0));
    steps.map(|place| place.distance(at)).fold(f32::MAX, f32::min)
}

/// The same land with other trees.
fn seeds(data: &WorldData, count: u64) -> impl Iterator<Item = Land> {
    (0..count).map(|more| {
        Land::new(WorldData {
            seed: data.seed + more,
            ..data.clone()
        })
    })
}

fn check(land: &Land, routes: &Routes) {
    let seed = land.data.seed;
    // From platform to platform by vines alone.
    let start = routes.stop_of(land.data.start());
    let mut is_reached = vec![false; routes.stops.len()];
    is_reached[start] = true;
    loop {
        let known = is_reached.clone();
        for swing in &routes.swings {
            if swing.stops.iter().any(|stop| known[*stop]) {
                swing.stops.iter().for_each(|stop| is_reached[*stop] = true);
            }
        }
        if known == is_reached {
            break;
        }
    }
    for (stop, is_reached) in routes.stops.iter().zip(&is_reached) {
        assert!(is_reached, "no vines lead to {stop:?} with seed {seed}");
    }
    for (index, place) in land.data.places.iter().enumerate() {
        let stop = routes.stop_of(index);
        assert_eq!(routes.stops[stop].place, Some(index));
        assert!(
            routes.ladders.iter().any(|ladder| ladder.stop == stop),
            "no ladder at {} with seed {seed}",
            place.name
        );
    }
    let arenas = land.data.places.iter().filter(|place| place.role == Role::Arena);
    for arena in arenas.map(Place::center) {
        for stop in &routes.stops {
            let away = flat(stop.center).distance(arena) - stop.radius;
            assert!(
                away >= 22.0,
                "{stop:?} is {away} m from the arena at {arena} with seed {seed}"
            );
        }
        for swing in &routes.swings {
            let away = beside(swing, arena);
            assert!(
                away >= 22.0,
                "{swing:?} is {away} m from the arena at {arena} with seed {seed}"
            );
        }
    }
    let rules = routes.rules(land);
    let broken: Vec<&Rule> = rules.iter().filter(|rule| !rule.holds()).collect();
    assert!(broken.is_empty(), "with seed {seed}: {broken:?}");
}

#[test]
fn every_place_hangs_together() {
    for land in seeds(&WorldData::of_the_game(), 16) {
        assert_eq!(land.arenas().count(), 3);
        let routes = Routes::plan(&land);
        assert!(routes.stops.len() > 250 && routes.swings.len() > routes.stops.len());
        check(&land, &routes);
    }
}

/// None of the three arenas of the game lies between two neighbours, but the next one may.
#[test]
fn a_way_leads_around_an_arena() {
    let place = |name: &str, x: f32, z: f32, role: Role| Place {
        name: name.into(),
        at: (x, z),
        radius: 20.0,
        role,
        look: "selva".into(),
    };
    let map = |role: Role| WorldData {
        side: 420.0,
        places: vec![
            place("inizio", 0.0, 175.0, Role::Start),
            place("cuore", 0.0, 0.0, Role::Heart(4.5, 70.0)),
            place("sinistra", -45.0, 100.0, Role::Sight),
            place("destra", 45.0, 100.0, Role::Sight),
            place("mezzo", 0.0, 82.0, role),
        ],
        ..WorldData::small()
    };
    let center = vec2(0.0, 82.0);
    let mut led_across = 0;
    for land in seeds(&map(Role::Arena), 12) {
        check(&land, &Routes::plan(&land));
    }
    for land in seeds(&map(Role::Sight), 12) {
        let routes = Routes::plan(&land);
        led_across += usize::from(routes.swings.iter().any(|swing| beside(swing, center) < 22.0));
    }
    assert_eq!(
        led_across, 12,
        "without the arena everybody would swing across its middle"
    );
}

/// The lists of what is near a block leave nothing out within twelve metres.
#[test]
fn what_is_near_is_never_overlooked() {
    let land = Land::new(WorldData::of_the_game());
    let routes = Routes::plan(&land);
    let mut rng = Rng::new(1, "test");
    let mut near = 0;
    for _ in 0..20_000 {
        // Somewhere around a platform or below a vine.
        let stop = &routes.stops[rng.below(routes.stops.len())];
        let aside = rng.heading() * rng.range(0.0, 24.0);
        let point = stop.center + aside + Vec3::Y * rng.range(-9.0, 9.0);
        let least = |distances: &mut dyn Iterator<Item = f32>| distances.fold(f32::MAX, f32::min);
        let vines = least(&mut routes.swings.iter().map(|swing| swing.clearance(point)));
        let platforms = least(&mut routes.stops.iter().map(|stop| stop.clearance(point)));
        let ladders = least(&mut routes.ladders.iter().map(|ladder| ladder.clearance(point)));
        let ropes = least(&mut routes.swings.iter().map(|swing| swing.rope_clearance(point)));
        let truth = vines.min(platforms).min(ladders);
        for (found, truth) in [(routes.clearance(point), truth), (routes.rope_clearance(point), ropes)] {
            assert!(
                found == truth || truth > 12.0 && found >= truth,
                "{found} instead of {truth} at {point}"
            );
            near += usize::from(truth <= 12.0);
        }
    }
    assert!(near > 10_000, "only {near} answers were near");
}
