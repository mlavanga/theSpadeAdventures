//! Plants the whole forest and makes it solid.

use glam::{Vec2, Vec3, vec2, vec3};
use ts_collision::{Capsule, Floor, Solids};
use ts_routes::Routes;
use ts_worldgen::{CELL, Kind, Land, Look, Role, WorldData, cell_rng};

use crate::thing::Thing;
use crate::tree::Tree;

/// Everything whose foot is in one square of 14 x 14 m.
#[derive(Default)]
pub struct Cell {
    pub trees: Vec<Tree>,
    pub things: Vec<Thing>,
    /// Webs between two trees: middle, half of the width to the side, half of the height.
    pub webs: Vec<[Vec3; 3]>,
    /// Platforms, by their index in the routes.
    pub stops: Vec<usize>,
    pub altars: Vec<Vec3>,
    /// What stands on the ground here, as circles: trunks and solid things.
    feet: Vec<(Vec2, f32)>,
}

pub struct Forest {
    pub land: Land,
    pub routes: Routes,
    pub cells: Vec<Cell>,
}

/// Free ground between two trunks, wide enough for the largest enemy, and between smaller things.
const PASSAGE: f32 = 1.7;
/// Free ground beside a way: what is solid keeps 1.2 m away from it.
const BESIDE: f32 = 1.35;
/// Attempts to find a free spot for something.
const TRIES: usize = 8;

impl Forest {
    pub fn grow(data: WorldData) -> Self {
        let land = Land::new(data);
        let routes = Routes::plan(&land);
        let mut cells = Vec::new();
        cells.resize_with(land.grid.cell_count(), Cell::default);
        let mut forest = Self { land, routes, cells };
        forest.plant_carriers();
        for place in 0..forest.land.sites.len() {
            if let Some(altar) = forest.land.sites[place].altar {
                let place = forest.land.on(altar);
                forest.cell_at(altar).altars.push(place);
            }
        }
        for index in 0..forest.cells.len() {
            forest.plant_trees(index);
        }
        for index in 0..forest.cells.len() {
            forest.scatter_things(index);
        }
        forest
    }

    fn cell_at(&mut self, at: Vec2) -> &mut Cell {
        let index = self.land.grid.index(self.land.grid.cell_at(at)).unwrap_or(0);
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
        let seed = self.land.data.seed;
        let mut rng = ts_core::Rng::new(seed, "carriers");
        let mut trees: Vec<Tree> = (0..self.routes.stops.len())
            .map(|index| {
                let stop = &self.routes.stops[index];
                let role = stop.place.map(|place| self.land.data.places[place].role);
                let height = role.and_then(|role| match role {
                    Role::Heart(_, height) => Some(height),
                    _ => None,
                });
                let look = self.land.look(vec2(stop.foot.x, stop.foot.z));
                Tree::carrier(&self.land, &self.routes, index, height, look, &mut rng)
            })
            .collect();
        for swing in &self.routes.swings {
            // The great tree has no branches so low.
            let heart = self.land.data.heart();
            let is_heart = |stop: usize| self.routes.stops[stop].place == Some(heart);
            let tree =
                swing.stops[usize::from(is_heart(swing.stops[0]) || (!is_heart(swing.stops[1]) && rng.chance(0.5)))];
            let look = self.land.look(vec2(swing.anchor.x, swing.anchor.z));
            trees[tree].hold(swing, look, &mut rng);
        }
        for (index, tree) in trees.into_iter().enumerate() {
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
            && self.routes.room(at) > radius + BESIDE
            && around.all(|(other, size)| other.distance(at) > size + radius + passage)
    }

    /// A free spot in a cell.
    fn find(&self, index: usize, radius: f32, passage: f32, rng: &mut ts_core::Rng) -> Option<Vec2> {
        let center = self.land.grid.cell_center(self.land.grid.cell(index));
        (0..TRIES)
            .map(|_| center + vec2(rng.range(-0.5, 0.5), rng.range(-0.5, 0.5)) * CELL)
            .find(|at| self.is_free(*at, radius, passage))
    }

    fn plant_trees(&mut self, index: usize) {
        let cell = self.land.grid.cell(index);
        let center = self.land.grid.cell_center(cell);
        let mut rng = cell_rng(self.land.data.seed, "trees", cell);
        let look: Look = self.land.look(center).clone();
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
                let tree = Tree::giant(&self.land, &self.routes, at, self.land.look(at), &mut rng);
                self.add_tree(tree);
            }
        }
        for _ in 0..small {
            if let Some(at) = self.find(index, 0.35, PASSAGE, &mut rng) {
                let tree = Tree::small(&self.land, &self.routes, at, self.land.look(at), &mut rng);
                self.add_tree(tree);
            }
        }
    }

    fn scatter_things(&mut self, index: usize) {
        let cell = self.land.grid.cell(index);
        let center = self.land.grid.cell_center(cell);
        let mut rng = cell_rng(self.land.data.seed, "things", cell);
        let look: Look = self.land.look(center).clone();
        for (kind, rate) in &look.things {
            for _ in 0..(rate + rng.unit()) as usize {
                let mut thing = Thing::new(*kind, self.land.data.sizes[kind], &mut rng);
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
                if !may_be_wet && self.land.shore(at) < radius {
                    continue;
                }
                if *kind == Kind::Snag {
                    let tree = Tree::snag(&self.land, &self.routes, at, &look, &mut rng);
                    self.add_tree(tree);
                    continue;
                }
                thing.at = self.land.on(at);
                if matches!(kind, Kind::Log | Kind::Pipe) {
                    // Long things follow the slope.
                    let reach = thing.ahead * (0.4 * thing.length);
                    let height = |offset: Vec3| self.land.height(at.x + offset.x, at.y + offset.z);
                    let rise = (height(reach) - height(-reach)) / (0.8 * thing.length);
                    thing.ahead = vec3(thing.ahead.x, rise, thing.ahead.z).normalize();
                    thing.at.y = 0.5 * (height(reach) + height(-reach));
                }
                if thing.is_solid() {
                    self.cells[index].feet.push((at, radius));
                }
                self.cells[index].things.push(thing);
            }
        }
    }

    /// Spans a web between two trunks that stand close to each other. Its lower edge is above the eye of the camera: nobody runs through
    /// a web, and none hides the hero.
    fn hang_web(&mut self, index: usize, web: &Thing, rng: &mut ts_core::Rng) {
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
        let is_clear = (-4..=4).all(|i| self.routes.clearance(middle + wide * (0.25 * i as f32)) > tall + 0.8);
        (is_clear && reaches(from) && reaches(to)).then_some([middle, wide, Vec3::Y * tall])
    }

    /// Everything that nobody passes through, except platforms and the ground.
    pub fn capsules(&self) -> Vec<Capsule> {
        let mut capsules = Vec::new();
        for cell in &self.cells {
            cell.trees
                .iter()
                .for_each(|tree| tree.solids(&self.land, &mut capsules));
            cell.things.iter().for_each(|thing| thing.solids(&mut capsules));
            for altar in &cell.altars {
                capsules.extend(crate::props::altar_stones(*altar).map(|(foot, height, radius)| {
                    Capsule::new(foot - Vec3::Y * 0.4, foot + Vec3::Y * (height - radius), radius)
                }));
            }
        }
        // A fence behind the ridge, higher than anybody flies.
        let edge = 0.5 * self.land.side() - 1.5;
        for i in 0..56 {
            let height = -8.0 + 1.6 * i as f32;
            for (a, b) in [
                ((-1.0, -1.0), (1.0, -1.0)),
                ((-1.0, 1.0), (1.0, 1.0)),
                ((-1.0, -1.0), (-1.0, 1.0)),
                ((1.0, -1.0), (1.0, 1.0)),
            ] {
                let corner = |(x, z): (f32, f32)| vec3(x * edge, height, z * edge);
                capsules.push(Capsule::new(corner(a), corner(b), 1.0));
            }
        }
        capsules
    }

    /// The solid world, ready for bodies.
    pub fn solids(&self) -> Solids {
        let floors = self.routes.stops.iter().map(|stop| Floor {
            center: stop.center,
            radius: stop.radius,
        });
        let height = |x: f32, z: f32| self.land.height(x, z);
        Solids::new(
            self.land.side(),
            self.land.samples,
            height,
            self.capsules(),
            floors.collect(),
        )
    }

    /// Where the seed of a place lies, if it has one.
    pub fn seed(&self, place: usize) -> Option<Vec3> {
        let Role::Seed(_) = self.land.data.places[place].role else {
            return None;
        };
        if let Some(seed) = self.land.sites[place].seed {
            return Some(self.land.on(seed));
        }
        // On the platform, as far as possible from the ladder and the vines.
        let index = self.routes.stop_of(place);
        let stop = &self.routes.stops[index];
        let swings = self.routes.swings.iter().filter(|swing| swing.stops.contains(&index));
        let ways = swings.map(|swing| {
            if swing.stops[0] == index {
                swing.along
            } else {
                -swing.along
            }
        });
        let ladders = self.routes.ladders.iter().filter(|ladder| ladder.stop == index);
        let taken: Vec<Vec2> = ways.chain(ladders.map(|ladder| ladder.out)).collect();
        let closest = |out: &Vec2| taken.iter().map(|way| way.dot(*out)).fold(-1.0, f32::max);
        let directions = (0..24).map(|i| {
            let angle = std::f32::consts::TAU * i as f32 / 24.0;
            vec2(libm::cosf(angle), libm::sinf(angle))
        });
        let out = directions
            .min_by(|a, b| closest(a).total_cmp(&closest(b)))
            .unwrap_or(Vec2::X);
        let away = 0.5 * (stop.trunk + stop.radius) + 0.15;
        Some(stop.center + vec3(out.x, 0.0, out.y) * away)
    }
}
