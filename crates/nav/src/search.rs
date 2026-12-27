//! The search for a way: straight if nothing is in between, or else A* over squares of half a metre, pulled tight afterwards.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::{Vec3, vec3};
use ts_collision::{Shape, Solids};

use crate::flat;
use crate::ground::Ground;

/// Side of a square of the search in metres.
const CELL: f32 = 0.5;
/// Squares per side of the area around the start that is searched: 80 m. A way that leads farther is found in pieces.
const SIDE: usize = 160;
/// Squares that are looked at before the search settles for the best place it has seen: a few milliseconds at worst. The second
/// time, for a narrow gap, it does not look so far.
const PATIENCE: u32 = 4500;
const NARROW_PATIENCE: u32 = 1500;
/// Room that a way keeps to trunks, and the least that is enough where there is not more, as at a goal beside a trunk.
const ROOM: f32 = 0.15;
pub(crate) const LEAST_ROOM: f32 = 0.02;
/// The room grows from the least to the usual one over this distance from both ends of a way.
const NARROW: f32 = 0.8;
/// Out of a place that is too narrow, such as the start beside a trunk, every way leads so far.
const CLOSE: f32 = 0.7;
/// Whoever stands on a stone or a fallen trunk goes at most so far on top of it before he gets down, and rather a shorter way: one up there
/// counts for so much more.
const ON_TOP: f32 = 4.0;
const BALANCE: f32 = 1.5;

/// Where a way ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrival {
    /// At the goal, or beside it if something solid stands there.
    There,
    /// As near as one gets on foot: at the rim of a platform, or on the way to a goal that is far away.
    Near,
}

/// Finds ways on foot. It keeps its memory from search to search.
pub struct Ways {
    pub(crate) ground: Ground,
    cells: Vec<Cell>,
    /// Number of the current search. What a cell knows from an earlier one does not count.
    search: u32,
    open: BinaryHeap<(Reverse<u32>, u32)>,
    path: Vec<Vec3>,
    /// How far somebody leaps down from a stone or a trunk where his way begins.
    drop: f32,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    search: u32,
    /// Shortest way from the start in millimetres.
    cost: u32,
    level: f32,
    /// Number of the neighbour it was reached from.
    from: u8,
    is_free: bool,
    is_done: bool,
    /// Whoever comes from the stone or the trunk on which the way begins passes on top of it, and nobody else.
    is_on_top: bool,
}

const NEIGHBOURS: [(i32, i32, u32); 8] = [
    (1, 0, 500),
    (0, 1, 500),
    (-1, 0, 500),
    (0, -1, 500),
    (1, 1, 707),
    (-1, 1, 707),
    (-1, -1, 707),
    (1, -1, 707),
];

impl Ways {
    /// Sorts the solids. Takes a few milliseconds, once.
    pub fn new(solids: &Solids, shape: Shape) -> Self {
        Self {
            ground: Ground::new(solids, shape),
            cells: vec![Cell::default(); SIDE * SIDE],
            search: 0,
            open: BinaryHeap::with_capacity(4096),
            path: Vec::with_capacity(512),
            drop: 0.0,
        }
    }

    /// For somebody who gets down by himself from a stone or a fallen trunk on which he has landed, if the ground is at most `drop` metres
    /// below him. Without this his ways begin only where the ground goes on. A platform nobody leaves, however low it is.
    pub fn with_drop(self, drop: f32) -> Self {
        Self { drop, ..self }
    }

    /// Height of the ground or of the platform at `place` for somebody who comes from `apart` metres away and from the height
    /// `place.y`. Nothing if there is a wall or a drop.
    pub fn level(&self, solids: &Solids, place: Vec3, apart: f32) -> Option<f32> {
        self.ground.level(solids, place, apart)
    }

    /// Whether somebody who stands at `from` gets on to a place right beside it without leaving what carries him: over the ground or a
    /// platform, but not over its rim. From a stone or a trunk he may also leap down there.
    pub fn leads_on(&self, solids: &Solids, from: Vec3, to: Vec3) -> bool {
        let (place, apart) = (to.with_y(from.y), flat(to - from).length());
        self.height(solids, place, apart, false).is_some()
            || self.is_perch(solids, from) && self.height(solids, place, apart, true).is_some()
    }

    /// Whether somebody with his soles there has to get down from a stone or a trunk before he gets anywhere, and does.
    pub(crate) fn is_perch(&self, solids: &Solids, soles: Vec3) -> bool {
        self.ground.is_perch(solids, soles, self.drop)
    }

    /// The same as [`Self::level`], but whoever is still on top of a stone or a trunk may leap down.
    fn height(&self, solids: &Solids, place: Vec3, apart: f32, is_on_top: bool) -> Option<f32> {
        let level = self.ground.level(solids, place, apart);
        if is_on_top {
            level.or_else(|| self.ground.below(solids, place, self.drop))
        } else {
            level
        }
    }

    /// Whether a body can run straight from one place to another. Both are places for its soles. On a stone or a trunk the way may begin
    /// with a leap down.
    pub fn is_clear(&self, solids: &Solids, from: Vec3, to: Vec3) -> bool {
        self.is_straight(solids, from, to, false)
            || self.is_perch(solids, from) && self.is_straight(solids, from, to, true)
    }

    fn is_straight(&self, solids: &Solids, from: Vec3, to: Vec3, mut is_on_top: bool) -> bool {
        const PIECE: f32 = 0.25;
        let way = flat(to - from);
        let length = way.length();
        let pieces = (length / PIECE).ceil().max(1.0);
        let mut level = from.y;
        let arrives = (1..=pieces as u32).all(|piece| {
            let gone = length * piece as f32 / pieces;
            let place = (from + way * (piece as f32 / pieces)).with_y(level);
            let Some(height) = self.height(solids, place, length / pieces, is_on_top) else {
                return false;
            };
            let room = room(gone.min(length - gone));
            let is_free = self.ground.is_free(place.with_y(height), room);
            if is_on_top && !is_free {
                // What he stands on is still below him.
                return gone < ON_TOP && self.ground.is_free(place, room);
            }
            (level, is_on_top) = (height, false);
            is_free
        });
        // The goal lies on what the way leads to, not above or below it.
        arrives && (level - to.y).abs() < 1.0
    }

    /// `place` itself where a body can stand, or else the first free place behind it in the direction of `way`: on the far side of
    /// the trunk that stands there. For whoever wants to get past it, not to it.
    pub fn beyond(&self, solids: &Solids, place: Vec3, way: Vec3) -> Vec3 {
        const PIECE: f32 = 0.25;
        /// More than the thickest trunk with its roots.
        const FARTHEST: f32 = 16.0;
        let piece = flat(way).normalize_or_zero() * PIECE;
        let mut here = place;
        for _ in 0..(FARTHEST / PIECE) as u32 {
            if let Some(level) = self.ground.level(solids, here, PIECE) {
                here.y = level;
                if self.ground.is_free(here, ROOM) {
                    return here;
                }
            }
            here += piece;
        }
        place
    }

    /// For somebody who wants to go straight `ahead`, a horizontal direction, and is held up by a trunk or by the pocket between a
    /// trunk and its root: fills `route` with the way around it, to where it goes on in his direction. Returns whether there is one
    /// that is not much longer than the way through.
    pub fn around(&mut self, solids: &Solids, from: Vec3, ahead: Vec3, route: &mut Vec<Vec3>) -> bool {
        /// Where the way through would begin, and how much longer the way around may be: a share, and metres.
        const BEGIN: f32 = 0.6;
        const LONGER: (f32, f32) = (2.0, 4.0);
        let ahead = flat(ahead).normalize_or_zero();
        let there = self.beyond(solids, from + ahead * BEGIN, ahead);
        let is_free = self.ground.is_free(there, LEAST_ROOM) && self.ground.level(solids, there, CELL).is_some();
        if ahead == Vec3::ZERO || !is_free || self.find(solids, from, there, route) != Arrival::There {
            route.clear();
            return false;
        }
        let mut here = from;
        let corners = route.iter();
        let length: f32 = corners
            .map(|corner| flat(*corner - std::mem::replace(&mut here, *corner)).length())
            .sum();
        let is_short = length < LONGER.0 * flat(there - from).length() + LONGER.1;
        if !is_short {
            route.clear();
        }
        is_short
    }

    /// Fills `route` with the corners of the way to `goal`, its end included. Both places are for the soles.
    pub fn find(&mut self, solids: &Solids, from: Vec3, goal: Vec3, route: &mut Vec<Vec3>) -> Arrival {
        route.clear();
        let goal = self.ground.nearest(solids, goal, from, LEAST_ROOM).unwrap_or(goal);
        if self.is_clear(solids, from, goal) {
            route.push(goal);
            return Arrival::There;
        }
        let mut arrival = self.seek(solids, from, goal, false);
        if arrival == Arrival::Near && flat(goal - from).length() < 0.45 * CELL * SIDE as f32 {
            // Perhaps there is a gap that is only just wide enough.
            arrival = self.seek(solids, from, goal, true);
        }
        self.tighten(solids, from, route);
        arrival
    }

    /// A*. Leaves the way in `path`, from its end to its start.
    fn seek(&mut self, solids: &Solids, from: Vec3, goal: Vec3, is_narrow: bool) -> Arrival {
        self.search += 1;
        self.open.clear();
        self.path.clear();
        // Middle of the square with these numbers.
        let corner = ((from / CELL).floor() - Vec3::splat(SIDE as f32 / 2.0)) * CELL;
        let place = |x: i32, z: i32| corner + vec3(x as f32 + 0.5, 0.0, z as f32 + 0.5) * CELL;
        let number = |x: i32, z: i32| z as usize * SIDE + x as usize;
        let split = |cell: usize| ((cell % SIDE) as i32, (cell / SIDE) as i32);
        // A little more than the least that is left. So it runs for the goal and looks at far fewer squares, and what the way gets
        // longer by, tightening takes away again.
        let left = |cell: usize| {
            let (x, z) = split(cell);
            let way = flat(goal - place(x, z)).abs();
            (1200.0 * (way.x.max(way.z) + 0.414 * way.x.min(way.z))) as u32
        };
        let start = number(SIDE as i32 / 2, SIDE as i32 / 2);
        self.cells[start] = Cell {
            search: self.search,
            level: from.y,
            is_free: true,
            is_on_top: self.is_perch(solids, from),
            ..Cell::default()
        };
        self.open.push((Reverse(left(start)), start as u32));
        let (mut best, mut best_left) = (start, left(start));
        let mut end = None;
        for _ in 0..if is_narrow { NARROW_PATIENCE } else { PATIENCE } {
            let Some((_, cell)) = self.open.pop() else { break };
            let cell = cell as usize;
            if std::mem::replace(&mut self.cells[cell].is_done, true) {
                continue;
            }
            let here = self.cells[cell];
            let (x, z) = split(cell);
            let there = place(x, z);
            if left(cell) < best_left {
                (best, best_left) = (cell, left(cell));
            }
            // From half a square away the rest is a straight line.
            if flat(goal - there).abs().max_element() <= 0.51 * CELL && (here.level - goal.y).abs() < 1.0 {
                end = Some(cell);
                break;
            }
            let mut is_open = [false; 8];
            for (index, (dx, dz, length)) in NEIGHBOURS.iter().enumerate() {
                let (nx, nz) = (x + dx, z + dz);
                if !(0..SIDE as i32).contains(&nx) || !(0..SIDE as i32).contains(&nz) {
                    continue;
                }
                let next = number(nx, nz);
                let known = self.cells[next];
                // Where nobody gets through on the ground he still may on top of it.
                let is_above = here.is_on_top && !(known.is_free || known.is_on_top || known.is_done);
                if known.search != self.search || is_above {
                    let middle = place(nx, nz).with_y(here.level);
                    let Some(level) = self.height(solids, middle, *length as f32 / 1000.0, here.is_on_top) else {
                        continue;
                    };
                    let gone = flat(middle - from).length();
                    let ends = gone.min(flat(middle - goal).length());
                    let room = if is_narrow { LEAST_ROOM } else { room(ends) };
                    let is_free = self.ground.is_free(middle.with_y(level), room);
                    let is_on_top = here.is_on_top
                        && !is_free
                        && (gone < CLOSE || gone < ON_TOP && self.ground.is_free(middle, room));
                    self.cells[next] = Cell {
                        search: self.search,
                        cost: u32::MAX,
                        level: if is_on_top { here.level } else { level },
                        is_free,
                        is_on_top,
                        ..Cell::default()
                    };
                }
                let neighbour = self.cells[next];
                is_open[index] = if neighbour.is_on_top {
                    here.is_on_top
                } else {
                    neighbour.is_free || flat(place(nx, nz) - from).length() < CLOSE
                };
                // No short cut across a corner that is not free.
                let is_across = index >= 4 && !(is_open[index - 4] && is_open[(index - 3) % 4]);
                if !is_open[index] || is_across || neighbour.is_done {
                    continue;
                }
                let least = if neighbour.is_on_top { BALANCE } else { 1.0 };
                let toil = least + (neighbour.level - here.level).abs();
                let cost = here.cost + (*length as f32 * toil) as u32;
                if cost < neighbour.cost {
                    self.cells[next].cost = cost;
                    self.cells[next].from = index as u8;
                    self.open.push((Reverse(cost + left(next)), next as u32));
                }
            }
        }
        let (mut cell, arrival) = match end {
            Some(cell) => (cell, Arrival::There),
            None => (best, Arrival::Near),
        };
        let last = cell;
        while cell != start {
            let (x, z) = split(cell);
            self.path.push(place(x, z).with_y(self.cells[cell].level));
            let (dx, dz, _) = NEIGHBOURS[self.cells[cell].from as usize];
            cell = number(x - dx, z - dz);
        }
        let end = self.path.first().copied().unwrap_or(from);
        if arrival == Arrival::There {
            // The goal itself instead of the middle of its square.
            if self.path.is_empty() {
                self.path.push(goal);
            } else {
                self.path[0] = goal.with_y(self.cells[last].level);
            }
        } else if self.is_clear(solids, end, goal) {
            // Its square is not free, but the goal in a corner of it is.
            self.path.insert(0, goal);
            return Arrival::There;
        }
        arrival
    }

    /// Leaves out every corner that one can pass straight.
    fn tighten(&mut self, solids: &Solids, from: Vec3, route: &mut Vec<Vec3>) {
        let mut here = from;
        // `path` leads from the goal to the start.
        let mut rest = self.path.len();
        while rest > 0 {
            // The farthest corner in sight, by halving. The nearest one always counts as such.
            let (mut seen, mut hidden) = (rest - 1, None);
            let mut look = 0;
            loop {
                if self.is_clear(solids, here, self.path[look]) {
                    seen = look;
                } else {
                    hidden = Some(look);
                }
                let nearest_hidden = hidden.map_or(0, |hidden| hidden + 1);
                if seen <= nearest_hidden {
                    break;
                }
                look = (seen + nearest_hidden) / 2;
            }
            here = self.path[seen];
            route.push(here);
            rest = seen;
        }
    }
}

fn room(from_end: f32) -> f32 {
    LEAST_ROOM + (ROOM - LEAST_ROOM) * (from_end / NARROW).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ts_collision::{Capsule, Floor, Mover, Nearby};
    use ts_core::Rng;

    fn trunk(x: f32, z: f32, radius: f32) -> Capsule {
        Capsule::new(vec3(x, -3.0, z), vec3(x, 40.0, z), radius)
    }

    fn hills(x: f32, z: f32) -> f32 {
        0.8 * libm(0.11 * x) * libm(0.09 * z + 1.0)
    }

    /// Any smooth wave will do.
    fn libm(x: f32) -> f32 {
        let x = (x / 3.2).rem_euclid(2.0) - 1.0;
        4.0 * x * (1.0 - x.abs())
    }

    fn on_hills(x: f32, z: f32) -> Vec3 {
        vec3(x, hills(x, z), z)
    }

    fn world(capsules: Vec<Capsule>, floors: Vec<Floor>) -> (Solids, Ways) {
        let solids = Solids::new(120.0, 121, hills, capsules, floors);
        let ways = Ways::new(&solids, Shape::HERO);
        (solids, ways)
    }

    fn length(from: Vec3, route: &[Vec3]) -> f32 {
        let mut here = from;
        let pieces = route
            .iter()
            .map(|corner| flat(*corner - std::mem::replace(&mut here, *corner)).length());
        pieces.sum()
    }

    #[test]
    fn an_open_way_is_straight() {
        let (solids, mut ways) = world(vec![trunk(0.0, 5.0, 1.0)], vec![]);
        let mut route = vec![];
        let goal = on_hills(20.0, -8.0);
        assert_eq!(ways.find(&solids, on_hills(0.0, 0.0), goal, &mut route), Arrival::There);
        assert!(route.len() == 1 && route[0].distance(goal) < 1e-3, "{route:?}");
    }

    #[test]
    fn a_way_leads_around_a_trunk_with_two_or_three_corners() {
        let (solids, mut ways) = world(vec![trunk(0.0, -6.0, 1.4)], vec![]);
        let (from, goal) = (on_hills(0.0, 0.0), on_hills(0.2, -12.0));
        let mut route = vec![];
        assert_eq!(ways.find(&solids, from, goal, &mut route), Arrival::There);
        assert!((2..=5).contains(&route.len()), "{route:?}");
        assert!(route.last().is_some_and(|end| flat(*end - goal).length() < 1e-3));
        assert!(length(from, &route) < 13.5, "a detour of {}", length(from, &route));
    }

    #[test]
    fn a_dead_end_is_left_again() {
        // A row of trunks like a horseshoe, open towards the start.
        let mut trunks = vec![];
        for i in -6..=6 {
            trunks.push(trunk(i as f32, -10.0, 0.7));
            if i <= 0 {
                trunks.push(trunk(-6.0, -10.0 - i as f32, 0.7));
                trunks.push(trunk(6.0, -10.0 - i as f32, 0.7));
            }
        }
        let (solids, mut ways) = world(trunks, vec![]);
        let (from, goal) = (on_hills(0.0, -6.0), on_hills(0.0, -14.0));
        let mut route = vec![];
        assert_eq!(ways.find(&solids, from, goal, &mut route), Arrival::There);
        assert!((16.0..32.0).contains(&length(from, &route)), "{}", length(from, &route));
    }

    #[test]
    fn a_click_on_a_trunk_leads_to_its_foot() {
        let (solids, mut ways) = world(vec![trunk(0.0, -9.0, 1.0)], vec![]);
        let mut route = vec![];
        assert_eq!(
            ways.find(&solids, on_hills(0.0, 0.0), on_hills(0.0, -8.8), &mut route),
            Arrival::There
        );
        let end = route[route.len() - 1];
        assert!((-8.0..-7.0).contains(&end.z), "{end}");
    }

    #[test]
    fn behind_a_trunk_is_the_first_place_on_its_far_side() {
        for radius in [0.15, 0.6, 2.5] {
            let (solids, ways) = world(vec![trunk(4.5, -6.0, radius)], vec![]);
            let ground = |x: f32, z: f32| vec3(x, solids.ground(x, z), z);
            for inside in [0.9, 0.0, -0.9] {
                let place = ways.beyond(&solids, ground(4.5, -6.0 + inside * radius), Vec3::NEG_Z);
                let gap = -6.0 - radius - place.z;
                assert!((0.4..0.9).contains(&gap), "{gap} m behind a trunk of radius {radius}");
                assert_eq!(place, ground(4.5, place.z));
            }
            let free = ground(8.0, -6.0);
            assert_eq!(ways.beyond(&solids, free, Vec3::NEG_Z), free);
        }
        // On a platform it does not lead over the rim, however little room there is.
        for (radius, end) in [(3.2, -1.75), (1.4, 0.5)] {
            let center = vec3(0.0, 10.0, 0.0);
            let (solids, ways) = world(vec![trunk(0.0, 0.0, 1.1)], vec![Floor { center, radius }]);
            let place = ways.beyond(&solids, vec3(0.0, 10.0, 0.5), Vec3::NEG_Z);
            assert!(place.distance(vec3(0.0, 10.0, end)) < 0.2, "{place}");
        }
    }

    #[test]
    fn a_way_leads_out_of_the_pocket_between_a_trunk_and_its_root() {
        // The root is too high to step over and leads away from the trunk, against the way of whoever runs ahead.
        let root = Capsule::new(vec3(1.2, 0.3, -6.0), vec3(2.6, 0.2, -3.6), 0.35);
        let (solids, mut ways) = world(vec![trunk(0.0, -6.0, 1.3), root], vec![]);
        let mut mover = Mover::at(Shape::HERO, on_hills(0.9, 0.0) + Vec3::Y * 0.05);
        let mut nearby = Nearby::default();
        (0..120).for_each(|_| mover.walk(&solids, &mut nearby, Vec3::NEG_Z * 6.0));
        assert!(mover.feet.z > -5.5, "nobody gets on there: {}", mover.feet);
        let mut route = vec![];
        assert!(ways.around(&solids, mover.feet, Vec3::NEG_Z, &mut route));
        assert!(route[route.len() - 1].z < -7.0, "{route:?}");
        for corner in &route {
            for _ in 0..200 {
                mover.walk(
                    &solids,
                    &mut nearby,
                    flat(corner - mover.feet).normalize_or_zero() * 6.0,
                );
                if flat(corner - mover.feet).length() < 0.2 {
                    break;
                }
            }
            assert!(
                flat(corner - mover.feet).length() < 0.3,
                "at {} on {route:?}",
                mover.feet
            );
        }
        // Nothing leads on from the rim of a platform.
        let floor = Floor {
            center: vec3(20.0, 10.0, 20.0),
            radius: 3.2,
        };
        let (solids, mut ways) = world(vec![], vec![floor]);
        assert!(!ways.around(&solids, vec3(20.0, 10.0, 17.0), Vec3::NEG_Z, &mut route) && route.is_empty());
    }

    #[test]
    fn nobody_runs_off_a_platform() {
        let floor = Floor {
            center: vec3(0.0, 10.0, 0.0),
            radius: 3.2,
        };
        let (solids, mut ways) = world(vec![trunk(0.0, 0.0, 1.1)], vec![floor]);
        let mut route = vec![];
        let from = vec3(0.0, 10.0, 2.5);
        // To the other side, around the trunk in the middle.
        assert_eq!(
            ways.find(&solids, from, vec3(0.3, 10.0, -2.6), &mut route),
            Arrival::There
        );
        assert!(
            route
                .iter()
                .all(|corner| corner.y == 10.0 && flat(*corner).length() < 3.2),
            "{route:?}"
        );
        // The ground below.
        assert_eq!(
            ways.find(&solids, from, on_hills(0.0, -20.0), &mut route),
            Arrival::Near
        );
        let end = route[route.len() - 1];
        assert!(end.y == 10.0 && end.z < -2.0, "stops at the rim: {end}");
        // Somebody on the ground does not get up by running.
        let below = on_hills(0.0, 9.0);
        assert_eq!(
            ways.find(&solids, below, vec3(0.0, 10.0, 2.5), &mut route),
            Arrival::Near
        );
        assert!(route[route.len() - 1].y < 2.0);
    }

    #[test]
    fn a_platform_can_be_crossed_in_every_direction() {
        let floor = Floor {
            center: vec3(3.0, 10.0, -18.0),
            radius: 3.2,
        };
        let (solids, mut ways) = world(vec![trunk(3.0, -18.0, 1.1)], vec![floor]);
        let mut rng = Rng::new(5, "platform");
        let mut place = || loop {
            let place = floor.center + rng.heading() * rng.range(1.5, 3.0);
            if ways_ground(&solids).is_free(place, 0.05) {
                return place;
            }
        };
        let mut route = vec![];
        for _ in 0..300 {
            let (from, goal) = (place(), place());
            assert_eq!(
                ways.find(&solids, from, goal, &mut route),
                Arrival::There,
                "{from} to {goal}"
            );
            assert!(length(from, &route) < 9.5, "{from} to {goal}: {route:?}");
            let mut mover = Mover::at(Shape::HERO, from + Vec3::Y * 0.02);
            for corner in &route {
                let mut steps = 0;
                while flat(corner - mover.feet).length() > 0.1 {
                    mover.walk(
                        &solids,
                        &mut Nearby::default(),
                        flat(corner - mover.feet).normalize() * 5.0,
                    );
                    steps += 1;
                    assert!(
                        steps < 200 && mover.feet.y > 9.9,
                        "at {} on the way to {corner} in {route:?}",
                        mover.feet
                    );
                }
            }
        }
    }

    /// Every way that is found can be run with the real controller, and nothing that can be reached is missed.
    #[test]
    fn ways_through_a_dense_forest_can_be_run() {
        let mut rng = Rng::new(3, "ways");
        let mut trunks = vec![];
        while trunks.len() < 260 {
            trunks.push(trunk(
                rng.range(-55.0, 55.0),
                rng.range(-55.0, 55.0),
                rng.range(0.2, 1.5),
            ));
        }
        let (solids, mut ways) = world(trunks, vec![]);
        let (mut route, mut nearby) = (vec![], Nearby::default());
        let mut place = || loop {
            let place = on_hills(rng.range(-50.0, 50.0), rng.range(-50.0, 50.0));
            if ways_ground(&solids).is_free(place, 0.05) {
                return place;
            }
        };
        let mut places: Vec<Vec3> = (0..60).map(|_| place()).collect();
        // Within the area of one search.
        places.sort_by(|a, b| a.x.total_cmp(&b.x));
        let mut arrivals = 0;
        for pair in places.windows(2).filter(|pair| pair[0].distance(pair[1]) < 38.0) {
            let arrival = ways.find(&solids, pair[0], pair[1], &mut route);
            assert_eq!(arrival, Arrival::There, "no way from {} to {}", pair[0], pair[1]);
            arrivals += 1;
            let mut mover = Mover::at(Shape::HERO, pair[0] + Vec3::Y * 0.05);
            for corner in &route {
                let mut steps = 0;
                while flat(corner - mover.feet).length() > 0.1 {
                    mover.walk(&solids, &mut nearby, flat(corner - mover.feet).normalize() * 5.0);
                    steps += 1;
                    assert!(steps < 900, "stuck at {} on the way to {corner}", mover.feet);
                }
            }
        }
        assert!(arrivals > 25, "{arrivals}");
    }

    fn ways_ground(solids: &Solids) -> Ground {
        Ground::new(solids, Shape::HERO)
    }
}
