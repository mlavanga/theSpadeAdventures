//! The kinematic controller: an upright capsule that runs, climbs low steps, falls and is swung.
//!
//! Every change of position is a sweep that starts from a free place and stops `skin` before the first contact. Whatever
//! the sliding rules decide, the capsule cannot end up inside anything.

use glam::{Vec3, vec3};
use parry3d::bounding_volume::Aabb;

use crate::solids::Solids;
use crate::sweep::{Hit, Nearby, TOUCH};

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

    /// Axis of the capsule, from bottom to top, for a body whose lowest point is at `feet`.
    fn core(&self, feet: Vec3) -> [Vec3; 2] {
        [
            feet + Vec3::Y * self.radius,
            feet + Vec3::Y * (self.height - self.radius),
        ]
    }

    fn sweep(&self, nearby: &Nearby, feet: Vec3, delta: Vec3) -> Option<Hit> {
        nearby.sweep(self.core(feet), self.radius + self.skin, delta)
    }
}

/// Steep contacts handled in one step. The fifth one ends it.
const MAX_SLIDES: usize = 4;
/// Contacts of any kind on the way over the ground. Where up to eight triangles meet, each of them can be steeper along the
/// way than the one before, and none of them may stop a runner.
const MAX_TOUCHES: usize = 16;
/// Share of a motion that leads away from the surface it slides on. Rounding is smaller by a factor of a thousand, so the
/// next sweep does not find the same contact again.
const LIFT: f32 = 1e-4;

/// What a body stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub normal: Vec3,
    /// The branch, root or trunk; the terrain or a floor otherwise.
    pub capsule: Option<u32>,
}

/// A body that moves through the solid world.
#[derive(Clone, Debug, PartialEq)]
pub struct Mover {
    pub shape: Shape,
    /// Lowest point of the capsule.
    pub feet: Vec3,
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
            self.gather(solids, nearby, path.length() + self.shape.tread);
            let before = self.feet;
            self.run(nearby, path, ground.normal);
            self.ground = self.settle(nearby);
            self.velocity = (self.feet - before) / STEP_SECONDS;
            if self.ground.is_none() {
                // Running over an edge is not a jump.
                self.velocity.y = self.velocity.y.min(0.0);
            }
        } else {
            self.velocity.y -= self.shape.gravity * STEP_SECONDS;
            let missing = wish.length() - self.velocity.dot(wish.normalize_or_zero());
            self.velocity += wish.normalize_or_zero() * missing.clamp(0.0, self.shape.air_control * STEP_SECONDS);
            self.gather(solids, nearby, self.velocity.length() * STEP_SECONDS);
            self.ground = self.glide(nearby);
        }
    }

    /// One step in the air with a velocity that something else decides, such as a vine.
    pub fn fly(&mut self, solids: &Solids, nearby: &mut Nearby, velocity: Vec3) {
        self.launch(velocity);
        self.gather(solids, nearby, velocity.length() * STEP_SECONDS);
        self.glide(nearby);
    }

    /// Collects the solids within reach of a step that covers at most `travel`.
    fn gather(&self, solids: &Solids, nearby: &mut Nearby, travel: f32) {
        // Settling can slide down a steep face, sideways by at most half of the drop.
        let side = self.shape.radius + self.shape.skin + travel + 0.5 * self.shape.snap;
        let below = vec3(side, travel + self.shape.snap + self.shape.skin, side);
        let above = vec3(
            side,
            self.shape.height + self.shape.step + self.shape.skin + travel,
            side,
        );
        solids.gather(Aabb::new(self.feet - below, self.feet + above), nearby);
    }

    /// Runs along the ground by the horizontal `path`, over low steps and along the foot of everything else.
    fn run(&mut self, nearby: &Nearby, mut path: Vec3, mut ground: Vec3) {
        let mut walls = Contacts::new(&self.shape);
        for _ in 0..MAX_TOUCHES {
            if path == Vec3::ZERO {
                return;
            }
            let delta = tilt(path, ground);
            let Some(hit) = self.shape.sweep(nearby, self.feet, delta) else {
                self.feet += delta;
                return;
            };
            self.feet += delta * hit.time;
            path *= 1.0 - hit.time;
            if hit.normal.y >= self.shape.walkable {
                ground = hit.normal;
                continue;
            }
            if walls.is_empty() && self.step_up(nearby, path) {
                return;
            }
            if walls.count == MAX_SLIDES {
                return;
            }
            walls.push(hit.normal);
            path = walls.around(path, ground);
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

    /// Finds the ground below the feet and moves down to it, along steep faces if need be.
    fn settle(&mut self, nearby: &Nearby) -> Option<Ground> {
        let mut feet = self.feet;
        let mut drop = Vec3::NEG_Y * self.shape.snap;
        let mut faces = Contacts::new(&self.shape);
        for _ in 0..MAX_SLIDES {
            let hit = self.shape.sweep(nearby, feet, drop)?;
            feet += drop * hit.time;
            faces.push(hit.normal);
            if let Some(normal) = faces.support() {
                self.feet = feet;
                return Some(Ground {
                    normal,
                    capsule: hit.capsule,
                });
            }
            drop = faces.along(drop * (1.0 - hit.time));
        }
        None
    }

    /// Moves through the air for one step and slides along whatever is in the way. Returns the ground it came down on.
    fn glide(&mut self, nearby: &Nearby) -> Option<Ground> {
        let mut left = STEP_SECONDS;
        let mut faces = Contacts::new(&self.shape);
        let mut ground = None;
        for _ in 0..MAX_SLIDES {
            let delta = self.velocity * left;
            let Some(hit) = self.shape.sweep(nearby, self.feet, delta) else {
                self.feet += delta;
                break;
            };
            self.feet += delta * hit.time;
            left *= 1.0 - hit.time;
            faces.push(hit.normal);
            if let Some(normal) = faces.support() {
                ground = Some(Ground {
                    normal,
                    capsule: hit.capsule,
                });
            }
            self.velocity = faces.along(self.velocity);
        }
        ground
    }
}

/// Turns a horizontal path so that it follows the ground. Its length, and with it the speed, stays the same.
fn tilt(path: Vec3, ground: Vec3) -> Vec3 {
    let length = path.length();
    let along = path - Vec3::Y * (path.dot(ground) / ground.y);
    along * (length / along.length()) + Vec3::Y * (length * LIFT)
}

/// The surfaces touched during one step.
struct Contacts {
    walkable: f32,
    normals: [Vec3; MAX_SLIDES],
    count: usize,
}

impl Contacts {
    fn new(shape: &Shape) -> Self {
        Self {
            walkable: shape.walkable,
            normals: [Vec3::ZERO; MAX_SLIDES],
            count: 0,
        }
    }

    fn is_empty(&self) -> bool {
        self.count == 0
    }

    fn push(&mut self, normal: Vec3) {
        self.normals[self.count] = normal;
        self.count += 1;
    }

    fn all(&self) -> &[Vec3] {
        &self.normals[..self.count]
    }

    /// Normal of the ground that the surfaces offer: the last one if it is gentle, or else the line or pit where steep ones
    /// meet, if the way down along it is gentle. Without this rule a hero in a fork or a ravine would fall forever.
    fn support(&self) -> Option<Vec3> {
        let last = *self.all().last()?;
        if last.y >= self.walkable {
            return Some(last);
        }
        if self.count < 2 || self.allow(Vec3::NEG_Y) {
            return None;
        }
        let way = self.slide(Vec3::NEG_Y).0.normalize_or_zero();
        // Up, seen across the way down. Its length is the cosine of the slope of that way.
        let up = Vec3::Y - way * way.y;
        (up.length() >= self.walkable).then(|| up.normalize())
    }

    /// Whether a motion leads into none of the surfaces.
    fn allow(&self, motion: Vec3) -> bool {
        self.all().iter().all(|normal| motion.dot(*normal) >= 0.0)
    }

    /// What is left of a motion through the air that runs into the surfaces.
    fn along(&self, motion: Vec3) -> Vec3 {
        let (slide, lift) = self.slide(motion);
        slide + lift
    }

    /// The part of a motion that goes on along one surface, along the line where two of them meet, or not at all, and the
    /// small lift that keeps it off them.
    fn slide(&self, motion: Vec3) -> (Vec3, Vec3) {
        let height = motion.length() * LIFT;
        let blocking = || self.all().iter().filter(|normal| motion.dot(**normal) < 0.0);
        for normal in blocking() {
            let (slide, lift) = (motion - normal * motion.dot(*normal), normal * height);
            if self.allow(slide + lift) {
                return (slide, lift);
            }
        }
        for first in blocking() {
            for second in self.all() {
                let edge = first.cross(*second).normalize_or_zero();
                let (slide, lift) = (edge * motion.dot(edge), (first + second) * height);
                if self.allow(slide + lift) {
                    return (slide, lift);
                }
            }
        }
        (Vec3::ZERO, Vec3::ZERO)
    }

    /// Turns a horizontal path so that it follows the foot of a steep surface, the line where it meets the ground.
    fn around(&self, path: Vec3, ground: Vec3) -> Vec3 {
        let flat = |direction: Vec3| vec3(direction.x, 0.0, direction.z).normalize_or_zero();
        let motion = tilt(path, ground);
        let away: Vec3 = self.all().iter().map(|normal| flat(*normal)).sum();
        for normal in self.all().iter().filter(|normal| motion.dot(**normal) < 0.0) {
            let foot = ground.cross(*normal).normalize_or_zero();
            let turned = flat(foot) * motion.dot(foot) + away * (path.length() * LIFT);
            if self.allow(tilt(turned, ground)) {
                return turned;
            }
        }
        Vec3::ZERO
    }
}
