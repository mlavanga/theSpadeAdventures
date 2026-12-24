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

    /// Somebody takes hold with this velocity. Returns the part of it that leads along the rope: the pull of the rope takes that
    /// away, and [`Settling`](crate::Settling) shows how.
    pub fn take_hold(&mut self, velocity: Vec3) -> Vec3 {
        self.velocity = self.across(velocity);
        velocity - self.velocity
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

/// The velocity with which a hero lets go. While the swing carries him upwards he pushes himself off, most of all in the good
/// moment. On the way down and at the turning points nothing is there to push against.
pub fn push_off(velocity: Vec3, tuning: &Swing) -> Vec3 {
    let ahead = flat(velocity).normalize_or_zero();
    let share = (velocity.y / tuning.good).clamp(0.0, 1.0);
    let share = share * share * (3.0 - 2.0 * share);
    velocity + (ahead * tuning.off.0 + Vec3::Y * tuning.off.1) * share
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning;
    use glam::vec3;

    #[test]
    fn whoever_lets_go_in_the_good_moment_flies_farther_and_higher() {
        let tuning = tuning();
        let mut rope = swinging(vec3(8.5, 0.0, 0.0));
        let start = rope.tip.y;
        // How far beyond the vine and how high above its lowest point the hands get until they are at that height again
        let mut flights = Vec::new();
        while rope.velocity.x > 0.05 {
            let velocity = push_off(rope.velocity, &tuning.swing);
            let up = rope.tip.y - start;
            let seconds = (velocity.y + (velocity.y * velocity.y + 2.0 * tuning.gravity * up).sqrt()) / tuning.gravity;
            let high = up + velocity.y * velocity.y / (2.0 * tuning.gravity);
            flights.push((rope.tip.x - rope.anchor.x + velocity.x * seconds, high));
            rope.step(tuning.gravity, Vec3::ZERO);
        }
        let farthest = flights.iter().map(|flight| flight.0).fold(0.0, f32::max);
        let highest = flights.iter().map(|flight| flight.1).fold(0.0, f32::max);
        let last = flights[flights.len() - 1];
        assert!(
            farthest > 10.0 && farthest > last.0 + 3.0,
            "{farthest} m, at the turning point {}",
            last.0
        );
        assert!(
            highest > last.1 + 0.3,
            "{highest} m high, at the turning point {}",
            last.1
        );
        assert_eq!(
            push_off(Vec3::NEG_Y * 3.0, &tuning.swing),
            Vec3::NEG_Y * 3.0,
            "on the way down"
        );
        // A quarter of a second before and after the best moment it is still nearly as good.
        let good = flights.iter().filter(|flight| flight.0 > 0.85 * farthest).count();
        assert!(good > 25, "only {good} steps are good");
    }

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
