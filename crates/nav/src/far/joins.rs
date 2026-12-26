//! What leads from one platform to another, or between one and the ground.

use glam::Vec3;
use ts_collision::{Floor, Solids};

use super::doors::Door;
use super::squares::Squares;
use super::{Link, NONE, Rates};
use crate::flat;
use crate::ground::RIM;

/// A vine or a ladder in one direction, or two floors that touch.
#[derive(Clone, Copy)]
pub struct Join {
    /// Numbers of the platforms, or nothing for the ground.
    pub from: Option<u32>,
    pub to: Option<u32>,
    pub begin: Vec3,
    pub end: Vec3,
    /// Number of the vine. None if he just runs on.
    pub by: Option<usize>,
    /// Seconds that count.
    pub cost: f32,
    pub is_closed: bool,
    /// How one gets to its beginning and away from its end, if that is on the ground.
    pub gates: [Gate; 2],
}

impl Join {
    /// Metres per second from the middle of one platform to that of the next one. Nobody swings for ever: between two vines he runs over a
    /// platform. An estimate without this would be so careful that the search looked at half of the forest.
    pub fn speed(&self, floors: &[Floor], rates: &Rates) -> f32 {
        let gone = flat(self.end - self.begin).length();
        let (Some(from), Some(to)) = (self.from, self.to) else {
            return gone / self.cost;
        };
        let [from, to] = [from, to].map(|floor| floors[floor as usize].center);
        let whole = flat(to - from).length().max(gone);
        whole / (self.cost + (whole - gone) / rates.run)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Gate {
    Unknown,
    Shut,
    At(Door),
}

/// All joins of a forest in the order of the platforms where they begin. Those that begin on the ground come last.
pub fn all(solids: &Solids, floors: &[Floor], links: Vec<Link>, rates: &Rates, step: f32) -> Vec<Join> {
    /// So far beside its rim a place still belongs to a platform.
    const BESIDE: f32 = 1.5;
    let end = |place: Vec3| {
        let floor = floor_at(floors, place, BESIDE);
        let place = floor.map_or(place, |floor| onto(&floors[floor], place));
        (floor.map(|floor| floor as u32), place)
    };
    let links = links.into_iter().map(|link| {
        let ((from, begin), (to, end)) = (end(link.from), end(link.to));
        Join {
            from,
            to,
            begin,
            end,
            by: Some(link.by),
            cost: link.seconds * rates.vines,
            is_closed: false,
            gates: [Gate::Unknown; 2],
        }
    });
    let mut joins: Vec<Join> = links.chain(touching(solids, floors, rates, step)).collect();
    joins.sort_by_key(|join| join.from.unwrap_or(NONE));
    joins
}

/// For every square the joins that begin on the ground in it or beside it, in the order of the squares. The way to the foot of a ladder may
/// lead out of a small pocket, and then it begins a few metres away.
pub fn feet(joins: &[Join], squares: &Squares) -> Vec<(u32, u32)> {
    let on_the_ground = joins.iter().enumerate().filter(|(_, join)| join.from.is_none());
    let mut feet: Vec<(u32, u32)> = on_the_ground
        .flat_map(|(number, join)| {
            let square = squares.square_of(squares.cell_at(join.begin));
            let around = squares.ring(square, 0).chain(squares.ring(square, 1));
            around.map(move |square| (square as u32, number as u32))
        })
        .collect();
    feet.sort_unstable();
    feet
}

/// The platform of a place, up to `beside` metres outside of its rim.
pub fn floor_at(floors: &[Floor], place: Vec3, beside: f32) -> Option<usize> {
    let gaps = floors.iter().enumerate().filter_map(|(index, floor)| {
        let aside = (flat(floor.center - place).length() - floor.radius).max(0.0);
        let above = (floor.center.y - place.y).abs();
        (aside <= beside && above < 1.0).then_some((aside + above, index))
    });
    gaps.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, index)| index)
}

/// The place on a platform that is nearest to another one, half a step away from the rim.
pub fn onto(floor: &Floor, place: Vec3) -> Vec3 {
    const AWAY: f32 = 0.5;
    floor.center + flat(place - floor.center).clamp_length_max((floor.radius - AWAY).max(0.0))
}

/// Joins floors that touch, such as the pieces of a bridge or of stairs, and floors with the ground where that is not a step higher or lower.
/// Two floors touch if they overlap by a quarter of a metre: nobody stands right at a rim.
fn touching(solids: &Solids, floors: &[Floor], rates: &Rates, step: f32) -> Vec<Join> {
    /// So far outside of the rim one stands on the ground for certain.
    const OUTSIDE: f32 = 0.5;
    const SIDE: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const AROUND: [(f32, f32); 8] = [
        (1.0, 0.0),
        (SIDE, SIDE),
        (0.0, 1.0),
        (-SIDE, SIDE),
        (-1.0, 0.0),
        (-SIDE, -SIDE),
        (0.0, -1.0),
        (SIDE, -SIDE),
    ];
    let mut joins = Vec::new();
    let mut join = |from: Option<usize>, begin: Vec3, to: Option<usize>, end: Vec3| {
        for (from, begin, to, end) in [(from, begin, to, end), (to, end, from, begin)] {
            joins.push(Join {
                from: from.map(|floor| floor as u32),
                to: to.map(|floor| floor as u32),
                begin,
                end,
                by: None,
                cost: flat(end - begin).length() / rates.run,
                is_closed: false,
                gates: [Gate::Unknown; 2],
            });
        }
    };
    for (index, floor) in floors.iter().enumerate() {
        let is_level = |place: Vec3| (solids.ground(place.x, place.z) - floor.center.y).abs() <= step;
        for (x, z) in AROUND {
            let at = |reach: f32| floor.center + Vec3::new(x, 0.0, z) * reach;
            let (inside, outside) = (at(floor.radius - RIM), at(floor.radius + OUTSIDE));
            if is_level(inside) && is_level(outside) {
                let outside = outside.with_y(solids.ground(outside.x, outside.z));
                join(Some(index), inside, None, outside);
            }
        }
        for (number, other) in floors.iter().enumerate().skip(index + 1) {
            let way = flat(other.center - floor.center);
            let (apart, own, its) = (way.length(), floor.radius - RIM, other.radius - RIM);
            if apart > own + its || (floor.center.y - other.center.y).abs() > step {
                continue;
            }
            // In the middle of what belongs to both
            let gone = 0.5 * ((apart - its).max(-own) + own.min(apart + its));
            let place = floor.center + way.normalize_or_zero() * gone;
            join(Some(index), place, Some(number), place.with_y(other.center.y));
        }
    }
    joins
}
