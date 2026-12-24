//! The ground: hills, the ridge that closes the area, level spots at the places, and mud pools.

use glam::{Vec2, Vec3, vec2, vec3};
use ts_core::Rng;

use crate::data::{Look, Role, SeedSpot, WorldData};
use crate::grid::Grid;
use crate::noise::{noise, smooth};

/// Land behind the crest of the ridge, in metres. Its trees hide the end of the world.
const BEHIND: f32 = 14.0;

/// Roots of the great tree. Between two of them is a room wide enough for the seeds, and between two others hangs its ladder.
pub const HEART_ROOTS: usize = 8;

/// Where the important things of a place are, seen from above.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    /// Foot of the tree that carries its platform.
    pub stop: Vec2,
    pub altar: Option<Vec2>,
    /// `None` also when the seed lies on the platform.
    pub seed: Option<Vec2>,
    /// Where the hero starts, or where the seeds are planted.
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

struct Flat {
    center: Vec2,
    radius: f32,
    border: f32,
    level: f32,
}

/// The ground of the whole area. Between its samples, one per metre, it is made of the same triangles as the solid ground of
/// `ts_collision`, so feet stand exactly on what is seen.
pub struct Land {
    pub data: WorldData,
    pub grid: Grid,
    /// One per place.
    pub sites: Vec<Site>,
    pub pools: Vec<Pool>,
    /// Samples per side.
    pub samples: usize,
    heights: Vec<f32>,
}

impl Land {
    pub fn new(data: WorldData) -> Self {
        let grid = Grid::covering(data.side + 2.0 * BEHIND);
        let sites: Vec<Site> = (0..data.places.len()).map(|place| site(&data, place)).collect();
        let mut flats = Vec::new();
        for (place, site) in data.places.iter().zip(&sites) {
            let radius = match place.role {
                Role::Start => 11.0,
                Role::Heart(trunk, _) => 3.4 * trunk,
                // A marsh is flat, so that all of its pools have the same level.
                _ if data.look(&place.look).pools > 0 => place.radius,
                _ => 5.0,
            };
            let center = place.center();
            let level = raw(&data, center)
                + if matches!(place.role, Role::Heart(..)) {
                    1.2
                } else {
                    0.0
                };
            flats.push(Flat {
                center,
                radius,
                border: 8.0,
                level,
            });
            for spot in [site.altar, site.seed].into_iter().flatten() {
                let level = flattened(&flats, spot, raw(&data, spot));
                flats.push(Flat {
                    center: spot,
                    radius: 2.6,
                    border: 3.0,
                    level,
                });
            }
        }
        let pools = pools(&data, &sites, &flats);
        let samples = grid.side() as usize + 1;
        let place = |index: usize| index as f32 - 0.5 * grid.side();
        let heights = (0..samples * samples).map(|i| {
            let at = vec2(place(i % samples), place(i / samples));
            pools
                .iter()
                .fold(flattened(&flats, at, raw(&data, at)), |height, pool| {
                    let gone =
                        pool.center.distance(at) - pool.radius + 0.5 * noise(data.seed ^ 5, at.x / 2.3, at.y / 2.3);
                    height - 0.5 * smooth(1.0, -0.6, gone)
                })
        });
        Self {
            samples,
            heights: heights.collect(),
            grid,
            sites,
            pools,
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

    /// How much each place and the ridge shape the look here, from 0 to 1. The rest is wild forest.
    fn shares(&self, at: Vec2) -> impl Iterator<Item = (&Look, f32)> {
        let wobble = 4.0 * noise(self.data.seed ^ 7, at.x / 9.0, at.y / 9.0);
        let places = self.data.places.iter().map(move |place| {
            let share = smooth(
                place.radius + 4.0,
                place.radius - 4.0,
                place.center().distance(at) + wobble,
            );
            (self.data.look(&place.look), share)
        });
        let edge = smooth(-5.0, 3.0, self.outside(at) + wobble);
        places.chain([(self.data.look(&self.data.edge), edge)])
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

    /// Distance to the nearest spot that has to stay free: the start, altars, seeds and the heart. Negative inside.
    pub fn room(&self, at: Vec2) -> f32 {
        let spots = self.sites.iter().zip(&self.data.places).flat_map(|(site, place)| {
            let spot = if place.role == Role::Start { 8.5 } else { 2.5 };
            [(site.altar, 3.0), (site.seed, 2.0), (site.spot, spot)]
        });
        spots
            .filter_map(|(center, radius)| Some(center?.distance(at) - radius))
            .fold(f32::MAX, f32::min)
    }

    /// Distance to the edge of the nearest pool. Negative inside.
    pub fn shore(&self, at: Vec2) -> f32 {
        self.pools
            .iter()
            .map(|pool| pool.center.distance(at) - pool.radius)
            .fold(f32::MAX, f32::min)
    }
}

/// Radius of the corners of the area.
const CORNER: f32 = 30.0;

/// How far a place lies beyond the middles of the round corners, in both directions.
fn past(data: &WorldData, at: Vec2) -> Vec2 {
    at.abs() - (0.5 * data.side - CORNER)
}

fn outside(data: &WorldData, at: Vec2) -> f32 {
    let beyond = past(data, at);
    let crest = beyond.max(Vec2::ZERO).length() + beyond.max_element().min(0.0) - CORNER;
    crest + data.ridge.1 + 4.0 * noise(data.seed ^ 3, at.x / 23.0, at.y / 23.0)
}

/// Hills and ridge.
fn raw(data: &WorldData, at: Vec2) -> f32 {
    let wave = |(height, width): (f32, f32), salt: u64| height * noise(data.seed ^ salt, at.x / width, at.y / width);
    let ridge = data.ridge.0 * smooth(0.0, data.ridge.1, outside(data, at));
    wave(data.hills, 0) + wave(data.hummocks, 1) + ridge
}

fn flattened(flats: &[Flat], at: Vec2, height: f32) -> f32 {
    flats.iter().fold(height, |height, flat| {
        let share = smooth(flat.radius + flat.border, flat.radius, flat.center.distance(at));
        height + (flat.level - height) * share
    })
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
        Role::Sight => Site {
            stop: center,
            altar: None,
            seed: None,
            spot: None,
        },
    }
}

/// Scatters the pools of every place.
fn pools(data: &WorldData, sites: &[Site], flats: &[Flat]) -> Vec<Pool> {
    let mut pools: Vec<Pool> = Vec::new();
    for (place, site) in data.places.iter().zip(sites) {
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
                pools.push(Pool {
                    center,
                    radius,
                    level: flattened(flats, center, raw(data, center)) - 0.13,
                });
            }
        }
    }
    pools
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_area_is_gentle_inside_and_closed_by_a_steep_ridge() {
        let land = Land::new(WorldData::of_the_game());
        // Tangent of 50 degrees, the steepest slope that anybody can walk on.
        const STEEPEST: f32 = 1.19;
        let slope = |x: f32, z: f32| {
            let normal = land.normal(x, z);
            normal.with_y(0.0).length() / normal.y
        };
        for i in 0..40_000 {
            let at = (vec2((i % 200) as f32, (i / 200) as f32) / 199.0 - 0.5) * land.data.side;
            if land.outside(at) < -1.0 {
                assert!(slope(at.x, at.y) < 0.8 * STEEPEST, "{} at {at}", slope(at.x, at.y));
            }
        }
        let mut rng = Rng::new(1, "test");
        for _ in 0..200 {
            let heading = rng.heading();
            let heading = vec2(heading.x, heading.z);
            let (mut climbed, mut before) = (0.0f32, f32::NAN);
            for step in 0..2000 {
                let at = heading * (0.1 * step as f32);
                if at.abs().max_element() >= 0.5 * land.side() - 1.0 {
                    break;
                }
                let height = land.height(at.x, at.y);
                if height - before > 0.1 * STEEPEST * 1.2 {
                    climbed += height - before;
                }
                before = height;
            }
            assert!(
                climbed > 9.0,
                "only {climbed} m of the ridge are too steep towards {heading}"
            );
        }
    }

    #[test]
    fn a_picture_of_the_ground_keeps_its_size_on_the_steep_ridge() {
        let land = Land::new(WorldData::of_the_game());
        let mut rng = Rng::new(2, "test");
        let (mut least, mut most) = (f32::MAX, 0.0f32);
        for _ in 0..300 {
            let heading = rng.heading();
            let places = (0..400).map(|step| vec2(heading.x, heading.z) * (0.5 * step as f32));
            let places = places.take_while(|at| at.abs().max_element() < 0.5 * land.side() - 1.0);
            let places: Vec<Vec2> = places.collect();
            for pair in places.windows(2) {
                let ground = land.on(pair[0]).distance(land.on(pair[1]));
                let stretched = ground / land.unrolled(pair[0]).distance(land.unrolled(pair[1]));
                (least, most) = (least.min(stretched), most.max(stretched));
            }
        }
        assert!(least > 0.6 && most < 1.6, "between {least} and {most} times its size");
    }

    #[test]
    fn the_start_is_level_and_the_mud_fills_its_basins() {
        let land = Land::new(WorldData::of_the_game());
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
        }
    }

    #[test]
    fn between_the_samples_the_ground_consists_of_triangles() {
        let land = Land::new(WorldData::of_the_game());
        let corner = |x: f32, z: f32| land.height(20.0 + x, 30.0 + z);
        assert!((land.height(20.5, 30.5) - 0.5 * (corner(1.0, 0.0) + corner(0.0, 1.0))).abs() < 1e-4);
        assert!((land.height(20.25, 30.0) - (0.75 * corner(0.0, 0.0) + 0.25 * corner(1.0, 0.0))).abs() < 1e-4);
    }
}
