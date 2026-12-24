//! The ground in squares of 8 m, with a few bits per metre.

use glam::{Vec3, vec3};
use ts_collision::Solids;

use crate::ground::{MOST_ROOM, SLOPE};
use crate::{Ways, flat};

/// Cells along the side of a square. A cell is one metre wide.
pub const SIDE: i32 = 8;
/// Room around a body in the middle of a wide cell. It is so much that nothing thin can stand between two such cells and stop him there.
const WIDE: f32 = MOST_ROOM;
/// And in the middle of a narrow one. Whether one gets from there to the next cell has to be looked at.
const NARROW: f32 = 0.05;
/// The first and the last column of a square.
const FIRST: u64 = 0x0101_0101_0101_0101;
const LAST: u64 = FIRST << 7;

/// The four neighbours of a cell or of a square.
pub const SIDES: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// A cell, counted from the corner of the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub x: i32,
    pub z: i32,
}

impl Cell {
    /// Its bit in its square.
    pub fn bit(self) -> u64 {
        1 << (self.z.rem_euclid(SIDE) * SIDE + self.x.rem_euclid(SIDE))
    }

    pub fn beside(self, (dx, dz): (i32, i32)) -> Self {
        Self {
            x: self.x + dx,
            z: self.z + dz,
        }
    }
}

/// The cells of a square around the row or column with this number in which a way comes in over one side.
pub fn near(side: (i32, i32), index: i32) -> u64 {
    /// A way may pass a trunk so many cells beside the straight line.
    const ASIDE: i32 = 4;
    let (first, last) = ((index - ASIDE).max(0), (index + ASIDE).min(SIDE - 1));
    let cells = (0xFF_u64 >> (SIDE - 1 - last + first)) << first;
    if side.0 == 0 {
        // Columns
        cells * FIRST
    } else {
        bits(cells).fold(0, |rows, row| rows | 0xFF << (row as i32 * SIDE))
    }
}

pub fn bits(mut cells: u64) -> impl Iterator<Item = u32> {
    std::iter::from_fn(move || {
        let bit = (cells != 0).then(|| cells.trailing_zeros())?;
        cells &= cells - 1;
        Some(bit)
    })
}

pub struct Squares {
    /// Half of the side of the world in metres.
    half: f32,
    /// Squares per side.
    side: i32,
    /// The cells of every square where a body can stand.
    free: Vec<u64>,
    /// Those from where it gets to the next one along x, and along z. The next one may be in the next square.
    steps: Vec<[u64; 2]>,
    /// Those where it would wade.
    wet: Vec<u64>,
    is_known: Vec<bool>,
    unknown: usize,
    /// Whether any water has been seen.
    has_water: bool,
}

impl Squares {
    pub fn new(solids: &Solids) -> Self {
        let half = 0.5 * solids.terrain().scale().x;
        let side = (2.0 * half / SIDE as f32).ceil().max(1.0) as i32;
        let count = (side * side) as usize;
        Self {
            half,
            side,
            free: vec![0; count],
            steps: vec![[0; 2]; count],
            wet: vec![0; count],
            is_known: vec![false; count],
            unknown: count,
            has_water: false,
        }
    }

    pub fn count(&self) -> usize {
        self.free.len()
    }

    pub fn unknown(&self) -> usize {
        self.unknown
    }

    pub fn is_known(&self, square: usize) -> bool {
        self.is_known[square]
    }

    /// The cell at a place, or the last one before the end of the world.
    pub fn cell_at(&self, place: Vec3) -> Cell {
        let index = |x: f32| ((x + self.half) as i32).clamp(0, self.side * SIDE - 1);
        Cell {
            x: index(place.x),
            z: index(place.z),
        }
    }

    pub fn is_inside(&self, cell: Cell) -> bool {
        let all = 0..self.side * SIDE;
        all.contains(&cell.x) && all.contains(&cell.z)
    }

    /// The middle of a cell, without its height.
    pub fn middle(&self, cell: Cell) -> Vec3 {
        let place = |index: i32| index as f32 + 0.5 - self.half;
        vec3(place(cell.x), 0.0, place(cell.z))
    }

    pub fn square_of(&self, cell: Cell) -> usize {
        (cell.z / SIDE * self.side + cell.x / SIDE) as usize
    }

    /// The first cell of a square.
    fn corner(&self, square: usize) -> Cell {
        let square = square as i32;
        Cell {
            x: square % self.side * SIDE,
            z: square / self.side * SIDE,
        }
    }

    pub fn cell(&self, square: usize, bit: u32) -> Cell {
        let bit = bit as i32;
        self.corner(square).beside((bit % SIDE, bit / SIDE))
    }

    /// The square on one side of another one.
    pub fn beside(&self, square: usize, (dx, dz): (i32, i32)) -> Option<usize> {
        let next = self.corner(square).beside((dx * SIDE, dz * SIDE));
        self.is_inside(next).then(|| self.square_of(next))
    }

    /// Squares on a ring around one of them.
    pub fn ring(&self, square: usize, ring: i32) -> impl Iterator<Item = usize> {
        let middle = self.corner(square);
        around(middle, ring, SIDE)
            .filter(|cell| self.is_inside(*cell))
            .map(|cell| self.square_of(cell))
    }

    pub fn free(&self, square: usize) -> u64 {
        self.free[square]
    }

    /// These cells of a square, and those next to them in it to which a body gets from there.
    pub fn grown(&self, square: usize, cells: u64) -> u64 {
        let [along, across] = self.steps[square];
        let sides = (cells & along & !LAST) << 1 | (cells & !FIRST) >> 1 & along;
        cells | sides | (cells & across) << SIDE | cells >> SIDE & across
    }

    /// All open cells of a square that hang together with some of them.
    pub fn together(&self, square: usize, open: u64, some: u64) -> u64 {
        let mut cells = some & open;
        loop {
            let more = self.grown(square, cells) & open;
            if more == cells {
                return cells;
            }
            cells = more;
        }
    }

    /// The cells of the next square on one side to which a body gets from these. Both squares have to be known.
    pub fn beyond(&self, square: usize, next: usize, cells: u64, side: (i32, i32)) -> u64 {
        const ACROSS: i32 = SIDE - 1;
        match side {
            (1, _) => (cells & LAST & self.steps[square][0]) >> ACROSS,
            (-1, _) => (cells & FIRST) << ACROSS & self.steps[next][0],
            (_, 1) => (cells & self.steps[square][1]) >> (ACROSS * SIDE),
            _ => cells << (ACROSS * SIDE) & self.steps[next][1],
        }
    }

    pub fn is_wet(&self, cell: Cell) -> bool {
        self.wet[self.square_of(cell)] & cell.bit() != 0
    }

    /// Metres of a straight way that lead through water. Whatever is not known counts as dry.
    pub fn wet(&self, from: Vec3, to: Vec3) -> f32 {
        if !self.has_water {
            return 0.0;
        }
        let length = flat(to - from).length();
        let pieces = length.ceil().max(1.0);
        let wet = steps(from, to)
            .filter(|place| self.is_wet(self.cell_at(*place)))
            .count();
        wet as f32 * length / pieces
    }

    /// The borders between squares that a straight way crosses one after the other: to which side, and in which row or column.
    pub fn borders(&self, from: Vec3, to: Vec3) -> impl Iterator<Item = ((i32, i32), i32)> + use<> {
        const METRES: f32 = SIDE as f32;
        let way = [to.x - from.x, to.z - from.z];
        let from = [from.x + self.half, from.z + self.half];
        let square = |place: Vec3| {
            let Cell { x, z } = self.cell_at(place);
            [x / SIDE, z / SIDE]
        };
        let mut here = square(vec3(from[0] - self.half, 0.0, from[1] - self.half));
        let end = square(to);
        std::iter::from_fn(move || {
            // How far it is to the next border on each axis, as a share of the way. None beyond the end.
            let share = |axis: usize| {
                if here[axis] == end[axis] {
                    return f32::MAX;
                }
                let border = here[axis] + i32::from(way[axis] > 0.0);
                (border as f32 * METRES - from[axis]) / way[axis]
            };
            let shares = [share(0), share(1)];
            if here == end {
                return None;
            }
            let axis = usize::from(shares[1] < shares[0]);
            let other = 1 - axis;
            let step = (end[axis] - here[axis]).signum();
            let place = from[other] + way[other] * shares[axis] - here[other] as f32 * METRES;
            here[axis] += step;
            let side = if axis == 0 { (step, 0) } else { (0, step) };
            Some((side, (place as i32).clamp(0, SIDE - 1)))
        })
    }

    /// Looks where a body can stand in a square and get on, and where it would wade, in water of at least this depth.
    pub fn look(&mut self, ways: &Ways, solids: &Solids, square: usize, deep: f32) {
        /// With the first cells beyond two of its sides.
        const MORE: usize = SIDE as usize + 1;
        let first = self.corner(square);
        let corner = self.middle(first) - vec3(0.5, 0.0, 0.5);
        let mut heights = [[0.0; MORE + 1]; MORE + 1];
        for (z, row) in heights.iter_mut().enumerate() {
            for (x, height) in row.iter_mut().enumerate() {
                *height = solids.ground(corner.x + x as f32, corner.z + z as f32);
            }
        }
        // Where the soles are in the middle of every cell, and whether it is free and wide.
        let mut cells = [[(Vec3::ZERO, false, false); MORE]; MORE];
        for (z, row) in cells.iter_mut().enumerate() {
            for (x, cell) in row.iter_mut().enumerate() {
                let middle = self.middle(first.beside((x as i32, z as i32)));
                let soles = middle.with_y(solids.ground(middle.x, middle.z));
                // Whoever crosses a cell that is not steep anywhere gets from its middle to that of every neighbour that is not either.
                let [[a, b], [c, d]] = [z, z + 1].map(|z| [heights[z][x], heights[z][x + 1]]);
                let (along, across) = ((b - a).abs().max((d - c).abs()), (c - a).abs().max((d - b).abs()));
                let is_gentle = along * along + across * across <= SLOPE * SLOPE;
                let is_ground = is_gentle && ways.ground.is_inside(middle);
                let is_wide = is_ground && ways.ground.is_free(soles, WIDE);
                let is_open = is_wide || is_ground && ways.ground.is_firm(soles, NARROW);
                *cell = (soles, is_open, is_wide);
            }
        }
        let (mut free, mut wet, mut steps) = (0, 0, [0; 2]);
        for (z, x) in (0..MORE - 1).flat_map(|z| (0..MORE - 1).map(move |x| (z, x))) {
            let bit = 1 << (z * (MORE - 1) + x);
            let (soles, is_open, is_wide) = cells[z][x];
            if solids
                .water(soles.x, soles.z)
                .is_some_and(|level| level - soles.y >= deep)
            {
                wet |= bit;
            }
            if !is_open {
                continue;
            }
            free |= bit;
            for (step, next) in steps.iter_mut().zip([cells[z][x + 1], cells[z + 1][x]]) {
                if is_wide && next.2 || next.1 && ways.is_clear(solids, soles, next.0) {
                    *step |= bit;
                }
            }
        }
        (self.free[square], self.wet[square], self.steps[square]) = (free, wet, steps);
        self.has_water |= wet != 0;
        if !std::mem::replace(&mut self.is_known[square], true) {
            self.unknown -= 1;
        }
    }
}

/// Every place on a straight way, one metre after the other, each in the middle of its metre.
pub fn steps(from: Vec3, to: Vec3) -> impl Iterator<Item = Vec3> {
    let way = flat(to - from);
    let pieces = way.length().ceil().max(1.0);
    (0..pieces as u32).map(move |piece| from + way * ((piece as f32 + 0.5) / pieces))
}

/// Cells on a square ring around one of them, `apart` cells from each other.
pub fn around(middle: Cell, ring: i32, apart: i32) -> impl Iterator<Item = Cell> {
    let last = 2 * ring;
    let whole = (0..=last).flat_map(move |z| {
        // Whole rows above and below, only two cells in between.
        let step = if z == 0 || z == last { 1 } else { last.max(1) };
        (0..=last).step_by(step as usize).map(move |x| (x - ring, z - ring))
    });
    whole.map(move |(x, z)| middle.beside((x * apart, z * apart)))
}

#[cfg(test)]
mod tests {
    use ts_collision::{Capsule, Shape};

    use super::*;

    mod squares {
        use super::super::*;

        /// The cell of a square in which a way comes in over one side.
        pub fn beyond_at(squares: &Squares, square: usize, side: (i32, i32), index: i32) -> Cell {
            let last = SIDE - 1;
            let (x, z) = match side {
                (1, _) => (0, index),
                (-1, _) => (last, index),
                (_, 1) => (index, 0),
                _ => (index, last),
            };
            squares.cell(square, (z * SIDE + x) as u32)
        }
    }

    fn trunk(x: f32, z: f32, radius: f32) -> Capsule {
        Capsule::new(vec3(x, -3.0, z), vec3(x, 20.0, z), radius)
    }

    fn known(size: f32, height: impl Fn(f32, f32) -> f32, trunks: Vec<Capsule>) -> (Solids, Ways, Squares) {
        let solids = Solids::new(size, size as usize + 1, height, trunks, Vec::new());
        let ways = Ways::new(&solids, Shape::HERO);
        let mut squares = Squares::new(&solids);
        (0..squares.count()).for_each(|square| squares.look(&ways, &solids, square, 0.35));
        assert_eq!(squares.unknown(), 0);
        (solids, ways, squares)
    }

    /// Every step from one cell to the next, whether in the same square or over a border, can be gone in both directions.
    #[test]
    fn cells_hang_together_where_a_body_gets_through() {
        let mut rng = ts_core::Rng::new(2, "cells");
        let trunks = (0..420).map(|_| trunk(rng.range(-44.0, 44.0), rng.range(-44.0, 44.0), rng.range(0.1, 1.2)));
        let hills = |x: f32, z: f32| 0.004 * (x * x - z * z) + 0.6 * ((x + 100.0) % 7.0 - 3.5).abs();
        let (solids, ways, squares) = known(96.0, hills, trunks.collect());
        let on = |cell: Cell| {
            let place = squares.middle(cell);
            place.with_y(solids.ground(place.x, place.z))
        };
        let (mut open, mut shut) = (0, 0);
        for (square, bit) in (0..squares.count()).flat_map(|square| (0..64).map(move |bit| (square, bit))) {
            let cell = squares.cell(square, bit);
            assert_eq!(
                (squares.cell_at(squares.middle(cell)), squares.square_of(cell)),
                (cell, square)
            );
            for side in SIDES {
                let next = cell.beside(side);
                if !squares.is_inside(next) {
                    assert!(squares.square_of(cell) != square || squares.beside(square, side).is_none());
                    continue;
                }
                let there = squares.square_of(next);
                let gets = if there == square {
                    squares.grown(square, cell.bit()) & next.bit() != 0
                } else {
                    assert_eq!(squares.beside(square, side), Some(there));
                    squares.beyond(square, there, cell.bit(), side) & next.bit() != 0
                };
                let gets = gets && squares.free(square) & cell.bit() != 0 && squares.free(there) & next.bit() != 0;
                if gets {
                    open += 1;
                    assert!(ways.is_clear(&solids, on(cell), on(next)), "{cell:?} to {next:?}");
                    assert!(ways.is_clear(&solids, on(next), on(cell)), "{next:?} back to {cell:?}");
                } else {
                    shut += 1;
                }
            }
        }
        assert!(open > 15_000 && shut > 3_000, "{open} open, {shut} shut");
    }

    #[test]
    fn a_straight_way_crosses_one_border_after_the_other() {
        let solids = Solids::new(80.0, 81, |_, _| 0.0, Vec::new(), Vec::new());
        let squares = Squares::new(&solids);
        let mut rng = ts_core::Rng::new(1, "lines");
        for round in 0..2000 {
            let mut place = || vec3(rng.range(-39.9, 39.9), 0.0, rng.range(-39.9, 39.9));
            let (from, mut to) = (place(), place());
            if round % 5 == 0 {
                to.x = from.x;
            }
            let end = squares.square_of(squares.cell_at(to));
            let mut here = squares.square_of(squares.cell_at(from));
            for (side, index) in squares.borders(from, to) {
                here = squares.beside(here, side).expect("the way does not leave the world");
                let cell = squares::beyond_at(&squares, here, side, index);
                let middle = squares.middle(cell);
                let share = (middle - from).dot(to - from) / (to - from).length_squared();
                let gap = (from + (to - from) * share).distance(middle);
                assert!(gap < 1.6, "{gap} m beside the way from {from} to {to}");
                assert_ne!(near(side, index) & cell.bit(), 0);
            }
            assert_eq!(here, end);
        }
        assert_eq!(near((1, 0), 0), 0xFF_FFFF_FFFF);
        assert_eq!(near((0, -1), 7), 0xF8F8_F8F8_F8F8_F8F8);
    }

    #[test]
    fn a_ring_has_every_cell_once() {
        let middle = Cell { x: 5, z: -2 };
        let mut cells: Vec<Cell> = (0..=4).flat_map(|ring| around(middle, ring, 1)).collect();
        assert_eq!(cells.len(), 81);
        cells.sort_by_key(|cell| (cell.z, cell.x));
        cells.dedup();
        assert_eq!(cells.len(), 81);
        assert!(
            cells
                .iter()
                .all(|cell| (cell.x - 5).abs() <= 4 && (cell.z + 2).abs() <= 4)
        );
    }
}
