//! The picture of the map while it is painted, step by step: every step is so short that the game does not falter.

use bevy::math::{Vec2, vec2};
use ts_contracts::{Realm, Vines};
use ts_core::Rng;

use super::chart::Chart;
use super::sheet::Sheet;
use super::style::{Paint, Style};
use super::survey::{HIGH, Kind, Plan, Trunks};
use super::things::mix;

pub struct Drawing<'a> {
    pub chart: Chart,
    style: &'a Style,
    stage: Stage,
    sheet: Sheet,
    noise: Noise,
    trunks: Trunks,
    trees: Vec<(f32, Vec2)>,
    plan: Plan<'a>,
    /// Squares of [`CELL`] pixels: height of the ground, and 1 where it is under water.
    raw: Vec<(f32, f32)>,
    /// From the same: light on the slope, water with a soft edge, share of a mountain.
    land: Vec<[f32; 3]>,
    /// The corners of larger squares.
    washes: Vec<Wash>,
    /// The same between two rows of them, for the row of pixels that is painted.
    row: Vec<Wash>,
}

/// What changes slowly from one side of the sheet to the other: the colours of the land and of its water, and how old the paper is.
#[derive(Clone, Copy, Debug)]
struct Wash {
    ground: Paint,
    water: Paint,
    broad: f32,
}

impl Wash {
    fn mix(&self, other: &Self, share: f32) -> Self {
        Self {
            ground: mix(self.ground, other.ground, share),
            water: mix(self.water, other.water, share),
            broad: self.broad + (other.broad - self.broad) * share,
        }
    }
}

/// What comes next, and how far it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Trunks(usize),
    Heights(usize),
    Slopes(usize),
    Washes(usize),
    Paper(usize),
    Plan,
    Ways(usize),
    Places,
    Mountains(usize),
    Trees(usize),
    Forest(usize),
    Grass(usize),
    Order,
    Things(usize),
    Done,
}

/// Pixels of a square of the land, and of a square with one wash.
const CELL: usize = 2;
const WASH: usize = 16;
/// How many solids, vines, rows of trunks and trees one step deals with.
const CAPSULES: usize = 1024;
const VINES: usize = 32;
const ROWS: usize = 32;
const TREES: usize = 256;

impl<'a> Drawing<'a> {
    pub fn new(realm: &Realm, style: &'a Style) -> Self {
        let chart = Chart::new(realm.solids.terrain().scale().x, style);
        let cells = (style.side / CELL) * (style.side / CELL);
        Self {
            chart,
            style,
            stage: Stage::Trunks(0),
            sheet: Sheet::new(style.side),
            noise: Noise::new(),
            trunks: Trunks::new(chart.metres),
            trees: Vec::new(),
            plan: Plan::new(chart, style),
            raw: Vec::with_capacity(cells),
            land: Vec::with_capacity(cells),
            washes: Vec::new(),
            row: Vec::new(),
        }
    }

    /// The finished picture: red, green, blue and alpha of every pixel. And where on it the sketches are, as shares of its side.
    pub fn finished(self) -> (Vec<u8>, Vec<Vec2>) {
        let sketches = self
            .plan
            .things
            .iter()
            .filter(|thing| matches!(thing.kind, Kind::Sketch(_)));
        let places = sketches.map(|thing| thing.at / self.chart.side).collect();
        (self.sheet.pixels, places)
    }

    /// Paints a little more. Says whether there is something left.
    pub fn go_on(&mut self, realm: &Realm, vines: &Vines) -> bool {
        let solids = &realm.solids;
        let rows = self.style.side / CELL;
        self.stage = match self.stage {
            Stage::Trunks(first) => {
                let capsules = solids.capsules();
                let end = (first + CAPSULES).min(capsules.len());
                self.trunks.note(solids, &capsules[first..end]);
                if end < capsules.len() {
                    Stage::Trunks(end)
                } else {
                    Stage::Heights(0)
                }
            }
            Stage::Heights(row) => {
                self.measure(realm, row);
                if row + 1 < rows {
                    Stage::Heights(row + 1)
                } else {
                    Stage::Slopes(0)
                }
            }
            Stage::Slopes(row) => {
                self.soften(row);
                if row + 1 < rows {
                    Stage::Slopes(row + 1)
                } else {
                    Stage::Washes(0)
                }
            }
            Stage::Washes(row) => {
                self.mix_washes(realm, row);
                if row < self.style.side / WASH {
                    Stage::Washes(row + 1)
                } else {
                    Stage::Paper(0)
                }
            }
            Stage::Paper(row) => {
                self.lay_paper(row);
                if row + 1 < self.style.side {
                    Stage::Paper(row + 1)
                } else {
                    Stage::Plan
                }
            }
            Stage::Plan => {
                self.plan.set_out(solids);
                Stage::Ways(0)
            }
            Stage::Ways(first) => {
                let end = (first + VINES).min(vines.0.len());
                self.plan.join(solids, &vines.0[first..end]);
                if end < vines.0.len() {
                    Stage::Ways(end)
                } else {
                    Stage::Places
                }
            }
            Stage::Places => {
                self.plan.sketch(&realm.places);
                Stage::Mountains(0)
            }
            Stage::Mountains(row) => {
                if self.plan.raise_mountains(solids, row) {
                    Stage::Mountains(row + 1)
                } else {
                    Stage::Trees(0)
                }
            }
            Stage::Trees(row) => {
                let end = (row + ROWS).min(self.trunks.rows());
                self.trees.extend(self.trunks.trees(row..end));
                if end < self.trunks.rows() {
                    Stage::Trees(end)
                } else {
                    // The thickest ones come first.
                    self.trees.sort_by(|a, b| b.0.total_cmp(&a.0));
                    Stage::Forest(0)
                }
            }
            Stage::Forest(first) => {
                let end = (first + TREES).min(self.trees.len());
                self.plan.plant(&self.trees[first..end], solids);
                if end < self.trees.len() {
                    Stage::Forest(end)
                } else {
                    Stage::Grass(0)
                }
            }
            Stage::Grass(row) => {
                if self.plan.strew(solids, row) {
                    Stage::Grass(row + 1)
                } else {
                    Stage::Order
                }
            }
            Stage::Order => {
                self.plan.order();
                Stage::Things(0)
            }
            Stage::Things(index) => {
                // What would be too small to see on the map of a large land stays a little larger.
                let fine = (0.33 * self.chart.scale()).clamp(0.6, 1.0);
                if let Some(thing) = self.plan.things.get(index) {
                    thing.draw(&mut self.sheet, self.style, fine);
                    Stage::Things(index + 1)
                } else {
                    Stage::Done
                }
            }
            Stage::Done => Stage::Done,
        };
        self.stage != Stage::Done
    }

    /// One row of squares of the ground and the water.
    fn measure(&mut self, realm: &Realm, row: usize) {
        for column in 0..self.style.side / CELL {
            let pixel = (vec2(column as f32, row as f32) + 0.5) * CELL as f32;
            let at = self.chart.land(pixel);
            let wet = if realm.solids.water(at.x, at.y).is_some() {
                1.0
            } else {
                0.0
            };
            self.raw.push((realm.solids.ground(at.x, at.y), wet));
        }
    }

    fn soften(&mut self, row: usize) {
        let across = self.style.side / CELL;
        // How much steeper the land is drawn than it is. Hills are low and the sheet is large.
        let steep = 1.3 * self.chart.scale() / (2.0 * CELL as f32);
        for column in 0..across {
            let raw = |x: isize, y: isize| {
                let near = |value: usize, by: isize| value.saturating_add_signed(by).min(across - 1);
                self.raw[near(row, y) * across + near(column, x)]
            };
            let light = (raw(1, 0).0 - raw(-1, 0).0) + (raw(0, 1).0 - raw(0, -1).0);
            let mut wet = 0.0;
            for y in -1..=1 {
                for x in -1..=1 {
                    wet += raw(x, y).1 / 9.0;
                }
            }
            let high = smooth(0.35 * HIGH, 1.2 * HIGH, raw(0, 0).0);
            self.land.push([(light * steep).clamp(-1.0, 1.0), wet, high]);
        }
    }

    /// One row of corners. Every place colours the land around itself.
    fn mix_washes(&mut self, realm: &Realm, row: usize) {
        for column in 0..=self.style.side / WASH {
            let pixel = vec2(column as f32, row as f32) * WASH as f32;
            let at = self.chart.land(pixel);
            let (mut ground, mut water, mut whole) = ([0.0; 3], [0.0; 3], 0.0);
            let mut add = |on_land: Paint, in_water: Paint, weight: f32| {
                for (sum, color) in [(&mut ground, on_land), (&mut water, in_water)] {
                    for (sum, value) in sum.iter_mut().zip([color.0, color.1, color.2]) {
                        *sum += value * weight;
                    }
                }
                whole += weight;
            };
            add(self.style.wild, self.style.water, 0.2);
            for landmark in &realm.places.landmarks {
                let Some(look) = self.style.places.get(landmark.name) else {
                    continue;
                };
                // A small place reaches a little farther than its edge, a zone just as far.
                let reach = if landmark.is_zone() { 0.9 } else { 1.5 } * landmark.radius;
                let far = at.distance(vec2(landmark.center.x, landmark.center.z)) / reach;
                add(look.wash, look.water.unwrap_or(self.style.water), (-far * far).exp());
            }
            let [ground, water] = [ground, water].map(|sum| (sum[0] / whole, sum[1] / whole, sum[2] / whole));
            let old = |size: f32, aside: f32| self.noise.at(size * pixel.x + aside, size * pixel.y);
            let broad = old(0.012, 0.0) + 0.5 * old(0.031, 40.0);
            self.washes.push(Wash { ground, water, broad });
        }
    }

    /// One row of pixels: paper, washes, hills, water, frame and the torn edge.
    fn lay_paper(&mut self, row: usize) {
        let style = self.style;
        let noise = &self.noise;
        let side = style.side;
        let (squares, corners) = (side / CELL, side / WASH + 1);
        // Between which two squares or corners a pixel lies, and how far.
        let between = |value: f32, size: usize, count: usize| {
            let place = (value / size as f32).max(0.0);
            let first = (place as usize).min(count - 2);
            (first, (place - first as f32).min(1.0))
        };
        let y = row as f32 + 0.5;
        let (upper, down) = between(y - 0.5 * CELL as f32, CELL, squares);
        let (above, below) = between(y, WASH, corners);
        let washes = self.washes[above * corners..(above + 2) * corners].split_at(corners);
        self.row.clear();
        self.row
            .extend(washes.0.iter().zip(washes.1).map(|(a, b)| a.mix(b, below)));
        for column in 0..side {
            let x = column as f32 + 0.5;
            let (left, right) = between(x - 0.5 * CELL as f32, CELL, squares);
            let first = upper * squares + left;
            let [a, b, c, d] = [first, first + 1, first + squares, first + squares + 1].map(|index| self.land[index]);
            let [light, wet, high] = std::array::from_fn(|index| {
                let row = |a: [f32; 3], b: [f32; 3]| a[index] + (b[index] - a[index]) * right;
                row(a, b) * (1.0 - down) + row(c, d) * down
            });
            let (west, east) = between(x, WASH, corners);
            let wash = self.row[west].mix(&self.row[west + 1], east);
            let fibre = noise.at(0.03 * x + 9.0, 0.55 * y) + noise.at(0.6 * x, 0.045 * y + 70.0);
            let grain = noise.grain(column, row);

            // The sheet itself, brown at its torn edge.
            let edge = x.min(y).min((side as f32 - x).min(side as f32 - y));
            let inside = edge - style.rim;
            let is_at_edge = inside < 40.0;
            let mut color = mix(style.paper, style.stain, (0.12 + 0.2 * wash.broad).clamp(0.0, 0.5));
            // The wash runs out before the frame, as it does under a brush.
            let (mut torn, mut brush) = (1.0, 1.0);
            if is_at_edge {
                torn = edge - 5.0 - 3.5 * noise.at(0.055 * x + 5.0, 0.055 * y + 5.0) - 1.2 * grain;
                color = mix(
                    color,
                    style.stain,
                    0.75 * (1.0 - smooth(0.0, 30.0, torn + 6.0 * wash.broad)),
                );
                brush = smooth(-6.0, 8.0, inside + 5.0 * noise.at(0.09 * x, 0.09 * y + 30.0));
            }

            let pool = 0.52 + 0.16 * wash.broad + 0.06 * fibre;
            color = mix(color, wash.ground, brush * pool * (1.0 - 0.8 * high));
            color = mix(color, style.mountains, brush * high * 0.7);
            let shade = light * brush * (1.0 - 0.6 * high);
            color = if shade > 0.0 {
                mix(color, style.slopes, 0.6 * shade)
            } else {
                mix(color, (252.0, 243.0, 214.0), 0.4 * -shade)
            };

            if wet > 0.0 {
                // Darker along the shore, as on old sea charts.
                let (deep, shore) = (smooth(0.35, 0.65, wet), 1.0 - smooth(0.6, 1.0, wet));
                color = mix(color, wash.water, brush * deep * (0.72 + 0.2 * shore));
                let line = 1.0 - ((wet - 0.5).abs() / 0.17).min(1.0);
                color = mix(color, style.ink, 0.85 * brush * line);
            }

            if is_at_edge {
                // Two lines around the land, drawn by hand.
                let wobble = inside + 1.2 * noise.at(0.02 * x + 3.0, 0.02 * y + 8.0);
                for (at, width) in [(-9.0, 1.1), (-4.5, 0.6)] {
                    let line = (1.3 - (wobble - at).abs() / width).clamp(0.0, 1.0);
                    color = mix(color, style.ink, 0.7 * line);
                }
            }

            let paper = 1.0 + 0.022 * fibre + 0.02 * grain;
            let color = (color.0 * paper, color.1 * paper, color.2 * paper);
            self.sheet.set((column, row), color, torn.clamp(0.0, 1.0));
        }
    }
}

/// From 0 below `low` to 1 above `high`.
fn smooth(low: f32, high: f32, value: f32) -> f32 {
    let share = ((value - low) / (high - low)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Random values at whole numbers, and soft ones in between, from -1 to 1. It repeats.
struct Noise(Vec<f32>);

impl Noise {
    const SIDE: usize = 128;

    fn new() -> Self {
        let mut rng = Rng::new(3, "paper");
        Self((0..Self::SIDE * Self::SIDE).map(|_| rng.range(-1.0, 1.0)).collect())
    }

    /// Another value for every pixel.
    fn grain(&self, x: usize, y: usize) -> f32 {
        self.0[(37 * x + 5147 * y + x * y) % self.0.len()]
    }

    fn at(&self, x: f32, y: f32) -> f32 {
        let (left, top) = (x as usize, y as usize);
        let soft = |share: f32| share * share * (3.0 - 2.0 * share);
        let (right, down) = (soft(x - left as f32), soft(y - top as f32));
        let row = |row: usize| {
            let first = (row % Self::SIDE) * Self::SIDE;
            let [a, b] = [left, left + 1].map(|column| self.0[first + column % Self::SIDE]);
            a + (b - a) * right
        };
        let upper = row(top);
        upper + (row(top + 1) - upper) * down
    }
}

#[cfg(test)]
impl Drawing<'_> {
    /// Name of the step that comes next.
    pub fn stage(&self) -> String {
        format!("{:?}", self.stage)
    }

    /// What painting has cost up to now, and what the next step costs besides, both in [`Sheet::looks`]. A look takes up to 25 ns on the laptop
    /// of the project. The prices of whatever is no painting are processor times measured there, too, and rounded up.
    pub fn looks(&self, realm: &Realm, vines: &Vines) -> (usize, usize) {
        let (floors, landmarks) = (realm.solids.floors().len(), realm.places.landmarks.len());
        let across = self.style.side / CELL;
        let things = self.plan.things.len();
        let next = match self.stage {
            Stage::Trunks(first) => 3 * CAPSULES.min(realm.solids.capsules().len() - first),
            Stage::Heights(_) => 12 * across,
            Stage::Slopes(_) => 2 * across,
            Stage::Washes(_) => (self.style.side / WASH + 1) * (8 + 2 * landmarks),
            Stage::Paper(_) => 10 * self.style.side,
            Stage::Plan => 4 * floors,
            Stage::Ways(first) => VINES.min(vines.0.len() - first) * floors,
            Stage::Places => 200 * landmarks,
            Stage::Mountains(_) => 2 * self.style.side,
            Stage::Trees(row) => {
                let is_last = row + ROWS >= self.trunks.rows();
                ROWS * self.trunks.rows() + if is_last { 4 * self.trees.len() } else { 0 }
            }
            Stage::Forest(first) => 36 * TREES.min(self.trees.len() - first),
            Stage::Grass(_) => 2 * self.style.side,
            Stage::Order => 6 * things,
            Stage::Things(_) | Stage::Done => 0,
        };
        (self.sheet.looks, next)
    }
}
