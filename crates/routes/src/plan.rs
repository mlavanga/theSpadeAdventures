//! Lays out platforms, vines and ladders on the land.

use std::f32::consts::{PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use ts_core::Rng;
use ts_worldgen::{HEART_ROOTS, Land, Near, Place, Role, Ways};

use crate::net::neighbours;
use crate::rules::{CLEAR, FROM_THE_RIDGE, HALF_GAP, LADDER_ASIDE, LEAST_APART};
use crate::{Ladder, NEAR, Routes, Stop, Swing, beside, cross};

/// Different courses of a chain that are tried, and the best one is taken.
const TRIES: usize = 60;
/// Where all of them break a rule, because two ways leave a place side by side, because a stream or an arena is there, or because the places
/// are too far apart for two vines and too close for three, as many others are tried that stray so many times as far aside, and so on until
/// one keeps all rules.
const DETOURS: [f32; 5] = [1.5, 2.0, 3.0, 4.0, 6.0];
/// If a chain finds no way nevertheless, all are laid out once more, and it comes first. This happens so many times at most.
const ROUNDS: usize = 12;
/// The two bends of a course: one to a side, and one to both sides after each other, as shares of how far it may stray.
const BENDS: [f32; 2] = [1.0, 0.6];
/// Wanted distance between two trunks with platforms, and between a trunk and somebody else's vine.
const TRUNKS_APART: f32 = 13.0;
const BESIDE_A_VINE: f32 = 6.0;
/// What it costs to break a rule, and the same again for each metre: more than all wishes of a chain together.
const BROKEN: f32 = 1000.0;
/// Rounding must not bring a gap back over its limit.
const HAIR: f32 = 0.01;

/// A platform before its height is known.
#[derive(Clone, Copy)]
struct Draft {
    at: Vec2,
    radius: f32,
    trunk: f32,
    place: Option<usize>,
    has_ladder: bool,
}

/// Platforms and the vines between them, before their heights are known.
struct Layout {
    drafts: Vec<Draft>,
    hops: Vec<[usize; 2]>,
    /// What all chains cost together that break a rule, and the last one of them.
    harm: f32,
    broken: Option<usize>,
}

impl Routes {
    pub fn plan(land: &Land) -> Self {
        let ways = &land.data.ways;
        let places: Vec<Draft> = (0..land.sites.len())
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
        let mut pairs = neighbours(&places.iter().map(|draft| draft.at).collect::<Vec<Vec2>>());
        let stream = || Rng::new(land.data.seed, "routes");
        let mut rng = stream();
        let mut layout = lay_out(land, &places, &pairs, &mut rng);
        let mut broken = layout.broken;
        for _ in 0..ROUNDS {
            let Some(chain) = broken.filter(|chain| *chain > 0) else {
                break;
            };
            // The others were there before it and left it no room.
            pairs[..=chain].rotate_right(1);
            let mut again = stream();
            let next = lay_out(land, &places, &pairs, &mut again);
            broken = next.broken;
            if next.harm < layout.harm {
                (layout, rng) = (next, again);
            }
        }
        let Layout { mut drafts, hops, .. } = layout;
        fit(ways, &mut drafts, &hops);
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
        let flat = |point: Vec3| vec2(point.x, point.z);
        let platforms = stops.iter().map(|stop| (flat(stop.center), stop.radius + NEAR));
        // Up to the trunks, because the trail on the ground leads from one to the other.
        let vines = swings.iter().map(|swing| {
            let [from, to] = swing.stops.map(|stop| flat(stops[stop].center));
            (from.midpoint(to), 0.5 * from.distance(to) + NEAR)
        });
        Self {
            near_stops: Near::new(land.grid, platforms),
            near_swings: Near::new(land.grid, vines),
            near_ladders: Near::new(land.grid, ladders.iter().map(|ladder| (flat(ladder.anchor), NEAR))),
            stops,
            swings,
            ladders,
        }
    }
}

/// Joins every pair of places by a chain, one after the other.
fn lay_out(land: &Land, places: &[Draft], pairs: &[[usize; 2]], rng: &mut Rng) -> Layout {
    let ways = &land.data.ways;
    let mut layout = Layout {
        drafts: places.to_vec(),
        hops: Vec::new(),
        harm: 0.0,
        broken: None,
    };
    for (index, ends) in pairs.iter().enumerate() {
        let (cost, chain) = chain(land, &layout.drafts, &layout.hops, *ends, rng);
        if cost >= BROKEN {
            layout.harm += cost;
            layout.broken = Some(index);
        }
        let mut last = ends[0];
        for (index, at) in chain.into_iter().enumerate() {
            layout.drafts.push(Draft {
                at,
                radius: rng.range(ways.radius.0, ways.radius.1),
                trunk: rng.range(ways.trunk.0, ways.trunk.1),
                place: None,
                has_ladder: index % ways.ladder_every == ways.ladder_every - 1,
            });
            layout.hops.push([last, layout.drafts.len() - 1]);
            last = layout.drafts.len() - 1;
        }
        layout.hops.push([last, ends[1]]);
    }
    layout
}

/// Where two trunks stand a little too far apart for a swing, or too close together, their platforms get larger or smaller. Those of the
/// places keep their size.
fn fit(ways: &Ways, drafts: &mut [Draft], hops: &[[usize; 2]]) {
    let (least, most) = (2.0 * HALF_GAP.0, 2.0 * HALF_GAP.1);
    // The narrow ones last, so that no platform grows into them.
    for (wanted, limits) in [(most - HAIR, f32::MIN..=most), (least + HAIR, least..=f32::MAX)] {
        for &[a, b] in hops {
            // Half of it each. What one of them cannot do is left to the other.
            for (stop, share) in [(a, 0.5), (b, 1.0), (a, 1.0)] {
                let gap = drafts[a].at.distance(drafts[b].at) - drafts[a].radius - drafts[b].radius;
                let draft = &mut drafts[stop];
                if draft.place.is_none() && !limits.contains(&gap) {
                    draft.radius = (draft.radius + share * (gap - wanted)).clamp(ways.radius.0, ways.radius.1);
                }
            }
        }
    }
}

/// Where the platforms between two places stand, and what that costs. Of many winding ways it takes the one that keeps clear of everything
/// else.
fn chain(land: &Land, drafts: &[Draft], hops: &[[usize; 2]], ends: [usize; 2], rng: &mut Rng) -> (f32, Vec<Vec2>) {
    let ways = &land.data.ways;
    let [from, to] = ends.map(|end| drafts[end]);
    let way = to.at - from.at;
    let (length, along) = (way.length(), way.normalize_or(Vec2::X));
    // A larger platform at an end counts as if its tree stood nearer.
    let usual = 0.5 * (ways.radius.0 + ways.radius.1);
    let (start, end) = (from.radius - usual, length - (to.radius - usual));
    let count = libm::roundf((end - start) * 1.02 / ways.apart).max(1.0) as usize;
    // How far aside a way is after a part of its length.
    let strays = |bends: [f32; 2], share: f32| bends[0] * libm::sinf(share) + bends[1] * libm::sinf(2.0 * share);
    let mut best = (f32::MAX, Vec::new());
    let mut consider = |around: &Around, points: Vec<Vec2>| {
        let cost = around.cost(&points, best.0);
        if cost < best.0 {
            best = (cost, points);
        }
        best.0 < BROKEN
    };
    let around = Around::new(land, drafts, hops, ends, ways.wander);
    let mut is_good = false;
    for _ in 0..TRIES {
        let bends = BENDS.map(|most| rng.range(-most, most));
        let points = (1..count).map(|i| {
            let gone = start + (end - start) * i as f32 / count as f32;
            from.at + along * gone + along.perp() * (ways.wander * strays(bends, PI * gone / length))
        });
        is_good = consider(&around, points.collect());
    }
    // Numbers of its own: what is laid out after this chain does not depend on how long it had to search.
    let mut rng = Rng::new(land.data.seed, &format!("detour {} {}", ends[0], ends[1]));
    for wider in DETOURS {
        if is_good {
            break;
        }
        let wander = wider * ways.wander;
        let around = Around::new(land, drafts, hops, ends, wander);
        for _ in 0..TRIES {
            let bends = BENDS.map(|most| rng.range(-most, most));
            let course = |share: f32| from.at + way * share + along.perp() * (wander * strays(bends, PI * share));
            is_good = consider(&around, stride(course, (start, to.radius - usual), ways.apart));
        }
    }
    best
}

/// Puts platforms on a course that leads from 0 to 1, all as far apart along its bends as fits best. `spare` is what the platforms at its
/// ends already cover of it.
fn stride(course: impl Fn(f32) -> Vec2, spare: (f32, f32), apart: f32) -> Vec<Vec2> {
    const PIECES: usize = 48;
    let line: Vec<Vec2> = (0..=PIECES).map(|i| course(i as f32 / PIECES as f32)).collect();
    let mut gone = vec![0.0];
    for pair in line.windows(2) {
        gone.push(gone[gone.len() - 1] + pair[0].distance(pair[1]));
    }
    let way = gone[PIECES] - spare.0 - spare.1;
    let count = libm::roundf(way * 1.02 / apart).max(1.0) as usize;
    let points = (1..count).map(|i| {
        let wanted = spare.0 + way * i as f32 / count as f32;
        let piece = gone.partition_point(|gone| *gone < wanted).clamp(1, PIECES);
        let share = (wanted - gone[piece - 1]) / (gone[piece] - gone[piece - 1]).max(1e-6);
        line[piece - 1].lerp(line[piece], share)
    });
    points.collect()
}

/// What is so near to a chain that it matters for its courses: also in a large forest only a few platforms and vines.
struct Around<'a> {
    land: &'a Land,
    /// The platforms at both ends of the chain, how large and where they are.
    ends: [usize; 2],
    radii: [f32; 2],
    line: [Vec2; 2],
    /// These two and others with their numbers, and vines with the numbers of their platforms, in the order in which they were laid out:
    /// so a sum is the same to the bit as the one of all.
    stops: Vec<(usize, Draft)>,
    vines: Vec<([usize; 2], [Vec2; 2])>,
    arenas: Vec<Vec2>,
}

impl<'a> Around<'a> {
    /// `wander` is how far the courses stray from the straight line, with both bends of [`BENDS`].
    fn new(land: &'a Land, drafts: &[Draft], hops: &[[usize; 2]], ends: [usize; 2], wander: f32) -> Self {
        let line = ends.map(|end| drafts[end].at);
        // And a little more, so that rounding hides nothing.
        let strays = wander * (BENDS[0] + BENDS[1]) + 0.1;
        let stops = drafts.iter().copied().enumerate();
        let vines = hops.iter().map(|hop| (*hop, hop.map(|stop| drafts[stop].at)));
        Self {
            land,
            ends,
            radii: ends.map(|end| drafts[end].radius),
            line,
            stops: stops
                .filter(|(_, other)| beside(line, other.at) < strays + TRUNKS_APART + other.trunk)
                .collect(),
            vines: vines
                .filter(|(_, [a, b])| {
                    beside(line, a.midpoint(*b)) < strays + 0.5 * a.distance(*b) + BESIDE_A_VINE + CLEAR
                })
                .collect(),
            arenas: land
                .arenas()
                .filter(|arena| beside(line, *arena) < strays + Place::ABOVE_ARENA + land.data.ways.radius.1)
                .collect(),
        }
    }

    /// How badly a chain fits: 0 if it keeps clear of everything, and at least [`BROKEN`] if it breaks a rule. It stops counting at `most`:
    /// that much is too much.
    fn cost(&self, points: &[Vec2], most: f32) -> f32 {
        let Self { land, ends, line, .. } = self;
        let ways = &land.data.ways;
        // What is missing of the wanted room, and more if it is less than the rules allow.
        let lack = |room: f32, wanted: f32, least: f32| {
            let broken = if room < least {
                BROKEN * (1.0 + least - room)
            } else {
                0.0
            };
            (wanted - room).max(0.0) + broken
        };
        let mut cost = 0.0;
        for point in points {
            for (index, other) in &self.stops {
                let wanted = TRUNKS_APART + if ends.contains(index) { other.trunk - 1.0 } else { 0.0 };
                cost += lack(other.at.distance(*point), wanted, LEAST_APART);
            }
            for (_, vine) in &self.vines {
                cost += lack(beside(*vine, *point), BESIDE_A_VINE, ways.trunk.1 + CLEAR);
            }
            for arena in &self.arenas {
                let least = Place::ABOVE_ARENA + ways.radius.1;
                cost += lack(arena.distance(*point), least, least);
            }
            cost += 4.0 * lack(-land.outside(*point), 10.0, FROM_THE_RIDGE);
            cost += lack(land.room(*point), 2.5, ways.trunk.1) + 0.2 * lack(land.shore(*point), 1.5, f32::MIN);
            if cost >= most {
                return cost;
            }
        }
        let whole = [&line[..1], points, &line[1..]].concat();
        // How small and how large the platform at each of them can be, which `fit` makes use of.
        let radii = |stop: usize| match stop {
            0 => (self.radii[0], self.radii[0]),
            last if last > points.len() => (self.radii[1], self.radii[1]),
            _ => ways.radius,
        };
        for (index, pair) in whole.windows(2).enumerate() {
            let pair = [pair[0], pair[1]];
            let (one, other) = (radii(index), radii(index + 1));
            let apart = pair[0].distance(pair[1]);
            let near = 2.0 * HALF_GAP.0 + one.0 + other.0 + HAIR;
            let far = 2.0 * HALF_GAP.1 + one.1 + other.1 - HAIR;
            cost += lack(apart, near, near) + lack(far, apart, apart);
            let others = self.stops.iter().filter(|(index, _)| !ends.contains(index));
            cost += others
                .map(|(_, other)| lack(beside(pair, other.at), BESIDE_A_VINE, other.trunk + CLEAR))
                .sum::<f32>();
            for arena in &self.arenas {
                cost += lack(beside(pair, *arena), Place::ABOVE_ARENA, Place::ABOVE_ARENA);
            }
            // Two vines that leave the same platform meet there.
            let is_joined = |hop: &[usize; 2]| {
                (index == 0 && hop.contains(&ends[0])) || (index == points.len() && hop.contains(&ends[1]))
            };
            let mut vines = self.vines.iter().filter(|(hop, _)| !is_joined(hop));
            if vines.any(|(_, vine)| cross(pair, *vine)) {
                cost += BROKEN;
            }
            if cost >= most {
                return cost;
            }
        }
        cost
    }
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
    // A degree more than the rule asks for, so that no last digit decides.
    let too_near = libm::cosf((LADDER_ASIDE + 1.0).to_radians());
    let score = |out: &Vec2| {
        let nearest = leaving.iter().map(|way| way.dot(*out)).fold(-1.0, f32::max);
        let fits = wanted.map_or(0.0, |wanted| (wanted - center).normalize_or_zero().dot(*out));
        let is_dry = land.shore(center + *out * (away + 0.6)) > 0.3;
        let is_in_the_way = nearest > too_near;
        // Beyond 40 degrees from a vine nothing gets better.
        0.6 * fits
            - 4.0 * (nearest - 0.76).max(0.0)
            - if is_dry { 0.0 } else { 0.5 }
            - if is_in_the_way { 9.0 } else { 0.0 }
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

#[cfg(test)]
mod tests {
    use ts_worldgen::WorldData;

    use super::*;

    /// A small forest and the one of the game.
    fn forests() -> [(Land, Routes); 2] {
        [WorldData::small(), WorldData::of_the_game()].map(|data| {
            let land = Land::new(data);
            let routes = Routes::plan(&land);
            (land, routes)
        })
    }

    #[test]
    fn platforms_and_vines_have_the_agreed_measures() {
        for (land, routes) in forests() {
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
    }

    #[test]
    fn every_place_can_be_reached_by_vine_and_climbed() {
        for (land, routes) in forests() {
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
    }

    #[test]
    fn ways_stay_clear_of_trunks_and_of_the_ridge() {
        for (land, routes) in forests() {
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

    /// Every chain of the game looks only at what is near. This gives the same costs, to the bit, as looking at everything, and whoever
    /// stops counting early still knows which course is the best.
    #[test]
    fn a_chain_misses_nothing_that_matters_to_it() {
        let land = Land::new(WorldData::of_the_game());
        let ways = &land.data.ways;
        let mut rng = Rng::new(land.data.seed, "routes");
        let mut places: Vec<Draft> = Vec::new();
        for site in &land.sites {
            places.push(Draft {
                at: site.stop,
                radius: ways.radius.1,
                trunk: if places.len() == land.data.heart() { 4.5 } else { 1.3 },
                place: Some(places.len()),
                has_ladder: true,
            });
        }
        let pairs = neighbours(&land.sites.iter().map(|site| site.stop).collect::<Vec<Vec2>>());
        let Layout { drafts, hops, .. } = lay_out(&land, &places, &pairs, &mut rng);
        let (mut asked, mut near, mut costly) = (0, 0, 0);
        for ends in &pairs {
            for wander in [5.0, 12.0, 30.0] {
                let around = Around::new(&land, &drafts, &hops, *ends, wander);
                let all = Around::new(&land, &drafts, &hops, *ends, 1e4);
                assert_eq!((all.stops.len(), all.vines.len()), (drafts.len(), hops.len()));
                let [from, to] = around.line;
                for _ in 0..20 {
                    let bends = BENDS.map(|most| rng.range(-most, most));
                    let course = |share: f32| {
                        let aside = bends[0] * (PI * share).sin() + bends[1] * (2.0 * PI * share).sin();
                        from.lerp(to, share) + (to - from).normalize().perp() * (wander * aside)
                    };
                    let points = stride(course, (0.0, 0.0), ways.apart);
                    let (cost, truth) = (around.cost(&points, f32::MAX), all.cost(&points, f32::MAX));
                    assert_eq!(
                        cost.to_bits(),
                        truth.to_bits(),
                        "{cost} instead of {truth} between {ends:?}"
                    );
                    let most = rng.range(0.0, 2.0) * truth;
                    let early = around.cost(&points, most);
                    assert!(
                        if truth < most { early == truth } else { early >= most },
                        "{early} of {truth}, and {most} was too much"
                    );
                    costly += usize::from(truth > 0.0);
                    near += around.stops.len();
                    asked += 1;
                }
            }
        }
        assert!(
            costly * 2 > asked,
            "only {costly} of {asked} courses came near to something"
        );
        println!("{} of {} platforms on average", near / asked, drafts.len());
        assert!(near / asked < drafts.len() / 6, "{} are not few", near / asked);
    }

    /// Two vines reach 40 m at most, and three need 45 m. Between places that are 42 m apart only a bend makes the gaps fit.
    #[test]
    fn vines_lead_over_any_distance() {
        let mut data = WorldData::small();
        data.places
            .retain(|place| matches!(place.role, Role::Start | Role::Heart(..)));
        let land = Land::new(data);
        let ways = &land.data.ways;
        let mut rng = Rng::new(1, "test");
        let mut wrong = Vec::new();
        for step in 0..=170 {
            let length = 15.7 + 0.5 * step as f32;
            let place = |x: f32| Draft {
                at: vec2(x, -110.0),
                radius: ways.radius.1,
                trunk: ways.trunk.1,
                place: Some(0),
                has_ladder: true,
            };
            let ends = [place(-0.5 * length), place(0.5 * length)];
            let (cost, points) = chain(&land, &ends, &[], [0, 1], &mut rng);
            let between = points.into_iter().map(|at| Draft {
                at,
                radius: rng.range(ways.radius.0, ways.radius.1),
                place: None,
                ..ends[0]
            });
            let mut drafts: Vec<Draft> = ends[..1].iter().copied().chain(between).collect();
            drafts.push(ends[1]);
            let hops: Vec<[usize; 2]> = (1..drafts.len()).map(|stop| [stop - 1, stop]).collect();
            fit(ways, &mut drafts, &hops);
            let halves = drafts
                .windows(2)
                .map(|pair| 0.5 * (pair[0].at.distance(pair[1].at) - pair[0].radius - pair[1].radius));
            let halves: Vec<f32> = halves.collect();
            if cost >= BROKEN || !halves.iter().all(|half| (HALF_GAP.0..=HALF_GAP.1).contains(half)) {
                wrong.push((length, cost, halves));
            }
        }
        assert!(wrong.is_empty(), "{} of 171 distances: {wrong:.2?}", wrong.len());
    }

    #[test]
    fn platforms_stand_evenly_along_a_bend() {
        // Half a circle, on which one gets ahead slowly at first and then faster and faster.
        let course = |share: f32| Vec2::from_angle(PI * share * share) * 50.0;
        let points = stride(course, (4.0, 0.0), 17.0);
        assert_eq!(points.len(), 8, "{points:?}");
        let gone = |at: &Vec2| 50.0 * at.to_angle();
        let steps = (PI * 50.0 - 4.0) / 9.0;
        for (index, point) in points.iter().enumerate() {
            assert!((point.length() - 50.0).abs() < 0.2, "{point} is beside the way");
            assert!((gone(point) - 4.0 - steps * (index + 1) as f32).abs() < 0.3, "{point}");
        }
    }

    #[test]
    fn a_platform_fits_itself_to_its_gaps() {
        let ways = &WorldData::small().ways;
        let draft = |x: f32, radius: f32, place: Option<usize>| Draft {
            at: vec2(x, 0.0),
            radius,
            trunk: 1.0,
            place,
            has_ladder: false,
        };
        // Too close to a place, right, too close, and much too far.
        let mut drafts = [
            draft(0.0, 3.4, Some(0)),
            draft(15.3, 3.4, None),
            draft(32.3, 3.1, None),
            draft(47.5, 3.4, None),
            draft(68.0, 2.9, None),
        ];
        fit(ways, &mut drafts, &[[0, 1], [1, 2], [2, 3], [3, 4]]);
        let halves = drafts
            .windows(2)
            .map(|pair| 0.5 * (pair[0].at.distance(pair[1].at) - pair[0].radius - pair[1].radius));
        let halves: Vec<f32> = halves.collect();
        assert_eq!(drafts[0].radius, 3.4, "the platform of a place keeps its size");
        assert!(
            halves[..3].iter().all(|half| (4.4..4.42).contains(half) || *half > 5.0),
            "{halves:?}"
        );
        assert!(drafts.iter().all(|draft| (2.9..=3.4).contains(&draft.radius)));
        assert!(
            halves[3] > 6.6,
            "nothing helps where the trunks stand much too far apart"
        );
        // One of them can hardly get smaller, so the other one does the rest, whichever comes first.
        for radii in [(2.92, 3.4), (3.4, 2.92)] {
            let mut drafts = [draft(0.0, radii.0, None), draft(14.7, radii.1, None)];
            fit(ways, &mut drafts, &[[0, 1]]);
            let half = 0.5 * (14.7 - drafts[0].radius - drafts[1].radius);
            assert!((4.4..4.42).contains(&half), "{half} between {radii:?}");
        }
    }
}
