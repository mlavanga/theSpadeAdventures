//! Where a body can stand: how high the ground is, and whether trunks leave it enough room.

use glam::{Vec3, vec3};
use ts_collision::{Capsule, Floor, Shape, Solids, graze};

use crate::flat;

/// Side of the squares into which the solids are sorted, in metres.
const SQUARE: f32 = 4.0;
/// Largest room that is asked for around a body.
pub(crate) const MOST_ROOM: f32 = 0.3;
/// How far from the rim of a platform a way ends.
pub const RIM: f32 = 0.12;
/// Steepest ground: rise per metre. A little less than what the controller climbs.
pub(crate) const SLOPE: f32 = 1.1;

/// The solids sorted by place. Made once: they never move.
pub struct Ground {
    shape: Shape,
    half: f32,
    /// Squares per side.
    side: usize,
    capsules: Lists<Capsule>,
    floors: Lists<Floor>,
}

impl Ground {
    pub fn new(solids: &Solids, shape: Shape) -> Self {
        let half = 0.5 * solids.terrain().scale().x;
        let side = (2.0 * half / SQUARE).ceil().max(1.0) as usize;
        let square = |x: f32| (((x + half) / SQUARE).max(0.0) as usize).min(side - 1);
        let squares = |low: Vec3, high: Vec3| {
            let columns = square(low.x)..=square(high.x);
            (square(low.z)..=square(high.z)).flat_map(move |row| columns.clone().map(move |column| row * side + column))
        };
        let capsules = Lists::new(side * side, solids.capsules(), |capsule| {
            let reach = Vec3::splat(capsule.radius + shape.radius + MOST_ROOM);
            let (a, b) = (capsule.segment.a, capsule.segment.b);
            squares(a.min(b) - reach, a.max(b) + reach)
        });
        let floors = Lists::new(side * side, solids.floors(), |floor| {
            let reach = Vec3::splat(floor.radius);
            squares(floor.center - reach, floor.center + reach)
        });
        Self {
            shape,
            half,
            side,
            capsules,
            floors,
        }
    }

    /// Highest step up or down that a way takes.
    pub fn snap(&self) -> f32 {
        self.shape.snap
    }

    fn square(&self, place: Vec3) -> usize {
        let index = |x: f32| (((x + self.half) / SQUARE).max(0.0) as usize).min(self.side - 1);
        index(place.z) * self.side + index(place.x)
    }

    pub fn is_inside(&self, place: Vec3) -> bool {
        // Two metres before the end of the world is the end of the way.
        place.x.abs().max(place.z.abs()) < self.half - 2.0
    }

    /// Height of the ground or of a platform at `place`, for somebody who comes there from `apart` metres away and from the
    /// height `place.y`. Nothing if the way there is a wall or a drop.
    pub fn level(&self, solids: &Solids, place: Vec3, apart: f32) -> Option<f32> {
        let step = self.shape.snap;
        let floors = self.floors.of(self.square(place)).iter();
        let floors = floors.filter(|floor| {
            let reach = floor.radius - RIM;
            flat(floor.center - place).length_squared() <= reach * reach && (floor.center.y - place.y).abs() <= step
        });
        let floor = floors.map(|floor| floor.center.y).max_by(f32::total_cmp);
        floor.or_else(|| {
            let ground = solids.ground(place.x, place.z);
            ((ground - place.y).abs() <= step.max(SLOPE * apart) && self.is_inside(place)).then_some(ground)
        })
    }

    /// Height of the ground at `place` for somebody who leaps down there from the height `place.y`, over `drop` metres at most.
    pub fn below(&self, solids: &Solids, place: Vec3, drop: f32) -> Option<f32> {
        let ground = solids.ground(place.x, place.z);
        ((0.0..=drop).contains(&(place.y - ground)) && self.is_inside(place)).then_some(ground)
    }

    /// Whether somebody with his soles there stands on a stone or a trunk: higher above the ground than any way begins, but not more than
    /// `drop` metres. Whoever has a platform under him, or half a foot beside it, stands on that one, whatever lies between the two. And whoever
    /// is inside of something does not stand on top of it.
    pub fn is_perch(&self, solids: &Solids, soles: Vec3, drop: f32) -> bool {
        const HALF_A_FOOT: f32 = 0.35;
        /// More than a body that leans on something ever sinks into it.
        const SUNK: f32 = 0.05;
        let above = soles.y - solids.ground(soles.x, soles.z);
        let is_under_him = |floor: &Floor| {
            let reach = floor.radius + HALF_A_FOOT;
            floor.center.y <= soles.y + self.shape.step && flat(floor.center - soles).length_squared() <= reach * reach
        };
        above > self.shape.snap
            && above <= drop
            && !solids.floors().iter().any(is_under_him)
            && self.is_free(soles, -SUNK)
    }

    /// Whether a body with its soles there keeps `room` metres to everything that it cannot step over.
    pub fn is_free(&self, soles: Vec3, room: f32) -> bool {
        let Shape {
            radius, height, step, ..
        } = self.shape;
        let core = [soles + Vec3::Y * (step + radius), soles + Vec3::Y * (height - radius)];
        self.capsules.of(self.square(soles)).iter().all(|capsule| {
            let (a, b, reach) = (capsule.segment.a, capsule.segment.b, capsule.radius + radius + room);
            a.y.min(b.y) > core[1].y + reach
                || a.y.max(b.y) < core[0].y - reach
                || graze(core, reach, a, b - a).is_none()
        })
    }

    /// Whether a body can stand there with that much room. It takes more than being free: nobody stands on the flank of a stone that is
    /// higher than a step, though only its foot is in the way.
    pub fn is_firm(&self, soles: Vec3, room: f32) -> bool {
        let Shape {
            radius, height, step, ..
        } = self.shape;
        let core = [soles + Vec3::Y * radius, soles + Vec3::Y * (height - radius)];
        let mut capsules = self.capsules.of(self.square(soles)).iter();
        let is_low = capsules.all(|capsule| {
            let (a, b) = (capsule.segment.a, capsule.segment.b);
            let nearest = graze(core, capsule.radius + radius + room, a, b - a);
            nearest.is_none_or(|share| a.lerp(b, share).y + capsule.radius <= soles.y + step)
        });
        is_low && self.is_free(soles, room)
    }

    /// The nearest place around `place` where a body can stand, preferably on the side of `from`.
    pub fn nearest(&self, solids: &Solids, place: Vec3, from: Vec3, room: f32) -> Option<Vec3> {
        const SIDE: f32 = std::f32::consts::FRAC_1_SQRT_2;
        const HALF: (f32, f32) = (0.923_879_5, 0.382_683_43);
        const AROUND: [(f32, f32); 16] = [
            (1.0, 0.0),
            HALF,
            (SIDE, SIDE),
            (HALF.1, HALF.0),
            (0.0, 1.0),
            (-HALF.1, HALF.0),
            (-SIDE, SIDE),
            (-HALF.0, HALF.1),
            (-1.0, 0.0),
            (-HALF.0, -HALF.1),
            (-SIDE, -SIDE),
            (-HALF.1, -HALF.0),
            (0.0, -1.0),
            (HALF.1, -HALF.0),
            (SIDE, -SIDE),
            (HALF.0, -HALF.1),
        ];
        let stand = |place: Vec3, apart: f32| {
            let level = self.level(solids, place, apart)?;
            let soles = vec3(place.x, level, place.z);
            self.is_free(soles, room).then_some(soles)
        };
        if let Some(soles) = stand(place, 0.5) {
            return Some(soles);
        }
        (1..=16).find_map(|ring| {
            let reach = ring as f32 * 0.25;
            let places = AROUND
                .iter()
                .filter_map(|(x, z)| stand(place + vec3(*x, 0.0, *z) * reach, reach + 0.5));
            places.min_by(|a, b| a.distance_squared(from).total_cmp(&b.distance_squared(from)))
        })
    }
}

/// A list of things for every square, one after the other in memory.
struct Lists<T> {
    /// Where the list of a square begins. The next one begins where it ends.
    begins: Vec<u32>,
    things: Vec<T>,
}

impl<T: Copy> Lists<T> {
    fn new<I: Iterator<Item = usize>>(squares: usize, things: &[T], places: impl Fn(&T) -> I) -> Self {
        let mut begins = vec![0; squares + 1];
        for square in things.iter().flat_map(&places) {
            begins[square + 1] += 1;
        }
        for square in 0..squares {
            begins[square + 1] += begins[square];
        }
        let mut next = begins.clone();
        let mut sorted: Vec<Option<T>> = vec![None; begins[squares] as usize];
        for thing in things {
            for square in places(thing) {
                sorted[next[square] as usize] = Some(*thing);
                next[square] += 1;
            }
        }
        Self {
            begins,
            things: sorted.into_iter().flatten().collect(),
        }
    }

    fn of(&self, square: usize) -> &[T] {
        &self.things[self.begins[square] as usize..self.begins[square + 1] as usize]
    }
}
