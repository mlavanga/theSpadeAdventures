//! The kinematic controller: an upright capsule that runs, climbs low steps, falls and is swung.
//!
//! A body moves by sweeps that stop `skin` before the first contact, so one step cannot take it into anything, whatever the
//! sliding rules decide. Many steps could: each rounds the position, and a steady input rounds it the same way every time. So
//! every step begins by restoring the gap.

use glam::{Vec3, vec3};
use parry3d::bounding_volume::Aabb;

use crate::contacts::{Contacts, Ground, follow};
use crate::solids::Solids;
use crate::sweep::{Hit, Nearby, TOLERANCE, TOUCH};

/// Fixed simulation step: 60 Hz.
pub const STEP_SECONDS: f32 = 1.0 / 60.0;

/// Size and abilities of a body. Lengths in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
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

impl Shape {
    /// The hero. Everybody else starts from it: `Shape { radius: 0.7, height: 2.6, ..Shape::HERO }`.
    pub const HERO: Self = Self {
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

    /// Axis of the capsule, from bottom to top, for a body whose lowest point is at `feet`. Whoever is wider than high is a
    /// ball.
    fn core(&self, feet: Vec3) -> [Vec3; 2] {
        let top = (self.height - self.radius).max(self.radius);
        [feet + Vec3::Y * self.radius, feet + Vec3::Y * top]
    }

    fn sweep(&self, nearby: &Nearby, feet: Vec3, delta: Vec3) -> Option<Hit> {
        nearby.sweep(self.core(feet), self.radius + self.skin, delta)
    }

    fn touching(&self, nearby: &Nearby, feet: Vec3) -> Contacts {
        nearby.touching(self.core(feet), self.radius + self.skin)
    }
}

/// Straight pieces of the way in one step, and as many of the way down to the ground. Each piece ends at a new solid, because
/// it is chosen with all contacts of its start in view, so few are enough even where many solids meet.
const MAX_SLIDES: usize = 4;

/// A body that moves through the solid world.
#[derive(Clone, Debug, PartialEq)]
pub struct Mover {
    pub shape: Shape,
    /// Lowest point of the capsule.
    pub feet: Vec3,
    /// On foot what the last step covered along the ground, and never more than the wish: a step up or down is no speed.
    pub velocity: Vec3,
    pub ground: Option<Ground>,
}

impl Mover {
    /// At rest in the air. The place has to be free.
    pub fn at(shape: Shape, feet: Vec3) -> Self {
        Self {
            shape,
            feet,
            velocity: Vec3::ZERO,
            ground: None,
        }
    }

    /// Axis of the capsule, from bottom to top.
    pub fn core(&self) -> [Vec3; 2] {
        self.shape.core(self.feet)
    }

    /// Middle of the capsule, where blows and shots aim at.
    pub fn center(&self) -> Vec3 {
        self.feet + Vec3::Y * (0.5 * self.shape.height)
    }

    /// Upper end of the axis, where the camera looks at.
    pub fn head(&self) -> Vec3 {
        self.core()[1]
    }

    /// Throws the body into the air.
    pub fn launch(&mut self, velocity: Vec3) {
        self.velocity = velocity;
        self.ground = None;
    }

    /// One step on foot, or in free fall when there is no ground. `wish` is the horizontal velocity asked for.
    pub fn walk(&mut self, solids: &Solids, nearby: &mut Nearby, wish: Vec3) {
        if let Some(ground) = self.ground {
            let path = wish * STEP_SECONDS;
            self.begin(solids, nearby, path.length() + self.shape.tread);
            let before = self.feet;
            self.run(nearby, path, ground.normal);
            self.ground = self.mount(nearby, before.y).or_else(|| self.settle(nearby));
            let moved = (self.feet - before) / STEP_SECONDS;
            let rise = match self.ground {
                Some(Ground { normal, .. }) => -moved.with_y(0.0).dot(normal) / normal.y,
                // Running over an edge is not a jump.
                None => moved.y.min(0.0),
            };
            // A step up is no speed either: whoever jumps in that moment would fly away.
            self.velocity = moved.with_y(rise).clamp_length_max(wish.length());
        } else {
            self.velocity.y -= self.shape.gravity * STEP_SECONDS;
            let missing = wish.length() - self.velocity.dot(wish.normalize_or_zero());
            self.velocity += wish.normalize_or_zero() * missing.clamp(0.0, self.shape.air_control * STEP_SECONDS);
            self.begin(solids, nearby, self.velocity.length() * STEP_SECONDS);
            self.ground = self.glide(nearby);
        }
    }

    /// One step in the air with a velocity that something else decides, such as a vine.
    pub fn fly(&mut self, solids: &Solids, nearby: &mut Nearby, velocity: Vec3) {
        self.launch(velocity);
        self.begin(solids, nearby, velocity.length() * STEP_SECONDS);
        self.glide(nearby);
    }

    /// Collects the solids within reach of a step that covers at most `travel`, and restores the gap to them.
    fn begin(&mut self, solids: &Solids, nearby: &mut Nearby, travel: f32) {
        // Restoring the gap takes a motion as long as the skin at most. Settling can slide down a steep face, sideways by at
        // most half of the drop.
        let around = self.shape.radius + 2.0 * self.shape.skin + travel;
        let side = around + 0.5 * self.shape.snap;
        let below = vec3(side, around + self.shape.snap, side);
        let above = vec3(side, around + self.shape.step, side);
        let [low, high] = self.core();
        solids.gather(Aabb::new(low - below, high + above), nearby);
        // What the sweeps tolerate has to stay. Whoever stands on two surfaces would creep away without it: pushed out of the
        // one, he settles on the other, and that brings him into the first again.
        let way = self.shape.touching(nearby, self.feet).way_out(TOLERANCE);
        // Whatever does not touch him is farther away than the skin, so a motion as long as that cannot take him into it.
        self.feet += way.clamp_length_max(self.shape.skin);
    }

    /// Runs along the ground by the horizontal `path`, over low steps and along the foot of everything else.
    fn run(&mut self, nearby: &Nearby, mut path: Vec3, ground: Vec3) {
        if path == Vec3::ZERO {
            return;
        }
        let mut delta = follow(path, ground);
        let mut may_climb = true;
        for _ in 0..MAX_SLIDES {
            let Some(hit) = self.shape.sweep(nearby, self.feet, delta) else {
                self.feet += delta;
                return;
            };
            self.feet += delta * hit.time;
            path *= 1.0 - hit.time;
            let contacts = self.shape.touching(nearby, self.feet);
            if let Some(ahead) = contacts.ahead(path, ground, self.shape.walkable) {
                delta = ahead;
                continue;
            }
            if std::mem::take(&mut may_climb) && self.step_up(nearby, path) {
                return;
            }
            let Some(aside) = contacts.aside(path, ground, self.shape.walkable) else {
                return;
            };
            delta = aside;
        }
    }

    /// Climbs an obstacle that is low enough and has something to stand on: up, ahead and down again.
    fn step_up(&mut self, nearby: &Nearby, path: Vec3) -> bool {
        let up = Vec3::Y * self.shape.step;
        let raised = self.feet + up * self.shape.sweep(nearby, self.feet, up).map_or(1.0, |hit| hit.time);
        let ahead = path.normalize_or_zero() * path.length().max(self.shape.tread);
        let above = raised + ahead * self.shape.sweep(nearby, raised, ahead).map_or(1.0, |hit| hit.time);
        let down = Vec3::Y * (self.feet.y - raised.y);
        let Some(hit) = self.shape.sweep(nearby, above, down) else {
            return false;
        };
        let top = above + down * hit.time;
        let climbs = hit.normal.y >= self.shape.walkable && top.y > self.feet.y + TOUCH;
        if climbs {
            self.feet = top;
        }
        climbs
    }

    /// Steps up onto a floor that a walkway or the terrain leads into, at most a step higher than the step began.
    fn mount(&mut self, nearby: &Nearby, began: f32) -> Option<Ground> {
        let most = self.shape.step - (self.feet.y - began).max(0.0);
        let up = Vec3::Y * nearby.rise_onto_floor(self.core(), self.shape.radius + self.shape.skin, most)?;
        if self.shape.sweep(nearby, self.feet, up).is_some() {
            return None;
        }
        self.feet += up;
        Some(Ground {
            normal: Vec3::Y,
            capsule: None,
        })
    }

    /// Finds the ground below the feet and moves down to it, along steep faces if need be.
    fn settle(&mut self, nearby: &Nearby) -> Option<Ground> {
        let mut feet = self.feet;
        let mut drop = Vec3::NEG_Y * self.shape.snap;
        for _ in 0..MAX_SLIDES {
            let hit = self.shape.sweep(nearby, feet, drop)?;
            feet += drop * hit.time;
            let ground = if hit.normal.y >= self.shape.walkable {
                Ground {
                    normal: hit.normal,
                    capsule: hit.capsule,
                }
            } else {
                let contacts = self.shape.touching(nearby, feet);
                let Some(ground) = contacts.support(self.shape.walkable) else {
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
            let Some(hit) = self.shape.sweep(nearby, self.feet, delta) else {
                self.feet += delta;
                break;
            };
            self.feet += delta * hit.time;
            left *= 1.0 - hit.time;
            let contacts = self.shape.touching(nearby, self.feet);
            // Whoever leaves the ground touches it still. A wall that he meets in this moment must not end his jump.
            let support = contacts.support(self.shape.walkable);
            ground = support
                .filter(|ground| self.velocity.dot(ground.normal) <= 0.0)
                .or(ground);
            self.velocity = contacts.slide(self.velocity * STEP_SECONDS) / STEP_SECONDS;
        }
        ground
    }
}
