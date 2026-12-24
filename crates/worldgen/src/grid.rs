//! The squares in which the forest is laid out and drawn.

use glam::{IVec2, Vec2};

/// Side of a cell in metres. Trees are planted cell by cell, and close to the camera every cell has meshes of its own.
pub const CELL: f32 = 14.0;
/// Cells per side of a block. Farther away a block is drawn at once.
pub const CELLS: usize = 2;
/// Side of a block in metres.
pub const BLOCK: f32 = CELL * CELLS as f32;

/// A square of whole blocks around the origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    /// Blocks per side.
    pub blocks: usize,
}

impl Grid {
    /// The smallest grid that covers a square with this side.
    pub fn covering(side: f32) -> Self {
        Self {
            blocks: libm::ceilf(side / BLOCK - 1e-3).max(1.0) as usize,
        }
    }

    /// Side in metres.
    pub fn side(&self) -> f32 {
        self.blocks as f32 * BLOCK
    }

    /// Cells per side.
    pub fn cells(&self) -> usize {
        self.blocks * CELLS
    }

    pub fn cell_count(&self) -> usize {
        self.cells() * self.cells()
    }

    pub fn block_count(&self) -> usize {
        self.blocks * self.blocks
    }

    /// Column and row of a cell, or of any other square when `per_side` says how many there are.
    fn split(index: usize, per_side: usize) -> IVec2 {
        IVec2::new((index % per_side) as i32, (index / per_side) as i32)
    }

    pub fn cell(&self, index: usize) -> IVec2 {
        Self::split(index, self.cells())
    }

    pub fn cell_center(&self, cell: IVec2) -> Vec2 {
        (cell.as_vec2() + 0.5) * CELL - 0.5 * self.side()
    }

    pub fn block_center(&self, block: usize) -> Vec2 {
        (Self::split(block, self.blocks).as_vec2() + 0.5) * BLOCK - 0.5 * self.side()
    }

    /// Index of a cell, if it exists.
    pub fn index(&self, cell: IVec2) -> Option<usize> {
        let side = self.cells() as i32;
        ((0..side).contains(&cell.x) && (0..side).contains(&cell.y)).then(|| (cell.y * side + cell.x) as usize)
    }

    /// The cell that holds a place. Places outside belong to the nearest cell.
    pub fn cell_at(&self, place: Vec2) -> IVec2 {
        let cell = (place + 0.5 * self.side()) / CELL;
        // What is less than nothing belongs to the first cell, so it does not matter that this rounds towards zero.
        cell.as_ivec2()
            .clamp(IVec2::ZERO, IVec2::splat(self.cells() as i32 - 1))
    }

    /// The block that holds a place. Places outside belong to the nearest one.
    pub fn block_at(&self, place: Vec2) -> usize {
        let block = self.cell_at(place) / CELLS as i32;
        block.y as usize * self.blocks + block.x as usize
    }

    /// Indices of the cells of a block.
    pub fn cells_of(&self, block: usize) -> impl Iterator<Item = usize> + use<> {
        let corner = Self::split(block, self.blocks) * CELLS as i32;
        let side = self.cells();
        (0..CELLS * CELLS).map(move |i| (corner.y as usize + i / CELLS) * side + corner.x as usize + i % CELLS)
    }

    /// Indices of all cells at most `reach` cells away from one.
    pub fn around(&self, cell: IVec2, reach: i32) -> impl Iterator<Item = usize> + use<> {
        let grid = *self;
        (-reach..=reach).flat_map(move |y| (-reach..=reach).filter_map(move |x| grid.index(cell + IVec2::new(x, y))))
    }
}

/// Distance of a place from a square around `center`: 0 inside.
pub(crate) fn outside_square(place: Vec2, center: Vec2, side: f32) -> f32 {
    ((place - center).abs() - 0.5 * side).max(Vec2::ZERO).length()
}

impl Grid {
    /// Distance from a place to the nearest point of a block.
    pub fn block_distance(&self, block: usize, place: Vec2) -> f32 {
        outside_square(place, self.block_center(block), BLOCK)
    }
}

/// For every block what is near it, as indices in rising order. Whoever asks about a place looks at these few instead of at everything, so
/// that a question costs the same in a forest of any size.
#[derive(Clone, Debug)]
pub struct Near {
    grid: Grid,
    lists: Vec<Vec<u32>>,
}

impl Near {
    pub fn empty(grid: Grid) -> Self {
        Self {
            grid,
            lists: vec![Vec::new(); grid.block_count()],
        }
    }

    /// Things in their order: where each one is, and up to which distance it matters.
    pub fn new(grid: Grid, things: impl IntoIterator<Item = (Vec2, f32)>) -> Self {
        let mut near = Self::empty(grid);
        for (index, (place, reach)) in things.into_iter().enumerate() {
            near.add(index, place, reach);
        }
        near
    }

    /// One more thing, whose index is higher than all before.
    pub fn add(&mut self, index: usize, place: Vec2, reach: f32) {
        // A hair more, because the distances of a place and of its block are not rounded alike.
        let reach = reach + 0.01;
        let [low, high] = [place - reach, place + reach].map(|corner| self.grid.cell_at(corner) / CELLS as i32);
        for block in (low.y..=high.y).flat_map(|y| (low.x..=high.x).map(move |x| IVec2::new(x, y))) {
            let block = block.y as usize * self.grid.blocks + block.x as usize;
            if self.grid.block_distance(block, place) <= reach {
                self.lists[block].push(index as u32);
            }
        }
    }

    /// What is near a place.
    pub fn at(&self, place: Vec2) -> impl ExactSizeIterator<Item = usize> {
        self.of(self.grid.block_at(place))
    }

    /// What is near a block.
    pub fn of(&self, block: usize) -> impl ExactSizeIterator<Item = usize> {
        self.lists[block].iter().map(|index| *index as usize)
    }
}

#[cfg(test)]
mod tests {
    use ts_core::Rng;

    use super::*;

    #[test]
    fn every_cell_belongs_to_one_block_and_holds_its_center() {
        let grid = Grid::covering(300.0);
        assert_eq!((grid.blocks, grid.side()), (11, 308.0));
        let mut seen = vec![0; grid.cell_count()];
        for block in 0..grid.block_count() {
            for cell in grid.cells_of(block) {
                seen[cell] += 1;
                let center = grid.cell_center(grid.cell(cell));
                assert_eq!(grid.block_distance(block, center), 0.0);
                assert_eq!(grid.index(grid.cell_at(center)), Some(cell));
            }
        }
        assert!(seen.iter().all(|count| *count == 1));
        assert_eq!(grid.around(IVec2::ZERO, 1).count(), 4);
        assert_eq!(grid.around(IVec2::new(5, 5), 1).count(), 9);
    }

    #[test]
    fn a_list_misses_nothing_that_matters() {
        let grid = Grid::covering(200.0);
        let mut rng = Rng::new(1, "test");
        let mut spot = |reach: f32| Vec2::new(rng.range(-reach, reach), rng.range(-reach, reach));
        let things: Vec<(Vec2, f32)> = (0..60).map(|index| (spot(110.0), 0.7 * index as f32)).collect();
        let near = Near::new(grid, things.iter().copied());
        let mut asked = 0;
        for _ in 0..4000 {
            // Also a little outside of the grid.
            let place = spot(125.0);
            let found: Vec<usize> = near.at(place).collect();
            assert!(found.is_sorted());
            for (index, (center, reach)) in things.iter().enumerate() {
                assert!(
                    center.distance(place) > *reach || found.contains(&index),
                    "{index} at {place}"
                );
            }
            asked += found.len();
        }
        assert!(asked < 4000 * 40, "the lists leave out what is far away");
    }
}
