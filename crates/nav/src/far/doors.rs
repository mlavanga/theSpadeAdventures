//! How one gets from the map to a place on the ground that is not in the open: a goal between roots, or the foot of a ladder.

use glam::Vec3;
use ts_collision::Solids;

use super::joins::{Gate, Join};
use super::squares::{self, Cell, SIDES};
use super::{Atlas, Effort};
use crate::{Ways, flat};

/// Cells to every side in which one looks for the way to a place on the ground that is not free itself.
const CLOSE: i32 = 3;
/// So many cells away from the middle of something large one is still beside it.
pub const BESIDE: i32 = 24;

/// How one gets to a place on the ground.
#[derive(Clone, Copy, PartialEq)]
pub struct Door {
    /// From here, which is not closed in unless `is_closed`.
    pub cell: Cell,
    /// The open cell next to the place. The same one, if the place is not in a pocket.
    pub inside: Cell,
    /// Whether nothing is between the place and that cell.
    pub is_clear: bool,
    /// It is in a small pocket from which no way leads out.
    pub is_closed: bool,
}

impl Atlas {
    /// The cell from which one gets to a place on the ground.
    ///
    /// Gaps that are little wider than a body can lie between the cells of the map, so that a place behind them seems to be closed in. Then
    /// the door is outside, where a straight line leads out over such a gap.
    pub(super) fn door(
        &mut self,
        ways: &Ways,
        solids: &Solids,
        place: Vec3,
        reach: i32,
        effort: &mut Effort,
    ) -> Option<Option<Door>> {
        self.pocket.clear();
        let Some((cell, is_clear)) = self.next_to(ways, solids, place, reach, effort)? else {
            return Some(None);
        };
        let mut door = Door {
            cell,
            inside: cell,
            is_clear,
            is_closed: false,
        };
        let mut pocket = std::mem::take(&mut self.pocket);
        let is_pocket = self.flood(ways, solids, cell, &mut pocket, effort)?;
        self.pocket = pocket;
        if is_pocket {
            match self.way_out(ways, solids, effort)? {
                Some(outside) => door.cell = outside,
                None => door.is_closed = true,
            }
        } else {
            self.pocket.clear();
        }
        Some(Some(door))
    }

    /// The nearest open cell to a place with nothing in between, and whether that is so. If there is none, just the nearest one within
    /// `reach` cells. Those in `pocket` do not count.
    pub(super) fn next_to(
        &mut self,
        ways: &Ways,
        solids: &Solids,
        place: Vec3,
        reach: i32,
        effort: &mut Effort,
    ) -> Option<Option<(Cell, bool)>> {
        const CELLS: usize = ((2 * CLOSE + 1) * (2 * CLOSE + 1)) as usize;
        let middle = self.squares.cell_at(place);
        let mut near = [(f32::MAX, middle); CELLS];
        let mut count = 0;
        for ring in 0..=reach {
            let mut best = (f32::MAX, middle);
            for cell in squares::around(middle, ring, 1) {
                if !self.squares.is_inside(cell) {
                    continue;
                }
                self.know(ways, solids, self.squares.square_of(cell), effort)?;
                if !self.is_open(cell) || self.is_in_pocket(cell) {
                    continue;
                }
                let gap = flat(self.squares.middle(cell) - place).length();
                if ring <= CLOSE {
                    near[count] = (gap, cell);
                    count += 1;
                } else if gap < best.0 {
                    best = (gap, cell);
                }
            }
            if ring == CLOSE.min(reach) && count > 0 {
                let near = &mut near[..count];
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                let there = |cell: Cell| self.on_ground(solids, cell);
                let clear = near.iter().find(|(_, cell)| ways.is_clear(solids, place, there(*cell)));
                return Some(Some(clear.map_or((near[0].1, false), |(_, cell)| (*cell, true))));
            }
            if best.0 < f32::MAX {
                return Some(Some((best.1, false)));
            }
        }
        Some(None)
    }

    pub(super) fn is_in_pocket(&self, cell: Cell) -> bool {
        let square = self.squares.square_of(cell);
        self.pocket
            .iter()
            .any(|(other, cells)| *other == square && cells & cell.bit() != 0)
    }

    /// Notes all cells that hang together with one of them. Returns whether they are only a few, so that something closes them in.
    pub(super) fn flood(
        &mut self,
        ways: &Ways,
        solids: &Solids,
        cell: Cell,
        cells: &mut Vec<(usize, u64)>,
        effort: &mut Effort,
    ) -> Option<bool> {
        /// More than these are not a pocket.
        const FEW: u32 = 64;
        cells.clear();
        let square = self.squares.square_of(cell);
        cells.push((
            square,
            self.squares.together(square, self.open_cells(square), cell.bit()),
        ));
        let (mut index, mut count) = (0, 0);
        while let Some((square, patch)) = cells.get(index).copied() {
            index += 1;
            count += patch.count_ones();
            if count > FEW {
                return Some(false);
            }
            for side in SIDES {
                let Some(next) = self.squares.beside(square, side) else {
                    continue;
                };
                self.know(ways, solids, next, effort)?;
                let open = self.open_cells(next);
                let doors = self.squares.beyond(square, next, patch, side) & open;
                let known = cells
                    .iter()
                    .filter(|(other, _)| *other == next)
                    .fold(0, |known, (_, more)| known | more);
                let more = self.squares.together(next, open, doors) & !known;
                if more != 0 {
                    cells.push((next, more));
                }
            }
        }
        Some(true)
    }

    /// The nearest cell outside of the pocket to which a straight line leads from one in it.
    pub(super) fn way_out(&mut self, ways: &Ways, solids: &Solids, effort: &mut Effort) -> Option<Option<Cell>> {
        /// Longest line, in cells.
        const REACH: i32 = 3;
        for ring in 1..=REACH {
            for index in 0..self.pocket.len() {
                let (square, cells) = self.pocket[index];
                for bit in squares::bits(cells) {
                    let inside = self.squares.cell(square, bit);
                    let from = self.on_ground(solids, inside);
                    for outside in squares::around(inside, ring, 1) {
                        if !self.squares.is_inside(outside) {
                            continue;
                        }
                        self.know(ways, solids, self.squares.square_of(outside), effort)?;
                        if !self.is_open(outside) || self.is_in_pocket(outside) {
                            continue;
                        }
                        let to = self.on_ground(solids, outside);
                        let is_shut = self.circles.iter().any(|circle| circle.gap(from, to) < 0.0);
                        if is_shut || !ways.is_clear(solids, from, to) {
                            continue;
                        }
                        // It may be one more pocket, such as the gap itself.
                        let mut others = Vec::new();
                        if !self.flood(ways, solids, outside, &mut others, effort)? {
                            return Some(Some(outside));
                        }
                    }
                }
            }
        }
        Some(None)
    }

    /// The nearest cell to a goal in a closed hole where nothing closes it in, unless a ladder leads into the hole.
    pub(super) fn beside_holes(
        &mut self,
        ways: &Ways,
        solids: &Solids,
        goal: Vec3,
        inside: Cell,
        effort: &mut Effort,
    ) -> Option<Option<Cell>> {
        /// Between large roots one hole lies beside the other.
        const HOLES: usize = 32;
        let mut holes = Vec::new();
        self.flood(ways, solids, inside, &mut holes, effort)?;
        self.pocket.clone_from(&holes);
        for (square, _) in &holes {
            for foot in self.feet_in(*square as u32) {
                let foot = self.squares.cell_at(self.joins[self.feet[foot].1 as usize].begin);
                let mut around = (0..=CLOSE).flat_map(|ring| squares::around(foot, ring, 1));
                if around.any(|cell| self.is_in_pocket(cell)) {
                    return Some(None);
                }
            }
        }
        for _ in 0..HOLES {
            let Some((cell, _)) = self.next_to(ways, solids, goal, BESIDE, effort)? else {
                break;
            };
            if !self.flood(ways, solids, cell, &mut holes, effort)? {
                return Some(Some(cell));
            }
            self.pocket.extend_from_slice(&holes);
        }
        Some(None)
    }

    /// Finds out how one gets to the beginning (0) or from the end (1) of a join on the ground.
    pub(super) fn open_gate(
        &mut self,
        ways: &Ways,
        solids: &Solids,
        join: u32,
        end: usize,
        effort: &mut Effort,
    ) -> Option<()> {
        let Join {
            begin,
            end: last,
            gates,
            ..
        } = self.joins[join as usize];
        if gates[end] == Gate::Unknown {
            let place = if end == 0 { begin } else { last };
            let door = self.door(ways, solids, place, CLOSE, effort)?;
            effort.0 -= Effort::GATE;
            self.joins[join as usize].gates[end] = door.map_or(Gate::Shut, Gate::At);
        }
        Some(())
    }
}
