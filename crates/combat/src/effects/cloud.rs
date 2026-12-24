//! Many small things that fly by themselves: sparks, dust, leaves, drops.

use std::f32::consts::TAU;

use bevy::prelude::*;
use ts_core::Rng;

use super::sprite::{Canvas, Ink, Shape};

/// Chance for the looks. It never touches the rules.
#[derive(Debug)]
pub(crate) struct Dice(Rng);

impl Default for Dice {
    fn default() -> Self {
        Self(Rng::new(1, "effects"))
    }
}

impl Dice {
    /// The same numbers for the same beat of something: it changes from beat to beat, and stands still when the game does.
    pub fn of(seed: f32, beat: u32) -> Self {
        Self(Rng::new(u64::from(seed.to_bits()) << 32 | u64::from(beat), "beat"))
    }

    pub fn unit(&mut self) -> f32 {
        self.0.unit()
    }

    pub fn range(&mut self, from: f32, to: f32) -> f32 {
        self.0.range(from, to)
    }

    pub fn angle(&mut self) -> f32 {
        TAU * self.unit()
    }

    /// Any direction, or somewhere inside a ball of 1 m.
    pub fn ball(&mut self) -> Vec3 {
        let (turn, up, far) = (self.angle(), self.range(-1.0, 1.0), self.range(0.4, 1.0));
        let flat = (1.0 - up * up).sqrt();
        Vec3::new(flat * libm::cosf(turn), up, flat * libm::sinf(turn)) * far
    }

    /// Any direction on the level.
    pub fn around(&mut self) -> Vec3 {
        let turn = self.angle();
        Vec3::new(libm::cosf(turn), 0.0, libm::sinf(turn))
    }

    pub fn pick(&mut self, inks: &[Ink]) -> Ink {
        inks[(self.unit() * inks.len() as f32) as usize % inks.len()]
    }
}

/// How a mote lies in the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Pose {
    Facing,
    /// Tumbles like a leaf.
    Tumbling,
    /// Points where it flies, and is as long as its way in so many seconds, or at least twice its height.
    Along(f32),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Mote {
    pub shape: Shape,
    pub pose: Pose,
    pub at: Vec3,
    pub velocity: Vec3,
    /// Falls with so many metres per second and second, or rises.
    pub weight: f32,
    /// Share of its speed that it loses in a second.
    pub drag: f32,
    /// Radians a second by which its way curls around the vertical axis.
    pub swirl: f32,
    /// Seconds. It still waits as long as this is negative.
    pub age: f32,
    pub lasts: f32,
    /// Half of its width and height at the beginning, and the factor at the end.
    pub size: Vec2,
    pub grows: f32,
    pub turn: f32,
    pub spin: f32,
    pub ink: Ink,
    pub seed: f32,
    /// It lands at this height and stays there.
    pub floor: f32,
}

impl Default for Mote {
    fn default() -> Self {
        Self {
            shape: Shape::Glow,
            pose: Pose::Facing,
            at: Vec3::ZERO,
            velocity: Vec3::ZERO,
            weight: 0.0,
            drag: 0.0,
            swirl: 0.0,
            age: 0.0,
            lasts: 0.5,
            size: Vec2::splat(0.1),
            grows: 1.0,
            turn: 0.0,
            spin: 0.0,
            ink: Ink::light(1.0, 1.0, 1.0),
            seed: 0.0,
            floor: f32::NEG_INFINITY,
        }
    }
}

impl Mote {
    /// Goes on for a step. Says whether it is still there.
    fn go_on(&mut self, step: f32) -> bool {
        self.age += step;
        if self.age > 0.0 && self.velocity != Vec3::ZERO {
            self.velocity.y -= self.weight * step;
            self.velocity *= (1.0 - self.drag * step).max(0.0);
            if self.swirl != 0.0 {
                self.velocity = Quat::from_rotation_y(self.swirl * step) * self.velocity;
            }
            self.at += self.velocity * step;
            if self.at.y < self.floor && self.velocity.y < 0.0 {
                self.at.y = self.floor;
                // Just enough to remember the direction.
                self.velocity = self.velocity.normalize() * 1e-3;
                (self.weight, self.drag, self.swirl, self.spin) = (0.0, 0.0, 0.0, 0.0);
            }
        }
        self.age < self.lasts
    }

    fn draw(&self, canvas: &mut Canvas) {
        if self.age < 0.0 {
            return;
        }
        let share = self.age / self.lasts;
        let fade = (share * 12.0).min(1.0) * (1.0 - ((share - 0.55) / 0.45).clamp(0.0, 1.0).powi(2));
        let size = self.size * (1.0 + (self.grows - 1.0) * (1.0 - (1.0 - share) * (1.0 - share)));
        let turn = self.turn + self.spin * self.age;
        // Dust lies on the ground and not half in it.
        let at = if self.shape == Shape::Puff {
            self.at.with_y(self.at.y.max(self.floor + 0.62 * size.y))
        } else {
            self.at
        };
        let mut ink = self.ink.at(fade);
        match self.pose {
            Pose::Facing => {
                if self.shape == Shape::Glow && self.spin != 0.0 {
                    ink = ink.at(0.65 + 0.35 * libm::sinf(turn));
                }
                canvas.facing(self.shape, at, size, turn, share, self.seed, ink);
            }
            Pose::Tumbling => {
                let size = Vec2::new(size.x * (0.25 + 0.75 * libm::cosf(2.3 * turn).abs()), size.y);
                canvas.facing(self.shape, self.at, size, turn, share, self.seed, ink);
            }
            Pose::Along(seconds) => {
                let speed = self.velocity.length();
                let back = self.velocity / speed.max(1e-6) * (speed * seconds).max(2.0 * size.y);
                canvas.line(self.shape, self.at - back, self.at, size.x, share, self.seed, ink);
            }
        }
    }
}

#[derive(Debug)]
pub(crate) struct Cloud(Vec<Mote>);

impl Default for Cloud {
    fn default() -> Self {
        Self(Vec::with_capacity(Self::MOST))
    }
}

impl Cloud {
    /// When there are so many, new ones are left out.
    const MOST: usize = 2000;

    pub fn add(&mut self, mote: Mote) {
        if self.0.len() < Self::MOST {
            self.0.push(mote);
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn go_on(&mut self, step: f32, canvas: &mut Canvas) {
        self.0.retain_mut(|mote| mote.go_on(step));
        for mote in &self.0 {
            mote.draw(canvas);
        }
    }
}
