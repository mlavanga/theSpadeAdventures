//! What every forest promises to whoever travels through its trees, whatever its map and its seed. The tests ask for it, and so does
//! whoever looks for a seed for a new map: `cargo run -p ts_routes --example seeds`.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2};
use ts_worldgen::{Land, Place};

use crate::{Routes, Stop, Swing, beside, cross};

/// Least distance between two trunks with platforms.
pub(crate) const LEAST_APART: f32 = 11.0;
/// Least room between somebody on a vine and a trunk.
pub(crate) const CLEAR: f32 = 1.2;
/// Half of the gap between two platforms, from the shortest swing to the longest one.
pub(crate) const HALF_GAP: (f32, f32) = (4.4, 6.6);
/// No platform is closer to the foot of the ridge.
pub(crate) const FROM_THE_RIDGE: f32 = 4.0;
/// Least angle between a ladder and a vine that leaves the same platform, in degrees. Whoever goes straight to a vine and has a ladder right
/// before him is offered the way down instead.
pub(crate) const LADDER_ASIDE: f32 = 15.0;

/// One promise, and how close the ways of a forest come to breaking it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub name: &'static str,
    /// The least and the most that it may be.
    pub limits: (f32, f32),
    /// The worst that was found, and where that is. `None` if there is nothing to ask, as in a forest without arenas.
    pub worst: Option<(f32, Vec2)>,
}

impl Rule {
    /// `found` is all that was measured, and where. Only the worst of it is kept.
    pub fn new(name: &'static str, limits: (f32, f32), found: impl IntoIterator<Item = (f32, Vec2)>) -> Self {
        let beyond = |(value, _): &(f32, Vec2)| (limits.0 - value).max(value - limits.1);
        Self {
            name,
            limits,
            worst: found.into_iter().max_by(|a, b| beyond(a).total_cmp(&beyond(b))),
        }
    }

    pub fn holds(&self) -> bool {
        self.worst
            .is_none_or(|(value, _)| (self.limits.0..=self.limits.1).contains(&value))
    }
}

fn flat(point: Vec3) -> Vec2 {
    vec2(point.x, point.z)
}

impl Routes {
    /// All promises, always in the same order.
    pub fn rules(&self, land: &Land) -> Vec<Rule> {
        const ANY: f32 = f32::INFINITY;
        /// Beside a vine nobody asks for more room than that.
        const WIDE: f32 = 3.0;
        let stops = || self.stops.iter().map(|stop| (stop, flat(stop.foot)));
        let ends = |swing: &Swing| swing.stops.map(|stop| flat(self.stops[stop].center));

        let is_reached = self.reachable(self.stop_of(land.data.start()));
        let lost: Vec<Vec2> = stops()
            .zip(&is_reached)
            .filter(|(_, is_reached)| !**is_reached)
            .map(|((_, at), _)| at)
            .collect();
        let apart = self.stops.iter().enumerate().flat_map(|(index, stop)| {
            let others = &self.stops[..index];
            others
                .iter()
                .map(move |other| (flat(stop.foot).distance(flat(other.foot)), flat(stop.foot)))
        });
        let beside_vines = self.swings.iter().flat_map(|swing| {
            let near = stops().filter(move |(stop, at)| beside(ends(swing), *at) < stop.trunk + WIDE);
            near.map(move |(stop, at)| {
                let trunk = (0..60).map(|step| swing.clearance(stop.foot.with_y(0.5 * step as f32)));
                (trunk.fold(f32::MAX, f32::min) - stop.trunk, at)
            })
        });
        let beside_ladders = self.ladders.iter().flat_map(|ladder| {
            let leaving = self.swings.iter().filter(|swing| swing.stops.contains(&ladder.stop));
            leaving.map(|swing| {
                let is_first = swing.stops[0] == ladder.stop;
                let way = if is_first { swing.along } else { -swing.along };
                let angle = libm::acosf(way.dot(ladder.out).clamp(-1.0, 1.0));
                (angle.to_degrees(), flat(ladder.anchor))
            })
        });
        // Two that leave the same platform meet there.
        let crossings: Vec<Vec2> = (0..self.swings.len())
            .flat_map(|index| (0..index).map(move |other| [&self.swings[index], &self.swings[other]]))
            .filter(|[a, b]| !a.stops.iter().any(|stop| b.stops.contains(stop)) && cross(ends(a), ends(b)))
            .map(|[a, _]| flat(a.anchor))
            .collect();
        let arenas = land.arenas().flat_map(|arena| {
            let platforms = stops().map(move |(stop, at)| (at.distance(arena) - stop.radius, at));
            let vines = self.swings.iter().map(move |swing| {
                let reach = swing.along * (swing.half + 0.4);
                let middle = flat(swing.anchor);
                (beside([middle - reach, middle + reach], arena), middle)
            });
            platforms.chain(vines)
        });
        // The bark of a trunk, all around it: running water is a way for everybody on foot.
        let runs = |at: Vec2| {
            let water = land.water(at);
            water.is_some_and(|water| water.depth > 0.0 && water.flow != Vec2::ZERO)
        };
        let is_drowned = |(stop, at): &(&Stop, Vec2)| {
            let around = (0..16).map(|i| Vec2::from_angle(TAU * i as f32 / 16.0) * stop.trunk);
            around.chain([Vec2::ZERO]).any(|aside| runs(*at + aside))
        };
        let drowned: Vec<Vec2> = stops().filter(is_drowned).map(|(_, at)| at).collect();
        let grips = self.swings.iter().flat_map(|swing| {
            let stops = swing.stops.map(|stop| self.stops[stop]);
            stops.map(|stop| (swing.tip().y - stop.center.y, flat(stop.center)))
        });
        vec![
            Rule::new(
                "cut off",
                (0.0, 0.0),
                [(lost.len() as f32, lost.first().copied().unwrap_or_default())],
            ),
            Rule::new("trunks apart", (LEAST_APART, ANY), apart),
            Rule::new("beside a vine", (CLEAR, ANY), beside_vines),
            Rule::new(
                "vines cross",
                (0.0, 0.0),
                [(crossings.len() as f32, crossings.first().copied().unwrap_or_default())],
            ),
            Rule::new(
                "half a gap",
                HALF_GAP,
                self.swings.iter().map(|swing| (swing.half, flat(swing.anchor))),
            ),
            Rule::new("to an arena", (Place::ABOVE_ARENA, ANY), arenas),
            Rule::new(
                "to spots, streams",
                (0.0, ANY),
                stops().map(|(stop, at)| (land.room(at) - stop.trunk, at)),
            ),
            Rule::new(
                "in a stream",
                (0.0, 0.0),
                [(drowned.len() as f32, drowned.first().copied().unwrap_or_default())],
            ),
            Rule::new(
                "to the ridge",
                (FROM_THE_RIDGE, ANY),
                stops().map(|(_, at)| (-land.outside(at), at)),
            ),
            Rule::new(
                "above the ground",
                (8.0, 14.0),
                stops().map(|(stop, at)| (stop.center.y - land.on(at).y, at)),
            ),
            Rule::new("grip", (0.5, 1.5), grips),
            Rule::new("ladder off a vine", (LADDER_ASIDE, ANY), beside_ladders),
        ]
    }
}

#[cfg(test)]
mod tests {
    use glam::vec3;
    use ts_worldgen::WorldData;

    use super::*;

    /// The names of the rules that these ways break.
    fn broken(routes: &Routes, land: &Land) -> Vec<&'static str> {
        let rules = routes.rules(land);
        rules
            .iter()
            .filter(|rule| !rule.holds())
            .map(|rule| rule.name)
            .collect()
    }

    #[test]
    fn both_forests_keep_all_rules() {
        for data in [WorldData::small(), WorldData::of_the_game()] {
            let land = Land::new(data);
            let rules = Routes::plan(&land).rules(&land);
            for rule in &rules {
                assert!(rule.holds(), "{rule:?} with {} m", land.data.side);
                let has_arenas = land.arenas().next().is_some();
                assert_eq!(
                    rule.worst.is_some(),
                    has_arenas || rule.name != "to an arena",
                    "{rule:?}"
                );
            }
        }
    }

    /// Whoever looks for a seed relies on it: each of these is wrong in one way.
    #[test]
    fn every_rule_catches_what_breaks_it() {
        let land = Land::new(WorldData::of_the_game());
        let on = |at: Vec2| land.on(at);
        let arena = land.arenas().next().expect("an arena");
        let stream = Vec2::from(land.data.streams[0].points[2]);
        // The last platform of a chain: nothing else hangs on it.
        let last = Routes::plan(&land).stops.len() - 1;
        let to = |routes: &mut Routes, at: Vec2| {
            let above = routes.stops[last].center.y - routes.stops[last].foot.y;
            routes.stops[last].foot = on(at);
            routes.stops[last].center = on(at) + Vec3::Y * above;
        };
        let cases: [(&str, &dyn Fn(&mut Routes)); 15] = [
            ("cut off", &|routes| {
                routes.swings.retain(|swing| !swing.stops.contains(&last))
            }),
            ("trunks apart", &|routes| {
                let other = flat(routes.stops[0].foot);
                to(routes, other + vec2(0.0, 10.9));
            }),
            ("beside a vine", &|routes| {
                let Swing { anchor, along, .. } = routes.swings[0];
                to(routes, flat(anchor) + along.perp() * 2.0);
            }),
            ("vines cross", &|routes| {
                // Between the start and the village's two sights nothing else crosses the way to the great tree.
                let from = routes.stop_of(land.data.start());
                let far = routes.stop_of(land.data.heart());
                routes.swings[0].stops = [from, far];
                let aside = routes.stops[from].center.midpoint(routes.stops[far].center);
                let [a, b] = [last, last - 1];
                routes.stops[a].center = aside + Vec3::X * 9.0;
                routes.stops[b].center = aside - Vec3::X * 9.0;
            }),
            ("half a gap", &|routes| routes.swings[3].half = 4.39),
            ("half a gap", &|routes| routes.swings[3].half = 6.61),
            ("to an arena", &|routes| to(routes, arena + vec2(22.0, 0.0))),
            ("to an arena", &|routes| {
                routes.swings[3].anchor = on(arena + vec2(21.9, 0.0)) + Vec3::Y * 20.0;
                routes.swings[3].along = Vec2::Y;
            }),
            ("to spots, streams", &|routes| to(routes, stream)),
            // Its middle stands on the bank, and its bark in the water.
            ("in a stream", &|routes| {
                let bank = (1..400).map(|step| stream + Vec2::X * 0.05 * step as f32);
                let is_dry = |at: &Vec2| land.water(*at).is_none_or(|water| water.depth <= 0.0);
                let bank = bank.clone().find(is_dry).expect("a bank");
                to(routes, bank + Vec2::X * 0.5);
            }),
            ("to the ridge", &|routes| {
                to(routes, vec2(0.5 * land.data.side - 13.0, 0.0))
            }),
            ("above the ground", &|routes| routes.stops[last].center.y += 6.0),
            ("above the ground", &|routes| {
                routes.stops[last].center.y = routes.stops[last].foot.y + 7.9
            }),
            ("grip", &|routes| routes.swings[3].anchor.y -= 1.1),
            ("ladder off a vine", &|routes| {
                let Swing { stops, along, .. } = routes.swings[0];
                let ladder = routes.ladders.iter_mut().find(|ladder| ladder.stop == stops[0]);
                ladder.expect("a ladder at the first place").out = along;
            }),
        ];
        for (name, damage) in cases {
            let mut routes = Routes::plan(&land);
            assert_eq!(broken(&routes, &land), Vec::<&str>::new());
            damage(&mut routes);
            let broken = broken(&routes, &land);
            assert!(broken.contains(&name), "{name} is not noticed, but {broken:?}");
        }
    }

    #[test]
    fn the_worst_is_what_comes_closest_to_a_limit() {
        let at = |x: f32| vec3(x, 0.0, 0.0).truncate();
        let rule = |found: &[f32]| Rule::new("", (4.0, 6.0), found.iter().map(|value| (*value, at(*value))));
        assert_eq!(rule(&[5.0, 4.5, 5.2]).worst, Some((4.5, at(4.5))));
        assert_eq!(rule(&[5.0, 4.5, 5.9]).worst, Some((5.9, at(5.9))));
        assert_eq!(rule(&[3.9, 7.0]).worst, Some((7.0, at(7.0))));
        assert!(rule(&[4.0, 6.0]).holds() && !rule(&[5.0, 6.1]).holds() && !rule(&[3.9]).holds());
        assert!(rule(&[]).holds());
        let open = Rule::new("", (1.0, f32::INFINITY), [(f32::MAX, at(0.0)), (1.5, at(1.0))]);
        assert_eq!(open.worst, Some((1.5, at(1.0))), "far away is never the worst");
    }
}
