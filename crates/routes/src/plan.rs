//! Lays out platforms, vines and ladders on the land.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::{BLOCK, HEART_ROOTS, Land, Role, Ways};

use crate::net::neighbours;
use crate::{Ladder, NEAR, Near, Routes, Stop, Swing};

/// Different courses of a chain that are tried, and the best one is taken.
const TRIES: usize = 60;
/// Least distance between two trunks with platforms, and between a trunk and somebody else's vine.
const TRUNKS_APART: f32 = 13.0;
const BESIDE_A_VINE: f32 = 6.0;

/// A platform before its height is known.
#[derive(Clone, Copy)]
struct Draft {
    at: Vec2,
    radius: f32,
    trunk: f32,
    place: Option<usize>,
    has_ladder: bool,
}

impl Routes {
    pub fn plan(land: &Land) -> Self {
        let ways = &land.data.ways;
        let mut rng = Rng::new(land.data.seed, "routes");
        let mut drafts: Vec<Draft> = (0..land.sites.len())
            .map(|place| {
                let (trunk, radius) = match land.data.places[place].role {
                    // The platform goes around the whole great tree.
                    Role::Heart(trunk, _) => (trunk, trunk + 2.9),
                    _ => (ways.trunk.1, ways.radius.1),
                };
                Draft {
                    at: land.sites[place].stop,
                    radius,
                    trunk,
                    place: Some(place),
                    has_ladder: true,
                }
            })
            .collect();
        let mut hops: Vec<[usize; 2]> = Vec::new();
        let places: Vec<Vec2> = drafts.iter().map(|draft| draft.at).collect();
        for ends in neighbours(&places) {
            let chain = chain(land, &drafts, &hops, ends, &mut rng);
            let mut last = ends[0];
            for (index, at) in chain.into_iter().enumerate() {
                drafts.push(Draft {
                    at,
                    radius: rng.range(ways.radius.0, ways.radius.1),
                    trunk: rng.range(ways.trunk.0, ways.trunk.1),
                    place: None,
                    has_ladder: index % ways.ladder_every == ways.ladder_every - 1,
                });
                hops.push([last, drafts.len() - 1]);
                last = drafts.len() - 1;
            }
            hops.push([last, ends[1]]);
        }
        let levels = levels(land, &drafts, &hops, &mut rng);
        let stops: Vec<Stop> = drafts
            .iter()
            .zip(levels)
            .map(|(draft, level)| Stop {
                foot: land.on(draft.at),
                trunk: draft.trunk,
                center: vec3(draft.at.x, level, draft.at.y),
                radius: draft.radius,
                place: draft.place,
            })
            .collect();
        let swings: Vec<Swing> = hops.iter().map(|hop| swing(ways, &stops, *hop, &mut rng)).collect();
        let ladders: Vec<Ladder> = (0..stops.len())
            .filter(|stop| drafts[*stop].has_ladder)
            .map(|stop| ladder(land, &stops, &swings, stop))
            .collect();
        Self {
            near: near(land, &stops, &swings, &ladders),
            grid: land.grid,
            stops,
            swings,
            ladders,
        }
    }
}

/// Where the platforms between two places stand. Of many winding ways it takes the one that keeps clear of everything else.
fn chain(land: &Land, drafts: &[Draft], hops: &[[usize; 2]], ends: [usize; 2], rng: &mut Rng) -> Vec<Vec2> {
    let ways = &land.data.ways;
    let [from, to] = ends.map(|end| drafts[end]);
    let way = to.at - from.at;
    let (length, along) = (way.length(), way.normalize_or(Vec2::X));
    // A larger platform at an end counts as if its tree stood nearer.
    let usual = 0.5 * (ways.radius.0 + ways.radius.1);
    let (start, end) = (from.radius - usual, length - (to.radius - usual));
    let count = libm::roundf((end - start) * 1.02 / ways.apart).max(1.0) as usize;
    let mut best = (f32::MAX, Vec::new());
    for _ in 0..TRIES {
        let bends = [rng.range(-1.0, 1.0), rng.range(-0.6, 0.6)];
        let points: Vec<Vec2> = (1..count)
            .map(|i| {
                let gone = start + (end - start) * i as f32 / count as f32;
                let share = PI * gone / length;
                let aside = bends[0] * libm::sinf(share) + bends[1] * libm::sinf(2.0 * share);
                from.at + along * gone + along.perp() * (ways.wander * aside)
            })
            .collect();
        let cost = cost(land, drafts, hops, ends, &points);
        if cost < best.0 {
            best = (cost, points);
        }
    }
    best.1
}

/// How badly a chain fits: 0 if it keeps clear of everything.
fn cost(land: &Land, drafts: &[Draft], hops: &[[usize; 2]], ends: [usize; 2], points: &[Vec2]) -> f32 {
    let lack = |room: f32, wanted: f32| (wanted - room).max(0.0);
    let mut cost = 0.0;
    for point in points {
        for (index, other) in drafts.iter().enumerate() {
            let wanted = TRUNKS_APART + if ends.contains(&index) { other.trunk - 1.0 } else { 0.0 };
            cost += lack(other.at.distance(*point), wanted);
        }
        for hop in hops {
            cost += lack(beside(hop.map(|stop| drafts[stop].at), *point), BESIDE_A_VINE);
        }
        cost += 4.0 * lack(-land.outside(*point), 10.0);
        cost += lack(land.room(*point), 2.5) + 0.2 * lack(land.shore(*point), 1.5);
    }
    let whole = [&[drafts[ends[0]].at], points, &[drafts[ends[1]].at]].concat();
    for pair in whole.windows(2) {
        let others = drafts.iter().enumerate().filter(|(index, _)| !ends.contains(index));
        cost += others
            .map(|(_, other)| lack(beside([pair[0], pair[1]], other.at), BESIDE_A_VINE))
            .sum::<f32>();
    }
    cost
}

/// Distance from a point to a line between two others.
fn beside([a, b]: [Vec2; 2], point: Vec2) -> f32 {
    let share = ((point - a).dot(b - a) / a.distance_squared(b).max(1e-6)).clamp(0.0, 1.0);
    a.lerp(b, share).distance(point)
}

/// Heights of the platforms: not too low or high above the ground, and about the same for neighbours.
fn levels(land: &Land, drafts: &[Draft], hops: &[[usize; 2]], rng: &mut Rng) -> Vec<f32> {
    let ways = &land.data.ways;
    let bounds: Vec<(f32, f32)> = drafts
        .iter()
        .map(|draft| {
            let ground = land.on(draft.at).y;
            (ground + ways.above_ground.0, ground + ways.above_ground.1)
        })
        .collect();
    let mut levels: Vec<f32> = bounds
        .iter()
        .map(|(low, high)| (ways.level + rng.range(-1.2, 1.2)).clamp(*low, *high))
        .collect();
    for _ in 0..200 {
        for [a, b] in hops {
            let more = levels[*a] - levels[*b];
            let shift = 0.5 * (more.abs() - 0.9 * ways.unevenness).max(0.0) * more.signum();
            levels[*a] = (levels[*a] - shift).clamp(bounds[*a].0, bounds[*a].1);
            levels[*b] = (levels[*b] + shift).clamp(bounds[*b].0, bounds[*b].1);
        }
    }
    levels
}

fn swing(ways: &Ways, stops: &[Stop], hop: [usize; 2], rng: &mut Rng) -> Swing {
    let [from, to] = hop.map(|stop| stops[stop]);
    let way = vec2(to.center.x - from.center.x, to.center.z - from.center.z);
    let along = way.normalize_or(Vec2::X);
    let half = 0.5 * (way.length() - from.radius - to.radius);
    let middle = vec2(from.center.x, from.center.z) + along * (from.radius + half);
    let length = rng.range(ways.length.0, ways.length.1);
    let tip = 0.5 * (from.center.y + to.center.y) + ways.grip;
    Swing {
        stops: hop,
        anchor: vec3(middle.x, tip + length, middle.y),
        length,
        along,
        half,
    }
}

/// Hangs a ladder where no vine leaves the platform, if possible on the side from which the hero comes.
fn ladder(land: &Land, stops: &[Stop], swings: &[Swing], index: usize) -> Ladder {
    let stop = &stops[index];
    let center = vec2(stop.center.x, stop.center.z);
    let away = 1.22 * stop.trunk + 0.55;
    let site = stop.place.map(|place| &land.sites[place]);
    let wanted = site.and_then(|site| site.spot.or(site.seed).or(site.altar));
    let swings = swings.iter().filter(|swing| swing.stops.contains(&index)).map(|swing| {
        let is_first = swing.stops[0] == index;
        if is_first { swing.along } else { -swing.along }
    });
    let leaving: Vec<Vec2> = swings.collect();
    let score = |out: &Vec2| {
        let nearest = leaving.iter().map(|way| way.dot(*out)).fold(-1.0, f32::max);
        let fits = wanted.map_or(0.0, |wanted| (wanted - center).normalize_or_zero().dot(*out));
        let is_dry = land.shore(center + *out * (away + 0.6)) > 0.3;
        // Vines leave a gap of 40 degrees at least.
        0.6 * fits - 4.0 * (nearest - 0.76).max(0.0) - if is_dry { 0.0 } else { 0.5 }
    };
    // At the great tree it hangs in the middle between two roots, and the seeds are planted there as well.
    let is_heart = stop.place == Some(land.data.heart());
    let (first, count) = if is_heart {
        (land.to_heart_spot(), HEART_ROOTS)
    } else {
        (Vec2::X, 48)
    };
    let directions = (0..count).map(|i| {
        let (sin, cos) = libm::sincosf(TAU * i as f32 / count as f32);
        first.rotate(vec2(cos, sin))
    });
    let out = directions
        .max_by(|a, b| score(a).total_cmp(&score(b)))
        .unwrap_or(Vec2::X);
    let place = center + out * away;
    let anchor = vec3(place.x, stop.center.y + 2.0, place.y);
    Ladder {
        stop: index,
        anchor,
        length: anchor.y - land.on(place).y - 0.4,
        out,
    }
}

fn near(land: &Land, stops: &[Stop], swings: &[Swing], ladders: &[Ladder]) -> Vec<Near> {
    let grid = land.grid;
    let flat = |point: Vec3| vec2(point.x, point.z);
    (0..grid.block_count())
        .map(|block| {
            let center = grid.block_center(block);
            let reach = 0.5 * BLOCK * std::f32::consts::SQRT_2 + NEAR;
            let pick = |is_near: &dyn Fn(usize) -> bool, count: usize| {
                (0..count)
                    .filter(|index| is_near(*index))
                    .map(|index| index as u32)
                    .collect()
            };
            Near {
                stops: pick(
                    &|index| flat(stops[index].center).distance(center) < reach + stops[index].radius,
                    stops.len(),
                ),
                swings: pick(
                    &|index| beside(swings[index].stops.map(|stop| flat(stops[stop].center)), center) < reach,
                    swings.len(),
                ),
                ladders: pick(
                    &|index| flat(ladders[index].anchor).distance(center) < reach,
                    ladders.len(),
                ),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ts_worldgen::WorldData;

    use super::*;

    fn game() -> (Land, Routes) {
        let land = Land::new(WorldData::of_the_game());
        let routes = Routes::plan(&land);
        (land, routes)
    }

    #[test]
    fn platforms_and_vines_have_the_agreed_measures() {
        let (land, routes) = game();
        for stop in &routes.stops {
            let above = stop.center.y - land.on(vec2(stop.center.x, stop.center.z)).y;
            assert!((8.0..=14.0).contains(&above), "{above} m above the ground: {stop:?}");
            let is_heart = stop.place == Some(land.data.heart());
            assert!(is_heart || (2.5..=3.5).contains(&stop.radius), "{stop:?}");
        }
        for swing in &routes.swings {
            let [a, b] = swing.stops.map(|stop| &routes.stops[stop]);
            // From edge to vine it is as far as on the practice course.
            assert!(
                (4.4..=6.6).contains(&swing.half),
                "{} m to the vine {swing:?}",
                swing.half
            );
            for stop in [a, b] {
                let grip = swing.tip().y - stop.center.y;
                assert!((0.5..=1.5).contains(&grip), "grip {grip} m above {stop:?}");
                assert!((11.0..=15.0).contains(&(swing.anchor.y - stop.center.y)));
            }
        }
        for (index, stop) in routes.stops.iter().enumerate() {
            for other in &routes.stops[..index] {
                let apart = stop.foot.with_y(0.0).distance(other.foot.with_y(0.0));
                assert!(apart > 11.0, "{apart} m between {stop:?} and {other:?}");
            }
        }
    }

    #[test]
    fn every_place_can_be_reached_by_vine_and_climbed() {
        let (land, routes) = game();
        let from_start = routes.reachable(routes.stop_of(land.data.start()));
        assert!(from_start.iter().all(|is_reached| *is_reached));
        for place in 0..land.data.places.len() {
            let stop = routes.stop_of(place);
            assert_eq!(routes.stops[stop].place, Some(place));
            assert!(
                routes.ladders.iter().any(|ladder| ladder.stop == stop),
                "no ladder at {place}"
            );
        }
        assert!(routes.ladders.len() * 5 > routes.stops.len(), "too few ladders");
        for ladder in &routes.ladders {
            let tip = ladder.anchor.y - ladder.length - land.height(ladder.anchor.x, ladder.anchor.z);
            assert!((0.2..0.8).contains(&tip), "{ladder:?}");
        }
    }

    #[test]
    fn ways_stay_clear_of_trunks_and_of_the_ridge() {
        let (land, routes) = game();
        for swing in &routes.swings {
            for stop in &routes.stops {
                for i in 0..60 {
                    let trunk = stop.foot.with_y(0.5 * i as f32);
                    let room = swing.clearance(trunk) - stop.trunk;
                    assert!(room > 1.2, "{room} m between {swing:?} and {stop:?}");
                }
            }
        }
        for stop in &routes.stops {
            assert!(
                land.outside(vec2(stop.foot.x, stop.foot.z)) < -4.0,
                "{stop:?} is on the ridge"
            );
        }
    }

    #[test]
    fn a_way_is_measured_to_the_body_on_the_vine() {
        let swing = Swing {
            stops: [0, 1],
            anchor: Vec3::Y * 22.0,
            length: 12.0,
            along: Vec2::X,
            half: 5.5,
        };
        assert!(
            swing.clearance(vec3(0.0, 9.0, 0.0)) < 1e-3,
            "in the middle hangs the body"
        );
        assert!((swing.clearance(vec3(0.0, 9.0, 2.0)) - 2.0).abs() < 1e-3);
        assert!(
            (swing.clearance(vec3(0.0, 6.1, 0.0)) - 2.0).abs() < 0.05,
            "below the feet"
        );
        assert!(
            (swing.clearance(vec3(8.9, 10.5, 0.0)) - 3.0).abs() < 0.05,
            "beyond the end"
        );
    }
}
