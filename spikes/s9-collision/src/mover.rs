//! The kinematic controller: an upright capsule that runs, climbs low steps, falls and is swung.
//!
//! He moves by sweeps that stop `skin` before the first contact, so one step cannot take him into anything, whatever the
//! sliding rules decide. Many steps could: each rounds his position, and a steady input rounds it the same way every time. So
//! every step begins by restoring the gap.

use glam::{Vec3, vec3};
use parry3d::bounding_volume::Aabb;

pub use crate::contacts::Ground;
use crate::contacts::{Contacts, follow};
use crate::sweep::{Hit, Nearby, TOLERANCE, TOUCH};
use crate::world::World;

/// Fixed simulation step: 60 Hz.
pub const STEP_SECONDS: f32 = 1.0 / 60.0;

/// Shape and abilities of the hero. Lengths in metres.
pub struct Body {
    pub radius: f32,
    pub height: f32,
    /// Free space kept around the capsule.
    pub skin: f32,
    /// Cosine of the steepest slope that carries the hero: 50 degrees.
    pub walkable: f32,
    /// Highest obstacle that is climbed without a jump.
    pub step: f32,
    /// Shortest look ahead for the top of a step, for a hero who walks slowly.
    pub tread: f32,
    /// Deepest drop that is followed without falling.
    pub snap: f32,
    pub gravity: f32,
    /// Acceleration in the air. Less than gravity gains on the steepest slope, so nobody climbs by steering.
    pub air_control: f32,
}

pub const BODY: Body = Body {
    radius: 0.35,
    height: 1.8,
    skin: 0.01,
    walkable: 0.642_787_6,
    step: 0.35,
    tread: 0.1,
    snap: 0.3,
    gravity: 9.81,
    air_control: 8.0,
};

/// Straight pieces of the way in one step, and as many of the way down to the ground. Each piece ends at a new solid, because
/// it is chosen with all contacts of its start in view, so few are enough even where many solids meet.
const MAX_SLIDES: usize = 4;

#[derive(Clone, Debug)]
pub struct Mover {
    /// Lowest point of the capsule.
    pub feet: Vec3,
    pub velocity: Vec3,
    pub ground: Option<Ground>,
}

impl Mover {
    /// At rest in the air. The place has to be free.
    pub fn at(feet: Vec3) -> Self {
        Self {
            feet,
            velocity: Vec3::ZERO,
            ground: None,
        }
    }

    /// Axis of the capsule, from bottom to top.
    pub fn core(&self) -> [Vec3; 2] {
        core(self.feet)
    }

    /// Where the camera looks at.
    pub fn head(&self) -> Vec3 {
        self.core()[1]
    }

    /// Throws the hero into the air.
    pub fn launch(&mut self, velocity: Vec3) {
        self.velocity = velocity;
        self.ground = None;
    }

    /// One step on foot, or falling when there is no ground. `wish` is the horizontal velocity asked for.
    pub fn walk(&mut self, world: &World, nearby: &mut Nearby, wish: Vec3) {
        if let Some(ground) = self.ground {
            let path = wish * STEP_SECONDS;
            self.begin(world, nearby, path.length() + BODY.tread);
            let before = self.feet;
            self.run(nearby, path, ground.normal);
            self.ground = self.settle(nearby);
            self.velocity = (self.feet - before) / STEP_SECONDS;
            if self.ground.is_none() {
                // Running over an edge is not a jump.
                self.velocity.y = self.velocity.y.min(0.0);
            }
        } else {
            self.velocity.y -= BODY.gravity * STEP_SECONDS;
            let missing = wish.length() - self.velocity.dot(wish.normalize_or_zero());
            self.velocity += wish.normalize_or_zero() * missing.clamp(0.0, BODY.air_control * STEP_SECONDS);
            self.begin(world, nearby, self.velocity.length() * STEP_SECONDS);
            self.ground = self.glide(nearby);
        }
    }

    /// One step in the air with a velocity that something else decides, such as a vine.
    pub fn fly(&mut self, world: &World, nearby: &mut Nearby, velocity: Vec3) {
        self.launch(velocity);
        self.begin(world, nearby, velocity.length() * STEP_SECONDS);
        self.glide(nearby);
    }

    /// Collects the solids within reach of a step that covers at most `travel`, and restores the gap to them.
    fn begin(&mut self, world: &World, nearby: &mut Nearby, travel: f32) {
        // Restoring the gap takes a motion as long as the skin at most. Settling can slide down a steep face, sideways by at
        // most half of the drop.
        let around = 2.0 * BODY.skin + travel;
        let side = around + BODY.radius + 0.5 * BODY.snap;
        let below = vec3(side, around + BODY.snap, side);
        let above = vec3(side, around + BODY.height + BODY.step, side);
        world.gather(Aabb::new(self.feet - below, self.feet + above), nearby);
        // What the sweeps tolerate has to stay. Whoever stands on two surfaces would creep away without it: pushed out of the
        // one, he settles on the other, and that brings him into the first again.
        let way = touching(nearby, self.feet).way_out(TOLERANCE);
        // Whatever does not touch him is farther away than the skin, so a motion as long as that cannot take him into it.
        self.feet += way.clamp_length_max(BODY.skin);
    }

    /// Runs along the ground by the horizontal `path`, over low steps and along the foot of everything else.
    fn run(&mut self, nearby: &Nearby, mut path: Vec3, ground: Vec3) {
        if path == Vec3::ZERO {
            return;
        }
        let mut delta = follow(path, ground);
        let mut may_climb = true;
        for _ in 0..MAX_SLIDES {
            let Some(hit) = sweep(nearby, self.feet, delta) else {
                self.feet += delta;
                return;
            };
            self.feet += delta * hit.time;
            path *= 1.0 - hit.time;
            let contacts = touching(nearby, self.feet);
            if let Some(ahead) = contacts.ahead(path, ground, BODY.walkable) {
                delta = ahead;
                continue;
            }
            if std::mem::take(&mut may_climb) && self.step_up(nearby, path) {
                return;
            }
            let Some(aside) = contacts.aside(path, ground, BODY.walkable) else {
                return;
            };
            delta = aside;
        }
    }

    /// Climbs an obstacle that is low enough and has something to stand on: up, ahead and down again.
    fn step_up(&mut self, nearby: &Nearby, path: Vec3) -> bool {
        let up = Vec3::Y * BODY.step;
        let raised = self.feet + up * sweep(nearby, self.feet, up).map_or(1.0, |hit| hit.time);
        let ahead = path.normalize_or_zero() * path.length().max(BODY.tread);
        let above = raised + ahead * sweep(nearby, raised, ahead).map_or(1.0, |hit| hit.time);
        let down = Vec3::Y * (self.feet.y - raised.y);
        let Some(hit) = sweep(nearby, above, down) else {
            return false;
        };
        let top = above + down * hit.time;
        let climbs = hit.normal.y >= BODY.walkable && top.y > self.feet.y + TOUCH;
        if climbs {
            self.feet = top;
        }
        climbs
    }

    /// Finds the ground below the feet and moves down to it, along steep faces if need be.
    fn settle(&mut self, nearby: &Nearby) -> Option<Ground> {
        let mut feet = self.feet;
        let mut drop = Vec3::NEG_Y * BODY.snap;
        for _ in 0..MAX_SLIDES {
            let hit = sweep(nearby, feet, drop)?;
            feet += drop * hit.time;
            let ground = if hit.normal.y >= BODY.walkable {
                Ground {
                    normal: hit.normal,
                    capsule: hit.capsule,
                }
            } else {
                let contacts = touching(nearby, feet);
                let Some(ground) = contacts.support(BODY.walkable) else {
                    drop = contacts.slide(drop * (1.0 - hit.time));
                    continue;
                };
                ground
            };
            self.feet = feet;
            return Some(ground);
        }
        None
    }

    /// Moves through the air for one step and slides along whatever is in the way. Returns the ground it came down on.
    fn glide(&mut self, nearby: &Nearby) -> Option<Ground> {
        let mut left = 1.0;
        let mut ground = None;
        for _ in 0..MAX_SLIDES {
            let delta = self.velocity * (left * STEP_SECONDS);
            let Some(hit) = sweep(nearby, self.feet, delta) else {
                self.feet += delta;
                break;
            };
            self.feet += delta * hit.time;
            left *= 1.0 - hit.time;
            let contacts = touching(nearby, self.feet);
            // Whoever leaves the ground touches it still. A wall that he meets in this moment must not end his jump.
            let support = contacts.support(BODY.walkable);
            ground = support
                .filter(|ground| self.velocity.dot(ground.normal) <= 0.0)
                .or(ground);
            self.velocity = contacts.slide(self.velocity * STEP_SECONDS) / STEP_SECONDS;
        }
        ground
    }
}

fn core(feet: Vec3) -> [Vec3; 2] {
    [
        feet + Vec3::Y * BODY.radius,
        feet + Vec3::Y * (BODY.height - BODY.radius),
    ]
}

fn sweep(nearby: &Nearby, feet: Vec3, delta: Vec3) -> Option<Hit> {
    nearby.sweep(core(feet), BODY.radius + BODY.skin, delta)
}

fn touching(nearby: &Nearby, feet: Vec3) -> Contacts {
    nearby.touching(core(feet), BODY.radius + BODY.skin)
}
