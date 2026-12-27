//! The search for the fastest way over squares, platforms and joins.

use std::cmp::Reverse;

use glam::Vec3;
use ts_collision::Solids;

use super::doors::{BESIDE, Door};
use super::joins::{Gate, Join, floor_at, onto};
use super::squares::{self, Cell, SIDES};
use super::{Atlas, Effort, Goal, NONE, Stage, Visit};
use crate::search::LEAST_ROOM;
use crate::{Ways, flat};

impl Atlas {
    pub(super) fn begin(&mut self, ways: &Ways, solids: &Solids, effort: &mut Effort) -> Option<Stage> {
        let Some(to) = self.to else { return Some(Stage::Idle) };
        let floor = self.floor_below(solids, to);
        let level = floor.map_or_else(|| solids.ground(to.x, to.z), |floor| self.floors[floor].center.y);
        let to = to.with_y(level);
        let free = ways.ground.nearest(solids, to, self.from, LEAST_ROOM);
        let to = free.unwrap_or(to);
        let mut end = None;
        if floor.is_none() {
            end = self.door(ways, solids, to, BESIDE, effort)?;
        }
        let start = self.floor_below(solids, self.from);
        let mut begins = None;
        if start.is_none() {
            // From a stone or a trunk the way begins where he gets down.
            let from = if ways.is_perch(solids, self.from) {
                self.from
            } else {
                self.from.with_y(solids.ground(self.from.x, self.from.z))
            };
            begins = self.door(ways, solids, from, BESIDE, effort)?;
            self.from = from;
        }
        if let (Some(begins), Some(end)) = (&mut begins, &mut end)
            && self.is_in_pocket(end.inside)
        {
            // Both are in the same pocket, so nobody has to leave it.
            (begins.cell, end.cell, end.is_closed) = (begins.inside, end.inside, false);
        }
        if let Some(closed) = end.as_mut().filter(|end| end.is_closed)
            && let Some(cell) = self.beside_holes(ways, solids, to, closed.inside, effort)?
        {
            (closed.cell, closed.is_clear) = (cell, false);
        }
        self.goal = match (floor, end) {
            (Some(floor), _) => Goal {
                spot: (self.squares.count() + floor) as u32,
                cell: None,
                place: to,
            },
            (None, Some(Door { cell, is_clear, .. })) => Goal {
                spot: self.squares.square_of(cell) as u32,
                cell: Some(cell),
                place: if is_clear && free.is_some() {
                    to
                } else {
                    self.on_ground(solids, cell)
                },
            },
            (None, None) => Goal {
                spot: NONE,
                cell: None,
                place: to,
            },
        };
        self.visits.clear();
        self.open.clear();
        self.current = NONE;
        self.first.fill(NONE);
        self.nearest = (f32::MAX, NONE, self.from);
        self.legs.clear();
        let start = match (start, begins) {
            (Some(floor), _) => Some((self.squares.count() + floor, 0, self.from)),
            (None, Some(Door { cell, .. })) => {
                let square = self.squares.square_of(cell);
                let cells = self.squares.together(square, self.open_cells(square), cell.bit());
                Some((square, cells, self.squares.middle(cell)))
            }
            // He stands where nobody gets away.
            (None, None) => None,
        };
        if let Some((spot, cells, at)) = start {
            self.reach(spot as u32, cells, at, 0.0, NONE, NONE);
        }
        Some(Stage::Search)
    }

    /// The platform on which somebody stands, though perhaps with half a foot over its rim.
    pub(super) fn floor_below(&self, solids: &Solids, place: Vec3) -> Option<usize> {
        const HALF_A_FOOT: f32 = 0.35;
        let above = |level: f32| (level - place.y).abs();
        let ground = solids.ground(place.x, place.z);
        floor_at(&self.floors, place, HALF_A_FOOT).filter(|floor| above(self.floors[*floor].center.y) <= above(ground))
    }

    /// Seconds from a place on, if nothing is in the way.
    pub(super) fn left(&self, at: Vec3) -> f32 {
        flat(self.goal.place - at).length() / self.fastest
    }

    /// Seconds for a straight way over the ground.
    pub(super) fn run(&self, from: Vec3, to: Vec3) -> f32 {
        (flat(to - from).length() + (self.rates.water - 1.0) * self.squares.wet(from, to)) / self.rates.run
    }

    pub(super) fn goal_spot(&self) -> u32 {
        (self.first.len() - 1) as u32
    }

    /// The platform of a visit, or nothing on the ground.
    pub(super) fn floor_of(&self, visit: &Visit) -> Option<usize> {
        (visit.spot as usize).checked_sub(self.squares.count())
    }

    /// Notes a place that can be reached, if there is no better way to it.
    pub(super) fn reach(&mut self, spot: u32, cells: u64, at: Vec3, cost: f32, from: u32, join: u32) {
        let left = self.left(at);
        let mut visit = Visit {
            spot,
            cells,
            at,
            cost,
            left,
            from,
            join,
            next: self.first[spot as usize],
            is_done: false,
        };
        if !self.is_better(spot, cells, cost + left) {
            return;
        }
        let index = if let Some(index) = self.visit_of(spot, cells) {
            let known = &mut self.visits[index as usize];
            visit.next = known.next;
            *known = visit;
            index
        } else {
            self.visits.push(visit);
            self.first[spot as usize] = self.visits.len() as u32 - 1;
            self.first[spot as usize]
        };
        // In milliseconds. Of two that are as good the later one is nearer to the goal.
        self.open.push((Reverse(((cost + left) * 1000.0) as u32), index));
    }

    pub(super) fn search(&mut self, ways: &Ways, solids: &Solids, effort: &mut Effort) -> Option<Stage> {
        loop {
            if self.current == NONE {
                let Some((_, index)) = self.open.pop() else { break };
                if std::mem::replace(&mut self.visits[index as usize].is_done, true) {
                    continue;
                }
                self.current = index;
            }
            let (index, visit) = (self.current, self.visits[self.current as usize]);
            if visit.spot == self.goal_spot() {
                self.arrives = true;
                self.trace(solids, index, None);
                return Some(Stage::Pull);
            }
            if effort.is_over() {
                return None;
            }
            // If this has to wait it begins anew in the next step. What it has found by then stays as it is.
            self.know_around(ways, solids, &visit, effort)?;
            match self.floor_of(&visit) {
                Some(floor) => self.leave_floor(index, &visit, floor),
                None => self.leave_square(ways, solids, index, &visit, effort)?,
            }
            effort.0 -= Effort::VISIT;
            self.current = NONE;
        }
        self.arrives = false;
        let (_, index, place) = self.nearest;
        self.trace(solids, index, Some(place));
        Some(Stage::Pull)
    }

    /// Everything that is needed to go on from a visit.
    pub(super) fn know_around(
        &mut self,
        ways: &Ways,
        solids: &Solids,
        visit: &Visit,
        effort: &mut Effort,
    ) -> Option<()> {
        if let Some(floor) = self.floor_of(visit) {
            for join in self.leaving(floor) {
                if self.joins[join as usize].to.is_none() {
                    self.open_gate(ways, solids, join, 1, effort)?;
                }
            }
            return Some(());
        }
        for side in SIDES {
            if let Some(next) = self.squares.beside(visit.spot as usize, side) {
                self.know(ways, solids, next, effort)?;
            }
        }
        for foot in self.feet_in(visit.spot) {
            let join = self.feet[foot].1;
            self.open_gate(ways, solids, join, 0, effort)?;
            if self.joins[join as usize].to.is_none() {
                self.open_gate(ways, solids, join, 1, effort)?;
            }
        }
        Some(())
    }

    /// The joins that begin on a platform.
    pub(super) fn leaving(&self, floor: usize) -> std::ops::Range<u32> {
        let begins = |floor: u32| self.joins.partition_point(|join| join.from.unwrap_or(NONE) < floor) as u32;
        begins(floor as u32)..begins(floor as u32 + 1)
    }

    /// Where in the list `feet` those of a square are.
    pub(super) fn feet_in(&self, square: u32) -> std::ops::Range<usize> {
        let begins = |square: u32| self.feet.partition_point(|(other, _)| *other < square);
        begins(square)..begins(square + 1)
    }

    pub(super) fn leave_floor(&mut self, index: u32, visit: &Visit, floor: usize) {
        if self.goal.spot == visit.spot {
            let cost = visit.cost + flat(self.goal.place - visit.at).length() / self.rates.run;
            self.reach(self.goal_spot(), 0, self.goal.place, cost, index, NONE);
        }
        let place = onto(&self.floors[floor], self.goal.place);
        self.note(index, place, place.distance(self.goal.place));
        for join in self.leaving(floor) {
            let gone = flat(self.joins[join as usize].begin - visit.at).length() / self.rates.run;
            self.take(index, visit.cost + gone, join);
        }
    }

    /// Remembers the place nearest to the goal, in case nobody gets there.
    pub(super) fn note(&mut self, index: u32, place: Vec3, gap: f32) {
        if gap < self.nearest.0 {
            self.nearest = (gap, index, place);
        }
    }

    pub(super) fn leave_square(
        &mut self,
        ways: &Ways,
        solids: &Solids,
        index: u32,
        visit: &Visit,
        effort: &mut Effort,
    ) -> Option<()> {
        let square = visit.spot as usize;
        if let Some(cell) = self.goal.cell
            && self.goal.spot == visit.spot
            && visit.cells & cell.bit() != 0
        {
            let (cost, from) = self.run_to(ways, solids, index, cell, effort)?;
            let cost = cost + self.run(self.squares.middle(cell), self.goal.place);
            self.reach(self.goal_spot(), 0, self.goal.place, cost, from, NONE);
        }
        // Whoever cannot get up to a goal at least gets below it.
        let goal = self.goal.place;
        for bit in squares::bits(visit.cells) {
            let place = self.squares.middle(self.squares.cell(square, bit));
            self.note(index, place, flat(place - goal).length());
        }
        let corner = self.visits[self.corner_of(index, visit) as usize];
        for side in SIDES {
            let Some(next) = self.squares.beside(square, side) else {
                continue;
            };
            let open = self.open_cells(next);
            let mut doors = self.squares.beyond(square, next, visit.cells, side) & open;
            while doors != 0 {
                let cells = self.squares.together(next, open, 1 << doors.trailing_zeros());
                // Where the border is crossed is up to the way: as straight as possible, and dry if that is not much longer.
                let places = squares::bits(doors & cells).map(|bit| {
                    let cell = self.squares.cell(next, bit);
                    let place = self.squares.middle(cell);
                    let water = (self.rates.water - 1.0) * self.squares.wet(visit.at, place);
                    let gone = (flat(place - corner.at).length() + water) / self.rates.run;
                    (gone + self.left(place), cell)
                });
                let best = places.min_by(|a, b| a.0.total_cmp(&b.0));
                doors &= !cells;
                let Some((_, cell)) = best else { continue };
                let at = self.squares.middle(cell);
                let least = corner.cost + flat(at - corner.at).length() / self.rates.run + self.left(at);
                if self.is_better(next as u32, cells, least) {
                    let (cost, from) = self.run_to(ways, solids, index, cell, effort)?;
                    self.reach(next as u32, cells, at, cost, from, NONE);
                }
            }
        }
        for foot in self.feet_in(visit.spot) {
            let join = self.feet[foot].1;
            let Join { begin, gates, .. } = self.joins[join as usize];
            if let Gate::At(Door { cell, .. }) = gates[0]
                && self.squares.square_of(cell) == square
                && visit.cells & cell.bit() != 0
            {
                let (cost, from) = self.run_to(ways, solids, index, cell, effort)?;
                self.take(from, cost + self.run(self.squares.middle(cell), begin), join);
            }
        }
        Some(())
    }

    /// The visit from which a straight way over the ground leads to this one, or itself.
    pub(super) fn corner_of(&self, index: u32, visit: &Visit) -> u32 {
        if visit.join == NONE && visit.from != NONE {
            visit.from
        } else {
            index
        }
    }

    /// The best way on foot over a visit to a cell in its square or right beside it: when he is there, and from which corner he comes.
    pub(super) fn run_to(
        &mut self,
        ways: &Ways,
        solids: &Solids,
        index: u32,
        cell: Cell,
        effort: &mut Effort,
    ) -> Option<(f32, u32)> {
        /// Longest straight line. A corner now and then costs next to nothing, but every visit would look along the whole line again.
        const LONGEST: f32 = 200.0;
        let (visit, at) = (self.visits[index as usize], self.squares.middle(cell));
        let over_here = (visit.cost + self.run(visit.at, at), index);
        let from = self.corner_of(index, &visit);
        if from != index {
            let corner = self.visits[from as usize];
            if flat(at - corner.at).length() < LONGEST && self.leads(ways, solids, corner.at, at, effort)? {
                let straight = corner.cost + self.run(corner.at, at);
                if straight <= over_here.0 {
                    return Some((straight, from));
                }
            }
        }
        Some(over_here)
    }

    /// Whether a way over the ground can follow the straight line between the middles of two cells, with small detours around trunks.
    pub(super) fn leads(
        &mut self,
        ways: &Ways,
        solids: &Solids,
        from: Vec3,
        to: Vec3,
        effort: &mut Effort,
    ) -> Option<bool> {
        let start = self.squares.cell_at(from);
        let mut square = self.squares.square_of(start);
        let mut cells = self.squares.together(square, self.open_cells(square), start.bit());
        for (count, (side, index)) in self.squares.borders(from, to).enumerate() {
            let Some(next) = self.squares.beside(square, side) else {
                return Some(false);
            };
            self.know(ways, solids, next, effort)?;
            effort.0 -= i64::from(count % Effort::LINE == 0);
            let open = self.open_cells(next);
            let doors = self.squares.beyond(square, next, cells, side) & open & squares::near(side, index);
            if doors == 0 {
                return Some(false);
            }
            cells = self.squares.together(next, open, doors);
            square = next;
        }
        Some(cells & self.squares.cell_at(to).bit() != 0)
    }

    /// Whether nobody has got there in so many seconds, those to the goal included.
    pub(super) fn is_better(&self, spot: u32, cells: u64, seconds: f32) -> bool {
        self.visit_of(spot, cells).is_none_or(|index| {
            let known = &self.visits[index as usize];
            !known.is_done && seconds < known.cost + known.left
        })
    }

    pub(super) fn visit_of(&self, spot: u32, cells: u64) -> Option<u32> {
        let mut index = self.first[spot as usize];
        while index != NONE && self.visits[index as usize].cells != cells {
            index = self.visits[index as usize].next;
        }
        (index != NONE).then_some(index)
    }

    /// Goes on from a visit over a vine or onto another floor. He is at the beginning of the join after `cost` seconds.
    pub(super) fn take(&mut self, index: u32, cost: f32, number: u32) {
        let join = self.joins[number as usize];
        if join.is_closed {
            return;
        }
        let cost = cost + join.cost;
        match (join.to, join.gates[1]) {
            (Some(floor), _) => {
                let spot = self.squares.count() as u32 + floor;
                self.reach(spot, 0, join.end, cost, index, number);
            }
            (None, Gate::At(Door { cell, .. })) => {
                let square = self.squares.square_of(cell);
                let cells = self.squares.together(square, self.open_cells(square), cell.bit());
                let at = self.squares.middle(cell);
                self.reach(square as u32, cells, at, cost + self.run(join.end, at), index, number);
            }
            _ => {}
        }
    }
}
