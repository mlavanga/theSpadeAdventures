//! Water that stands and water that runs: how it shapes the ground, and what its surface is like.

use glam::{Vec2, vec2};

use crate::data::{Course, Flood, Role, WorldData};
use crate::grid::{BLOCK, Grid, Near};
use crate::noise::{noise, smooth};

/// No bank is lower above the water. Whatever has to be dry lies so high as well.
pub(crate) const BANK: f32 = 0.3;
/// Width of its top.
const TOP: f32 = 1.8;
/// Height of the highest islands.
const ISLAND: f32 = 0.4;
/// Beyond this distance from a shore nobody asks how far away it is.
pub(crate) const SHORE: f32 = 4.0;
/// How far away a stream still shapes the ground.
const VALLEY: f32 = 24.0;
/// Its line consists of straight pieces of about this length.
const PIECE: f32 = 2.0;

/// The water at a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// Height of its surface.
    pub level: f32,
    /// From the surface down to the ground, never more than [`WorldData::DEEPEST`]. Negative where the ground is higher: the water has a level
    /// also below its banks and islands, so that its surface can end inside of them.
    pub depth: f32,
    /// Distance to the nearest shore, negative in the water, like [`Land::shore`](crate::Land::shore). It ends at 4 m.
    pub shore: f32,
    /// Direction and speed of the current, in metres per second. Nothing where the water stands.
    pub flow: Vec2,
}

/// A flood in its basin.
struct Basin {
    flood: Flood,
    seed: u64,
    level: f32,
    /// The values of the relief at the shore and where the water is deepest.
    relief: (f32, f32),
    /// Around these places there are no islands: where streams end, and at the trunks of places in the water.
    open: Vec<Vec2>,
}

impl Basin {
    /// Outside of its rim the bank passes into the land over so many metres.
    const OUTSIDE: f32 = 16.0;
    /// So many metres outside of its rim the water still has a level. In a small pond the bank is so steep that the next sample of the ground
    /// lies there already, and without a level the surface would end in the air.
    const BEYOND: f32 = 2.0;

    fn new(flood: Flood, seed: u64, land: impl Fn(Vec2) -> f32) -> Self {
        const STEPS: i32 = 20;
        let steps =
            (-STEPS..=STEPS).flat_map(|z| (-STEPS..=STEPS).map(move |x| vec2(x as f32, z as f32) / STEPS as f32));
        let steps: Vec<Vec2> = steps.filter(|step| step.length() < 1.0).collect();
        let places = |radius: f32| steps.iter().map(move |step| Vec2::from(flood.at) + step * radius);
        // Nearer to its rim it is the slope that makes the depth.
        let bottom = places(flood.radius - Self::slope(&flood));
        let mut reliefs: Vec<f32> = bottom.map(|at| relief(seed, at)).collect();
        reliefs.sort_by(f32::total_cmp);
        let share = |share: f32| reliefs[(share * (reliefs.len() - 1) as f32) as usize];
        let deep = share(0.9);
        let shore = if flood.islands > 0.0 {
            share(flood.islands)
        } else {
            // Even its highest place is under water.
            share(0.0) - 0.3 * (deep - share(0.0))
        };
        Self {
            flood,
            seed,
            level: places(flood.radius).map(land).sum::<f32>() / steps.len() as f32,
            relief: (shore, deep.max(shore + 0.1)),
            open: Vec::new(),
        }
    }

    fn center(&self) -> Vec2 {
        self.flood.at.into()
    }

    /// Within so many metres from its rim the bottom falls to its depth.
    fn slope(flood: &Flood) -> f32 {
        (0.6 * flood.radius).min(12.0)
    }

    /// Metres from its rim, positive in the basin.
    fn inside(&self, at: Vec2) -> f32 {
        let winding = self.flood.winding() * noise(self.seed ^ 33, at.x / 19.0, at.y / 19.0);
        self.flood.radius - self.center().distance(at) - winding
    }

    /// The ground at a place that has this height without the flood.
    fn ground(&self, at: Vec2, inside: f32, land: f32) -> f32 {
        // The land closes the basin wherever it is too low.
        let rim = land.max(self.level + BANK);
        if inside <= 0.0 {
            return rim + (land - rim) * smooth(0.0, -Self::OUTSIDE, inside);
        }
        let (shore, deep) = self.relief;
        let below = (relief(self.seed, at) - shore) / (deep - shore);
        let open = self.open.iter().map(|place| place.distance(at));
        let open = smooth(16.0, 8.0, open.fold(f32::MAX, f32::min));
        // What would be an island there still has its ups and downs, but under water.
        let below = below + (0.45 - 0.75 * below).max(0.0) * open;
        // Steep at the shore, or else a shore would be a wide strip that is neither wet nor dry.
        let rise = |share: f32| share.min(1.0) * (2.0 - share.min(1.0));
        let depth = if below > 0.0 {
            self.flood.deepest * rise(below)
        } else {
            -ISLAND * rise(-2.0 * below)
        };
        rim + (self.level - depth - rim) * smooth(0.0, Self::slope(&self.flood), inside)
    }
}

/// Ups and downs of the bottom of a flood: the more, the deeper. They are turned and bent, so that no shore follows the squares of the noise.
fn relief(seed: u64, at: Vec2) -> f32 {
    let bend = |salt: u64| 5.0 * noise(seed ^ salt, at.x / 23.0, at.y / 23.0);
    let at = at + vec2(bend(34), bend(35));
    let part = |salt: u64, width: f32, way: Vec2| {
        let turned = way.rotate(at) / width;
        noise(seed ^ salt, turned.x, turned.y)
    };
    0.66 * part(31, 18.0, vec2(0.8, 0.6))
        + 0.24 * part(32, 8.0, vec2(0.47, 0.88))
        + 0.1 * part(36, 3.5, vec2(0.28, -0.96))
}

/// A straight piece of a stream. What is there twice, belongs to its two ends.
struct Stretch {
    ends: [Vec2; 2],
    levels: [f32; 2],
    /// Half of its width.
    halves: [f32; 2],
    flows: [Vec2; 2],
    depth: f32,
}

/// The nearest point of a stream.
pub(crate) struct Bed {
    /// Distance to its middle.
    pub away: f32,
    pub level: f32,
    pub half: f32,
    depth: f32,
    flow: Vec2,
}

impl Bed {
    /// From its middle to the top of its bank.
    fn edge(&self) -> f32 {
        self.half + 0.7
    }

    /// The lowest and the highest ground at a distance from its middle. In the bed this is the bottom. Beside it banks close the water in, also
    /// where the land is lower, and nowhere are they steep.
    fn bounds(&self, away: f32) -> (f32, f32) {
        let beyond = away - self.edge();
        let bank = self.level + BANK;
        if beyond < 0.0 {
            let bottom = bank - (self.depth + BANK) * smooth(self.edge(), 0.25 * self.half, away);
            return (bottom, bottom);
        }
        (bank - 0.3 * (beyond - TOP).max(0.0), bank + 0.6 * beyond)
    }

    /// The current is strongest in the middle.
    fn flow(&self) -> Vec2 {
        let aside = (self.away / self.half).min(1.0);
        self.flow * (1.0 - aside * aside)
    }
}

/// All waters before the ground has its height.
pub(crate) struct Waters {
    basins: Vec<Basin>,
    stretches: Vec<Stretch>,
    near_basins: Near,
    near_stretches: Near,
}

impl Waters {
    /// `land` is the height without any water.
    pub fn plan(data: &WorldData, grid: Grid, land: impl Fn(Vec2) -> f32) -> Self {
        let seed = |index: usize| data.seed ^ (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let basins = data.floods.iter().enumerate();
        let mut basins: Vec<Basin> = basins
            .map(|(index, flood)| Basin::new(*flood, seed(index), &land))
            .collect();
        for place in &data.places {
            if matches!(place.role, Role::Sight | Role::Altar) {
                let flood = basins.iter_mut().find(|basin| basin.inside(place.center()) > 0.0);
                flood.into_iter().for_each(|basin| basin.open.push(place.center()));
            }
        }
        let mut stretches = Vec::new();
        for (index, course) in data.streams.iter().enumerate() {
            stretches.extend(run(course, seed(index) ^ 41, &mut basins, &land));
        }
        let reach = |basin: &Basin| basin.flood.radius + basin.flood.winding() + Basin::OUTSIDE;
        Self {
            near_basins: Near::new(grid, basins.iter().map(|basin| (basin.center(), reach(basin)))),
            near_stretches: Near::new(
                grid,
                stretches
                    .iter()
                    .map(|Stretch { ends: [from, to], .. }| (from.midpoint(*to), 0.5 * from.distance(*to) + VALLEY)),
            ),
            basins,
            stretches,
        }
    }

    /// The ground of the floods at a place that has this height without them, and the level of the water if it lies in one.
    pub fn flooded(&self, block: usize, at: Vec2, land: f32) -> (f32, Option<f32>) {
        self.near_basins.of(block).fold((land, None), |(ground, level), index| {
            let basin = &self.basins[index];
            let inside = basin.inside(at);
            let level = if inside > -Basin::BEYOND {
                Some(basin.level)
            } else {
                level
            };
            (basin.ground(at, inside, ground), level)
        })
    }

    /// Whether water is near enough to a block to matter there.
    pub fn is_near(&self, block: usize) -> bool {
        self.near_basins
            .of(block)
            .chain(self.near_stretches.of(block))
            .next()
            .is_some()
    }

    /// The nearest point of a stream, if one is near enough to shape the ground.
    pub fn bed(&self, block: usize, at: Vec2) -> Option<Bed> {
        let near = self.near_stretches.of(block).map(|index| {
            let stretch = &self.stretches[index];
            let [from, to] = stretch.ends;
            let share = ((at - from).dot(to - from) / from.distance_squared(to).max(1e-6)).clamp(0.0, 1.0);
            (from.lerp(to, share).distance_squared(at), share, stretch)
        });
        let (away, share, stretch) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
        let mix = |[from, to]: [f32; 2]| from + (to - from) * share;
        (away < VALLEY * VALLEY).then(|| Bed {
            away: away.sqrt(),
            level: mix(stretch.levels),
            half: mix(stretch.halves),
            depth: stretch.depth,
            flow: stretch.flows[0].lerp(stretch.flows[1], share),
        })
    }

    /// The ground beside and in a stream, where floods and level spots have given it this height, and the surface there.
    pub fn banked(&self, block: usize, at: Vec2, ground: f32, flood: Option<f32>) -> (f32, Option<(f32, Vec2)>) {
        let Some(bed) = self.bed(block, at) else {
            return (ground, flood.map(|level| (level, Vec2::ZERO)));
        };
        let (low, high) = bed.bounds(bed.away);
        // In a flood it only digs its bed: no banks stand in the water.
        let low = if flood.is_some() { f32::MIN } else { low };
        // Its surface ends below the top of its banks.
        let level = flood.or((bed.away < bed.edge() + TOP - 0.2).then_some(bed.level));
        (ground.max(low).min(high), level.map(|level| (level, bed.flow())))
    }

    /// The lowest and the highest level that a flat circle with a border may have, so that it is dry by `above`, breaks no bank, and no stream
    /// cuts into it.
    pub fn limits(&self, block: usize, at: Vec2, (radius, border): (f32, f32), above: f32) -> (f32, f32) {
        let floods = self.near_basins.of(block).filter_map(|index| {
            let basin = &self.basins[index];
            let reach = basin.flood.radius + basin.flood.winding() + radius + border;
            (basin.center().distance(at) < reach).then_some((basin.level + above, f32::MAX))
        });
        let beds = self.near_stretches.of(block).flat_map(|index| {
            let Stretch {
                ends,
                levels,
                halves,
                depth,
                flows,
            } = &self.stretches[index];
            (0..2).map(move |end| {
                let bed = Bed {
                    away: 0.0,
                    level: levels[end],
                    half: halves[end],
                    depth: *depth,
                    flow: flows[end],
                };
                bed.bounds((ends[end].distance(at) - radius).max(bed.edge()))
            })
        });
        floods
            .chain(beds)
            .fold((f32::MIN, f32::MAX), |(low, high), (least, most)| {
                (low.max(least), high.min(most))
            })
    }
}

/// A smooth line through points, with one about every [`PIECE`] metres, and which of them are the given ones.
fn curve(points: &[Vec2]) -> (Vec<Vec2>, Vec<usize>) {
    let last = points.len() - 1;
    let (mut line, mut given) = (Vec::new(), Vec::new());
    for span in 0..last {
        given.push(line.len());
        // Catmull and Rom: at every point it runs in parallel to the line between its neighbours.
        let [a, b, c, d] = [span.max(1) - 1, span, span + 1, (span + 2).min(last)].map(|index| points[index]);
        let steps = libm::ceilf(b.distance(c) / PIECE).max(1.0) as usize;
        line.extend((0..steps).map(|step| {
            let t = step as f32 / steps as f32;
            let bend = (a * 2.0 - b * 5.0 + c * 4.0 - d) + (b * 3.0 - a - c * 3.0 + d) * t;
            0.5 * (b * 2.0 + (c - a) * t + bend * (t * t))
        }));
    }
    given.push(line.len());
    line.push(points[last]);
    (line, given)
}

/// The line that never rises and comes closest to these heights: what rises is averaged with what is before it.
fn falling(heights: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut groups: Vec<(f32, usize)> = Vec::new();
    for height in heights {
        let mut group = (height, 1);
        while let Some((sum, count)) = groups.pop_if(|(sum, count)| *sum / (*count as f32) < group.0 / group.1 as f32) {
            group = (group.0 + sum, group.1 + count);
        }
        groups.push(group);
    }
    let level = |(sum, count): (f32, usize)| std::iter::repeat_n(sum / count as f32, count);
    groups.into_iter().flat_map(level).collect()
}

/// Lays a stream from its spring into the open water of its flood.
fn run(course: &Course, seed: u64, basins: &mut [Basin], land: impl Fn(Vec2) -> f32) -> Vec<Stretch> {
    /// Metres per metre: it falls at least and at most so much.
    const FALL: (f32, f32) = (0.0015, 0.035);
    const SPREAD: usize = 7;
    let mut points: Vec<Vec2> = course.points.iter().map(|point| Vec2::from(*point)).collect();
    let end = points[points.len() - 1];
    let flood = basins.iter_mut().find(|basin| basin.flood.holds(end));
    if let Some(basin) = &flood {
        // On beyond the shore, until it is in open water.
        let (away, open) = (basin.center().distance(end), (basin.flood.radius - 20.0).max(0.0));
        if away > open {
            points.push(basin.center() + (end - basin.center()) * (open / away));
        }
    }
    let (mut line, given) = curve(&points);
    let gone: Vec<f32> = std::iter::once(0.0)
        .chain(line.windows(2).map(|pair| pair[0].distance(pair[1])))
        .scan(0.0, |sum, step| {
            *sum += step;
            Some(*sum)
        })
        .collect();
    let whole = gone[gone.len() - 1];
    // It winds, but it runs through its points: somebody may have put stones there.
    let way = |line: &[Vec2], index: usize| {
        (line[(index + 1).min(line.len() - 1)] - line[index.max(1) - 1]).normalize_or(Vec2::X)
    };
    let aside: Vec<Vec2> = (0..line.len())
        .map(|index| {
            let free = given
                .iter()
                .map(|point| (gone[*point] - gone[index]).abs())
                .fold(f32::MAX, f32::min);
            way(&line, index).perp() * (3.0 * smooth(0.0, 14.0, free) * noise(seed, gone[index] / 13.0, 0.0))
        })
        .collect();
    line.iter_mut().zip(aside).for_each(|(point, aside)| *point += aside);
    // From where it reaches the flood it has the level of that one.
    let (entry, mouth) = match &flood {
        Some(basin) => (
            line.iter()
                .position(|point| basin.inside(*point) > 0.0)
                .unwrap_or(line.len() - 1),
            basin.level,
        ),
        None => (line.len() - 1, land(line[line.len() - 1]) - BANK),
    };
    let falls = falling(line[..entry].iter().map(|point| (land(*point) - BANK).max(mouth)));
    let levels: Vec<f32> = (0..line.len())
        .map(|index| {
            let to_go = (gone[entry] - gone[index]).max(0.0);
            // Rapids are spread over the pieces around them.
            let near = (0..=2 * SPREAD).map(|step| (index + step).saturating_sub(SPREAD));
            let near = near.map(|index| falls.get(index).copied().unwrap_or(mouth));
            let mean = near.sum::<f32>() / (2 * SPREAD + 1) as f32;
            mean.min(mouth + FALL.1 * to_go) + FALL.0 * to_go
        })
        .collect();
    if let Some(basin) = flood {
        basin.open.push(line[line.len() - 1]);
    }
    let halves: Vec<f32> = gone
        .iter()
        // Its spring is a small pool.
        .map(|gone| {
            0.5 * course.width * (1.0 + 0.25 * noise(seed ^ 1, gone / 8.0, 0.0) + 0.7 * smooth(7.0, 0.0, *gone))
        })
        .collect();
    let flows: Vec<Vec2> = (0..line.len())
        .map(|index| {
            let next = (index + 1).min(line.len() - 1);
            let fall = (levels[index] - levels[next]) / PIECE;
            // It fades away in the flood.
            let share = smooth(whole, gone[entry], gone[index]);
            way(&line, index) * ((0.35 + 15.0 * fall).min(1.1) * share)
        })
        .collect();
    (1..line.len())
        .map(|index| Stretch {
            ends: [line[index - 1], line[index]],
            levels: [levels[index - 1], levels[index]],
            halves: [halves[index - 1], halves[index]],
            flows: [flows[index - 1], flows[index]],
            depth: course.depth,
        })
        .collect()
}

/// Where the surface cuts a triangle of the ground, given by its corners and the depths there.
fn shoreline([a, b, c]: [(Vec2, f32); 3]) -> Option<[Vec2; 2]> {
    let mut cuts = [[a, b], [b, c], [c, a]]
        .into_iter()
        .filter(|[(_, deep), (_, other)]| (*deep > 0.0) != (*other > 0.0))
        .map(|[(from, deep), (to, other)]| from.lerp(to, deep / (deep - other)));
    let ends = [cuts.next()?, cuts.next()?];
    ends.iter().all(|end| end.is_finite()).then_some(ends)
}

/// The surface at one sample of the ground. Where there is none, level and depth are not a number.
#[derive(Clone, Copy)]
struct Wet {
    level: f32,
    depth: f32,
    shore: f32,
    flow: Vec2,
}

/// The surface of all waters. It is sampled like the ground, so both fit together to the millimetre.
pub(crate) struct Surface {
    grid: Grid,
    /// The samples of every block that has water in it or beside it.
    tiles: Vec<Option<Box<[Wet]>>>,
}

impl Surface {
    /// Samples per side of a block, with those of the next one at its border.
    const SIDE: usize = BLOCK as usize + 1;

    /// From the heights of the ground, `samples` per side, and from those of its samples that have a surface, with level and current.
    /// `may_be_wet` says for a block whether water is near.
    pub fn new(
        grid: Grid,
        samples: usize,
        heights: &[f32],
        wet: &[(usize, f32, Vec2)],
        may_be_wet: impl Fn(usize) -> bool,
    ) -> Self {
        if wet.is_empty() {
            return Self {
                grid,
                tiles: Vec::new(),
            };
        }
        let mut levels = vec![f32::NAN; heights.len()];
        wet.iter().for_each(|(index, level, _)| levels[*index] = *level);
        // Squares of the distances.
        let mut shores = vec![SHORE * SHORE; heights.len()];
        for (index, ..) in wet {
            let (column, row) = (index % samples, index / samples);
            if column + 1 == samples || row + 1 == samples {
                continue;
            }
            let [a, b, c, d] = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, z)| {
                let index = index + z * samples + x;
                (
                    vec2((column + x) as f32, (row + z) as f32),
                    levels[index] - heights[index],
                )
            });
            for [from, to] in [[a, b, c], [d, c, b]].into_iter().filter_map(shoreline) {
                let way = to - from;
                let along = way / way.length_squared().max(1e-6);
                let (low, high) = (from.min(to) - SHORE, from.max(to) + SHORE + 1.0);
                let span = |low: f32, high: f32| low.max(0.0) as usize..samples.min(high as usize);
                for z in span(low.y, high.y) {
                    let columns = span(low.x, high.x);
                    let row = &mut shores[z * samples..][columns.clone()];
                    for (x, shore) in columns.zip(row) {
                        let offset = vec2(x as f32, z as f32) - from;
                        let away = offset - way * offset.dot(along).clamp(0.0, 1.0);
                        *shore = shore.min(away.length_squared());
                    }
                }
            }
        }
        let mut flows = wet.iter().map(|(index, _, flow)| (*index, *flow)).collect::<Vec<_>>();
        flows.sort_unstable_by_key(|(index, _)| *index);
        let flow = |index: usize| {
            flows
                .binary_search_by_key(&index, |(index, _)| *index)
                .map_or(Vec2::ZERO, |at| flows[at].1)
        };
        let sample = |index: usize| {
            let (depth, away) = (levels[index] - heights[index], shores[index].sqrt());
            Wet {
                level: levels[index],
                depth,
                shore: if depth > 0.0 { -away } else { away },
                flow: flow(index),
            }
        };
        let tiles = (0..grid.block_count()).map(|block| {
            let corner = (block / grid.blocks * samples + block % grid.blocks) * BLOCK as usize;
            let mut inside =
                (0..Self::SIDE * Self::SIDE).map(|index| corner + index / Self::SIDE * samples + index % Self::SIDE);
            let is_near = |index: usize| !levels[index].is_nan() || shores[index] < SHORE * SHORE;
            (may_be_wet(block) && inside.clone().any(is_near)).then(|| inside.by_ref().map(sample).collect())
        });
        Self {
            grid,
            tiles: tiles.collect(),
        }
    }

    /// What the three samples around a place say about it. The triangles are those of the solid ground.
    fn sample(&self, at: Vec2) -> Option<Wet> {
        let block = self.grid.block_at(at);
        let tile = self.tiles.get(block)?.as_ref()?;
        let place = (at - self.grid.block_center(block) + 0.5 * BLOCK).clamp(Vec2::ZERO, Vec2::splat(BLOCK));
        let corner = place.floor().min(Vec2::splat(BLOCK - 1.0));
        let Vec2 { x, y } = place - corner;
        let at = |right: usize, down: usize| tile[(corner.y as usize + down) * Self::SIDE + corner.x as usize + right];
        let around = if x + y <= 1.0 {
            [(at(0, 0), 1.0 - x - y), (at(1, 0), x), (at(0, 1), y)]
        } else {
            [(at(1, 1), x + y - 1.0), (at(0, 1), 1.0 - x), (at(1, 0), 1.0 - y)]
        };
        let mix = |of: fn(&Wet) -> f32| around.iter().map(|(wet, share)| of(wet) * share).sum::<f32>();
        let (depth, shore) = (mix(|wet| wet.depth), mix(|wet| wet.shore));
        Some(Wet {
            level: mix(|wet| wet.level),
            depth,
            // Close to a shore the distances of the samples are too coarse to say on which side of it a place lies.
            shore: if depth > 0.0 { shore.min(0.0) } else { shore.max(0.0) },
            flow: around.iter().map(|(wet, share)| wet.flow * *share).sum(),
        })
    }

    /// Distance to the nearest shore, if there is one close enough.
    pub fn shore(&self, at: Vec2) -> Option<f32> {
        Some(self.sample(at)?.shore)
    }

    pub fn at(&self, at: Vec2) -> Option<Water> {
        let Wet {
            level,
            depth,
            shore,
            flow,
        } = self.sample(at)?;
        (!level.is_nan()).then_some(Water {
            level,
            depth,
            shore,
            flow,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_falls_never_rises_and_keeps_its_average() {
        let heights = [3.0, 1.0, 2.0, 2.5, 0.5, 0.75, -1.0];
        let fallen = falling(heights.into_iter());
        assert_eq!(fallen.len(), heights.len());
        assert!(fallen.windows(2).all(|pair| pair[1] <= pair[0]), "{fallen:?}");
        assert!((fallen.iter().sum::<f32>() - heights.iter().sum::<f32>()).abs() < 1e-5);
        assert_eq!((fallen[0], fallen[6]), (3.0, -1.0), "what falls already stays as it is");
        assert!(falling(std::iter::empty()).is_empty());
    }

    #[test]
    fn a_curve_runs_through_its_points_in_small_steps() {
        let points = [vec2(0.0, 0.0), vec2(30.0, 5.0), vec2(40.0, 40.0), vec2(10.0, 60.0)];
        let (line, given) = curve(&points);
        assert_eq!(given.len(), points.len());
        for (point, index) in points.iter().zip(given) {
            assert!(line[index].distance(*point) < 1e-4);
        }
        assert!(line.windows(2).all(|pair| pair[0].distance(pair[1]) < 1.5 * PIECE));
    }

    #[test]
    fn a_shoreline_lies_where_the_depth_is_zero() {
        let corners = [vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0)];
        let line = |depths: [f32; 3]| shoreline([0, 1, 2].map(|index| (corners[index], depths[index])));
        assert_eq!(line([1.0, -1.0, -3.0]), Some([vec2(0.5, 0.0), vec2(0.0, 0.25)]));
        assert_eq!(line([1.0, 0.5, 0.1]), None);
        assert_eq!(line([-1.0, -0.5, -0.1]), None);
        assert_eq!(line([f32::NAN, -0.5, -0.1]), None, "nothing is known there");
    }
}
