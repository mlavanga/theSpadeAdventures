//! The ground: hills, the ridge that closes the area, water, level spots at the places, and mud pools.

use glam::{Vec2, Vec3, vec2, vec3};
use ts_core::Rng;

use crate::data::{Kind, Look, Piece, Place, Role, SeedSpot, WorldData, Zone};
use crate::grid::{Grid, Near};
use crate::noise::{Lattice, noise, smooth};
use crate::water::{BANK, Surface, Water, Waters};

/// Land behind the crest of the ridge, in metres. Its trees hide the end of the world.
const BEHIND: f32 = 14.0;

/// Roots of the great tree. Between two of them is a room wide enough for the seeds, and between two others hangs its ladder.
pub const HEART_ROOTS: usize = 8;
/// Up to this distance [`Land::room`] and [`Land::shore`] are exact. Farther away from everything they are just a large number.
const NEAR: f32 = 12.0;
/// How many metres the foot of the ridge and the border of a place wind, and how many times as far that of a zone.
const WINDING: f32 = 4.0;
const WIDER: f32 = 2.5;

/// Where the important things of a place are, seen from above.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    /// Foot of the tree that carries its platform.
    pub stop: Vec2,
    pub altar: Option<Vec2>,
    /// `None` also when the seed lies on the platform.
    pub seed: Option<Vec2>,
    /// Where the hero starts, where the seeds are planted, or the middle of an arena.
    pub spot: Option<Vec2>,
}

/// A basin full of mud.
#[derive(Clone, Copy, Debug)]
pub struct Pool {
    pub center: Vec2,
    pub radius: f32,
    /// Height of the mud.
    pub level: f32,
}

impl Pool {
    /// So far beyond its radius the mud ends, below the ground.
    pub const EDGE: f32 = 1.3;
}

struct Flat {
    center: Vec2,
    radius: f32,
    border: f32,
    level: f32,
    /// An island in a flood is no circle: this is the noise of its bays and headlands.
    shore: Option<u64>,
}

impl Flat {
    /// Most metres that a headland reaches out.
    const HEADLAND: f32 = 7.0;

    /// Most metres from its middle at which it still shapes the ground.
    fn reach(&self) -> f32 {
        self.radius + self.border + self.shore.map_or(0.0, |_| Self::HEADLAND)
    }

    /// How much of the ground at a place belongs to it, from 0 to 1. Its circle is always whole.
    fn share(&self, at: Vec2) -> f32 {
        let headland = self.shore.map_or(0.0, |seed| {
            let part = |salt: u64, width: f32| noise(seed ^ salt, at.x / width, at.y / width);
            Self::HEADLAND * (0.5 + 0.31 * part(51, 17.0) + 0.19 * part(52, 7.0))
        });
        smooth(
            self.radius + self.border,
            self.radius,
            self.center.distance(at) - headland,
        )
    }
}

/// The ground of the whole area. Between its samples, one per metre, it is made of the same triangles as the solid ground of
/// `ts_collision`, so feet stand exactly on what is seen.
///
/// A place is asked for very often. So for every block there are lists of what is near it, and everything here looks only at those.
pub struct Land {
    pub data: WorldData,
    pub grid: Grid,
    /// One per place.
    pub sites: Vec<Site>,
    pub pools: Vec<Pool>,
    /// What somebody has put down on the map, measured from its middle: the pieces of the data, and the pillars of the arenas.
    pub pieces: Vec<Piece>,
    /// Samples per side.
    pub samples: usize,
    heights: Vec<f32>,
    waters: Waters,
    surface: Surface,
    /// Circles that have to stay free.
    spots: Vec<(Vec2, f32)>,
    near_spots: Near,
    near_pools: Near,
    near_places: Near,
    near_zones: Near,
}

impl Land {
    pub fn new(data: WorldData) -> Self {
        let grid = Grid::covering(data.side + 2.0 * BEHIND);
        let sites: Vec<Site> = (0..data.places.len()).map(|place| site(&data, place)).collect();
        let waters = Waters::plan(&data, grid, |at| raw(&data, at));
        let flats = flats(&data, &sites, grid, &waters);
        let pools = pools(&data, &sites, &flats, grid, &waters);
        // The mud ends within a metre and a half of its edge.
        let near_pools = Near::new(grid, pools.iter().map(|pool| (pool.center, pool.radius + NEAR)));
        let near_flats = Near::new(grid, flats.iter().map(|flat| (flat.center, flat.reach())));
        let samples = grid.side() as usize + 1;
        let place = |index: usize| index as f32 - 0.5 * grid.side();
        let (mut hills, mut wet) = (Hills::new(&data), Vec::new());
        let heights = (0..samples * samples).map(|index| {
            let at = vec2(place(index % samples), place(index / samples));
            let block = grid.block_at(at);
            let (ground, flood) = waters.flooded(block, at, hills.at(at));
            let ground = flattened(near_flats.of(block).map(|flat| &flats[flat]), at, ground);
            let (ground, water) = waters.banked(block, at, ground, flood);
            wet.extend(water.map(|(level, flow)| (index, level, flow)));
            near_pools
                .of(block)
                .map(|pool| &pools[pool])
                .fold(ground, |height, pool| {
                    let gone =
                        pool.center.distance(at) - pool.radius + 0.5 * noise(data.seed ^ 5, at.x / 2.3, at.y / 2.3);
                    height - 0.5 * smooth(1.0, -0.6, gone)
                })
        });
        let heights: Vec<f32> = heights.collect();
        let spots = spots(&data, &sites);
        let border = 0.5 * Zone::BORDER + WIDER * WINDING;
        Self {
            surface: Surface::new(grid, samples, &heights, &wet, |block| waters.is_near(block)),
            pieces: pieces(&data),
            near_spots: Near::new(grid, spots.iter().map(|(center, radius)| (*center, radius + NEAR))),
            near_places: Near::new(
                grid,
                data.places
                    .iter()
                    .map(|place| (place.center(), place.radius + 4.0 + WINDING)),
            ),
            near_zones: Near::new(
                grid,
                data.zones.iter().map(|zone| (zone.center(), zone.radius + border)),
            ),
            near_pools,
            samples,
            heights,
            grid,
            sites,
            pools,
            spots,
            waters,
            data,
        }
    }

    /// Direction from the great tree to where the seeds are planted.
    pub fn to_heart_spot(&self) -> Vec2 {
        let site = &self.sites[self.data.heart()];
        (site.spot.unwrap_or(site.stop) - site.stop).normalize_or(Vec2::NEG_Y)
    }

    /// Side of the whole land in metres, with what lies behind the ridge.
    pub fn side(&self) -> f32 {
        self.grid.side()
    }

    /// Height of the sample in this column and row. Beyond the border it is the one at the border.
    fn sample(&self, column: i32, row: i32) -> f32 {
        let last = self.samples as i32 - 1;
        self.heights[row.clamp(0, last) as usize * self.samples + column.clamp(0, last) as usize]
    }

    /// Height of the ground.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let half = 0.5 * self.side();
        let (x, z) = (x + half, z + half);
        let last = self.samples as f32 - 2.0;
        let (column, row) = (libm::floorf(x).clamp(0.0, last), libm::floorf(z).clamp(0.0, last));
        let (tx, tz) = ((x - column).clamp(0.0, 1.0), (z - row).clamp(0.0, 1.0));
        let at = |dx: i32, dz: i32| self.sample(column as i32 + dx, row as i32 + dz);
        if tx + tz <= 1.0 {
            at(0, 0) + (at(1, 0) - at(0, 0)) * tx + (at(0, 1) - at(0, 0)) * tz
        } else {
            at(1, 1) + (at(0, 1) - at(1, 1)) * (1.0 - tx) + (at(1, 0) - at(1, 1)) * (1.0 - tz)
        }
    }

    /// Upwards from the ground, smoothed over two metres.
    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        let slope_x = self.height(x + 1.0, z) - self.height(x - 1.0, z);
        let slope_z = self.height(x, z + 1.0) - self.height(x, z - 1.0);
        vec3(-0.5 * slope_x, 1.0, -0.5 * slope_z).normalize()
    }

    /// The point of the ground at a place that is seen from above.
    pub fn on(&self, place: Vec2) -> Vec3 {
        vec3(place.x, self.height(place.x, place.y), place.y)
    }

    /// Metres beyond the foot of the ridge, negative where one can walk.
    pub fn outside(&self, place: Vec2) -> f32 {
        outside(&self.data, place)
    }

    /// A place as measured along the ground instead of from above, in metres. A picture that is laid out by it is not stretched on the
    /// steep ridge.
    pub fn unrolled(&self, place: Vec2) -> Vec2 {
        const PIECES: usize = 8;
        let (height, width) = self.data.ridge;
        let beyond = self.outside(place);
        if beyond <= 0.0 {
            return place;
        }
        // The slope of `smooth` in the middle of each piece of the way up.
        let way = beyond.min(width);
        let pieces = (0..PIECES).map(|piece| {
            let share = way * (piece as f32 + 0.5) / (PIECES as f32 * width);
            let slope = height / width * 6.0 * share * (1.0 - share);
            libm::sqrtf(1.0 + slope * slope)
        });
        let longer = pieces.sum::<f32>() / PIECES as f32 - 1.0;
        let outwards = past(&self.data, place).max(Vec2::ZERO) * place.signum();
        place + outwards.normalize_or_zero() * (way * longer)
    }

    /// How much each zone, each place and the ridge shape the look here, from 0 to 1, the uppermost last. The rest is wild forest.
    fn shares(&self, at: Vec2) -> impl Iterator<Item = (&Look, f32)> {
        let block = self.grid.block_at(at);
        let (zones, places) = (self.near_zones.of(block), self.near_places.of(block));
        // In most of the forest there is no border that could wind.
        let is_edge = beyond_foot(&self.data, at) > -5.0 - 2.0 * WINDING;
        let wobble = if is_edge || zones.len() + places.len() > 0 {
            WINDING * noise(self.data.seed ^ 7, at.x / 9.0, at.y / 9.0)
        } else {
            0.0
        };
        let share = move |center: Vec2, radius: f32, half: f32, wobble: f32| {
            smooth(radius + half, radius - half, center.distance(at) + wobble)
        };
        let zones = zones.map(move |zone| {
            let zone = &self.data.zones[zone];
            let share = share(zone.center(), zone.radius, 0.5 * Zone::BORDER, WIDER * wobble);
            (self.data.look(&zone.look), share)
        });
        let places = places.map(move |place| {
            let place = &self.data.places[place];
            (
                self.data.look(&place.look),
                share(place.center(), place.radius, 4.0, wobble),
            )
        });
        let edge = is_edge.then(|| {
            let share = smooth(-5.0, 3.0, self.outside(at) + wobble);
            (self.data.look(&self.data.edge), share)
        });
        zones.chain(places).chain(edge)
    }

    /// Mixes something of all looks that meet here.
    pub fn blend(&self, at: Vec2, of: impl Fn(&Look) -> Vec3) -> Vec3 {
        let wild = of(self.data.look(&self.data.wild));
        self.shares(at)
            .filter(|(_, share)| *share > 0.0)
            .fold(wild, |sum, (look, share)| sum.lerp(of(look), share))
    }

    /// The look that prevails here.
    pub fn look(&self, at: Vec2) -> &Look {
        let wild = self.data.look(&self.data.wild);
        self.shares(at)
            .filter(|(_, share)| *share > 0.5)
            .last()
            .map_or(wild, |(look, _)| look)
    }

    /// Distance to the nearest spot that has to stay free: the start, altars, seeds, the heart, arenas and the beds of streams. Negative
    /// inside.
    pub fn room(&self, at: Vec2) -> f32 {
        let block = self.grid.block_at(at);
        let spots = self.near_spots.of(block).map(|spot| {
            let (center, radius) = self.spots[spot];
            center.distance(at) - radius
        });
        // Reeds may stand in the edge of a stream.
        let bed = self.waters.bed(block, at).map(|bed| bed.away - bed.half + 0.4);
        spots.chain(bed).fold(f32::MAX, f32::min)
    }

    /// Distance to the nearest edge of mud or water. Negative inside. That of water ends at 4 m on both sides.
    pub fn shore(&self, at: Vec2) -> f32 {
        let pools = self.near_pools.at(at).map(|pool| &self.pools[pool]);
        pools
            .map(|pool| pool.center.distance(at) - pool.radius)
            .chain(self.surface.shore(at))
            .fold(f32::MAX, f32::min)
    }

    /// The water of floods and streams, for whoever draws it, wades through it or hears it. Somewhat below its banks it has a surface as well:
    /// there its depth is negative.
    pub fn water(&self, at: Vec2) -> Option<Water> {
        self.surface.at(at)
    }

    /// Level of whatever one wades through: the mud of a pool, or the water of floods and streams. Where the ground is higher it is dry.
    pub fn wading(&self, at: Vec2) -> Option<f32> {
        let mut pools = self.near_pools.at(at).map(|pool| &self.pools[pool]);
        let mud = pools.find(|pool| pool.center.distance(at) < pool.radius + Pool::EDGE);
        mud.map(|pool| pool.level).or_else(|| Some(self.water(at)?.level))
    }

    /// How dry something solid is at a place: 0 in the water of floods and streams and at its edge, 1 some steps away from it or half a metre
    /// above it. The mud of the pools counts as dry, it has a surface of its own.
    pub fn dryness(&self, at: Vec3) -> f32 {
        /// Metres from the shore between which the ground gets dry, and metres above the ground or the water.
        const ASIDE: (f32, f32) = (0.1, 1.7);
        const ABOVE: (f32, f32) = (0.1, 0.5);
        /// So much farther or less far does the ground suck up the water from place to place.
        const RAGGED: f32 = 0.5;
        let place = vec2(at.x, at.z);
        let Some(away) = self.surface.shore(place).filter(|away| *away < ASIDE.1 + RAGGED) else {
            return 1.0;
        };
        let ragged = RAGGED * noise(self.data.seed ^ 28, at.x / 1.4, at.z / 1.4);
        let aside = smooth(ASIDE.0, ASIDE.1, away + ragged * away.clamp(0.0, 1.0));
        let level = self.water(place).map_or(f32::MIN, |water| water.level);
        let above = at.y - level.max(self.height(at.x, at.z));
        1.0 - (1.0 - aside) * (1.0 - smooth(ABOVE.0, ABOVE.1, above))
    }

    /// Middles of the arenas. Platforms and vines keep [`Place::ABOVE_ARENA`] away from them.
    pub fn arenas(&self) -> impl Iterator<Item = Vec2> {
        let arenas = self.data.places.iter().filter(|place| place.role == Role::Arena);
        arenas.map(Place::center)
    }
}

/// Radius of the corners of the area.
const CORNER: f32 = 30.0;

/// How far a place lies beyond the middles of the round corners, in both directions.
fn past(data: &WorldData, at: Vec2) -> Vec2 {
    at.abs() - (0.5 * data.side - CORNER)
}

/// The same as [`outside`] for a ridge whose foot is a straight line.
fn beyond_foot(data: &WorldData, at: Vec2) -> f32 {
    let beyond = past(data, at);
    let crest = beyond.max(Vec2::ZERO).length() + beyond.max_element().min(0.0) - CORNER;
    crest + data.ridge.1
}

fn outside(data: &WorldData, at: Vec2) -> f32 {
    beyond_foot(data, at) + WINDING * noise(data.seed ^ 3, at.x / 23.0, at.y / 23.0)
}

/// The land before anybody has changed it: hills, hummocks on them, and the ridge.
struct Hills<'a> {
    data: &'a WorldData,
    hills: Lattice,
    hummocks: Lattice,
}

impl<'a> Hills<'a> {
    fn new(data: &'a WorldData) -> Self {
        Self {
            data,
            hills: Lattice::new(data.seed),
            hummocks: Lattice::new(data.seed ^ 1),
        }
    }

    fn at(&mut self, at: Vec2) -> f32 {
        let WorldData {
            hills, hummocks, ridge, ..
        } = self.data;
        let land = hills.0 * self.hills.at(at.x / hills.1, at.y / hills.1)
            + hummocks.0 * self.hummocks.at(at.x / hummocks.1, at.y / hummocks.1);
        // Most of the land lies far from the ridge, however its foot winds.
        if beyond_foot(self.data, at) < -WINDING {
            return land;
        }
        land + ridge.0 * smooth(0.0, ridge.1, outside(self.data, at))
    }
}

fn raw(data: &WorldData, at: Vec2) -> f32 {
    Hills::new(data).at(at)
}

fn flattened<'a>(flats: impl IntoIterator<Item = &'a Flat>, at: Vec2, height: f32) -> f32 {
    flats
        .into_iter()
        .fold(height, |height, flat| height + (flat.level - height) * flat.share(at))
}

/// Level ground at the places, dry also in the middle of a flood.
fn flats(data: &WorldData, sites: &[Site], grid: Grid, waters: &Waters) -> Vec<Flat> {
    /// The basins of mud pools stay above the water, too.
    const MARSH: f32 = 0.6;
    let mut flats: Vec<Flat> = Vec::new();
    let is_flooded = |at: Vec2| waters.flooded(grid.block_at(at), at, 0.0).1.is_some();
    let mut add = |center: Vec2, radius: f32, border: f32, above: f32, level: &dyn Fn(&[Flat], f32) -> f32| {
        let block = grid.block_at(center);
        let (ground, _) = waters.flooded(block, center, raw(data, center));
        let (low, high) = waters.limits(block, center, (radius, border), above);
        let level = level(&flats, ground).max(low).min(high);
        flats.push(Flat {
            center,
            radius,
            border,
            level,
            shore: is_flooded(center).then_some(data.seed ^ flats.len() as u64),
        });
    };
    for (place, site) in data.places.iter().zip(sites) {
        let center = place.center();
        let (radius, higher) = match place.role {
            Role::Start => (11.0, 0.0),
            Role::Heart(trunk, _) => (3.4 * trunk, 1.2),
            Role::Arena => (Place::ARENA, 0.0),
            // A marsh is flat, so that all of its pools have the same level.
            _ if data.look(&place.look).pools > 0 => (place.radius, 0.0),
            _ => (5.0, 0.0),
        };
        let has_pools = data.look(&place.look).pools > 0;
        // Where nobody has to stand, the tree with the platform stands in the water.
        if has_pools || !is_flooded(center) || !matches!(place.role, Role::Sight | Role::Altar) {
            add(
                center,
                radius,
                8.0,
                if has_pools { MARSH } else { BANK },
                &|_, ground| ground + higher,
            );
        }
        for spot in [site.altar, site.seed].into_iter().flatten() {
            add(spot, 2.6, 3.0, BANK, &|flats, ground| flattened(flats, spot, ground));
        }
    }
    flats
}

/// What has to stay free, as circles.
fn spots(data: &WorldData, sites: &[Site]) -> Vec<(Vec2, f32)> {
    let spots = sites.iter().zip(&data.places).flat_map(|(site, place)| {
        let spot = match place.role {
            Role::Start => 8.5,
            Role::Arena => Place::ARENA,
            _ => 2.5,
        };
        [(site.altar, 3.0), (site.seed, 2.0), (site.spot, spot)]
    });
    spots.filter_map(|(center, radius)| Some((center?, radius))).collect()
}

/// What was put down by hand, where it is on the map.
fn pieces(data: &WorldData) -> Vec<Piece> {
    /// So many pillars stand on a ring in every arena, wide enough apart for its lord.
    const PILLARS: usize = 5;
    const RING: f32 = 10.0;
    // Whoever tries out the data with other places loses the pieces of those that are gone.
    let known = data
        .pieces
        .iter()
        .filter_map(|(name, pieces)| Some((data.middle(name)?, pieces)));
    let of_places = known.flat_map(|(middle, pieces)| {
        pieces.iter().map(move |piece| Piece {
            at: (middle + Vec2::from(piece.at)).into(),
            ..*piece
        })
    });
    let arenas = (0..data.places.len()).filter(|place| data.places[*place].role == Role::Arena);
    let of_arenas = arenas.flat_map(|place| {
        let center = data.places[place].center();
        // Whoever comes from the platform walks in between two of them.
        let first = (site(data, place).stop - center).normalize_or(Vec2::X);
        (0..PILLARS).map(move |index| {
            let (sin, cos) = libm::sincosf(((index as f32 + 0.5) * 360.0 / PILLARS as f32).to_radians());
            let away = turned(first, cos, sin);
            Piece {
                kind: Kind::Pillar,
                at: (center + away * RING).into(),
                turn: libm::atan2f(away.y, away.x).to_degrees(),
                size: 0.5,
            }
        })
    });
    of_places.chain(of_arenas).collect()
}

/// Turns a direction to the right, seen from above, by an angle given as its cosine and sine.
fn turned(direction: Vec2, cos: f32, sin: f32) -> Vec2 {
    vec2(
        direction.x * cos - direction.y * sin,
        direction.x * sin + direction.y * cos,
    )
}

fn site(data: &WorldData, index: usize) -> Site {
    let place = &data.places[index];
    let center = place.center();
    let toward = |other: usize| (data.places[other].center() - center).normalize_or(Vec2::NEG_Y);
    let (to_start, to_heart) = (toward(data.start()), toward(data.heart()));
    match place.role {
        Role::Start => Site {
            stop: center + to_heart * 13.0,
            altar: Some(center + turned(to_heart, 0.17, 0.98) * 6.5),
            seed: None,
            spot: Some(center),
        },
        Role::Heart(trunk, _) => Site {
            stop: center,
            altar: Some(center + turned(to_start, 0.81, 0.59) * (2.8 * trunk)),
            seed: None,
            spot: Some(center + to_start * (1.95 * trunk)),
        },
        Role::Seed(spot) => Site {
            stop: center,
            altar: Some(center + turned(to_start, 0.77, -0.64) * 11.0),
            seed: (spot == SeedSpot::Ground).then(|| center + turned(to_start, -0.17, 0.98) * 6.5),
            spot: None,
        },
        // Outside of the circle, on the side from which the hero comes.
        Role::Arena => Site {
            stop: center + to_heart * 28.0,
            altar: Some(center + turned(to_heart, 0.951, 0.309) * 40.0),
            seed: None,
            spot: Some(center),
        },
        Role::Altar => Site {
            stop: center,
            altar: Some(center + turned(to_start, 0.77, -0.64) * 9.0),
            seed: None,
            spot: None,
        },
        Role::Sight => Site {
            stop: center,
            altar: None,
            seed: None,
            spot: None,
        },
    }
}

/// Scatters the pools of every place. Arenas have none.
fn pools(data: &WorldData, sites: &[Site], flats: &[Flat], grid: Grid, waters: &Waters) -> Vec<Pool> {
    let mut pools: Vec<Pool> = Vec::new();
    let places = data.places.iter().zip(sites);
    for (place, site) in places.filter(|(place, _)| place.role != Role::Arena) {
        let mut rng = Rng::new(data.seed, &format!("pools {}", place.name));
        let wanted = pools.len() + data.look(&place.look).pools as usize;
        for _ in 0..60 * data.look(&place.look).pools {
            if pools.len() == wanted {
                break;
            }
            let radius = rng.range(2.2, 5.2);
            let away = rng.range(6.0, (place.radius - radius - 1.8).max(6.5));
            let heading = rng.heading();
            let center = place.center() + vec2(heading.x, heading.z) * away;
            let spots = [(Some(site.stop), 3.4), (site.altar, 4.4), (site.seed, 3.6)];
            let is_free = spots
                .iter()
                .all(|(spot, room)| spot.is_none_or(|spot| spot.distance(center) > radius + room))
                && pools
                    .iter()
                    .all(|pool| pool.center.distance(center) > pool.radius + radius + 3.4);
            if is_free {
                let (ground, _) = waters.flooded(grid.block_at(center), center, raw(data, center));
                pools.push(Pool {
                    center,
                    radius,
                    level: flattened(flats, center, ground) - 0.13,
                });
            }
        }
    }
    pools
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tangent of 50 degrees, the steepest slope that anybody can walk on.
    const STEEPEST: f32 = 1.19;

    /// Also at the banks of streams and on the shores of islands.
    #[test]
    fn everywhere_inside_the_area_one_can_walk() {
        let game = WorldData::of_the_game();
        let others = (1..8).map(|more| WorldData {
            seed: game.seed + more,
            ..game.clone()
        });
        for data in [WorldData::small(), game.clone()].into_iter().chain(others) {
            let land = Land::new(data);
            let half = (0.5 * land.data.side) as i32;
            let mut steepest = (0.0f32, Vec2::ZERO);
            for at in (-half..half).flat_map(|z| (-half..half).map(move |x| vec2(x as f32, z as f32))) {
                if land.outside(at) < -1.0 {
                    let normal = land.normal(at.x, at.y);
                    let slope = normal.with_y(0.0).length() / normal.y;
                    steepest = if slope > steepest.0 { (slope, at) } else { steepest };
                }
            }
            let (slope, at) = steepest;
            println!("{} m, seed {}: {slope} at {at}", land.data.side, land.data.seed);
            assert!(slope < 0.8 * STEEPEST, "{slope} at {at} with seed {}", land.data.seed);
        }
    }

    fn lands() -> [Land; 2] {
        [WorldData::small(), WorldData::of_the_game()].map(Land::new)
    }

    /// The way from the middle to the end of the land, in steps of this length.
    fn outwards(land: &Land, heading: Vec3, step: f32) -> impl Iterator<Item = Vec2> {
        let end = 0.5 * land.side() - 1.0;
        let places = (0..).map(move |index| vec2(heading.x, heading.z) * (step * index as f32));
        places.take_while(move |at| at.abs().max_element() < end)
    }

    #[test]
    fn a_steep_ridge_closes_the_area() {
        for land in lands() {
            let mut rng = Rng::new(1, "test");
            for _ in 0..200 {
                let heading = rng.heading();
                let heights: Vec<f32> = outwards(&land, heading, 0.1).map(|at| land.on(at).y).collect();
                let steps = heights.windows(2).map(|pair| pair[1] - pair[0]);
                let climbed: f32 = steps.filter(|step| *step > 0.1 * STEEPEST * 1.2).sum();
                assert!(
                    climbed > 9.0,
                    "only {climbed} m of the ridge are too steep towards {heading}"
                );
            }
        }
    }

    #[test]
    fn a_picture_of_the_ground_keeps_its_size_on_the_steep_ridge() {
        for land in lands() {
            let mut rng = Rng::new(2, "test");
            let (mut least, mut most) = (f32::MAX, 0.0f32);
            for _ in 0..300 {
                let places: Vec<Vec2> = outwards(&land, rng.heading(), 0.5).collect();
                for pair in places.windows(2) {
                    let ground = land.on(pair[0]).distance(land.on(pair[1]));
                    let stretched = ground / land.unrolled(pair[0]).distance(land.unrolled(pair[1]));
                    (least, most) = (least.min(stretched), most.max(stretched));
                }
            }
            assert!(
                least > 0.6 && most < 1.6,
                "between {least} and {most} times its size on {} m",
                land.data.side
            );
        }
    }

    #[test]
    fn the_start_is_level_and_the_mud_fills_its_basins() {
        for land in lands() {
            let start = land.sites[land.data.start()].spot.unwrap();
            for i in 0..100 {
                let at = start + vec2((i % 10) as f32 - 4.5, (i / 10) as f32 - 4.5) * 1.5;
                assert!((land.on(at).y - land.on(start).y).abs() < 0.05);
            }
            assert!(land.pools.len() >= 6, "{} pools", land.pools.len());
            for pool in &land.pools {
                let depth = pool.level - land.on(pool.center).y;
                assert!((0.2..0.6).contains(&depth), "{depth} m of mud at {}", pool.center);
                for (x, z) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
                    let shore = land.on(pool.center + vec2(x, z) * (pool.radius + 1.6));
                    assert!(
                        shore.y > pool.level,
                        "the mud at {} has no shore at {shore}",
                        pool.center
                    );
                }
                let water = land.water(pool.center);
                assert!(
                    water.is_none_or(|water| water.level < pool.level - 0.1),
                    "the mud at {} lies in {water:?}",
                    pool.center
                );
            }
        }
    }

    #[test]
    fn between_the_samples_the_ground_consists_of_triangles() {
        let land = Land::new(WorldData::small());
        let corner = |x: f32, z: f32| land.height(20.0 + x, 30.0 + z);
        assert!((land.height(20.5, 30.5) - 0.5 * (corner(1.0, 0.0) + corner(0.0, 1.0))).abs() < 1e-4);
        assert!((land.height(20.25, 30.0) - (0.75 * corner(0.0, 0.0) + 0.25 * corner(1.0, 0.0))).abs() < 1e-4);
    }
}
