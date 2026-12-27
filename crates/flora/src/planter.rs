//! Plants the forest: first the trees with the platforms, then what somebody has put down by hand, then everything random between them.

use glam::{Vec2, Vec3, vec2, vec3};
use ts_core::Rng;
use ts_routes::Routes;
use ts_worldgen::{CELL, Kind, Land, Look, Piece, Role, cell_rng};

use crate::forest::Cell;
use crate::thing::Thing;
use crate::tree::{Sapling, Tree};
use crate::water::Wet;
use crate::ways::Paths;

/// Free ground between two trunks, wide enough for the largest enemy, and between smaller things.
const PASSAGE: f32 = 1.7;
/// Free ground beside a way: what is solid keeps 1.2 m away from it.
const BESIDE: f32 = 1.35;
/// Attempts to find a free spot for something.
const TRIES: usize = 8;
/// Free height below a web: whoever runs there and the camera behind him see nothing of it before them.
const UNDER_WEB: f32 = 3.4;

/// All cells, in which nothing grows yet.
fn dry_ground(land: &Land) -> Vec<Cell> {
    let grid = land.grid;
    let waters: Vec<(Wet, f32)> = (0..grid.cell_count())
        .map(|cell| Wet::of(land, grid.cell(cell)))
        .collect();
    let cells = waters.iter().enumerate().map(|(index, (wet, _))| Cell {
        wet: *wet,
        // What belongs to a cell may lie in the water of the next one.
        damp: grid
            .around(grid.cell(index), 1)
            .map(|cell| waters[cell].1)
            .fold(f32::MIN, f32::max),
        ..Cell::default()
    });
    cells.collect()
}

/// A forest while it is planted. It only ever looks at what is near, so a large forest takes as long per square metre as a small one.
pub(crate) struct Planter<'a> {
    land: &'a Land,
    paths: Paths<'a>,
    cells: Vec<Cell>,
}

/// Plants all cells of the grid. Leaves come out later, see [`Twigs`](crate::Twigs).
pub(crate) fn plant(land: &Land, routes: &Routes) -> Vec<Cell> {
    let mut planter = Planter {
        land,
        paths: Paths::new(routes, land),
        cells: dry_ground(land),
    };
    planter.plant_carriers();
    for altar in land.sites.iter().filter_map(|site| site.altar) {
        planter.cell_at(altar).altars.push(land.on(altar));
    }
    // The number of a piece decides how it looks and what of it is solid. What floats comes last, so that it changes no other number.
    let (floating, standing): (Vec<_>, Vec<_>) = land.pieces.iter().partition(|piece| piece.kind == Kind::WaterLily);
    for (index, piece) in standing.into_iter().chain(floating).enumerate() {
        planter.put_down(index, piece);
    }
    for index in 0..planter.cells.len() {
        planter.plant_trees(index);
    }
    for index in 0..planter.cells.len() {
        planter.scatter_things(index);
    }
    planter.cells
}

impl Planter<'_> {
    fn index_at(&self, at: Vec2) -> usize {
        self.land.grid.index(self.land.grid.cell_at(at)).unwrap_or(0)
    }

    fn cell_at(&mut self, at: Vec2) -> &mut Cell {
        let index = self.index_at(at);
        &mut self.cells[index]
    }

    fn add_tree(&mut self, tree: Tree) {
        let at = vec2(tree.foot.x, tree.foot.z);
        let footprint = tree.radius * if tree.is_giant() { 1.25 } else { 1.0 };
        let cell = self.cell_at(at);
        cell.feet.push((at, footprint));
        cell.trees.push(tree);
    }

    /// The trees with platforms, and on them the branches from which the vines hang.
    fn plant_carriers(&mut self) {
        let (land, routes) = (self.land, self.paths.routes);
        let mut rng = Rng::new(land.data.seed, "carriers");
        let mut trees: Vec<Sapling> = (0..routes.stops.len())
            .map(|index| {
                let stop = &routes.stops[index];
                let role = stop.place.map(|place| land.data.places[place].role);
                let height = role.and_then(|role| match role {
                    Role::Heart(_, height) => Some(height),
                    _ => None,
                });
                let look = land.look(vec2(stop.foot.x, stop.foot.z));
                Tree::carrier(land, &self.paths, index, height, look, &mut rng)
            })
            .collect();
        // The great tree has no branches so low.
        let heart = land.data.heart();
        let is_heart = |stop: usize| routes.stops[stop].place == Some(heart);
        for swing in &routes.swings {
            let tree =
                swing.stops[usize::from(is_heart(swing.stops[0]) || (!is_heart(swing.stops[1]) && rng.chance(0.5)))];
            let look = land.look(vec2(swing.anchor.x, swing.anchor.z));
            trees[tree].hold(swing, look, &mut rng);
        }
        for (index, tree) in trees.into_iter().map(Sapling::grown).enumerate() {
            let at = vec2(tree.foot.x, tree.foot.z);
            self.add_tree(tree);
            self.cell_at(at).stops.push(index);
        }
    }

    /// Whether a circle on the ground is free, with a passage around it.
    fn is_free(&self, at: Vec2, radius: f32, passage: f32) -> bool {
        let grid = self.land.grid;
        let mut around = grid.around(grid.cell_at(at), 1).flat_map(|cell| &self.cells[cell].feet);
        self.land.room(at) > radius + 0.4
            && self.paths.routes.room(at) > radius + BESIDE
            && around.all(|(other, size)| other.distance(at) > size + radius + passage)
    }

    /// A free spot in a cell.
    fn find(&self, index: usize, radius: f32, passage: f32, rng: &mut Rng) -> Option<Vec2> {
        let center = self.land.grid.cell_center(self.land.grid.cell(index));
        (0..TRIES)
            .map(|_| center + vec2(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5)) * CELL)
            .find(|at| self.is_free(*at, radius, passage))
    }

    /// Puts down what the data say, exactly there. Only what would stand in a trunk, before a ladder or outside of the map is left out:
    /// whoever moves a place, or looks for another seed, still gets a whole forest.
    fn put_down(&mut self, index: usize, piece: &Piece) {
        let (land, at) = (self.land, Vec2::from(piece.at));
        if at.abs().max_element() > 0.5 * land.side() {
            return;
        }
        let mut rng = Rng::new(land.data.seed ^ index as u64, "pieces");
        let (size, length) = land.data.sizes[&piece.kind].of(piece);
        let (sin, cos) = libm::sincosf(piece.turn.to_radians());
        let thing = Thing {
            kind: piece.kind,
            at: land.on(at),
            ahead: vec3(cos, 0.0, sin),
            up: Vec3::Y,
            size,
            length,
            seed: rng.bits(),
        };
        let grid = land.grid;
        let mut trees = grid
            .around(grid.cell_at(at), 1)
            .flat_map(|cell| &self.cells[cell].trees);
        let mut ladders = self.paths.routes.ladders.iter();
        if trees.any(|tree| thing.away(vec2(tree.foot.x, tree.foot.z)) < tree.radius)
            || ladders.any(|ladder| thing.away(vec2(ladder.anchor.x, ladder.anchor.z)) < BESIDE)
        {
            return;
        }
        match piece.kind {
            Kind::Snag => self.add_tree(Tree::snag(land, &self.paths, at, land.look(at), &mut rng)),
            // It needs two trunks, and nobody knows yet where they will stand.
            Kind::Web => {}
            // On the water, and in the way of nothing that grows or lies at its bottom.
            Kind::WaterLily => {
                if let Some(water) = land.water(at).filter(|water| water.depth > 0.0) {
                    let at = thing.at.with_y(water.level);
                    self.cell_at(vec2(at.x, at.z)).things.push(Thing { at, ..thing });
                }
            }
            _ => {
                let cell = self.index_at(at);
                self.cells[cell].feet.push((at, thing.footprint()));
                self.lay_down(cell, thing, at);
            }
        }
    }

    /// Lays a thing on the ground of a cell.
    fn lay_down(&mut self, cell: usize, mut thing: Thing, at: Vec2) {
        thing.at = self.land.on(at);
        if matches!(thing.kind, Kind::Log | Kind::Pipe | Kind::Ribs | Kind::Bone) {
            // Long things follow the slope.
            let reach = thing.ahead * (0.4 * thing.length);
            let height = |offset: Vec3| self.land.height(at.x + offset.x, at.y + offset.z);
            let rise = (height(reach) - height(-reach)) / (0.8 * thing.length);
            thing.ahead = vec3(thing.ahead.x, rise, thing.ahead.z).normalize();
            thing.at.y = 0.5 * (height(reach) + height(-reach));
            // Wood swims.
            let level = self
                .land
                .water(at)
                .map_or(f32::MIN, |water| water.level - 0.6 * thing.size);
            if thing.kind == Kind::Log && level > thing.at.y {
                thing.at.y = level;
                thing.ahead = thing.ahead.with_y(0.0).normalize();
            }
        }
        self.let_sink(&mut thing);
        self.cells[cell].things.push(thing);
    }

    /// What is heavy lies as flat on the ground as it can, and has sunk in so deep that no light falls through below it. Seen from above it
    /// stays where it was.
    fn let_sink(&self, thing: &mut Thing) {
        /// The ground is measured at the ends of so many equal parts of a sole.
        const PARTS: usize = 12;
        if thing.soles().is_none() {
            return;
        }
        let height = |offset: Vec3| self.land.height(thing.at.x + offset.x, thing.at.z + offset.z);
        // How far the ground rises from the middle of the thing to one of its sides, measured near both ends of that side.
        let rise = |way: Vec3, across: Vec3| {
            let along = |line: Vec3| height(line + way) - height(line - way);
            Vec3::Y * (0.25 * (along(across * 0.8) + along(across * -0.8)))
        };
        let (ahead, aside) = (thing.ahead * (0.33 * thing.length), thing.aside() * 1.3);
        let (ahead, aside) = (ahead + rise(ahead, aside), aside + rise(aside, ahead));
        (thing.ahead, thing.up) = (ahead.normalize(), aside.cross(ahead).normalize());
        let points = thing.soles().into_iter().flatten().flat_map(|[from, to]| {
            let share = |part: usize| part as f32 / PARTS as f32;
            (0..=PARTS).map(move |part| from.lerp(to, share(part)))
        });
        let air = points.map(|point| thing.at.y + point.y - height(point));
        thing.at.y -= air.fold(f32::MIN, f32::max) + 0.02;
    }

    fn plant_trees(&mut self, index: usize) {
        let land = self.land;
        let cell = land.grid.cell(index);
        let mut rng = cell_rng(land.data.seed, "trees", cell);
        let look: &Look = land.look(land.grid.cell_center(cell));
        let mut count = |rate: f32| (rate + rng.unit()) as usize;
        let (giants, small) = (count(look.giants), count(look.trees));
        // Giants keep their distance from each other. A platform tree takes the place of a random one.
        let has_giant = |cell: &Cell| cell.trees.iter().any(Tree::is_giant);
        for _ in 0..giants {
            if has_giant(&self.cells[index]) && look.giants < 1.0 {
                break;
            }
            let passage = if look.giants > 0.9 { 2.6 } else { 4.4 };
            if let Some(at) = self.find(index, 1.6, passage, &mut rng) {
                let tree = Tree::giant(land, &self.paths, at, land.look(at), &mut rng);
                self.add_tree(tree);
            }
        }
        for _ in 0..small {
            if let Some(at) = self.find(index, 0.35, PASSAGE, &mut rng) {
                let tree = Tree::small(land, &self.paths, at, land.look(at), &mut rng);
                self.add_tree(tree);
            }
        }
    }

    fn scatter_things(&mut self, index: usize) {
        let land = self.land;
        let cell = land.grid.cell(index);
        let mut rng = cell_rng(land.data.seed, "things", cell);
        let look: &Look = land.look(land.grid.cell_center(cell));
        for (kind, rate) in &look.things {
            for _ in 0..(rate + rng.unit()) as usize {
                let thing = Thing::new(*kind, land.data.sizes[kind], &mut rng);
                if *kind == Kind::Web {
                    self.hang_web(index, &thing, &mut rng);
                    continue;
                }
                let (radius, passage) = if thing.is_solid() {
                    (thing.footprint(), 1.2)
                } else {
                    (thing.footprint(), 0.1)
                };
                let Some(at) = self.find(index, radius, passage, &mut rng) else {
                    continue;
                };
                // Only logs, dead trees and rocks lie in the mud.
                let may_be_wet = matches!(kind, Kind::Log | Kind::Snag | Kind::Rock);
                if !may_be_wet && land.shore(at) < radius {
                    continue;
                }
                if self.is_sunken(&thing, at) {
                    continue;
                }
                if *kind == Kind::Snag {
                    let tree = Tree::snag(land, &self.paths, at, look, &mut rng);
                    self.add_tree(tree);
                    continue;
                }
                if thing.is_solid() {
                    self.cells[index].feet.push((at, radius));
                }
                self.lay_down(index, thing, at);
            }
        }
    }

    /// Whether a rock would be hidden below the water. Nobody runs into what he cannot see.
    fn is_sunken(&self, thing: &Thing, at: Vec2) -> bool {
        let depth = self.land.water(at).map_or(0.0, |water| water.depth);
        thing.kind == Kind::Rock && 0.75 * thing.size < depth + 0.1
    }

    /// Spans a web between two trunks that stand close to each other. Its lower edge is above the eye of the camera: nobody runs through
    /// a web, and none hides the hero.
    fn hang_web(&mut self, index: usize, web: &Thing, rng: &mut Rng) {
        let grid = self.land.grid;
        let own = &self.cells[index].trees;
        if own.is_empty() {
            return;
        }
        let from = &own[rng.below(own.len())];
        let around = grid.around(grid.cell(index), 1);
        let mut near: Vec<&Tree> = around
            .flat_map(|cell| &self.cells[cell].trees)
            .filter(|tree| (3.5..11.0).contains(&tree.foot.distance(from.foot)))
            .collect();
        near.sort_by(|a, b| a.foot.distance(from.foot).total_cmp(&b.foot.distance(from.foot)));
        near.truncate(4);
        if near.is_empty() {
            return;
        }
        // One of them, or else the next one that has room for it.
        let first = rng.below(near.len());
        near.rotate_left(first);
        let found = near.iter().find_map(|to| self.web_between(from, to, web));
        self.cells[index].webs.extend(found);
    }

    fn web_between(&self, from: &Tree, to: &Tree, web: &Thing) -> Option<[Vec3; 3]> {
        let tall = web.size;
        let height = 0.5 * (from.foot.y + to.foot.y) + web.length + tall;
        let way = (to.foot - from.foot).with_y(0.0).normalize();
        // Between the bark of both, where they are still thick enough.
        let reaches = |tree: &Tree| height + tall < tree.foot.y + 0.85 * tree.height;
        let (start, end) = (from.bark(height - from.foot.y, way), to.bark(height - to.foot.y, -way));
        let (middle, wide) = (start.midpoint(end), 0.5 * (end - start).with_y(0.0));
        // The ways lead around it, and the camera passes below it, also where the ground rises between the trees.
        let is_clear = (-4..=4).map(|i| middle + wide * (0.25 * i as f32)).all(|at| {
            let below = at.y - tall - self.land.height(at.x, at.z);
            below > UNDER_WEB && self.paths.routes.clearance(at) > tall + 0.8
        });
        (is_clear && reaches(from) && reaches(to)).then_some([middle, wide, Vec3::Y * tall])
    }
}
