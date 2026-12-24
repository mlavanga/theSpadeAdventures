//! Follows a way corner by corner.

use glam::Vec3;
use ts_collision::STEP_SECONDS;

use crate::flat;

/// A way that somebody is on.
pub struct Walk {
    /// Corners of the way. Fill it with [`Ways::find`](crate::Ways::find) and then call [`Walk::begin`].
    pub route: Vec<Vec3>,
    next: usize,
    /// Shortest distance to the end so far, and the seconds since it was reached.
    least: f32,
    idle: f32,
}

impl Default for Walk {
    /// With room for more corners than a way usually has.
    fn default() -> Self {
        Self {
            route: Vec::with_capacity(64),
            next: 0,
            least: f32::MAX,
            idle: 0.0,
        }
    }
}

impl Walk {
    pub fn begin(&mut self) {
        self.next = 0;
        self.least = f32::MAX;
        self.idle = 0.0;
    }

    /// Instead of [`Walk::begin`] for a way whose end only has moved on, because it leads to somebody who does not wait. Getting closer
    /// still counts from the beginning.
    pub fn follow(&mut self) {
        self.next = 0;
    }

    pub fn clear(&mut self) {
        self.route.clear();
        self.begin();
    }

    pub fn end(&self) -> Option<Vec3> {
        self.route.last().copied()
    }

    /// Way to the next corner and the distance to the end along all of them, both over the ground. Nothing without a way.
    pub fn ahead(&mut self, soles: Vec3) -> Option<(Vec3, f32)> {
        /// Corners are passed within this distance.
        const PASSED: f32 = 0.25;
        while self.next + 1 < self.route.len() {
            let (corner, after) = (self.route[self.next], self.route[self.next + 1]);
            let to_corner = flat(corner - soles);
            let is_behind = to_corner.dot(flat(after - corner)) < 0.0 && to_corner.length() < 1.0;
            if to_corner.length() > PASSED && !is_behind {
                break;
            }
            self.next += 1;
        }
        let corner = *self.route.get(self.next)?;
        let rest: f32 = self.route[self.next..]
            .windows(2)
            .map(|pair| flat(pair[1] - pair[0]).length())
            .sum();
        let way = flat(corner - soles);
        let left = way.length() + rest;
        if left < self.least - 0.02 {
            self.least = left;
            self.idle = 0.0;
        } else {
            self.idle += STEP_SECONDS;
        }
        Some((way, left))
    }

    /// How long nothing has got better. Something is in the way.
    pub fn idle(&self) -> f32 {
        self.idle
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    #[test]
    fn a_walk_passes_its_corners_and_knows_how_far_it_is() {
        let mut walk = Walk::default();
        assert_eq!(walk.ahead(Vec3::ZERO), None);
        walk.route.extend([vec3(4.0, 0.0, 0.0), vec3(4.0, 1.0, 3.0)]);
        walk.begin();
        assert_eq!(walk.ahead(Vec3::ZERO), Some((vec3(4.0, 0.0, 0.0), 7.0)));
        let (way, left) = walk.ahead(vec3(3.9, 0.0, 0.1)).unwrap();
        assert!(way.z > 2.8 && (left - way.length()).abs() < 1e-5);
        assert_eq!(walk.end(), Some(vec3(4.0, 1.0, 3.0)));
    }

    #[test]
    fn somebody_who_does_not_get_on_is_noticed() {
        let mut walk = Walk::default();
        walk.route.push(Vec3::X * 9.0);
        walk.begin();
        for step in 0..30 {
            walk.ahead(Vec3::X * 0.1 * step as f32);
        }
        assert_eq!(walk.idle(), 0.0);
        (0..30).for_each(|_| {
            walk.ahead(Vec3::X * 2.9);
        });
        assert!((walk.idle() - 0.5).abs() < 0.02, "{}", walk.idle());
    }

    #[test]
    fn whoever_runs_after_somebody_faster_does_not_get_on() {
        for (speed, gets_on) in [(3.0, true), (6.5, false)] {
            let mut walk = Walk::default();
            walk.begin();
            for step in 0..120 {
                let seconds = step as f32 * STEP_SECONDS;
                if step % 10 == 0 {
                    walk.route.clear();
                    walk.route.push(Vec3::X * (9.0 + speed * seconds));
                    walk.follow();
                }
                walk.ahead(Vec3::X * 6.0 * seconds);
            }
            assert_eq!(
                walk.idle() < 0.5,
                gets_on,
                "{} s after somebody with {speed} m/s",
                walk.idle()
            );
        }
    }
}
