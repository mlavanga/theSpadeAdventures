//! A rope as a pendulum: a weight at the end of a line that never gets longer.

use glam::Vec3;
use ts_collision::STEP_SECONDS;

use crate::flat;
use crate::tuning::Swing;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rope {
    pub anchor: Vec3,
    pub length: f32,
    /// The lower end, where the hands are.
    pub tip: Vec3,
    /// Of the lower end, always at a right angle to the rope.
    pub velocity: Vec3,
}

impl Rope {
    pub fn at_rest(anchor: Vec3, length: f32) -> Self {
        Self {
            anchor,
            length,
            tip: anchor - Vec3::Y * length,
            velocity: Vec3::ZERO,
        }
    }

    pub fn is_at_rest(&self) -> bool {
        self.velocity == Vec3::ZERO && self.tip == self.anchor - Vec3::Y * self.length
    }

    /// Unit vector from the anchor to the lower end.
    pub fn down(&self) -> Vec3 {
        (self.tip - self.anchor).normalize_or(Vec3::NEG_Y)
    }

    /// The part of a motion that the rope allows.
    pub fn across(&self, motion: Vec3) -> Vec3 {
        let down = self.down();
        motion - down * motion.dot(down)
    }

    /// Per kilogram, 0 at rest.
    pub fn energy(&self, gravity: f32) -> f32 {
        0.5 * self.velocity.length_squared() + gravity * (self.tip.y - self.anchor.y + self.length)
    }

    /// Somebody takes hold with this velocity. The pull of the rope takes away what leads along it.
    pub fn take_hold(&mut self, velocity: Vec3) {
        self.velocity = self.across(velocity);
    }

    /// Puts the lower end near a place, for a swing that ran into something. The rope keeps its length.
    pub fn move_to(&mut self, place: Vec3, velocity: Vec3) {
        self.tip = self.anchor + (place - self.anchor).normalize_or(Vec3::NEG_Y) * self.length;
        self.velocity = self.across(velocity);
    }

    /// One step: half of the pull, a turn around the anchor, the other half. The turn is exact and the whole step can be run
    /// backwards, so the energy of a swing neither grows nor shrinks over time, however long it lasts.
    pub fn step(&mut self, gravity: f32, push: Vec3) {
        let half = 0.5 * STEP_SECONDS * (push - Vec3::Y * gravity);
        self.velocity = self.across(self.velocity + half);
        let speed = self.velocity.length();
        if speed > 1e-6 {
            let (down, ahead) = (self.down(), self.velocity / speed);
            let (sin, cos) = libm::sincosf(speed * STEP_SECONDS / self.length);
            self.tip = self.anchor + (down * cos + ahead * sin) * self.length;
            self.velocity = (ahead * cos - down * sin) * speed;
        }
        self.velocity = self.across(self.velocity + half);
    }

    /// One step of a rope that nobody holds: it comes to rest.
    pub fn sway(&mut self, gravity: f32, tuning: &Swing) {
        /// Below this energy the eye sees no motion any more.
        const STILL: f32 = 1e-4;
        if self.is_at_rest() {
            return;
        }
        self.step(gravity, -self.velocity * tuning.air);
        if self.energy(gravity) < STILL {
            *self = Self::at_rest(self.anchor, self.length);
        }
    }
}

/// How a hero works a swing: along the way it wants to go it gains speed in both directions, and what leads aside dies away.
/// `wish` is horizontal and at most 1 long.
pub fn push_towards(rope: &Rope, wish: Vec3, gravity: f32, tuning: &Swing) -> Vec3 {
    let strength = wish.length();
    let ahead = rope.across(wish).normalize_or_zero();
    if strength < 1e-3 || ahead == Vec3::ZERO {
        return Vec3::ZERO;
    }
    let along = rope.velocity.dot(ahead);
    let aside = rope.velocity - ahead * along;
    // At the turning points the rope itself says where it goes next. At rest the hero begins with the way ahead.
    let side = flat(rope.tip - rope.anchor).dot(wish);
    let is_going_ahead = if along.abs() > 0.3 { along > 0.0 } else { side < 0.05 };
    let room = 1.0 - rope.energy(gravity) / (tuning.widest * gravity * rope.length);
    let pump = tuning.pump * room.max(0.0) * if is_going_ahead { 1.0 } else { -1.0 };
    (ahead * pump - aside * tuning.steer) * strength.min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning;
    use glam::vec3;

    fn swinging(speed: Vec3) -> Rope {
        let mut rope = Rope::at_rest(vec3(3.0, 23.0, -9.0), 12.0);
        rope.take_hold(speed);
        rope
    }

    #[test]
    fn a_swing_keeps_its_energy_and_its_length() {
        for speed in [vec3(7.5, 0.0, 0.0), vec3(2.0, 0.0, -4.0), vec3(10.0, -5.0, 3.0)] {
            for length in [4.0, 12.0, 20.0] {
                let mut rope = Rope::at_rest(Vec3::Y * 30.0, length);
                rope.take_hold(speed);
                let before = rope.energy(14.0);
                for _ in 0..600 {
                    rope.step(14.0, Vec3::ZERO);
                    let share = rope.energy(14.0) / before;
                    assert!((share - 1.0).abs() < 0.01, "{share} of the energy at {length} m");
                    assert!((rope.tip.distance(rope.anchor) - length).abs() < 1e-3);
                    assert!(rope.velocity.dot(rope.down()).abs() < 1e-3);
                }
            }
        }
    }

    #[test]
    fn a_long_rope_swings_slowly() {
        let mut rope = swinging(Vec3::X);
        let mut steps = 0;
        // From the middle to the turning point.
        while rope.velocity.x > 0.0 {
            rope.step(9.81, Vec3::ZERO);
            steps += 1;
        }
        let quarter = 0.25 * std::f32::consts::TAU * (12.0_f32 / 9.81).sqrt();
        assert!((steps as f32 / 60.0 - quarter).abs() < 0.04, "{steps} steps");
    }

    #[test]
    fn a_hero_gets_going_from_rest_and_never_swings_too_high() {
        let tuning = tuning();
        let mut rope = swinging(Vec3::ZERO);
        let mut highest: f32 = 0.0;
        for step in 0..1800 {
            let push = push_towards(&rope, Vec3::NEG_Z, tuning.gravity, &tuning.swing);
            rope.step(tuning.gravity, push);
            highest = highest.max(rope.energy(tuning.gravity) / (tuning.gravity * rope.length));
            assert!(step != 360 || highest > 0.1, "only {highest} after 6 s");
        }
        assert!((0.3..=0.361).contains(&highest), "{highest}");
        assert!(
            (rope.tip.x - rope.anchor.x).abs() < 0.01,
            "it swings where the hero wants to go"
        );
    }

    #[test]
    fn a_swing_turns_to_where_the_hero_wants_to_go() {
        let tuning = tuning();
        let mut rope = swinging(Vec3::X * 7.0);
        for _ in 0..240 {
            let push = push_towards(&rope, Vec3::NEG_Z, tuning.gravity, &tuning.swing);
            rope.step(tuning.gravity, push);
        }
        let mut widest = Vec3::ZERO;
        for _ in 0..240 {
            let push = push_towards(&rope, Vec3::NEG_Z, tuning.gravity, &tuning.swing);
            rope.step(tuning.gravity, push);
            widest = widest.max((rope.tip - rope.anchor).abs());
        }
        assert!(widest.x < 1.0 && widest.z > 5.0, "{widest}");
    }

    #[test]
    fn an_empty_vine_comes_to_rest() {
        let tuning = tuning();
        let mut rope = swinging(vec3(6.0, 0.0, 3.0));
        let mut steps = 0;
        while !rope.is_at_rest() {
            rope.sway(tuning.gravity, &tuning.swing);
            steps += 1;
            assert!(steps < 60 * 60, "still swings after a minute");
        }
        assert!(steps > 60 * 5, "stops after {steps} steps as if it stuck");
        assert_eq!(rope, Rope::at_rest(rope.anchor, rope.length));
    }
}
