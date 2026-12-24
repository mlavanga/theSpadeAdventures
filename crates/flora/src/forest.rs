//! The whole forest, and what of it is solid. `planter.rs` plants it.

use std::sync::OnceLock;

use glam::{Vec2, Vec3, vec2, vec3};
use ts_collision::{Capsule, Floor, Solids};
use ts_routes::Routes;
use ts_worldgen::{Land, Role, WorldData};

use crate::planter;
use crate::plants::Group;
use crate::thing::Thing;
use crate::tree::{Tree, Twig};
use crate::water::Wet;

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
    /// What stands on the ground here, as circles: trunks and things.
    pub(crate) feet: Vec<(Vec2, f32)>,
    /// Whether there is water in it.
    pub(crate) wet: Wet,
    /// Nothing solid is wet above this height. Where there is no water far and wide it is the lowest number.
    pub(crate) damp: f32,
    /// The groups of plants on the ground. Nobody looks for them before they are drawn for the first time.
    pub(crate) groups: OnceLock<Box<[Group]>>,
}

pub struct Forest {
    pub land: Land,
    pub routes: Routes,
    pub cells: Vec<Cell>,
}

impl Forest {
    pub fn grow(data: WorldData) -> Self {
        let land = Land::new(data);
        let routes = Routes::plan(&land);
        let cells = planter::plant(&land, &routes);
        Self { land, routes, cells }
    }

    /// Makes the leaves of a cell come out, if nobody has seen them yet. [`draw`](Self::draw) does the same in a step of its own.
    pub fn leaf_out(&self, cell: usize) {
        self.cells[cell].trees.iter().for_each(|tree| {
            let _: &[Twig] = &tree.twigs;
        });
    }

    /// No leaf of a cell is higher: known at once, also while its leaves are not out. The lowest number if there are none.
    pub fn top(&self, cell: usize) -> f32 {
        let tops = self.cells[cell].trees.iter().map(|tree| tree.twigs.top());
        tops.fold(f32::MIN, f32::max)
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

    /// The solid world, ready for bodies, and the water and the mud through which they wade.
    pub fn solids(&self) -> Solids {
        let floors = self.routes.stops.iter().map(|stop| Floor {
            center: stop.center,
            radius: stop.radius,
        });
        let height = |x: f32, z: f32| self.land.height(x, z);
        let solids = Solids::new(
            self.land.side(),
            self.land.samples,
            height,
            self.capsules(),
            floors.collect(),
        );
        solids.with_water(|x, z| self.land.wading(vec2(x, z)))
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
