//! The cases of the brief: scripted movers in a generated tile. Everything follows from the seed.

use glam::{Vec3, vec3};

use crate::mover::{BODY, Mover, STEP_SECONDS};
use crate::rng::Rng;
use crate::sweep::Nearby;
use crate::world::World;

/// Speeds in metres per second.
const RUN: f32 = 6.0;
const SWING: f32 = 20.0;
/// Length of a vine, and the sine of the angle at which the hero changes to the next one.
const VINE: f32 = 10.0;
const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
const ENEMIES: u64 = 10;
/// Distance and radius of the camera.
const CAMERA_REACH: f32 = 6.0;
const CAMERA_RADIUS: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    /// Running at 6 m/s among trunks.
    Run,
    /// Running along a branch and dropping off its end, again and again.
    Branch,
    /// Swinging at 20 m/s between trunks.
    Swing,
    Stand,
    /// The camera's sphere cast alone, from places on a run.
    Camera,
    /// Load case: one hero who does all of the above in turn.
    Hero,
    /// Load case: the same hero, ten enemies that chase him, and the camera.
    Crowd,
}

impl Case {
    pub const ALL: [Self; 7] = [
        Self::Run,
        Self::Branch,
        Self::Swing,
        Self::Stand,
        Self::Camera,
        Self::Hero,
        Self::Crowd,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Run => "run_among_trunks",
            Self::Branch => "branch_run_and_drop",
            Self::Swing => "swing_20_m_s",
            Self::Stand => "stand_still",
            Self::Camera => "camera_probe",
            Self::Hero => "load_one_hero",
            Self::Crowd => "load_hero_10_enemies_camera",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    Run,
    Branch,
    Swing,
    Stand,
    Chase,
}

/// What a hero does in turn, and for how many steps.
type Orders = &'static [(Order, u32)];

const TOUR: Orders = &[
    (Order::Run, 600),
    (Order::Branch, 360),
    (Order::Swing, 600),
    (Order::Stand, 120),
];

struct Actor {
    mover: Mover,
    rng: Rng,
    orders: Orders,
    /// Free places where an order can begin.
    places: Vec<Vec3>,
    /// Waypoint of a runner, place beside the hero for an enemy, anchor of the vine.
    goal: Vec3,
    /// Steps until the goal is given up.
    patience: u32,
    /// Direction of the present swing, or the last one of a runner.
    forward: Vec3,
}

pub struct Scene {
    pub world: World,
    nearby: Nearby,
    actors: Vec<Actor>,
    /// Whether the camera follows the first actor.
    camera: bool,
    /// Prepared sphere casts of `Case::Camera`.
    views: Vec<(Vec3, Vec3)>,
    tick: u32,
    hash: u64,
}

impl Scene {
    /// A tile in the middle of the map.
    pub fn new(case: Case, seed: u64) -> Self {
        Self::at(Vec3::ZERO, case, seed)
    }

    /// The same tile and the same orders somewhere else on the map.
    pub fn at(origin: Vec3, case: Case, seed: u64) -> Self {
        let world = World::generate(seed).moved(origin);
        let orders: Orders = match case {
            Case::Run => &[(Order::Run, u32::MAX)],
            Case::Branch => &[(Order::Branch, u32::MAX)],
            Case::Swing => &[(Order::Swing, u32::MAX)],
            Case::Stand => &[(Order::Stand, u32::MAX)],
            Case::Camera => &[],
            Case::Hero | Case::Crowd => TOUR,
        };
        let mut actors = Vec::new();
        if !orders.is_empty() {
            actors.push(Actor::new(&world, seed, orders));
        }
        if case == Case::Crowd {
            let enemies =
                (1..=ENEMIES).map(|number| Actor::new(&world, seed + 1000 * number, &[(Order::Chase, u32::MAX)]));
            actors.extend(enemies);
        }
        let mut views = Vec::new();
        if case == Case::Camera {
            let mut run = Self::at(origin, Case::Run, seed);
            for _ in 0..1200 {
                run.step();
                views.push(run.actors[0].view());
            }
        }
        Self {
            world,
            nearby: Nearby::default(),
            actors,
            camera: case == Case::Crowd,
            views,
            tick: 0,
            hash: 0xCBF2_9CE4_8422_2325,
        }
    }

    pub fn step(&mut self) {
        let hero = self.actors.first().map_or(Vec3::ZERO, |hero| hero.mover.feet);
        for actor in &mut self.actors {
            actor.step(&self.world, &mut self.nearby, self.tick, hero);
        }
        let mut hash = self.hash;
        for mover in self.actors.iter().map(|actor| &actor.mover) {
            hash = fold(hash, mover.feet.to_array());
            hash = fold(hash, mover.velocity.to_array());
        }
        let followed = self.camera.then(|| self.actors[0].view());
        let prepared = (!self.views.is_empty()).then(|| self.views[self.tick as usize % self.views.len()]);
        if let Some((head, path)) = followed.or(prepared) {
            let distance = self.world.probe(&mut self.nearby, head, path, CAMERA_RADIUS);
            hash = fold(hash, [distance]);
        }
        self.hash = hash;
        self.tick += 1;
    }

    /// Covers every bit of every state since the start.
    pub fn hash(&self) -> u64 {
        self.hash
    }

    pub fn movers(&self) -> impl Iterator<Item = &Mover> {
        self.actors.iter().map(|actor| &actor.mover)
    }
}

/// FNV-1a over the bits of some numbers.
pub(crate) fn fold<const N: usize>(hash: u64, values: [f32; N]) -> u64 {
    values.into_iter().fold(hash, |hash, value| {
        (hash ^ u64::from(value.to_bits())).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

impl Actor {
    fn new(world: &World, seed: u64, orders: Orders) -> Self {
        let mut rng = Rng::new(seed);
        let places: Vec<Vec3> = (0..32).map(|_| world.free_place(&mut rng)).collect();
        Self {
            mover: Mover::at(places[0]),
            rng,
            orders,
            places,
            goal: Vec3::ZERO,
            patience: 0,
            forward: Vec3::X,
        }
    }

    fn step(&mut self, world: &World, nearby: &mut Nearby, tick: u32, hero: Vec3) {
        let total: u32 = self.orders.iter().fold(0, |sum, (_, steps)| sum.saturating_add(*steps));
        let mut into = tick % total;
        let mut order = self.orders[0].0;
        for (next, steps) in self.orders {
            order = *next;
            if into < *steps {
                break;
            }
            into -= steps;
        }
        let begins = into == 0;
        self.patience = if begins { 0 } else { self.patience.saturating_sub(1) };
        match order {
            Order::Run => {
                let way = self.goal - self.mover.feet;
                if self.patience == 0 || vec3(way.x, 0.0, way.z).length() < 1.0 {
                    self.goal = world.origin + vec3(self.rng.range(-27.0, 27.0), 0.0, self.rng.range(-27.0, 27.0));
                    self.patience = 300;
                }
                self.run_to(world, nearby, self.goal, RUN);
            }
            Order::Chase => {
                if self.patience == 0 {
                    self.goal = self.rng.heading() * self.rng.range(1.5, 4.0);
                    self.patience = 60 + (self.rng.unit() * 180.0) as u32;
                }
                self.run_to(world, nearby, hero + self.goal, 0.7 * RUN);
            }
            Order::Branch => {
                let branch = world.capsules[1].segment;
                let along = branch.b - branch.a;
                self.forward = vec3(along.x, 0.0, along.z).normalize();
                let landed = self.mover.ground.is_some_and(|ground| ground.capsule != Some(1));
                if begins || (landed && self.patience == 0) {
                    let side = vec3(-self.forward.z, 0.0, self.forward.x) * self.rng.range(-0.25, 0.25);
                    let start = branch.a.lerp(branch.b, 0.2) + side;
                    self.mover = Mover::at(start + Vec3::Y * (world.capsules[1].radius + 0.2));
                    self.patience = 240;
                }
                self.mover.walk(world, nearby, self.forward * RUN);
            }
            Order::Swing => {
                if begins {
                    self.mover = Mover::at(self.place() + Vec3::Y * 9.0);
                }
                self.swing(world, nearby);
            }
            Order::Stand => {
                if begins {
                    self.mover = Mover::at(self.place());
                }
                self.mover.walk(world, nearby, Vec3::ZERO);
            }
        }
    }

    fn place(&mut self) -> Vec3 {
        self.places[self.rng.below(self.places.len())]
    }

    fn run_to(&mut self, world: &World, nearby: &mut Nearby, goal: Vec3, speed: f32) {
        let way = goal - self.mover.feet;
        self.forward = vec3(way.x, 0.0, way.z).normalize_or(self.forward);
        self.mover.walk(world, nearby, self.forward * speed);
    }

    /// A pendulum that keeps its energy: 20 m/s at the lowest point, 4 m above the ground. An eighth of a turn behind it, or
    /// when a trunk stops him, the hero takes the next vine, towards a new place.
    fn swing(&mut self, world: &World, nearby: &mut Nearby) {
        let hands = self.mover.head();
        let velocity = self.mover.velocity;
        let stopped = velocity.length() < 0.2 * SWING;
        let over = velocity.y > 0.0 && hands.y > self.goal.y - VINE * DIAGONAL;
        if self.patience == 0 || stopped || over {
            // One swing covers 14 m, so the hero stays inside the tile.
            let middle = vec3(self.rng.range(-14.0, 14.0), 0.0, self.rng.range(-14.0, 14.0));
            let way = world.origin + middle - hands;
            self.forward = vec3(way.x, 0.0, way.z).normalize_or(Vec3::X);
            let rise = (world.ground(hands) + 4.0 + VINE - hands.y).clamp(0.5 * VINE, 0.95 * VINE);
            self.goal = hands + self.forward * (VINE * VINE - rise * rise).sqrt() + Vec3::Y * rise;
            self.patience = 90;
            self.mover.velocity = self.forward - Vec3::Y;
        }
        let rope = hands - self.goal;
        let outward = rope.normalize_or(Vec3::NEG_Y);
        let height = rope.y + VINE;
        let speed = (SWING * SWING - 2.0 * BODY.gravity * height).max(1.0).sqrt();
        let velocity = self.mover.velocity;
        let along = (velocity - outward * velocity.dot(outward)).normalize_or(self.forward);
        let next = self.goal + (rope + along * (speed * STEP_SECONDS)).normalize() * VINE;
        self.mover.fly(world, nearby, (next - hands) / STEP_SECONDS);
    }

    /// Start and path of the camera: from the head to a place behind and above.
    fn view(&self) -> (Vec3, Vec3) {
        (self.mover.head(), (Vec3::Y * 0.436 - self.forward * 0.9) * CAMERA_REACH)
    }
}
