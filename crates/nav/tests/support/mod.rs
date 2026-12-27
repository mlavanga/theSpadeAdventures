//! Forests for the tests of far ways and for the example that measures them, and somebody who goes these ways with the real body.
#![allow(dead_code, reason = "the example does not need everything that the tests need")]

use glam::{Vec3, vec3};
use ts_collision::{Capsule, Floor, Mover, Nearby, Shape, Solids};
use ts_core::Rng;
use ts_nav::{Answer, Arrival, Atlas, Circle, Leg, Link, Rates, Walk, Ways};

/// About the numbers of `hero.ron`.
pub const RATES: Rates = Rates {
    run: 6.0,
    vines: 0.75,
    water: 1.5,
    deep: 0.35,
};
/// From stones and trunks that are not higher than this the hero gets down by himself.
pub const DROP: f32 = 2.5;

pub fn flat(way: Vec3) -> Vec3 {
    way.with_y(0.0)
}

/// Any smooth wave will do: gentle hills up to 1.6 m high.
pub fn hills(x: f32, z: f32) -> f32 {
    let wave = |x: f32| {
        let x = (x / 3.2).rem_euclid(2.0) - 1.0;
        4.0 * x * (1.0 - x.abs())
    };
    1.6 * wave(0.05 * x) * wave(0.04 * z + 1.0)
}

/// Something that is being planted.
pub struct Plan {
    pub side: f32,
    pub height: fn(f32, f32) -> f32,
    pub capsules: Vec<Capsule>,
    pub floors: Vec<Floor>,
    pub links: Vec<Link>,
    /// Vines and ladders so far.
    vines: usize,
}

impl Plan {
    pub fn new(side: f32, height: fn(f32, f32) -> f32) -> Self {
        Self {
            side,
            height,
            capsules: Vec::new(),
            floors: Vec::new(),
            links: Vec::new(),
            vines: 0,
        }
    }

    pub fn on(&self, x: f32, z: f32) -> Vec3 {
        vec3(x, (self.height)(x, z), z)
    }

    pub fn trunk(&mut self, x: f32, z: f32, radius: f32) {
        let foot = self.on(x, z);
        self.capsules
            .push(Capsule::new(foot - Vec3::Y * 3.0, foot + Vec3::Y * 30.0, radius));
    }

    /// As many trunks as stand on `area` square metres each, with roots, and none of them within 2.5 m of a place that has to stay free.
    pub fn plant(&mut self, seed: u64, area: f32, free: &[Vec3]) {
        let mut rng = Rng::new(seed, "trunks");
        let half = 0.5 * self.side - 4.0;
        for _ in 0..(self.side * self.side / area) as usize {
            let (x, z) = (rng.range(-half, half), rng.range(-half, half));
            let radius = if rng.chance(0.2) {
                rng.range(0.9, 2.0)
            } else {
                rng.range(0.15, 0.5)
            };
            let foot = self.on(x, z);
            let is_free = |place: &Vec3| flat(place - foot).length() > radius + 2.5;
            let is_beside = |floor: &Floor| flat(floor.center - foot).length() > radius + 1.5 + floor.radius;
            if !free.iter().all(is_free) || !self.floors.iter().all(is_beside) {
                continue;
            }
            self.trunk(x, z, radius);
            for _ in 0..if radius > 0.8 { 3 } else { 0 } {
                let end = foot + rng.heading() * (radius + rng.range(0.6, 1.8));
                let end = self.on(end.x, end.z) - Vec3::Y * 0.1;
                self.capsules
                    .push(Capsule::new(foot + Vec3::Y * 0.7, end, 0.25 * radius.min(1.2)));
            }
        }
    }

    /// A wall as high as a man, from one place to another.
    pub fn wall(&mut self, from: Vec3, to: Vec3) {
        let pieces = (flat(to - from).length() / 20.0).ceil() as u32;
        for piece in 0..pieces {
            let at = |share: f32| {
                let place = from.lerp(to, (piece as f32 + share) / pieces as f32);
                self.on(place.x, place.z) + Vec3::Y * 0.6
            };
            self.capsules.push(Capsule::new(at(0.0), at(1.0), 2.4));
        }
    }

    /// A platform around a trunk.
    pub fn platform(&mut self, x: f32, y: f32, z: f32) -> usize {
        self.trunk(x, z, 1.0);
        self.floors.push(Floor {
            center: vec3(x, y, z),
            radius: 3.2,
        });
        self.floors.len() - 1
    }

    /// A vine between two platforms. Returns its number.
    pub fn vine(&mut self, one: usize, other: usize) -> usize {
        let by = self.vines;
        self.vines += 1;
        let [a, b] = [one, other].map(|floor| self.floors[floor]);
        let way = flat(b.center - a.center).normalize();
        let (from, to) = (a.center + way * (a.radius - 0.4), b.center - way * (b.radius - 0.8));
        let back = (b.center - way * (b.radius - 0.4), a.center + way * (a.radius - 0.8));
        for (from, to) in [(from, to), back] {
            self.links.push(Link {
                from,
                to,
                by,
                seconds: 5.0,
            });
        }
        by
    }

    /// A ladder up to a platform, on the side `out` of its trunk. Returns its number.
    pub fn ladder(&mut self, floor: usize, out: Vec3) -> usize {
        let by = self.vines;
        self.vines += 1;
        let Floor { center, .. } = self.floors[floor];
        let place = center + out * 1.8;
        let foot = self.on(place.x, place.z);
        let top = place;
        let seconds = 1.0 + (top.y - foot.y) / 4.0;
        for (from, to) in [(foot, top), (top, foot)] {
            self.links.push(Link { from, to, by, seconds });
        }
        by
    }

    pub fn grow(self) -> Wood {
        self.grow_with_water(|_, _| None)
    }

    pub fn grow_with_water(self, water: impl Fn(f32, f32) -> Option<f32>) -> Wood {
        let samples = self.side as usize + 1;
        let solids = Solids::new(self.side, samples, self.height, self.capsules, self.floors).with_water(water);
        let ways = Ways::new(&solids, Shape::HERO).with_drop(DROP);
        Wood {
            solids,
            ways,
            links: self.links,
        }
    }
}

pub struct Wood {
    pub solids: Solids,
    pub ways: Ways,
    pub links: Vec<Link>,
}

impl Wood {
    pub fn on(&self, x: f32, z: f32) -> Vec3 {
        vec3(x, self.solids.ground(x, z), z)
    }

    pub fn atlas(&self) -> Atlas {
        Atlas::new(&self.ways, &self.solids, self.links.clone(), RATES)
    }

    /// The answer to a question, with so many squares per step, and the number of steps that it took.
    pub fn ask(&self, atlas: &mut Atlas, from: Vec3, to: Vec3, avoid: &[Circle], squares: u32) -> (Answer, u32) {
        atlas.ask(from, to, avoid);
        for step in 1..200_000 {
            assert!(atlas.is_looking());
            if let Some(answer) = atlas.go_on(&self.ways, &self.solids, squares) {
                assert!(!atlas.is_looking());
                return (answer, step);
            }
        }
        panic!("no answer to the way from {from} to {to}");
    }

    /// The way from one place to another, which there is.
    pub fn way(&self, atlas: &mut Atlas, from: Vec3, to: Vec3) -> Vec<Leg> {
        match self.ask(atlas, from, to, &[], 64).0 {
            Answer::Way(legs) => legs,
            Answer::Near(legs) => panic!("only near from {from} to {to}: {legs:?}"),
        }
    }

    /// Goes a far way with the body of the hero: every piece on foot as `ts_player` does it, with [`Walk`] over the corners of [`Ways::find`],
    /// and with a vine or a ladder through the air to where it leads. Returns the metres on foot.
    pub fn go(&mut self, from: Vec3, legs: &[Leg]) -> f32 {
        let mut mover = Mover::at(Shape::HERO, from + Vec3::Y * 0.05);
        let mut nearby = Nearby::default();
        let (mut walk, mut metres) = (Walk::default(), 0.0);
        for (number, leg) in legs.iter().enumerate() {
            let place = format!("leg {number} of {}: {leg:?}", legs.len());
            let goal = match leg.by {
                None => leg.to,
                // First to where the vine is taken.
                Some(by) => {
                    let is_it = |link: &&Link| link.by == by && link.to.distance(leg.to) < 0.7;
                    let link = self
                        .links
                        .iter()
                        .find(is_it)
                        .unwrap_or_else(|| panic!("no vine leads there, {place}"));
                    let is_same = |floor: &&Floor| {
                        let is_on = |place: Vec3| {
                            flat(place - floor.center).length() < floor.radius + 1.5
                                && (place.y - floor.center.y).abs() < 1.0
                        };
                        is_on(link.from) && is_on(mover.feet)
                    };
                    let is_near =
                        flat(link.from - mover.feet).length() < 7.0 && (link.from.y - mover.feet.y).abs() < 1.0;
                    assert!(
                        is_near || self.solids.floors().iter().any(|floor| is_same(&floor)),
                        "the vine is not here but at {}, he is at {}, {place}",
                        link.from,
                        mover.feet
                    );
                    link.from
                }
            };
            let arrival = self.ways.find(&self.solids, mover.feet, goal, &mut walk.route);
            assert_eq!(arrival, Arrival::There, "from {}, {place}", mover.feet);
            walk.begin();
            let mut steps = 0;
            while let Some((way, left)) = walk.ahead(mover.feet)
                && left > 0.25
            {
                let before = mover.feet;
                mover.walk(&self.solids, &mut nearby, way.normalize() * RATES.run);
                metres += flat(mover.feet - before).length();
                steps += 1;
                assert!(
                    walk.idle() < 1.0 && steps < 6000,
                    "stuck at {}, {way} before a corner, {place}",
                    mover.feet
                );
            }
            if leg.by.is_some() {
                self.fly(&mut mover, &mut nearby, leg.to, &place);
            }
            assert!(
                (mover.feet.y - leg.to.y).abs() < 0.7 && flat(mover.feet - leg.to).length() < 0.7,
                "at {} instead, {place}",
                mover.feet
            );
        }
        metres
    }

    /// Through the air: up first if it leads up, then over, then down. A ladder leads down through its platform, as in `ts_player`.
    fn fly(&self, mover: &mut Mover, nearby: &mut Nearby, to: Vec3, place: &str) {
        let top = mover.feet.y.max(to.y) + 0.3;
        for goal in [mover.feet.with_y(top), to.with_y(top), to + Vec3::Y * 0.05] {
            if goal.y < mover.feet.y - 5.0 {
                mover.feet.y -= 2.0;
            }
            let mut steps = 0;
            while goal.distance(mover.feet) > 0.08 {
                let way = (goal - mover.feet).clamp_length_max(8.0 / 60.0);
                mover.fly(&self.solids, nearby, way * 60.0);
                steps += 1;
                assert!(
                    steps < 400,
                    "in the air at {} on the way to {goal}, {place}",
                    mover.feet
                );
            }
        }
        (0..30).for_each(|_| mover.walk(&self.solids, nearby, Vec3::ZERO));
        assert!(mover.ground.is_some(), "falls at {}, {place}", mover.feet);
    }
}

/// The vines and ladders of a way, in their order.
pub fn vines(legs: &[Leg]) -> Vec<usize> {
    legs.iter().filter_map(|leg| leg.by).collect()
}

/// Metres over the ground, vines included.
pub fn length(from: Vec3, legs: &[Leg]) -> f32 {
    let mut here = from;
    let pieces = legs
        .iter()
        .map(|leg| flat(leg.to - std::mem::replace(&mut here, leg.to)).length());
    pieces.sum()
}

/// A forest of `side` metres with everything: a horseshoe of walls whose three sides are 700 m long together, open to the east, and north of it
/// a row of ten platforms with a vine between two neighbours and a ladder at both ends.
pub struct Large {
    pub wood: Wood,
    /// In the closed end of the horseshoe, and right behind it.
    pub inside: Vec3,
    pub behind: Vec3,
    /// Vines and ladders of the row from west to east.
    pub row: Vec<usize>,
    pub platforms: Vec<Vec3>,
}

pub fn large(side: f32) -> Large {
    let mut plan = Plan::new(side, hills);
    let corner = |x: f32, z: f32| vec3(x, 0.0, z);
    plan.wall(corner(-150.0, -50.0), corner(-150.0, 50.0));
    plan.wall(corner(-150.0, -50.0), corner(150.0, -50.0));
    plan.wall(corner(-150.0, 50.0), corner(150.0, 50.0));
    let floors: Vec<usize> = (0..10)
        .map(|i| plan.platform(-80.0 + 16.0 * i as f32, 12.0 + 0.1 * i as f32, -200.0 - (i % 3) as f32))
        .collect();
    let mut row = vec![plan.ladder(floors[0], Vec3::NEG_X)];
    row.extend(
        floors
            .windows(2)
            .map(|pair| plan.vine(pair[0], pair[1]))
            .collect::<Vec<usize>>(),
    );
    row.push(plan.ladder(floors[9], Vec3::X));
    let (inside, behind) = (plan.on(-140.0, 0.0), plan.on(-165.0, 3.0));
    let feet: Vec<Vec3> = plan.links.iter().map(|link| link.from).collect();
    let platforms = plan.floors.iter().map(|floor| floor.center + Vec3::Z * 2.0).collect();
    plan.plant(7, 79.0, &[&[inside, behind], &feet[..]].concat());
    Large {
        wood: plan.grow(),
        inside,
        behind,
        row,
        platforms,
    }
}
