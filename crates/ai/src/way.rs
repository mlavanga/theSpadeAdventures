//! Follows a way to a goal, on foot around trunks and in the air between them, and frees itself when it is stuck.

use glam::{Quat, Vec3};
use ts_collision::{Nearby, STEP_SECONDS, Solids};
use ts_core::Rng;

use crate::field::Field;
use crate::flat;

/// Time between two looks at the way, in seconds.
const LOOK: f32 = 0.2;
/// A way is searched anew after this time, or when its goal has moved by this many metres.
const STALE: f32 = 1.6;
const MOVED: f32 = 2.5;
/// How far a flying body looks ahead.
const AHEAD: f32 = 4.0;
/// A body that covers less than this share of the way it wants for this time is stuck. It then steps aside for a moment.
const PROGRESS: f32 = 0.3;
const PATIENCE: f32 = 0.6;
const ASIDE: f32 = 0.45;

#[derive(Clone, Debug)]
pub struct Way {
    corners: Vec<Vec3>,
    next: usize,
    goal: Vec3,
    age: f32,
    is_straight: bool,
    /// Until the next look.
    look: f32,
    /// Direction that a flying body has chosen around something, or zero for the direct one.
    course: Vec3,
    /// Side to which it turned last: it stays on it, so it does not waver in front of a trunk.
    side: f32,
    /// Where and when the progress was measured.
    mark: Vec3,
    wanted: f32,
    measured: f32,
    aside: f32,
    escape: Vec3,
}

impl Default for Way {
    fn default() -> Self {
        Self {
            corners: Vec::with_capacity(64),
            next: 0,
            goal: Vec3::ZERO,
            age: STALE,
            is_straight: false,
            look: 0.0,
            course: Vec3::ZERO,
            side: 1.0,
            mark: Vec3::ZERO,
            wanted: 0.0,
            measured: 0.0,
            aside: 0.0,
            escape: Vec3::ZERO,
        }
    }
}

impl Way {
    /// Horizontal direction that leads a walker to `goal` around everything in between.
    pub fn on_foot(&mut self, field: &mut Field, solids: &Solids, from: Vec3, goal: Vec3, radius: f32) -> Vec3 {
        self.age += STEP_SECONDS;
        self.look -= STEP_SECONDS;
        if self.aside > 0.0 {
            return self.escape;
        }
        if self.look <= 0.0 {
            self.look = LOOK;
            self.plan(field, solids, from, goal, radius);
        }
        self.follow(from, goal)
    }

    /// Looks for the straight way or, if there is none, for one around the trunks.
    fn plan(&mut self, field: &mut Field, solids: &Solids, from: Vec3, goal: Vec3, radius: f32) {
        self.is_straight = field.is_open(solids, from, goal, radius);
        let is_old = self.age > STALE || self.goal.distance(goal) > MOVED || self.next >= self.corners.len();
        if !self.is_straight && is_old && field.find(solids, from, goal, radius, &mut self.corners).is_some() {
            self.goal = goal;
            self.age = 0.0;
            self.next = 0;
        }
        // Cuts every corner that it can.
        while self.next + 1 < self.corners.len() && field.is_open(solids, from, self.corners[self.next + 1], radius) {
            self.next += 1;
        }
    }

    /// Horizontal direction to the next corner of the way.
    fn follow(&mut self, from: Vec3, goal: Vec3) -> Vec3 {
        while let Some(corner) = self.corners.get(self.next).filter(|_| !self.is_straight) {
            let way = flat(corner - from);
            if way.length() > 0.45 {
                return way.normalize();
            }
            self.next += 1;
        }
        flat(goal - from).normalize_or_zero()
    }

    /// Direction that leads a flying body to `goal` past trunks and branches. `from` is its middle.
    pub fn in_the_air(
        &mut self,
        field: &mut Field,
        solids: &Solids,
        nearby: &mut Nearby,
        from: Vec3,
        goal: Vec3,
        radius: f32,
    ) -> Vec3 {
        self.age += STEP_SECONDS;
        self.look -= STEP_SECONDS;
        if self.aside > 0.0 {
            return self.escape;
        }
        let way = goal - from;
        if way.length() < 0.3 {
            return way;
        }
        let direct = way.normalize();
        if self.look > 0.0 {
            return if self.course == Vec3::ZERO { direct } else { self.course };
        }
        self.look = 0.5 * LOOK;
        self.course = Vec3::ZERO;
        let ahead = way.length().min(AHEAD);
        let mut free = |direction: Vec3| solids.probe(nearby, from, direction * ahead, radius + 0.15) / ahead;
        if free(direct) >= 0.98 {
            return direct;
        }
        // Trunks stand upright, so the way around them on the ground leads around them in the air as well.
        self.plan(field, solids, from, goal, radius);
        let level = self.follow(from, goal).normalize_or(Vec3::X);
        let climb = Vec3::Y * (0.6 * direct.y);
        let mut best = (0.0, direct);
        for turn in [0.0, 0.35, 0.8, 1.3, 1.9] {
            for side in [self.side, -self.side] {
                let course = (Quat::from_rotation_y(turn * side) * level + climb).normalize();
                let open = free(course);
                if open > best.0 + 0.02 {
                    best = (open, course);
                }
                if open >= 0.98 || (turn == 0.0 && open >= 0.6) {
                    self.side = side;
                    self.course = course;
                    return course;
                }
            }
        }
        self.course = best.1;
        best.1
    }

    /// Measures the progress. `wish` is the velocity that the body wants. When it is stuck, it steps aside for a moment and
    /// then looks for another way.
    pub fn check(&mut self, at: Vec3, wish: Vec3, rng: &mut Rng) {
        self.aside = (self.aside - STEP_SECONDS).max(0.0);
        self.wanted += wish.length() * STEP_SECONDS;
        self.measured += STEP_SECONDS;
        if self.measured < PATIENCE {
            return;
        }
        let is_stuck = self.wanted > 0.4 && at.distance(self.mark) < PROGRESS * self.wanted;
        self.mark = at;
        self.wanted = 0.0;
        self.measured = 0.0;
        if is_stuck {
            let back = -wish.normalize_or(Vec3::X);
            let turned = Quat::from_rotation_y(rng.range(-1.7, 1.7)) * flat(back).normalize_or(Vec3::X);
            let up = if wish.y.abs() > 0.1 {
                Vec3::Y * rng.range(-0.3, 0.8)
            } else {
                Vec3::ZERO
            };
            self.escape = (turned + up).normalize();
            self.aside = ASIDE;
            self.age = STALE;
            self.look = 0.0;
            self.side = -self.side;
        }
    }

    /// Whether it frees itself at the moment.
    pub fn is_stuck(&self) -> bool {
        self.aside > 0.0
    }
}

#[cfg(test)]
mod tests {
    use glam::vec3;
    use ts_collision::{Mover, Shape};

    use super::*;
    use crate::field::tests::{plain, pocket, trunk};

    const SHAPE: Shape = Shape {
        radius: 0.55,
        height: 1.15,
        ..Shape::HERO
    };

    #[test]
    fn a_walker_finds_out_of_a_pocket() {
        let solids = plain(pocket());
        let (mut field, mut nearby, mut way) = (Field::default(), Nearby::default(), Way::default());
        let goal = vec3(0.0, 0.0, -12.0);
        let mut mover = Mover::at(SHAPE, Vec3::Y * 0.05);
        let mut steps = 0;
        while flat(mover.feet - goal).length() > 1.5 {
            field.step();
            let wish = 5.0 * way.on_foot(&mut field, &solids, mover.feet, goal, SHAPE.radius);
            way.check(mover.feet, wish, &mut Rng::new(1, "test"));
            mover.walk(&solids, &mut nearby, wish);
            steps += 1;
            // The way is about 28 m long.
            assert!(steps < 60 * 8, "still at {}", mover.feet);
        }
    }

    #[test]
    fn a_flying_body_passes_between_trunks() {
        let mut rng = Rng::new(5, "trunks");
        let trunks = (0..60).map(|_| trunk(rng.range(-14.0, 14.0), rng.range(-30.0, -4.0), rng.range(0.4, 1.2)));
        let solids = plain(trunks.collect());
        let (mut field, mut nearby, mut way) = (Field::default(), Nearby::default(), Way::default());
        let goal = vec3(0.0, 9.0, -36.0);
        let mut mover = Mover::at(SHAPE, Vec3::Y * 2.0);
        let mut steps = 0;
        let mut rng = Rng::new(1, "test");
        while mover.center().distance(goal) > 1.0 {
            field.step();
            let wish = 7.0 * way.in_the_air(&mut field, &solids, &mut nearby, mover.center(), goal, SHAPE.radius);
            way.check(mover.feet, wish, &mut rng);
            mover.fly(&solids, &mut nearby, wish);
            steps += 1;
            assert!(steps < 60 * 15, "still at {}", mover.feet);
        }
    }
}
