//! Whoever runs through a tile without end: to a random goal and on to the next one, or after somebody else.

use glam::{Vec3, vec3};
use ts_collision::{Mover, Nearby, Shape, Solids};
use ts_core::Rng;

use super::tile::free_place;

pub struct Runner {
    pub mover: Mover,
    rng: Rng,
    goal: Vec3,
    /// Steps until the goal is given up.
    patience: u32,
    /// Direction of the last step.
    pub forward: Vec3,
    /// Goals that were reached, and those that were given up after five seconds.
    pub reached: u32,
    pub missed: u32,
}

impl Runner {
    pub fn new(solids: &Solids, shape: Shape, mut rng: Rng) -> Self {
        // The experiment drew 32 places and began at the first one. Its goals depend on that.
        let places: Vec<Vec3> = (0..32).map(|_| free_place(solids, &mut rng)).collect();
        Self {
            mover: Mover::at(shape, places[0]),
            rng,
            goal: Vec3::ZERO,
            patience: 1,
            forward: Vec3::X,
            reached: 0,
            missed: 0,
        }
    }

    /// One step at 6 m/s towards places anywhere in the tile.
    pub fn roam(&mut self, solids: &Solids, nearby: &mut Nearby) {
        self.patience -= 1;
        let there = self.way().length() < 1.0;
        if self.patience == 0 || there {
            self.reached += u32::from(there);
            self.missed += u32::from(!there);
            self.goal = vec3(self.rng.range(-27.0, 27.0), 0.0, self.rng.range(-27.0, 27.0));
            self.patience = 300;
        }
        self.run(solids, nearby, 6.0);
    }

    /// One step at 4.2 m/s towards a changing place around `prey`.
    pub fn chase(&mut self, solids: &Solids, nearby: &mut Nearby, prey: Vec3) {
        self.patience -= 1;
        if self.patience == 0 {
            self.goal = self.rng.heading() * self.rng.range(1.5, 4.0);
            self.patience = 60 + (self.rng.unit() * 180.0) as u32;
        }
        let beside = self.goal;
        self.goal += prey;
        self.run(solids, nearby, 4.2);
        self.goal = beside;
    }

    fn way(&self) -> Vec3 {
        (self.goal - self.mover.feet).with_y(0.0)
    }

    fn run(&mut self, solids: &Solids, nearby: &mut Nearby, speed: f32) {
        self.forward = self.way().normalize_or(self.forward);
        self.mover.walk(solids, nearby, self.forward * speed);
    }
}
