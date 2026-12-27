//! Where one can stand on the ground, and the way around trunks and roots.
//!
//! The field is made in pieces, when somebody first asks for them, so the size of the forest does not matter. Every cell knows
//! the height of the ground and how much room there is around a body that stands there.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use glam::{Vec3, vec3};
use parry3d::query::details::closest_points_segment_segment_with_locations_nD;
use parry3d::shape::{Capsule, Segment};
use ts_collision::Solids;

use crate::flat;

/// Side of a cell in metres, and cells along the side of a piece.
const CELL: f32 = 0.7;
const PIECE: i32 = 32;
/// Room that is measured at most, in metres. A cell stores it in 255 parts.
const ROOM: f32 = 2.55;
/// Part of a body above the ground that has to fit: what is lower is stepped over.
const LOW: f32 = 0.35;
const HIGH: f32 = 2.5;
/// Steepest way, as height per length. The controller carries a body up to 50 degrees.
const STEEPEST: f32 = 1.0;
/// Free space that a way keeps in addition to the radius of the body.
const MARGIN: f32 = 0.12;
/// Where there is less room than this, a way costs more, so it keeps away from trunks if it can.
const COMFORT: f32 = 0.5;

/// Cells along the side of the window that a search looks at, and how many of them it opens at most.
const WINDOW: i32 = 88;
const OPENED: usize = 2600;
const STRAIGHT: u32 = 10;
const DIAGONAL: u32 = 14;

#[derive(Clone, Copy)]
struct Cell {
    ground: f32,
    room: u8,
}

struct Piece(Box<[Cell]>);

#[derive(Clone, Copy, Default)]
struct Node {
    /// The search that wrote this node. Older ones count as empty, so nothing has to be wiped.
    search: u32,
    cost: u32,
    from: u16,
    is_done: bool,
}

pub struct Field {
    pieces: BTreeMap<(i32, i32), Piece>,
    nodes: Vec<Node>,
    open: BinaryHeap<Reverse<(u32, u16)>>,
    search: u32,
    /// Searches that may still run in this step.
    budget: u32,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            pieces: BTreeMap::new(),
            nodes: vec![Node::default(); (WINDOW * WINDOW) as usize],
            open: BinaryHeap::with_capacity(1024),
            search: 0,
            budget: 1,
        }
    }
}

impl Field {
    /// Once in every step of the simulation: one search per step is plenty and cannot be felt.
    pub fn step(&mut self) {
        self.budget = 1;
    }

    /// Forgets everything it has measured: the hero is in another forest.
    pub fn forget(&mut self) {
        self.pieces.clear();
    }

    /// Forgets what it has measured within `reach` metres of a place, where something was put up or taken away.
    pub fn forget_around(&mut self, place: Vec3, reach: f32) {
        // Whoever stands beside it feels it as well.
        let around = Vec3::splat(reach + ROOM);
        let ((left, near), (right, far)) = (index(place - around), index(place + around));
        let is_there =
            |cell: i32, low: i32, high: i32| (low.div_euclid(PIECE)..=high.div_euclid(PIECE)).contains(&cell);
        self.pieces
            .retain(|(column, row), _| !(is_there(*column, left, right) && is_there(*row, near, far)));
    }

    /// Height of the ground and room at a place.
    fn cell(&mut self, solids: &Solids, x: i32, z: i32) -> Cell {
        let key = (x.div_euclid(PIECE), z.div_euclid(PIECE));
        let piece = self.pieces.entry(key).or_insert_with(|| measure(solids, key));
        piece.0[(z.rem_euclid(PIECE) * PIECE + x.rem_euclid(PIECE)) as usize]
    }

    fn at(&mut self, solids: &Solids, place: Vec3) -> Cell {
        let (x, z) = index(place);
        self.cell(solids, x, z)
    }

    /// Whether a body with this radius can stand at a place on the ground.
    pub fn is_free(&mut self, solids: &Solids, place: Vec3, radius: f32) -> bool {
        self.at(solids, place).fits(radius)
    }

    /// Whether the straight way over the ground is free.
    pub fn is_open(&mut self, solids: &Solids, from: Vec3, to: Vec3, radius: f32) -> bool {
        let way = flat(to - from);
        let pieces = (way.length() / (0.6 * CELL)).ceil().max(1.0);
        let mut last = self.at(solids, from).ground;
        (1..=pieces as u32).all(|i| {
            let cell = self.at(solids, from + way * (i as f32 / pieces));
            let is_gentle = (cell.ground - last).abs() <= STEEPEST * CELL;
            last = cell.ground;
            is_gentle && cell.fits(radius)
        })
    }

    /// Finds a way over the ground and writes its corners into `way`, without the start. If the goal cannot be reached, the way
    /// leads as near as possible. Returns whether it arrives, or `None` if there was a search in this step already.
    pub fn find(&mut self, solids: &Solids, from: Vec3, to: Vec3, radius: f32, way: &mut Vec<Vec3>) -> Option<bool> {
        self.budget = self.budget.checked_sub(1)?;
        way.clear();
        self.search += 1;
        self.open.clear();
        let start = index(from);
        let half = WINDOW / 2;
        let corner = (start.0 - half, start.1 - half);
        // A goal beyond the window becomes the place on its border that lies on the way there.
        let far = flat(to - from);
        let reach = (half - 2) as f32 * CELL;
        let goal = index(from + far * (reach / far.length().max(reach)));
        let node = |x: i32, z: i32| ((z - corner.1) * WINDOW + x - corner.0) as u16;
        let place = |node: u16| (corner.0 + i32::from(node) % WINDOW, corner.1 + i32::from(node) / WINDOW);
        let left = |x: i32, z: i32| {
            let (dx, dz) = (goal.0.abs_diff(x), goal.1.abs_diff(z));
            STRAIGHT * dx.max(dz) + (DIAGONAL - STRAIGHT) * dx.min(dz)
        };

        let first = node(start.0, start.1);
        self.nodes[usize::from(first)] = Node {
            search: self.search,
            cost: 0,
            from: first,
            is_done: false,
        };
        self.open.push(Reverse((left(start.0, start.1), first)));
        let mut best = (left(start.0, start.1), first);
        let mut opened = 0;
        while let Some(Reverse((_, current))) = self.open.pop() {
            let known = self.nodes[usize::from(current)];
            if known.is_done {
                continue;
            }
            self.nodes[usize::from(current)].is_done = true;
            opened += 1;
            let (x, z) = place(current);
            let missing = left(x, z);
            if missing < best.0 {
                best = (missing, current);
            }
            // Next to the goal is good enough: the hero himself may lean on a trunk.
            if missing <= DIAGONAL || opened > OPENED {
                break;
            }
            let ground = self.cell(solids, x, z).ground;
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (nx, nz) = (x + dx, z + dz);
                if (nx - corner.0).clamp(0, WINDOW - 1) != nx - corner.0
                    || (nz - corner.1).clamp(0, WINDOW - 1) != nz - corner.1
                {
                    continue;
                }
                let is_diagonal = dx != 0 && dz != 0;
                let cell = self.cell(solids, nx, nz);
                let length = if is_diagonal {
                    CELL * std::f32::consts::SQRT_2
                } else {
                    CELL
                };
                if !cell.fits(radius) || (cell.ground - ground).abs() > STEEPEST * length {
                    continue;
                }
                // No short cut across the corner of an obstacle.
                if is_diagonal && !(self.cell(solids, nx, z).fits(radius) && self.cell(solids, x, nz).fits(radius)) {
                    continue;
                }
                let tight = if cell.room() < radius + COMFORT {
                    STRAIGHT / 2
                } else {
                    0
                };
                let cost = known.cost + if is_diagonal { DIAGONAL } else { STRAIGHT } + tight;
                let next = node(nx, nz);
                let seen = &mut self.nodes[usize::from(next)];
                if seen.search == self.search && (seen.is_done || seen.cost <= cost) {
                    continue;
                }
                *seen = Node {
                    search: self.search,
                    cost,
                    from: current,
                    is_done: false,
                };
                self.open.push(Reverse((cost + left(nx, nz), next)));
            }
        }
        let arrives = best.0 <= DIAGONAL;
        let mut current = best.1;
        while current != first {
            let (x, z) = place(current);
            let ground = self.cell(solids, x, z).ground;
            way.push(vec3((x as f32 + 0.5) * CELL, ground, (z as f32 + 0.5) * CELL));
            current = self.nodes[usize::from(current)].from;
        }
        way.reverse();
        Some(arrives)
    }
}

impl Cell {
    fn room(self) -> f32 {
        f32::from(self.room) * (ROOM / 255.0)
    }

    fn fits(self, radius: f32) -> bool {
        self.room() >= radius + MARGIN
    }
}

fn index(place: Vec3) -> (i32, i32) {
    ((place.x / CELL).floor() as i32, (place.z / CELL).floor() as i32)
}

/// Nothing in the world is higher or deeper than this.
const TOP: f32 = 1.0e4;

/// Measures one piece: the ground of every cell and the distance to everything that stands around it.
fn measure(solids: &Solids, (column, row): (i32, i32)) -> Piece {
    let half = 0.5 * solids.terrain().scale();
    let middle = |x: i32, z: i32| {
        (
            ((x + column * PIECE) as f32 + 0.5) * CELL,
            ((z + row * PIECE) as f32 + 0.5) * CELL,
        )
    };
    let mut cells: Vec<Cell> = (0..PIECE * PIECE)
        .map(|i| {
            let (x, z) = middle(i % PIECE, i / PIECE);
            // The border of the world is a wall.
            let inside = (half.x - x.abs()).min(half.z - z.abs());
            Cell {
                ground: solids.ground(x, z),
                room: (inside.clamp(0.0, ROOM) * (255.0 / ROOM)) as u8,
            }
        })
        .collect();
    let (low, high) = (middle(0, 0), middle(PIECE - 1, PIECE - 1));
    let near = |(x, z): (f32, f32), side: f32| vec3(x + side * ROOM, side * TOP, z + side * ROOM);
    for capsule in solids.capsules_in(near(low, -1.0), near(high, 1.0)) {
        let Segment { a, b } = capsule.segment;
        let reach = capsule.radius + ROOM;
        let from = (a.x.min(b.x) - reach, a.z.min(b.z) - reach);
        let to = (a.x.max(b.x) + reach, a.z.max(b.z) + reach);
        let cell = |at: f32, low: f32| (((at - low) / CELL).round() as i32).clamp(0, PIECE - 1);
        for z in cell(from.1, low.1)..=cell(to.1, low.1) {
            for x in cell(from.0, low.0)..=cell(to.0, low.0) {
                let at = middle(x, z);
                let cell = &mut cells[(z * PIECE + x) as usize];
                let room = room_beside(capsule, vec3(at.0, cell.ground, at.1)).clamp(0.0, ROOM);
                cell.room = cell.room.min((room * (255.0 / ROOM)) as u8);
            }
        }
    }
    Piece(cells.into_boxed_slice())
}

/// Horizontal distance from the axis of a body that stands at `feet` to the part of a capsule that is in its way.
fn room_beside(capsule: &Capsule, feet: Vec3) -> f32 {
    let (low, high) = (feet + Vec3::Y * LOW, feet + Vec3::Y * HIGH);
    let (_, on_axis) =
        closest_points_segment_segment_with_locations_nD((&low, &high), (&capsule.segment.a, &capsule.segment.b));
    let nearest = capsule.segment.point_at(&on_axis);
    // How far the nearest ball of the capsule is above or below the band.
    let beside = nearest.y - nearest.y.clamp(low.y, high.y);
    let slice = capsule.radius * capsule.radius - beside * beside;
    if slice <= 0.0 {
        return ROOM;
    }
    flat(nearest - feet).length() - slice.sqrt()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn trunk(x: f32, z: f32, radius: f32) -> Capsule {
        Capsule::new(vec3(x, -2.0, z), vec3(x, 40.0, z), radius)
    }

    /// A row of trunks without gaps that is open towards +Z, with somebody inside it.
    pub fn pocket() -> Vec<Capsule> {
        let back = (-6..=6).map(|i| trunk(i as f32, -4.0, 0.6));
        let sides = (-4..=2).flat_map(|i| [trunk(-6.0, i as f32, 0.6), trunk(6.0, i as f32, 0.6)]);
        back.chain(sides).collect()
    }

    pub fn plain(capsules: Vec<Capsule>) -> Solids {
        Solids::new(120.0, 121, |_, _| 0.0, capsules, Vec::new())
    }

    #[test]
    fn room_counts_trunks_and_leaves_out_what_is_stepped_over() {
        assert!((room_beside(&trunk(3.0, 0.0, 1.0), Vec3::ZERO) - 2.0).abs() < 1e-3);
        let root = Capsule::new(vec3(-2.0, 0.0, 1.0), vec3(2.0, 0.0, 1.0), 0.3);
        assert_eq!(room_beside(&root, Vec3::ZERO), ROOM);
        let branch = Capsule::new(vec3(-2.0, 6.0, 0.0), vec3(2.0, 6.0, 0.0), 0.5);
        assert_eq!(room_beside(&branch, Vec3::ZERO), ROOM, "high above the head");
    }

    #[test]
    fn the_way_out_of_a_pocket_is_found_and_free() {
        let solids = plain(pocket());
        let mut field = Field::default();
        // The middle of a cell.
        let (from, to) = (vec3(0.35, 0.0, 0.35), vec3(0.35, 0.0, -12.0));
        assert!(!field.is_open(&solids, from, to, 0.6));
        let mut way = Vec::new();
        assert_eq!(field.find(&solids, from, to, 0.6, &mut way), Some(true));
        assert_eq!(
            field.find(&solids, from, to, 0.6, &mut way),
            None,
            "one search per step"
        );
        assert!(way.last().is_some_and(|end| end.distance(to) < 1.5), "{way:?}");
        let mut last = from;
        for corner in &way {
            assert!(
                field.is_free(&solids, *corner, 0.6) && corner.distance(last) < 1.1,
                "{corner}"
            );
            last = *corner;
        }
    }

    #[test]
    fn it_forgets_a_place_or_everything() {
        let (before, after) = (
            plain(Vec::new()),
            plain(vec![trunk(5.0, 0.0, 1.0), trunk(40.0, 0.0, 1.0)]),
        );
        let mut field = Field::default();
        let (here, there) = (vec3(5.0, 0.0, 0.0), vec3(40.0, 0.0, 0.0));
        let free = |field: &mut Field, solids: &Solids| [here, there].map(|at| field.is_free(solids, at, 0.5));
        assert_eq!(free(&mut field, &before), [true, true]);
        assert_eq!(free(&mut field, &after), [true, true], "it measures only once");
        field.forget_around(here - Vec3::X * 24.0, 22.0);
        assert_eq!(free(&mut field, &after), [false, true]);
        field.forget();
        assert_eq!(free(&mut field, &after), [false, false]);
        field.forget();
        assert_eq!(free(&mut field, &before), [true, true]);
    }

    #[test]
    fn a_goal_that_nobody_reaches_is_approached() {
        let ring = (0..24).map(|i| {
            let turn = i as f32 * std::f32::consts::TAU / 24.0;
            trunk(10.0 + 3.0 * libm::cosf(turn), 3.0 * libm::sinf(turn), 0.6)
        });
        let solids = plain(ring.collect());
        let mut way = Vec::new();
        let found = Field::default().find(&solids, Vec3::ZERO, vec3(10.0, 0.0, 0.0), 0.6, &mut way);
        assert_eq!(found, Some(false));
        assert!(way.last().is_some_and(|end| end.x > 4.0), "{way:?}");
    }

    #[test]
    fn a_steep_wall_and_the_border_of_the_world_stop_a_way() {
        let step = |x: f32, _: f32| if x > 5.0 { 4.0 } else { 0.0 };
        let solids = Solids::new(60.0, 61, step, Vec::new(), Vec::new());
        let mut field = Field::default();
        assert!(!field.is_open(&solids, Vec3::ZERO, vec3(10.0, 0.0, 0.0), 0.5));
        assert!(field.is_open(&solids, Vec3::ZERO, vec3(-20.0, 0.0, 0.0), 0.5));
        assert!(!field.is_free(&solids, vec3(-29.8, 0.0, 0.0), 0.5));
    }
}
