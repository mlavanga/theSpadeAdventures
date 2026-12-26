//! The far map: ways to places that are farther away than [`Ways::find`] looks, on foot, over vines and ladders, and over platforms.
//!
//! The ground is divided into squares of 8 m, and what is known of a square fits into four numbers: for every metre a bit whether a body can
//! stand there, two whether it gets on to the next one along both axes, and one whether it would wade. Cells of a square that hang together
//! are one place of the map, and two of them are joined where one gets over the border. Every platform is a place too, and a [`Link`] joins
//! two of them, or one with the ground.
//!
//! The map is not stored anywhere, so it is never older than the forest. [`Atlas::prepare`] looks at the squares one after the other while
//! nothing else happens, and a question ([`Atlas::ask`], [`Atlas::go_on`]) looks at those that it needs. The answer is the same, however few
//! squares are looked at per step and however many were known before.
//!
//! Whoever goes the way runs to the leg that [`Atlas::ahead`] names, with [`Ways::find`], and takes the vines in their order. If he does not
//! get on, [`Atlas::close`] says where, and he asks again.
//!
//! The next kind of way (a raft, a lift) is one more [`Link`], and whatever floors make up is run over without any.

mod doors;
mod joins;
mod legs;
mod search;
mod squares;

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::Vec3;
use ts_collision::{Floor, Solids};

use crate::{Ways, flat};
use joins::{Gate, Join};
use squares::{Cell, Squares};

/// How somebody gets on. The way that takes the least time is the best one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    /// Metres per second on foot.
    pub run: f32,
    /// Share of the time on vines and ladders that counts. If it is less than 1, whoever is up there rather stays there.
    pub vines: f32,
    /// How many times as long a metre takes in water, and how deep that is at least. No depth closes a way.
    pub water: f32,
    pub deep: f32,
}

/// One vine in one direction, or a ladder up or down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    /// Where one takes it, and where one gets with it. A place on a platform, or up to 1.5 m beside its rim, belongs to the platform, every
    /// other place to the ground.
    pub from: Vec3,
    pub to: Vec3,
    /// Number of the vine, for whoever goes this way.
    pub by: usize,
    pub seconds: f32,
}

/// A part of the ground that a way keeps out of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub middle: Vec3,
    pub radius: f32,
}

/// A piece of a far way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    /// Where it ends, for the soles.
    pub to: Vec3,
    /// The vine or ladder that leads there. It begins on the same platform where the leg before ended, or on the ground within a few
    /// metres. Without one he runs, over at most 32 m: [`Ways::find`] knows the way, and on the ground nearly always nothing is in between.
    pub by: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// To the goal, or beside it if something solid stands there.
    Way(Vec<Leg>),
    /// Nobody gets there. This leads to the nearest place that can be reached. Without any leg he is already there.
    Near(Vec<Leg>),
}

/// The far map of one forest, and the question that is being answered.
pub struct Atlas {
    rates: Rates,
    /// Nobody gets on faster than this for long, whatever he uses.
    fastest: f32,
    squares: Squares,
    floors: Vec<Floor>,
    joins: Vec<Join>,
    /// For every square the joins that begin on the ground in it or beside it.
    feet: Vec<(u32, u32)>,
    /// The square around which [`Atlas::prepare`] looks, and the ring that it has got to.
    center: usize,
    ring: i32,

    stage: Stage,
    from: Vec3,
    to: Option<Vec3>,
    goal: Goal,
    /// Where the way must not lead: what was asked for, and what [`Atlas::close`] has closed.
    circles: Vec<Circle>,
    closed: Vec<Circle>,
    /// The cells of a small pocket, square by square.
    pocket: Vec<(usize, u64)>,
    visits: Vec<Visit>,
    /// The first visit of every spot.
    first: Vec<u32>,
    open: BinaryHeap<(Reverse<u32>, u32)>,
    /// The visit from which the search goes on at the moment.
    current: u32,
    /// The place nearest to the goal that was reached: how far away it is, and the visit that got there.
    nearest: (f32, u32, Vec3),
    path: Vec<Step>,
    /// The last step of the path that has become the end of a leg.
    here: usize,
    legs: Vec<Leg>,
    arrives: bool,
}

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    Begin,
    Search,
    Pull,
}

#[derive(Clone, Copy)]
struct Goal {
    /// A square or a platform, numbered as in [`Visit::spot`].
    spot: u32,
    cell: Option<Cell>,
    place: Vec3,
}

/// A place that the search has reached.
#[derive(Clone, Copy)]
struct Visit {
    /// A square, or with the numbers after the squares a platform, or with the last number the goal.
    spot: u32,
    /// The cells of the square that hang together. None on a platform.
    cells: u64,
    /// Where one gets there.
    at: Vec3,
    /// Seconds from the start, and at least so many to the goal.
    cost: f32,
    left: f32,
    /// The last corner of the way: a visit from which a straight line leads here, past trunks but not past walls. Or the one from which
    /// such a line leads to the beginning of this join.
    from: u32,
    join: u32,
    /// The next visit of the same spot.
    next: u32,
    is_done: bool,
}

/// One of the many small steps of a way before it is pulled tight.
#[derive(Clone, Copy)]
struct Step {
    at: Vec3,
    by: Option<usize>,
    is_wet: bool,
}

/// What may be done in one call. A square that has to be looked at is the measure, and everything else counts for about as much of one as it
/// takes time.
struct Effort(i64);

impl Effort {
    const SQUARE: i64 = 32;
    const VISIT: i64 = 2;
    /// Finding the way to the foot of a ladder.
    const GATE: i64 = 8;
    /// So many squares on a straight line are one part.
    const LINE: usize = 4;
    /// A metre of a leg that is looked at closely, if nothing is in the way. Otherwise the look ends early.
    const CLEAR_METRE: f32 = 1.5;
    const METRE: f32 = 0.5;

    fn is_over(&self) -> bool {
        self.0 <= 0
    }
}

impl Atlas {
    /// `links` are all vines and ladders, each of them once in every direction in which it leads.
    pub fn new(ways: &Ways, solids: &Solids, links: Vec<Link>, rates: Rates) -> Self {
        let floors = solids.floors().to_vec();
        let joins = joins::all(solids, &floors, links, &rates, ways.ground.snap());
        let speeds = joins.iter().map(|join| join.speed(&floors, &rates));
        let fastest = speeds.filter(|speed| speed.is_finite()).fold(rates.run, f32::max);
        let squares = Squares::new(solids);
        Self {
            rates,
            fastest,
            first: vec![NONE; squares.count() + floors.len() + 1],
            feet: joins::feet(&joins, &squares),
            squares,
            floors,
            joins,
            center: 0,
            ring: 0,
            stage: Stage::Idle,
            from: Vec3::ZERO,
            to: None,
            goal: Goal {
                spot: NONE,
                cell: None,
                place: Vec3::ZERO,
            },
            circles: Vec::new(),
            closed: Vec::new(),
            pocket: Vec::new(),
            visits: Vec::with_capacity(1024),
            open: BinaryHeap::with_capacity(1024),
            current: NONE,
            nearest: (f32::MAX, NONE, Vec3::ZERO),
            path: Vec::new(),
            here: 0,
            legs: Vec::new(),
            arrives: false,
        }
    }

    /// Looks at the next squares, those around a place first, so that later questions are answered at once. Returns whether all are known.
    pub fn prepare(&mut self, ways: &Ways, solids: &Solids, around: Vec3, squares: u32) -> bool {
        let center = self.squares.square_of(self.squares.cell_at(around));
        if std::mem::replace(&mut self.center, center) != center {
            self.ring = 0;
        }
        for _ in 0..squares {
            if self.squares.unknown() == 0 {
                break;
            }
            let next = loop {
                let mut ring = self.squares.ring(center, self.ring);
                match ring.find(|square| !self.squares.is_known(*square)) {
                    Some(square) => break square,
                    None => self.ring += 1,
                }
            };
            self.squares.look(ways, solids, next, self.rates.deep);
        }
        self.squares.unknown() == 0
    }

    /// Asks for the way from one place to another, for the soles of somebody who stands there. It takes the place of the last question.
    ///
    /// The way keeps out of the circles of `avoid`. Where it begins or ends inside of one, that one is only as large as this place allows.
    /// Vines and platforms may lead over them.
    ///
    /// Before it is certain that nobody gets to a goal, everything that can be reached has been looked at. In a forest of 700 m that takes
    /// seconds, so do not ask for goals that are known to be out of reach, such as those behind the ridge.
    pub fn ask(&mut self, from: Vec3, to: Vec3, avoid: &[Circle]) {
        /// A goal that has moved by less is the same one.
        const SAME: f32 = 1.0;
        /// The middle of the cell in which somebody stands is not farther away from him.
        const CELL: f32 = 1.0;
        if self.to.is_none_or(|known| known.distance(to) > SAME) {
            self.forget();
        }
        (self.from, self.to) = (from, Some(to));
        self.circles.clear();
        self.circles.extend(avoid.iter().filter_map(|circle| {
            let gaps = [from, to].map(|place| flat(place - circle.middle).length() - CELL);
            let radius = gaps.into_iter().fold(circle.radius, f32::min);
            (radius > 0.0).then_some(Circle { radius, ..*circle })
        }));
        self.circles.extend_from_slice(&self.closed);
        self.joins.iter_mut().for_each(|join| join.gates = [Gate::Unknown; 2]);
        self.stage = Stage::Begin;
    }

    /// Whether a question waits for its answer.
    pub fn is_looking(&self) -> bool {
        self.stage != Stage::Idle
    }

    /// Goes on with the question and looks at no more than so many new squares, or does as much other work. The answer comes once.
    pub fn go_on(&mut self, ways: &Ways, solids: &Solids, squares: u32) -> Option<Answer> {
        let mut effort = Effort(i64::from(squares) * Effort::SQUARE);
        while self.is_looking() {
            let next = match self.stage {
                Stage::Idle => Stage::Idle,
                Stage::Begin => self.begin(ways, solids, &mut effort)?,
                Stage::Search => self.search(ways, solids, &mut effort)?,
                Stage::Pull => self.pull(ways, solids, &mut effort)?,
            };
            self.stage = next;
            if next == Stage::Idle {
                let legs = std::mem::take(&mut self.legs);
                return Some(if self.arrives {
                    Answer::Way(legs)
                } else {
                    Answer::Near(legs)
                });
            }
        }
        None
    }

    /// Nobody gets on with this leg, though the map says so, and `at` is where he is. Later answers lead around what is ahead of him there, or
    /// do without this vine in this direction, until somebody asks for another goal or [forgets](Self::forget) it.
    pub fn close(&mut self, at: Vec3, leg: Leg) {
        /// How far ahead of him the middle of what he does not get past is, and how large that is.
        const AHEAD: f32 = 1.5;
        const RADIUS: f32 = 1.2;
        let way = flat(leg.to - at);
        let ahead = Circle {
            middle: at + way.normalize_or_zero() * AHEAD.min(way.length()),
            radius: RADIUS,
        };
        let is_ahead = |place: Vec3| ahead.gap(place, place) < 0.0 && (place.y - at.y).abs() < 1.0;
        for join in self.joins.iter_mut().filter(|join| join.by == leg.by) {
            join.is_closed |= match leg.by {
                Some(_) => join.end.distance(leg.to) < 0.5,
                None => is_ahead(join.begin) || is_ahead(join.end),
            };
        }
        if leg.by.is_none() {
            self.closed.push(ahead);
        }
    }

    /// A new journey begins: everything that [`Self::close`] has closed is open again, also for the same goal, and a question that still waits
    /// is given up. What is known of the ground stays.
    pub fn forget(&mut self) {
        self.to = None;
        self.closed.clear();
        self.joins.iter_mut().for_each(|join| join.is_closed = false);
        self.legs.clear();
        self.stage = Stage::Idle;
    }

    /// Sees to it that a square is known. Nothing if that has to wait for the next step.
    fn know(&mut self, ways: &Ways, solids: &Solids, square: usize, effort: &mut Effort) -> Option<()> {
        if !self.squares.is_known(square) {
            if effort.is_over() {
                return None;
            }
            effort.0 -= Effort::SQUARE;
            self.squares.look(ways, solids, square, self.rates.deep);
        }
        Some(())
    }

    /// The cells of a square that a way may use.
    fn open_cells(&self, square: usize) -> u64 {
        let free = self.squares.free(square);
        if self.circles.is_empty() {
            return free;
        }
        let middle = |bit: u32| self.squares.middle(self.squares.cell(square, bit));
        let from = middle(0).midpoint(middle(u64::BITS - 1));
        let near = self
            .circles
            .iter()
            .filter(|circle| circle.gap(from, from) < squares::SIDE as f32);
        near.fold(free, |open, circle| {
            let shut = squares::bits(open).filter(|bit| circle.gap(middle(*bit), middle(*bit)) < 0.0);
            shut.fold(open, |open, bit| open & !(1 << bit))
        })
    }

    fn is_open(&self, cell: Cell) -> bool {
        self.squares.is_inside(cell) && self.open_cells(self.squares.square_of(cell)) & cell.bit() != 0
    }

    /// The middle of a cell, for the soles.
    fn on_ground(&self, solids: &Solids, cell: Cell) -> Vec3 {
        let place = self.squares.middle(cell);
        place.with_y(solids.ground(place.x, place.z))
    }
}

impl Circle {
    /// Metres between the circle and a straight way, negative if it leads through.
    fn gap(&self, from: Vec3, to: Vec3) -> f32 {
        let (way, offset) = (flat(to - from), flat(self.middle - from));
        let share = (offset.dot(way) / way.length_squared().max(f32::MIN_POSITIVE)).clamp(0.0, 1.0);
        (offset - way * share).length() - self.radius
    }
}
