//! Things that fly through the air on their own: mud, webs.

use glam::Vec3;
use ts_collision::{Mover, Nearby, STEP_SECONDS, Solids, graze};

/// Nothing flies for longer.
const LONGEST: f32 = 6.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub at: Vec3,
    pub velocity: Vec3,
    pub gravity: f32,
    pub radius: f32,
    age: f32,
}

/// Where a shot ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Landing {
    Prey,
    /// With the direction that leads away from what it hit.
    Solid(Vec3),
    /// Somewhere far away.
    Lost,
}

impl Shot {
    /// A throw that reaches `to` with about this speed over the ground, in as high an arc as gravity needs for it.
    pub fn at(from: Vec3, to: Vec3, speed: f32, gravity: f32, radius: f32) -> Self {
        let way = to - from;
        let flight = Self::flight(from, to, speed);
        Self {
            at: from,
            velocity: way / flight + Vec3::Y * (0.5 * gravity * flight),
            gravity,
            radius,
            age: 0.0,
        }
    }

    /// Seconds of such a throw. Upwards it takes longer, so that it comes down on whoever stands above.
    pub fn flight(from: Vec3, to: Vec3, speed: f32) -> f32 {
        let way = to - from;
        (way.with_y(0.0).length() + 1.2 * way.y.abs()).max(2.0) / speed
    }

    /// Goes on by one step. The shot is over when this returns something.
    pub fn step(&mut self, solids: &Solids, nearby: &mut Nearby, prey: Option<&Mover>) -> Option<Landing> {
        self.age += STEP_SECONDS;
        self.velocity.y -= self.gravity * STEP_SECONDS;
        let path = self.velocity * STEP_SECONDS;
        let hit = solids.cast(nearby, self.at, path, 0.5 * self.radius);
        let free = hit.map_or(1.0, |hit| hit.time);
        let met = prey.and_then(|prey| {
            graze(
                prey.core(),
                prey.shape.radius + self.radius,
                self.at,
                path * free.max(1e-3),
            )
        });
        if let Some(share) = met {
            self.at += path * free * share.clamp(0.0, 1.0);
            return Some(Landing::Prey);
        }
        self.at += path * free;
        if let Some(hit) = hit {
            return Some(Landing::Solid(hit.normal));
        }
        (self.age > LONGEST).then_some(Landing::Lost)
    }
}

#[cfg(test)]
mod tests {
    use ts_collision::{Capsule, Shape};

    use super::*;

    fn plain(capsules: Vec<Capsule>) -> Solids {
        Solids::new(80.0, 81, |_, _| 0.0, capsules, Vec::new())
    }

    fn fly(mut shot: Shot, solids: &Solids, prey: Option<&Mover>) -> (Landing, Shot) {
        let mut nearby = Nearby::default();
        loop {
            if let Some(landing) = shot.step(solids, &mut nearby, prey) {
                return (landing, shot);
            }
        }
    }

    #[test]
    fn a_throw_meets_its_mark_on_the_ground_and_high_up() {
        let solids = plain(Vec::new());
        for to in [
            Vec3::new(12.0, 0.0, 3.0),
            Vec3::new(-6.0, 10.0, 9.0),
            Vec3::new(2.0, 0.0, 0.0),
        ] {
            let prey = Mover::at(Shape::HERO, to);
            let shot = Shot::at(Vec3::Y * 2.5, prey.center(), 15.0, 9.81, 0.3);
            let (landing, shot) = fly(shot, &solids, Some(&prey));
            assert_eq!(landing, Landing::Prey);
            assert!(shot.at.distance(prey.center()) < 1.5, "{} for {to}", shot.at);
        }
    }

    #[test]
    fn a_trunk_catches_it_and_a_miss_falls_to_the_ground() {
        let trunk = Capsule::new(Vec3::new(5.0, -1.0, 0.0), Vec3::new(5.0, 30.0, 0.0), 0.8);
        let solids = plain(vec![trunk]);
        let prey = Mover::at(Shape::HERO, Vec3::new(10.0, 0.0, 0.0));
        let shot = Shot::at(Vec3::Y * 2.0, prey.center(), 15.0, 9.81, 0.3);
        let (landing, shot) = fly(shot, &solids, Some(&prey));
        assert!(
            matches!(landing, Landing::Solid(normal) if normal.x < -0.9),
            "{landing:?}"
        );
        assert!(shot.at.x < 4.3);
        let (landing, shot) = fly(
            Shot::at(Vec3::Y * 2.0, Vec3::new(0.0, 1.0, 9.0), 15.0, 9.81, 0.3),
            &solids,
            None,
        );
        assert!(
            matches!(landing, Landing::Solid(normal) if normal.y > 0.9) && shot.at.y < 0.3,
            "{landing:?}"
        );
    }
}
