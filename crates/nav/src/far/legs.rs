//! Turns the places that the search has found into a few legs.

use glam::Vec3;
use ts_collision::Solids;

use super::joins::Gate;
use super::squares::{self, Cell};
use super::{Atlas, Effort, Leg, NONE, Stage, Step};
use crate::{Ways, flat};

/// Longest leg on foot: [`Ways::find`] finds everything within this distance.
const LONGEST: f32 = 32.0;
/// So far before the end of one leg somebody already sees that of the next one, and runs on without braking.
const EARLY: f32 = 2.0;
/// Whoever is so close to the end of a leg has got there.
const NEXT: f32 = 1.0;

impl Atlas {
    /// The number of the leg to whose end somebody runs best from where he is now, so that he leaves out what is behind him: the last one
    /// before a vine to which a straight way leads, over at most 32 m, neither through a circle of the last question nor through more water.
    /// 0 if there is none.
    ///
    /// [`Ways::find`] knows nothing of circles and water. So whoever makes for a corner that this does not name may run right through them.
    pub fn ahead(&self, ways: &Ways, solids: &Solids, at: Vec3, legs: &[Leg]) -> usize {
        let mut wet = 0.0;
        let mut here = at;
        let mut best = 0;
        for (number, leg) in legs.iter().enumerate() {
            if leg.by.is_some() {
                // At the foot of a ladder or on its platform it is the next one.
                let is_here = number > 0 && flat(here - at).length() < NEXT && (here.y - at.y).abs() < NEXT;
                return if is_here { number } else { best };
            }
            wet += self.squares.wet(here, leg.to);
            here = leg.to;
            if flat(leg.to - at).length() < LONGEST && self.is_free_line(ways, solids, at, leg.to, wet) {
                best = number;
            }
        }
        best
    }

    /// Writes down every step of the way that was found: to a visit, or on to the place nearest to a goal that nobody reaches.
    pub(super) fn trace(&mut self, solids: &Solids, last: u32, near: Option<Vec3>) {
        let step = |at: Vec3, by: Option<usize>| Step { at, by, is_wet: false };
        self.path.clear();
        self.path.push(step(self.from, None));
        self.here = 0;
        // From the end to the start
        let mut chain = Vec::new();
        let mut index = last;
        while index != NONE {
            chain.push(index);
            index = self.visits[index as usize].from;
        }
        for (count, index) in chain.iter().rev().enumerate() {
            let visit = self.visits[*index as usize];
            let before = (count > 0).then(|| self.visits[visit.from as usize]);
            let ground = before.filter(|before| self.floor_of(before).is_none());
            let cell = self.squares.cell_at(visit.at);
            if let Some(join) = self.joins.get(visit.join as usize).copied() {
                if let (Some(before), Gate::At(door)) = (ground, join.gates[0]) {
                    self.follow(solids, before.at, door.cell);
                    // Through the gap, so that the leg before a ladder ends beside its foot.
                    if door.inside != door.cell {
                        self.step_onto(solids, door.inside);
                    }
                }
                self.path.push(step(join.end, join.by));
                if let (None, Gate::At(door)) = (self.floor_of(&visit), join.gates[1]) {
                    if door.inside != door.cell {
                        self.step_onto(solids, door.inside);
                    }
                    self.step_onto(solids, door.cell);
                }
            } else if visit.spot == self.goal_spot() {
                if let (Some(before), Some(cell)) = (ground, self.goal.cell) {
                    self.follow(solids, before.at, cell);
                }
                self.path.push(step(visit.at, None));
            } else if let Some(before) = ground {
                self.follow(solids, before.at, cell);
            } else if self.floor_of(&visit).is_none() {
                self.step_onto(solids, cell);
            }
        }
        let Some(place) = near else { return };
        match self.visits.get(last as usize).copied() {
            Some(visit) if self.floor_of(&visit).is_none() => {
                self.follow(solids, visit.at, self.squares.cell_at(place));
            }
            Some(_) => self.path.push(step(place, None)),
            None => {}
        }
    }

    /// Steps from cell to cell along the straight line between the middles of two of them, where [`Self::leads`] has found a way.
    pub(super) fn follow(&mut self, solids: &Solids, from: Vec3, to: Cell) {
        let mut here = self.squares.cell_at(from);
        let mut square = self.squares.square_of(here);
        let mut cells = self.squares.together(square, self.open_cells(square), here.bit());
        // The cells of every square that he can reach, and those over which he gets into it
        let mut line = vec![(square, cells, 0, (0, 0), 0)];
        for (side, index) in self.squares.borders(from, self.squares.middle(to)) {
            let Some(next) = self.squares.beside(square, side) else {
                return;
            };
            let open = self.open_cells(next);
            let doors = self.squares.beyond(square, next, cells, side) & open & squares::near(side, index);
            cells = self.squares.together(next, open, doors);
            square = next;
            line.push((square, cells, doors, side, index));
        }
        // Not all of them lead on. So the cells where he crosses the borders are chosen from the end.
        let mut ends = vec![to];
        for (square, cells, doors, side, index) in line[1..].iter().rev() {
            let leading = self.squares.together(*square, *cells, ends[ends.len() - 1].bit());
            let places = squares::bits(doors & leading).map(|bit| self.squares.cell(*square, bit));
            let aside = |cell: &Cell| {
                let row = if side.0 == 0 { cell.x } else { cell.z };
                (row.rem_euclid(squares::SIDE) - index).abs()
            };
            let Some(door) = places.min_by_key(aside) else { return };
            ends.push(door);
            ends.push(door.beside((-side.0, -side.1)));
        }
        for (square, cells, ..) in line {
            if let Some(end) = ends.pop() {
                self.cross(solids, square, cells, here, end);
                here = end;
            }
            if let Some(door) = ends.pop() {
                self.step_onto(solids, door);
                here = door;
            }
        }
    }

    pub(super) fn step_onto(&mut self, solids: &Solids, cell: Cell) {
        self.path.push(Step {
            at: self.on_ground(solids, cell),
            by: None,
            is_wet: self.squares.is_wet(cell),
        });
    }

    /// Steps through the cells of a square from one of them to another, from neighbour to neighbour.
    pub(super) fn cross(&mut self, solids: &Solids, square: usize, cells: u64, from: Cell, to: Cell) {
        // All cells within 0, 1, 2 ... steps of the end
        let mut layers = [0; u64::BITS as usize];
        let (mut count, mut reached) = (0, to.bit());
        while reached & from.bit() == 0 && count < layers.len() {
            layers[count] = reached;
            count += 1;
            reached = self.squares.grown(square, reached) & cells;
        }
        let mut here = from;
        for layer in layers[..count].iter().rev() {
            let next =
                squares::bits(self.squares.grown(square, here.bit()) & layer).map(|bit| self.squares.cell(square, bit));
            let left = |cell: &Cell| (cell.x - to.x).pow(2) + (cell.z - to.z).pow(2);
            let Some(next) = next.min_by_key(left) else { return };
            here = next;
            self.step_onto(solids, here);
        }
    }

    /// Leaves out every step that one can pass straight, one leg after the other.
    pub(super) fn pull(&mut self, ways: &Ways, solids: &Solids, effort: &mut Effort) -> Option<Stage> {
        /// Steps that are looked at for one leg.
        const STEPS: usize = 48;
        while self.here + 1 < self.path.len() {
            if effort.is_over() {
                return None;
            }
            let (here, next) = (self.here, self.here + 1);
            if let Step { at, by: Some(by), .. } = self.path[next] {
                self.legs.push(Leg { to: at, by: Some(by) });
                self.here = next;
                continue;
            }
            let from = self.path[here].at;
            let steps = self.path[next..].iter().take(STEPS);
            let steps = steps.take_while(|step| step.by.is_none() && flat(step.at - from).length() < LONGEST - EARLY);
            let last = here + steps.count().max(1);
            // The farthest one in sight, by halving. The next one counts as such in any case.
            let (mut seen, mut hidden, mut look) = (next, last + 1, last);
            while seen + 1 < hidden {
                for place in squares::steps(from, self.path[look].at) {
                    let square = self.squares.square_of(self.squares.cell_at(place));
                    self.know(ways, solids, square, effort)?;
                }
                let metres = flat(self.path[look].at - from).length();
                let cost = if self.is_straight(ways, solids, here, look) {
                    seen = look;
                    Effort::CLEAR_METRE
                } else {
                    hidden = look;
                    Effort::METRE
                };
                effort.0 -= (cost * metres) as i64;
                look = (seen + hidden) / 2;
            }
            effort.0 -= 1;
            self.legs.push(Leg {
                to: self.path[seen].at,
                by: None,
            });
            self.here = seen;
        }
        Some(Stage::Idle)
    }

    /// Whether everything between two steps can be left out: nothing stands in the way, and the straight way is not wetter.
    pub(super) fn is_straight(&self, ways: &Ways, solids: &Solids, here: usize, there: usize) -> bool {
        let (from, to) = (self.path[here].at, self.path[there].at);
        let steps = self.path[here + 1..=there].iter();
        let wet = steps.filter(|step| step.is_wet).count() as f32;
        self.is_free_line(ways, solids, from, to, wet)
    }

    /// Whether a straight way leads through no circle, through about so many metres of water at most, and past everything solid.
    fn is_free_line(&self, ways: &Ways, solids: &Solids, from: Vec3, to: Vec3, wet: f32) -> bool {
        self.circles.iter().all(|circle| circle.gap(from, to) >= 0.0)
            && self.squares.wet(from, to) <= wet + 0.5
            && ways.is_clear(solids, from, to)
    }
}
