//! What there is to draw: trees, mountains, waters, ways and platforms, found in the solid world and set out on the sheet.

use std::ops::Range;

use bevy::math::{Vec2, Vec3, vec2};
use ts_collision::{Capsule, Solids};
use ts_contracts::{Places, Vine};
use ts_core::Rng;

use super::chart::Chart;
use super::style::{Look, Sketch, Style};

/// A small drawing of the pen, with its foot or its middle at a pixel.
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub at: Vec2,
    pub kind: Kind,
    /// From 0 to 1: no two trees are quite the same.
    pub whim: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// Radius of its crown
    Tree(f32),
    /// Its width
    Peak(f32),
    Wave,
    Grass,
    Platform(f32),
    /// The other end of the way
    Way(Vec2),
    Ladder,
    Sketch(Sketch),
    /// One of its [`COMPASS`] parts
    Compass(usize),
}

pub const COMPASS: usize = 10;

/// The thickest trunk in each square of the land.
pub struct Trunks {
    across: usize,
    metres: f32,
    cells: Vec<(f32, Vec2)>,
}

/// Side of these squares in metres.
const CELL: f32 = 3.0;
/// Room around a sketch in pixels.
const SKETCH: f32 = 34.0;
/// Room for a sign of the page.
const SIGN: f32 = 17.0;
/// Radius of the smallest platform in pixels.
const PLATFORM: f32 = 3.0;

impl Trunks {
    pub fn new(metres: f32) -> Self {
        let across = (metres / CELL).ceil() as usize + 1;
        Self {
            across,
            metres,
            cells: vec![(0.0, Vec2::ZERO); across * across],
        }
    }

    /// Notes the trunks among these solids: upright, out of the ground and higher than a stump.
    pub fn note(&mut self, solids: &Solids, capsules: &[Capsule]) {
        for capsule in capsules {
            let ends = capsule.segment;
            let way = ends.b - ends.a;
            if way.y.abs() < 2.5 || way.y.abs() < 2.0 * way.x.hypot(way.z) {
                continue;
            }
            let (low, high) = if way.y > 0.0 {
                (ends.a, ends.b)
            } else {
                (ends.b, ends.a)
            };
            let ground = solids.ground(low.x, low.z);
            if low.y > ground + 0.5 || high.y < ground + 2.5 {
                continue;
            }
            let at = vec2(low.x, low.z);
            let cell = self.cell(at);
            if self.cells[cell].0 < capsule.radius {
                self.cells[cell] = (capsule.radius, at);
            }
        }
    }

    fn cell(&self, at: Vec2) -> usize {
        let index = |value: f32| ((value / CELL + 0.5 * self.metres / CELL).max(0.0) as usize).min(self.across - 1);
        index(at.y) * self.across + index(at.x)
    }

    pub fn rows(&self) -> usize {
        self.across
    }

    /// One trunk per tree, out of these rows of squares.
    pub fn trees(&self, rows: Range<usize>) -> impl Iterator<Item = (f32, Vec2)> {
        let is_alone = move |index: usize, radius: f32, at: Vec2| {
            let (row, column) = (index / self.across, index % self.across);
            let rows = row.saturating_sub(1)..(row + 2).min(self.across);
            rows.flat_map(|row| {
                (column.saturating_sub(1)..(column + 2).min(self.across)).map(move |column| row * self.across + column)
            })
            .filter(|other| *other != index)
            .all(|other| {
                let (thick, there) = self.cells[other];
                thick < radius || thick == radius && other > index || there.distance(at) > thick + radius
            })
        };
        let cells = rows.start * self.across..rows.end * self.across;
        cells
            .map(|index| (index, self.cells[index]))
            .filter(move |(index, (radius, at))| *radius > 0.0 && is_alone(*index, *radius, *at))
            .map(|(_, tree)| tree)
    }
}

/// Everything that is set out on the sheet, and where there is still room.
pub struct Plan<'a> {
    pub chart: Chart,
    pub style: &'a Style,
    pub things: Vec<Thing>,
    rng: Rng,
    across: usize,
    /// What stands in each square of the sheet: its middle and the room that it needs.
    squares: Vec<Vec<(Vec2, f32)>>,
}

/// Side of these squares in pixels. Nothing needs more room than this around itself.
const SQUARE: f32 = 64.0;

impl<'a> Plan<'a> {
    pub fn new(chart: Chart, style: &'a Style) -> Self {
        let across = (chart.side / SQUARE).ceil() as usize;
        Self {
            chart,
            style,
            things: Vec::new(),
            rng: Rng::new(7, "map"),
            across,
            squares: vec![Vec::new(); across * across],
        }
    }

    fn square(&self, at: Vec2) -> (usize, usize) {
        let index = |value: f32| ((value / SQUARE).max(0.0) as usize).min(self.across - 1);
        (index(at.x), index(at.y))
    }

    fn is_free(&self, at: Vec2, room: f32) -> bool {
        let (column, row) = self.square(at);
        let rows = row.saturating_sub(1)..(row + 2).min(self.across);
        let mut around = rows.flat_map(|row| {
            (column.saturating_sub(1)..(column + 2).min(self.across)).map(move |column| row * self.across + column)
        });
        around.all(|square| {
            self.squares[square]
                .iter()
                .all(|(other, taken)| other.distance_squared(at) > (taken + room) * (taken + room))
        })
    }

    fn take(&mut self, at: Vec2, room: f32) {
        let (column, row) = self.square(at);
        self.squares[row * self.across + column].push((at, room));
    }

    fn put(&mut self, at: Vec2, kind: Kind) {
        let whim = self.rng.unit();
        self.things.push(Thing { at, kind, whim });
    }

    /// The compass and the platforms. All the rest keeps away from them, from the ways and from the places.
    pub fn set_out(&mut self, solids: &Solids) {
        let (compass, room) = self.chart.compass();
        // All its parts have one whim, so that nothing else on the map depends on how many there are.
        let whim = self.rng.unit();
        self.things.extend((0..COMPASS).map(|part| Thing {
            at: compass,
            kind: Kind::Compass(part),
            whim,
        }));
        self.take(compass, room);
        for floor in solids.floors() {
            let at = self.chart.pixel(floor.center);
            let radius = (floor.radius * self.chart.scale()).max(PLATFORM);
            self.put(at, Kind::Platform(radius));
            self.take(at, radius);
        }
    }

    /// The ways along these vines, from platform to platform.
    pub fn join(&mut self, solids: &Solids, vines: &[Vine]) {
        let floors = solids.floors();
        for vine in vines {
            if vine.is_ladder {
                let at = self.chart.pixel(vine.anchor);
                self.put(at, Kind::Ladder);
                self.take(at, 5.0);
            } else if let Some(ends) = joined(vine.anchor, floors.iter().map(|floor| floor.center)) {
                let [from, to] = ends.map(|end| self.chart.pixel(end));
                self.put(from, Kind::Way(to));
                for share in [0.15, 0.3, 0.45, 0.6, 0.75, 0.9] {
                    self.take(from.lerp(to, share), 3.0);
                }
            }
        }
    }

    /// Sketches of the places. The page sets signs on the altars, and on the hero and the people around him where he begins.
    pub fn sketch(&mut self, places: &Places) {
        for at in &places.altars {
            self.take(self.chart.pixel(*at), SIGN);
        }
        self.take(self.chart.pixel(places.start), 2.0 * SIGN);
        for landmark in &places.landmarks {
            if let Some(Look {
                sketch: Some(sketch), ..
            }) = self.style.places.get(landmark.name)
            {
                let at = self.beside(self.chart.pixel(landmark.center));
                self.put(at, Kind::Sketch(*sketch));
                self.take(at, SKETCH);
            }
        }
    }

    /// The nearest place for a sketch where it covers no platform.
    fn beside(&self, middle: Vec2) -> Vec2 {
        const WAYS: [(f32, f32); 8] = [
            (0.0, 1.0),
            (0.7, 0.7),
            (-0.7, 0.7),
            (1.0, 0.0),
            (-1.0, 0.0),
            (0.7, -0.7),
            (-0.7, -0.7),
            (0.0, -1.0),
        ];
        let rings = (0..14).map(|ring| 6.0 * ring as f32);
        let mut around = rings.flat_map(|far| WAYS.map(|way| middle + Vec2::from(way) * far));
        around.find(|at| self.is_free(*at, 0.8 * SKETCH)).unwrap_or(middle)
    }

    /// Mountains wherever the ground rises as high as nowhere inside of the forest: one row after the other. Says whether there is another.
    pub fn raise_mountains(&mut self, solids: &Solids, row: usize) -> bool {
        let width = self.style.peaks;
        let step = 0.66 * width;
        let count = ((self.chart.side - 2.0 * self.chart.rim) / step) as usize;
        for column in 0..count {
            let grid = vec2(column as f32, row as f32) + 0.5;
            let whim = vec2(self.rng.range(-0.25, 0.25), self.rng.range(-0.25, 0.25));
            let at = self.chart.rim + (grid + whim) * step;
            let land = self.chart.land(at);
            let reach = 0.25 * width / self.chart.scale();
            let mut around = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter();
            let is_high = around.any(|way| {
                let near = land + *way * reach;
                solids.ground(near.x, near.y) > HIGH
            });
            if is_high && self.is_free(at, 0.1 * width) {
                let size = width * self.rng.range(0.7, 1.25);
                self.put(at + vec2(0.0, 0.3 * width), Kind::Peak(size));
                self.take(at, 0.36 * width);
            }
        }
        row + 1 < count
    }

    /// Trees where they stand, as many as there is room for. Those in the water and on the mountains are left out.
    pub fn plant(&mut self, trees: &[(f32, Vec2)], solids: &Solids) {
        let scale = self.chart.scale();
        for (radius, at) in trees {
            let share = ((radius - 0.4) / 1.6).clamp(0.0, 1.0);
            let [small, large] = self.style.crowns.map(|(metres, least)| (metres * scale).max(least));
            let crown = small + (large - small) * share;
            let foot = self.chart.pixel(Vec3::new(at.x, 0.0, at.y));
            let room = 0.5 * self.style.apart * crown;
            if self.is_open(foot, solids) && self.is_free(foot, room) {
                let size = crown * self.rng.range(0.88, 1.12);
                self.put(foot, Kind::Tree(size));
                self.take(foot, room);
            }
        }
    }

    /// Whether something can grow at this pixel.
    fn is_open(&self, pixel: Vec2, solids: &Solids) -> bool {
        let edge = self.chart.rim + self.style.peaks;
        let land = self.chart.land(pixel);
        pixel.min_element() > edge
            && pixel.max_element() < self.chart.side - edge
            && solids.water(land.x, land.y).is_none()
            && solids.ground(land.x, land.y) < 0.5 * HIGH
    }

    /// Small waves on open water, and grass where nothing else is.
    pub fn strew(&mut self, solids: &Solids, row: usize) -> bool {
        const STEP: f32 = 22.0;
        let count = (self.chart.side / STEP) as usize;
        for column in 0..count {
            let grid = vec2(column as f32, row as f32) + 0.5;
            let whim = vec2(self.rng.range(-0.4, 0.4), self.rng.range(-0.4, 0.4));
            let at = (grid + whim) * STEP;
            let is_wet = |aside: f32| {
                let land = self.chart.land(at + vec2(aside, 0.0));
                solids.water(land.x, land.y).is_some()
            };
            if [-7.0, 0.0, 7.0].into_iter().all(is_wet) {
                if self.is_free(at, 7.0) {
                    self.put(at, Kind::Wave);
                    self.take(at, 7.0);
                }
            } else if self.is_open(at, solids) && !is_wet(-7.0) && !is_wet(7.0) && self.is_free(at, 6.0) {
                self.put(at, Kind::Grass);
                self.take(at, 6.0);
            }
        }
        row + 1 < count
    }

    /// What lies on the ground comes first, then everything from north to south, so that a tree covers the foot of the one behind it.
    pub fn order(&mut self) {
        let rank = |thing: &Thing| match thing.kind {
            Kind::Wave => 0,
            Kind::Way(_) => 1,
            Kind::Compass(_) => 3,
            _ => 2,
        };
        self.things
            .sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.at.y.total_cmp(&b.at.y)));
    }
}

/// Metres above which the ground is a mountain. Hills in the forest stay far below.
pub const HIGH: f32 = 8.0;

/// The two platforms that a vine joins: the nearest one, and the nearest one on the other side of it.
pub fn joined(anchor: Vec3, floors: impl Iterator<Item = Vec3> + Clone) -> Option<[Vec3; 2]> {
    /// Nobody swings farther than this, in metres.
    const REACH: f32 = 24.0;
    let flat = |way: Vec3| vec2(way.x, way.z);
    let far = |at: &Vec3| flat(*at - anchor).length();
    let nearest = |floors: &mut dyn Iterator<Item = Vec3>| {
        floors
            .filter(|at| far(at) < REACH)
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    };
    let first = nearest(&mut floors.clone())?;
    let is_across = |at: &Vec3| {
        let (one, other) = (flat(first - anchor), flat(*at - anchor));
        one.dot(other) < -0.5 * one.length() * other.length()
    };
    let second = nearest(&mut floors.filter(is_across))?;
    Some([first, second])
}
