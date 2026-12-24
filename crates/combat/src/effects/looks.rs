//! What every effect looks like. One arm of [`Show::burst`] for each `ts_contracts::Effect`.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use ts_arsenal::{Look, Spell, power};
use ts_collision::Nearby;
use ts_contracts::{Burst, Effect, Harm, Realm};
use ts_core::PowerId;

use super::Flourish;
use super::awakening::Awakening;
use super::cloud::{Cloud, Dice, Mote, Pose};
use super::sprite::{Canvas, Ink, Shape};

pub(crate) const GOLD: Ink = Ink::light(2.6, 1.5, 0.35);
const EMBER: Ink = Ink::light(3.0, 1.35, 0.35);
pub(crate) const WATER: Ink = Ink::light(0.25, 1.35, 1.6);
pub(crate) const SHOCK: Ink = Ink::light(0.55, 1.25, 3.0);
const VIOLET: Ink = Ink::light(1.3, 0.6, 2.8);
/// The bolt of the crossbow
pub(crate) const STEEL: Ink = Ink::light(1.5, 1.9, 2.4);
pub(crate) const LIME: Ink = Ink::light(0.75, 1.9, 0.3);
const WHITE: Ink = Ink::light(2.2, 2.2, 2.2);
const FIREFLY: Ink = Ink::light(1.9, 2.1, 0.45);
pub(crate) const EARTH: Ink = Ink {
    light: Vec3::new(0.27, 0.205, 0.135),
    cover: 0.62,
};
const FOAM: Ink = Ink {
    light: Vec3::new(0.55, 0.85, 0.92),
    cover: 0.45,
};
const WOODS: [Ink; 3] = [
    Ink::solid(0.25, 0.165, 0.09),
    Ink::solid(0.36, 0.255, 0.14),
    Ink::solid(0.16, 0.105, 0.06),
];
const LEAVES: [Ink; 4] = [
    Ink::solid(0.20, 0.42, 0.08),
    Ink::solid(0.38, 0.55, 0.12),
    Ink::solid(0.62, 0.52, 0.12),
    Ink::solid(0.12, 0.30, 0.10),
];

/// Something that is drawn by a rule of its own for a while.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
    what: What,
    at: Vec3,
    /// Direction, or the way to its other end.
    toward: Vec3,
    /// Seconds. It still waits as long as this is negative.
    age: f32,
    lasts: f32,
    ink: Ink,
    seed: f32,
}

#[derive(Clone, Copy, Debug)]
enum What {
    /// Lies on the ground and grows. It begins at the angle `turn` and turns by `spin`.
    Floor {
        shape: Shape,
        from: f32,
        to: f32,
        turn: f32,
        spin: f32,
    },
    /// Faces the eye and grows.
    Facing {
        shape: Shape,
        from: Vec2,
        to: Vec2,
        turn: f32,
        /// Metres by which it is farther away than its place, so that whoever stands there is in front of it.
        behind: f32,
    },
    /// Light that stands upright behind its place.
    Upright {
        shape: Shape,
        size: Vec2,
    },
    /// Light around a hero who has learned something. It goes with him.
    Praise {
        who: Entity,
    },
    /// The spirit of the jaguar runs with a hero for some seconds and then a little farther. `side`: how it is turned.
    Jaguar {
        who: Entity,
        side: Vec3,
        seconds: f32,
    },
    /// Lies between its two ends.
    Line {
        shape: Shape,
        width: f32,
    },
    Shockwave {
        radius: f32,
        speed: f32,
    },
    Rain {
        radius: f32,
        delay: f32,
        seconds: f32,
    },
    Pulse {
        radius: f32,
        speed: f32,
    },
    Serpent {
        length: f32,
        speed: f32,
    },
}

/// Everything that is being shown.
#[derive(Resource, Debug)]
pub(crate) struct Show {
    pub cloud: Cloud,
    pieces: Vec<Piece>,
    /// Pieces that begin in this frame. Some come out of others while those are being drawn.
    born: Vec<Piece>,
    /// The end of the game.
    awakening: Option<Awakening>,
    pub nearby: Nearby,
    pub dice: Dice,
    /// How many small things are drawn, 1 on the laptop this game was made on.
    pub amount: f32,
    /// What bursts gives so many small things at once, and this is 1. What goes on gives so many in a sixtieth of a second, and this is the
    /// length of the frame, so that it looks the same at every frame rate.
    pub flow: f32,
}

impl Default for Show {
    fn default() -> Self {
        Self {
            cloud: Cloud::default(),
            pieces: Vec::with_capacity(Self::MOST),
            born: Vec::with_capacity(Self::MOST),
            awakening: None,
            nearby: Nearby::default(),
            dice: Dice::default(),
            amount: 1.0,
            flow: 1.0,
        }
    }
}

/// Height of the ground around a place: the terrain, or the platform on which the effect began.
pub(crate) fn ground(realm: Option<&Realm>, origin: Vec3) -> impl Fn(Vec3) -> f32 + '_ {
    let terrain = realm.map(|realm| &realm.solids);
    let terrain = terrain.filter(|solids| (solids.ground(origin.x, origin.z) - origin.y).abs() < 0.9);
    move |at| terrain.map_or(origin.y, |solids| solids.ground(at.x, at.z))
}

/// Angle at which something that lies on the ground points along `way`.
fn heading(way: Vec3) -> f32 {
    libm::atan2f(way.x, -way.z)
}

pub(crate) fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

impl Show {
    const MOST: usize = 160;

    pub fn clear(&mut self) {
        self.cloud.clear();
        self.pieces.clear();
        self.born.clear();
        self.awakening = None;
    }

    fn piece(&mut self, piece: Piece) {
        if self.pieces.len() + self.born.len() < Self::MOST {
            self.born.push(piece);
        }
    }

    /// Adds `count` motes, more or fewer by the detail that the machine can stand.
    pub fn spray(&mut self, count: u32, mut make: impl FnMut(&mut Dice) -> Mote) {
        let count = count as f32 * self.amount * self.flow;
        // The rest behind the comma decides by chance, so that single ones appear in the right share.
        let count = count as u32 + u32::from(self.dice.unit() < count.fract());
        for _ in 0..count {
            let mote = make(&mut self.dice);
            self.cloud.add(mote);
        }
    }

    fn facing(&mut self, shape: Shape, at: Vec3, sizes: [f32; 2], lasts: f32, ink: Ink) {
        self.halo(shape, at, 0.0, sizes, lasts, ink);
    }

    /// The same, but `behind` metres farther from the eye, so that whoever stands there is in front of the light.
    fn halo(&mut self, shape: Shape, at: Vec3, behind: f32, sizes: [f32; 2], lasts: f32, ink: Ink) {
        let (seed, turn) = (self.dice.unit(), self.dice.angle());
        let turn = if shape == Shape::Star { 0.0 } else { turn };
        let what = What::Facing {
            shape,
            from: Vec2::splat(sizes[0]),
            to: Vec2::splat(sizes[1]),
            turn,
            behind,
        };
        self.piece(Piece {
            what,
            at,
            toward: Vec3::ZERO,
            age: 0.0,
            lasts,
            ink,
            seed,
        });
    }

    pub fn floor(&mut self, shape: Shape, at: Vec3, sizes: [f32; 2], spin: f32, lasts: f32, ink: Ink) {
        let (seed, turn) = (self.dice.unit(), self.dice.angle());
        let what = What::Floor {
            shape,
            from: sizes[0],
            to: sizes[1],
            turn,
            spin,
        };
        self.piece(Piece {
            what,
            at,
            toward: Vec3::ZERO,
            age: 0.0,
            lasts,
            ink,
            seed,
        });
    }

    fn line(&mut self, shape: Shape, from: Vec3, to: Vec3, width: f32, lasts: f32, ink: Ink) {
        let seed = self.dice.unit();
        self.piece(Piece {
            what: What::Line { shape, width },
            at: from,
            toward: to - from,
            age: 0.0,
            lasts,
            ink,
            seed,
        });
    }

    fn sparks(&mut self, count: u32, at: Vec3, toward: Vec3, speed: f32, ink: Ink) {
        self.spray(count, |dice| Mote {
            shape: Shape::Streak,
            pose: Pose::Along(0.05),
            at,
            velocity: (toward * 0.7 + dice.ball()) * speed * dice.range(0.4, 1.0),
            weight: 12.0,
            drag: 2.5,
            lasts: dice.range(0.18, 0.45),
            size: Vec2::new(dice.range(0.018, 0.035), 0.05),
            ink,
            ..default()
        });
    }

    /// Dust that stays low and is gone soon: nobody may be able to hide in it.
    fn puffs(&mut self, count: u32, at: Vec3, spread: f32, size: f32, floor: f32, ink: Ink) {
        self.spray(count, |dice| {
            let away = dice.ball();
            Mote {
                shape: Shape::Puff,
                at: at + away * 0.3 * spread,
                velocity: away * Vec3::new(1.0, 0.2, 1.0) * spread * 2.6,
                drag: 3.2,
                lasts: dice.range(0.3, 0.6),
                size: Vec2::splat(size * dice.range(0.7, 1.2)),
                grows: 1.8,
                turn: dice.angle(),
                spin: dice.range(-0.6, 0.6),
                ink: ink.at(dice.range(0.7, 1.0)),
                seed: dice.unit(),
                floor,
                ..default()
            }
        });
    }

    fn chips(&mut self, count: u32, at: Vec3, toward: Vec3, speed: f32, floor: f32, inks: &[Ink]) {
        self.spray(count, |dice| Mote {
            shape: Shape::Splinter,
            at,
            velocity: (toward * 0.6 + dice.ball() + Vec3::Y * 0.5) * speed * dice.range(0.4, 1.0),
            weight: 14.0,
            drag: 0.8,
            lasts: dice.range(0.5, 1.0),
            size: Vec2::new(0.032, 0.08) * dice.range(0.6, 1.4),
            turn: dice.angle(),
            spin: dice.range(-14.0, 14.0),
            ink: dice.pick(inks),
            seed: dice.unit(),
            floor,
            ..default()
        });
    }

    pub fn leaves(&mut self, count: u32, at: Vec3, spread: f32, up: f32, floor: f32) {
        self.spray(count, |dice| Mote {
            shape: Shape::Leaf,
            pose: Pose::Tumbling,
            at: at + dice.ball() * 0.4 * spread,
            velocity: dice.ball() * spread * 2.0 + Vec3::Y * up,
            weight: 3.4,
            drag: 1.8,
            swirl: dice.range(-2.0, 2.0),
            lasts: dice.range(1.0, 2.1),
            size: Vec2::new(0.06, 0.11) * dice.range(0.7, 1.4),
            turn: dice.angle(),
            spin: dice.range(-4.0, 4.0),
            ink: dice.pick(&LEAVES),
            seed: dice.unit(),
            floor,
            ..default()
        });
    }

    fn drops(&mut self, count: u32, at: Vec3, toward: Vec3, speed: f32, ink: Ink) {
        self.spray(count, |dice| Mote {
            shape: Shape::Drop,
            pose: Pose::Along(0.03),
            at,
            velocity: (toward * 0.6 + dice.ball() + Vec3::Y * 0.6) * speed * dice.range(0.35, 1.0),
            weight: 13.0,
            drag: 0.6,
            lasts: dice.range(0.35, 0.75),
            size: Vec2::new(0.04, 0.065) * dice.range(0.7, 1.7),
            ink,
            ..default()
        });
    }

    /// Lights that rise in curls.
    pub fn spirits(&mut self, count: u32, at: Vec3, radius: f32, speed: f32, inks: &[Ink]) {
        self.spray(count, |dice| {
            let away = dice.around();
            Mote {
                at: at + away * radius * dice.range(0.3, 1.0) + Vec3::Y * dice.range(0.0, 1.2),
                velocity: away.cross(Vec3::Y) * speed * 0.7 + Vec3::Y * speed * dice.range(0.5, 1.2),
                swirl: 3.5,
                drag: 0.5,
                age: -dice.range(0.0, 0.35),
                lasts: dice.range(0.8, 1.7),
                size: Vec2::splat(dice.range(0.05, 0.13)),
                grows: 0.3,
                spin: dice.range(6.0, 18.0),
                ink: dice.pick(inks),
                ..default()
            }
        });
    }

    /// Something meets a body or a trunk: a flash that is gone at once, and splinters that fly on along `toward`.
    fn hit(&mut self, harm: Harm, at: Vec3, toward: Vec3, floor: f32) {
        let strength = toward.length().clamp(0.4, 2.0);
        let ahead = toward.normalize_or(Vec3::Y);
        let flash = match harm {
            Harm::Water => WATER,
            Harm::Spark => SHOCK,
            Harm::Thorn | Harm::Venom => LIME,
            _ => GOLD,
        };
        // Thorns come down several times a second. They must not cover whom they hurt.
        let is_frequent = matches!(harm, Harm::Thorn | Harm::Venom);
        let size = strength * if is_frequent { 0.45 } else { 1.0 };
        self.facing(Shape::Flash, at, [0.65 * size, 1.15 * size], 0.14, flash);
        if strength >= 1.5 {
            self.facing(Shape::Star, at, [1.1 * size, 0.4 * size], 0.2, WHITE.mix(flash, 0.4));
            self.sparks(12, at, ahead + Vec3::Y * 0.6, 13.0, WHITE.mix(flash, 0.5));
        }
        match harm {
            Harm::Blade => {
                self.sparks(15, at, ahead + Vec3::Y * 0.3, 10.0 * strength, EMBER);
                // The cut goes across whoever is struck.
                let lean = self.dice.range(-0.6, 0.6);
                let across = (ahead.cross(Vec3::Y) + Vec3::Y * lean).normalize_or(Vec3::Y) * strength;
                self.line(Shape::Streak, at - across, at + across, 0.075, 0.16, WHITE);
                self.chips(3, at, ahead, 4.0, floor, &WOODS);
            }
            Harm::Blunt => {
                self.facing(Shape::Flash, at, [0.9 * strength, 1.7 * strength], 0.18, EMBER.at(0.7));
                self.chips(10, at, ahead + Vec3::Y * 0.4, 7.5, floor, &WOODS);
                self.sparks(10, at, ahead + Vec3::Y * 0.4, 9.0, GOLD);
            }
            Harm::Arrow => {
                // It goes in on this side and what it breaks off comes out on the other one.
                self.line(Shape::Streak, at - ahead * 0.5, at + ahead * 1.1, 0.07, 0.14, WHITE);
                self.sparks(12, at, ahead, 9.0 * strength, GOLD);
                self.chips(6, at, -ahead, 4.0, floor, &WOODS);
            }
            Harm::Water => {
                let spray = Ink {
                    cover: 0.4,
                    ..WATER.at(0.7)
                };
                self.drops(18, at, ahead * 0.5, 6.5 * strength, spray);
                self.sparks(8, at, Vec3::Y * 0.5, 7.0, WATER);
            }
            Harm::Spark => {
                for _ in 0..3 {
                    let to = at + self.dice.ball() * 1.1 * strength;
                    self.line(Shape::Lightning, at, to, 0.16, 0.2, SHOCK);
                }
                self.sparks(12, at, ahead, 7.0, SHOCK);
            }
            Harm::Thorn => {
                self.chips(4, at, ahead, 5.0, floor, &LEAVES[..2]);
                self.leaves(1, at, 0.6, 1.5, floor);
                self.sparks(4, at, ahead, 5.0, LIME);
            }
            Harm::Venom => {
                let venom = Ink {
                    light: Vec3::new(0.35, 0.8, 0.08),
                    cover: 0.7,
                };
                self.drops(12, at, ahead, 4.5, venom);
            }
            Harm::Mud => {
                self.drops(16, at, ahead, 5.0, Ink::solid(0.22, 0.15, 0.08));
                self.chips(4, at, ahead, 4.0, floor, &WOODS[2..]);
            }
            Harm::Fall => {
                self.puffs(6, at, 1.4, 0.2, floor, EARTH);
                self.leaves(5, at, 1.0, 2.0, floor);
            }
        }
    }

    /// `hero` is the one who stands there, if somebody does.
    pub fn burst(&mut self, burst: Burst, hero: Option<Entity>, realm: Option<&Realm>) {
        let Burst { effect, at, toward } = burst;
        if self.awakens(burst, realm) {
            return;
        }
        let floor = ground(realm, at)(at) + 0.04;
        let size = toward.length();
        match effect {
            Effect::Hit(harm) => self.hit(
                harm,
                at,
                toward,
                realm.map_or(at.y - 1.0, |realm| realm.solids.ground(at.x, at.z)),
            ),
            Effect::Dust => {
                let size = if size > 0.1 { size.clamp(0.5, 2.5) } else { 1.0 };
                self.spray(9, |dice| {
                    let away = dice.around();
                    Mote {
                        shape: Shape::Puff,
                        at: at + away * 0.3 * size + Vec3::Y * 0.1,
                        velocity: away * 2.4 * size,
                        drag: 4.0,
                        lasts: dice.range(0.3, 0.55),
                        size: Vec2::splat(0.17 * size * dice.range(0.7, 1.2)),
                        grows: 1.7,
                        turn: dice.angle(),
                        ink: EARTH.at(0.6),
                        seed: dice.unit(),
                        floor,
                        ..default()
                    }
                });
                self.leaves(4, at + Vec3::Y * 0.2, 0.9 * size, 2.0, floor);
            }
            Effect::Leaves => self.leaves(12, at, 1.0, 0.5, floor.min(at.y - 3.0)),
            Effect::Shockwave => {
                let speed = match power(PowerId::ScossaTellurica).form {
                    Spell::Wave { speed, .. } => speed,
                    _ => 20.0,
                };
                let radius = size.max(1.0);
                let what = What::Shockwave { radius, speed };
                let seed = self.dice.unit();
                self.piece(Piece {
                    what,
                    at,
                    toward,
                    age: 0.0,
                    lasts: radius / speed + 0.35,
                    ink: EMBER,
                    seed,
                });
                self.floor(Shape::Cracks, at, [0.95 * radius; 2], 0.0, 1.7, EMBER.at(0.5));
                self.floor(Shape::Glow, at, [0.40 * radius; 2], 0.0, 0.3, EMBER.at(0.3));
                self.halo(Shape::Flash, at + Vec3::Y * 0.6, 1.0, [2.0, 3.6], 0.18, GOLD);
                self.chips(20, at + Vec3::Y * 0.2, Vec3::Y * 1.2, 9.0, floor, &WOODS);
                self.leaves(8, at + Vec3::Y * 0.4, 2.2, 5.0, floor);
            }
            Effect::Thorns => {
                let Spell::Rain { delay, seconds, .. } = power(PowerId::PioggiaDiSpine).form else {
                    return;
                };
                let radius = size.max(1.0);
                let seed = self.dice.unit();
                let lasts = delay + seconds;
                self.piece(Piece {
                    what: What::Rain { radius, delay, seconds },
                    at,
                    toward,
                    age: 0.0,
                    lasts,
                    ink: LIME,
                    seed,
                });
                self.floor(
                    Shape::Circle,
                    at,
                    [0.55 * radius, radius],
                    0.4,
                    lasts + 0.4,
                    LIME.at(0.6),
                );
                self.floor(Shape::Glow, at, [radius; 2], 0.0, lasts, LIME.at(0.1));
            }
            Effect::Pulse => {
                let speed = match power(PowerId::ImpulsoEmp).form {
                    Spell::Pulse { speed, .. } => speed,
                    _ => 28.0,
                };
                let radius = size.max(1.0);
                let seed = self.dice.unit();
                let what = What::Pulse { radius, speed };
                self.piece(Piece {
                    what,
                    at,
                    toward,
                    age: 0.0,
                    lasts: radius / speed + 0.4,
                    ink: SHOCK,
                    seed,
                });
                self.halo(Shape::Glow, at, 1.0, [1.0, 2.4], 0.2, SHOCK.at(0.8));
                self.halo(
                    Shape::Star,
                    at + Vec3::Y * 0.4,
                    1.0,
                    [3.4, 1.2],
                    0.25,
                    WHITE.mix(SHOCK, 0.5),
                );
                self.sparks(30, at, Vec3::ZERO, 16.0, SHOCK);
            }
            Effect::Healing => {
                let feet = at + Vec3::Y * 0.03;
                self.floor(Shape::Circle, feet, [0.6, 1.9], 0.7, 1.5, WATER.at(1.1));
                self.floor(Shape::Ring, feet, [0.3, 2.8], 0.0, 0.7, WATER);
                self.floor(Shape::Ring, feet, [0.2, 2.0], 0.0, 1.1, WATER.at(0.8));
                self.upright(Shape::Pillar, at, Vec2::new(1.1, 2.0), 1.0, WATER.at(0.8));
                self.spray(26, |dice| {
                    let away = dice.around();
                    Mote {
                        shape: Shape::Drop,
                        pose: Pose::Along(0.05),
                        at: at + away * dice.range(0.5, 1.2),
                        velocity: away.cross(Vec3::Y) * 2.4 + Vec3::Y * dice.range(2.5, 5.5),
                        swirl: 3.2,
                        weight: 4.0,
                        age: -dice.range(0.0, 0.3),
                        lasts: dice.range(0.6, 1.1),
                        size: Vec2::new(0.045, 0.07) * dice.range(0.8, 1.6),
                        ink: Ink {
                            cover: 0.35,
                            ..WATER.at(0.7)
                        },
                        ..default()
                    }
                });
                self.spirits(14, at, 1.0, 1.6, &[WATER, LIME.mix(WATER, 0.5)]);
            }
            Effect::Bark => {
                let height = if size > 0.1 { size } else { 1.8 };
                let middle = at + Vec3::Y * 0.5 * height;
                self.floor(Shape::Circle, at, [2.4, 1.0], 1.2, 0.9, LIME);
                self.halo(Shape::Glow, middle, 1.0, [1.2, 1.7], 0.35, LIME.at(0.4));
                self.spray(16, |dice| {
                    // Plates of bark come from all sides and close around the body.
                    let away = dice.around();
                    let lasts = dice.range(0.28, 0.5);
                    let from = middle + away * 2.7 + Vec3::Y * dice.range(-0.8, 0.9) * 0.5 * height;
                    Mote {
                        shape: Shape::Plate,
                        at: from,
                        velocity: -away * 2.25 / lasts,
                        lasts,
                        size: Vec2::new(0.11, 0.17) * dice.range(0.8, 1.3),
                        turn: dice.range(-0.4, 0.4),
                        spin: dice.range(-2.0, 2.0),
                        ink: Ink::solid(1.0, 1.0, 1.0),
                        seed: dice.unit(),
                        ..default()
                    }
                });
                self.leaves(10, middle, 1.5, 2.5, floor);
            }
            Effect::Serpent => {
                let speed = match power(PowerId::SpiritoDellAnaconda).form {
                    Spell::Surge { speed, .. } => speed,
                    _ => 21.0,
                };
                let length = size.max(1.0);
                let seed = self.dice.unit();
                let what = What::Serpent { length, speed };
                let lasts = (length + SERPENT) / speed;
                self.piece(Piece {
                    what,
                    at,
                    toward: toward / length,
                    age: 0.0,
                    lasts,
                    ink: WATER,
                    seed,
                });
                self.floor(Shape::Ring, at, [0.4, 2.2], 0.0, 0.45, WATER.at(0.7));
                self.drops(
                    16,
                    at + toward / length * 1.4 + Vec3::Y * 0.3,
                    toward / length,
                    6.0,
                    Ink {
                        cover: 0.4,
                        ..WATER.at(0.6)
                    },
                );
            }
            Effect::Fireflies => {
                // As long as they are still beside the hero, only few of them, or else they hide him.
                let is_shown = hero.is_none() || self.dice.unit() < 0.3;
                self.spray(if is_shown { 3 } else { 0 }, |dice| Mote {
                    at: at + dice.ball() * 0.42,
                    velocity: toward * 0.3 + dice.ball() * 1.7,
                    swirl: dice.range(-7.0, 7.0),
                    drag: 1.2,
                    lasts: dice.range(0.35, 1.05),
                    size: Vec2::splat(dice.range(0.06, 0.13)),
                    grows: 0.5,
                    spin: dice.range(14.0, 34.0),
                    ink: dice.pick(&[
                        Ink::light(2.2, 2.3, 0.45),
                        Ink::light(1.3, 2.4, 0.5),
                        Ink::light(2.8, 1.7, 0.4),
                    ]),
                    ..default()
                });
                // A soft light trails behind the group.
                self.cloud.add(Mote {
                    at,
                    lasts: 0.3,
                    size: Vec2::splat(0.62),
                    grows: 0.4,
                    ink: FIREFLY.at(0.16),
                    ..default()
                });
            }
            Effect::Vanish => {
                let height = if size > 0.1 { size.clamp(0.6, 4.0) } else { 1.4 };
                let middle = at + Vec3::Y * 0.5 * height;
                self.floor(Shape::Ring, at, [0.3, 1.1 * height], 0.0, 0.8, LIME.at(0.7));
                self.facing(Shape::Glow, middle, [0.9 * height, 0.3], 0.5, LIME.at(0.4));
                self.spirits(26, at, 0.55 * height, 1.5, &[LIME, GOLD.at(0.8), LIME.at(0.6)]);
                let mould = Ink {
                    light: Vec3::new(0.16, 0.20, 0.12),
                    cover: 0.45,
                };
                self.puffs(6, middle, 0.8 * height, 0.22 * height, floor, mould);
                self.leaves(9, middle, 0.8 * height, 1.5, floor);
            }
            Effect::Seed => {
                self.halo(Shape::Rays, at, 0.8, [0.6, 3.2], 1.6, GOLD.at(0.8));
                self.halo(Shape::Star, at, 0.3, [0.6, 2.2], 0.8, WHITE.mix(GOLD, 0.6));
                self.floor(Shape::Ring, at.with_y(floor), [0.2, 3.0], 0.0, 0.9, GOLD);
                self.spirits(34, at - Vec3::Y * 0.8, 1.2, 2.2, &[GOLD, LIME, GOLD.at(0.7)]);
                self.leaves(12, at, 1.8, 2.5, floor.min(at.y - 0.5));
            }
            Effect::LevelUp => {
                let foot = at.with_y(self.below(at, realm));
                self.floor(Shape::Ring, foot, [0.3, 3.2], 0.0, 0.7, GOLD.at(0.8));
                if let Some(who) = hero {
                    self.piece(Piece {
                        what: What::Praise { who },
                        at: at + Vec3::Y * 0.9,
                        toward: Vec3::Y,
                        age: 0.0,
                        lasts: 1.9,
                        ink: GOLD,
                        seed: 0.4,
                    });
                }
                self.spirits(30, at, 1.3, 2.6, &[GOLD, LIME, WHITE.mix(GOLD, 0.5)]);
                self.leaves(10, at + Vec3::Y * 0.4, 1.8, 4.5, floor);
            }
        }
    }

    /// The seeds are planted at the foot of the great Ceiba. `ts_story` has no effect of its own for that yet: it writes the one of a found
    /// seed there and then one of a new level after the other, which would hide hero and tree behind light.
    fn awakens(&mut self, Burst { effect, at, .. }: Burst, realm: Option<&Realm>) -> bool {
        let Some(realm) = realm.filter(|realm| at.distance(realm.places.heart) < 4.0) else {
            return false;
        };
        match effect {
            Effect::Seed => self.awakening = Some(Awakening::new(realm, &mut self.nearby)),
            Effect::LevelUp => {}
            _ => return false,
        }
        self.awakening.is_some()
    }

    /// Height of what lies below a place, be it the ground, a root or a platform. Whoever hangs on a vine may be far above it.
    fn below(&mut self, at: Vec3, realm: Option<&Realm>) -> f32 {
        const DEEP: f32 = 30.0;
        let from = at + Vec3::Y * 0.4;
        let hit = realm.and_then(|realm| realm.solids.cast(&mut self.nearby, from, Vec3::NEG_Y * DEEP, 0.05));
        hit.map_or(at.y, |hit| from.y - DEEP * hit.time)
    }

    fn upright(&mut self, shape: Shape, at: Vec3, size: Vec2, lasts: f32, ink: Ink) {
        let seed = self.dice.unit();
        let what = What::Upright { shape, size };
        self.piece(Piece {
            what,
            at,
            toward: Vec3::Y,
            age: 0.0,
            lasts,
            ink,
            seed,
        });
    }

    /// The spirit of the jaguar leaps with the hero, whose middle is at `middle`, and leaves the marks of its claws on the way.
    pub fn leap(&mut self, who: Entity, middle: Vec3, way: Vec3, eye: Vec3, realm: Option<&Realm>) {
        const MARKS: u32 = 4;
        /// It is turned to the eye at least so far that this share of its length can be seen.
        const SEEN: f32 = 0.72;
        let seconds = match power(PowerId::BalzoDelGiaguaro).form {
            Spell::Leap { seconds, .. } => seconds,
            _ => 0.4,
        };
        let along = way.with_y(0.0).normalize_or(Vec3::NEG_Z);
        let look = (middle - eye).with_y(0.0).normalize_or(along);
        let across = look.cross(Vec3::Y);
        let aside = along.dot(across);
        let side = if aside.abs() >= SEEN {
            along
        } else {
            let ahead = (1.0 - SEEN * SEEN).sqrt().copysign(along.dot(look));
            across * SEEN.copysign(aside) + look * ahead
        };
        self.piece(Piece {
            what: What::Jaguar { who, side, seconds },
            at: middle,
            toward: along,
            age: 0.0,
            lasts: seconds + 0.4,
            ink: GOLD.at(0.75),
            seed: 0.3,
        });
        let feet = middle - Vec3::Y * 0.85;
        self.floor(Shape::Ring, feet, [0.3, 2.0], 0.0, 0.35, GOLD.at(0.7));
        let height = ground(realm, feet);
        for i in 0..MARKS {
            let share = (i as f32 + 0.6) / MARKS as f32;
            let paw = if i % 2 == 0 { 1.0 } else { -1.0 };
            let foot = feet + way * share + along.cross(Vec3::Y) * 0.55 * paw;
            self.piece(Piece {
                what: What::Floor {
                    shape: Shape::Claws,
                    from: 0.42,
                    to: 0.42,
                    turn: heading(along) - 0.45 * paw,
                    spin: 0.0,
                },
                at: foot.with_y(height(foot)),
                toward: along,
                age: -share * seconds,
                lasts: 0.9,
                ink: EMBER.at(0.22),
                seed: 0.0,
            });
        }
    }

    pub fn flourish(&mut self, flourish: Flourish, realm: Option<&Realm>) {
        match flourish {
            Flourish::Spark { from, to } => {
                let at = from.midpoint(to);
                self.line(Shape::Lightning, from, to, 0.42, 0.26, SHOCK);
                self.line(Shape::Lightning, from, to, 0.26, 0.2, VIOLET);
                self.facing(Shape::Glow, from, [0.3, 0.5], 0.14, SHOCK.at(0.7));
                self.sparks(6, at, Vec3::ZERO, 5.0, SHOCK);
            }
            Flourish::Muzzle { at, look, charge } => match look {
                Look::Orb => {
                    self.facing(Shape::Flash, at, [0.35, 0.7], 0.12, WATER);
                    let spray = Ink {
                        cover: 0.4,
                        ..WATER.at(0.6)
                    };
                    self.drops(9, at, Vec3::ZERO, 3.5, spray);
                }
                Look::Arrow | Look::Bolt => {
                    self.facing(Shape::Flash, at, [0.25 + 0.3 * charge, 0.5 + 0.7 * charge], 0.1, GOLD);
                    if charge >= 1.0 {
                        self.facing(Shape::Star, at, [1.6, 0.5], 0.2, WHITE.mix(GOLD, 0.6));
                    }
                }
            },
            Flourish::Trail { from, to, look, charge } => {
                // The eye is slower than a shot. What it has missed is still there for a moment.
                let ink = match look {
                    Look::Orb => WATER,
                    Look::Arrow => GOLD,
                    Look::Bolt => STEEL,
                };
                let from = to + (from - to).clamp_length_max(18.0);
                self.line(Shape::Streak, from, to, 0.07 + 0.09 * charge, 0.28, ink);
            }
            Flourish::Claws { at } => {
                let what = What::Facing {
                    shape: Shape::Claws,
                    from: Vec2::new(0.8, 1.15),
                    to: Vec2::new(0.95, 1.3),
                    turn: -0.5,
                    behind: 0.0,
                };
                self.piece(Piece {
                    what,
                    at,
                    toward: Vec3::ZERO,
                    age: 0.0,
                    lasts: 0.5,
                    ink: GOLD.at(1.3),
                    seed: 0.0,
                });
            }
            Flourish::Slam { at } => {
                let mut foot = at;
                foot.y = ground(realm, at)(at);
                self.floor(Shape::Cracks, foot, [1.9; 2], 0.0, 1.2, EMBER.at(0.6));
                self.floor(Shape::Ring, foot, [0.4, 2.3], 0.0, 0.3, EMBER.at(0.5));
                self.puffs(6, foot + Vec3::Y * 0.1, 2.0, 0.17, foot.y, EARTH.at(0.7));
                self.chips(14, foot + Vec3::Y * 0.15, Vec3::Y, 7.5, foot.y + 0.03, &WOODS);
                self.sparks(10, foot + Vec3::Y * 0.15, Vec3::Y * 0.8, 9.0, EMBER);
                self.leaves(4, foot + Vec3::Y * 0.2, 1.4, 3.5, foot.y + 0.03);
            }
            Flourish::Stuck { at, along, look } => {
                if look == Look::Orb {
                    return;
                }
                let is_bolt = look == Look::Bolt;
                let (from, to) = (at - along * 0.7, at + along * 0.1);
                self.line(Shape::Arrow, from, to, 0.075, 5.0, Ink::solid(1.0, 1.0, 1.0));
                if let Some(piece) = self.born.last_mut() {
                    piece.seed = f32::from(u8::from(is_bolt));
                }
            }
        }
    }

    /// Goes on for a step and draws everything. `place` says where the middle of a body is shown.
    pub fn go_on(
        &mut self,
        step: f32,
        canvas: &mut Canvas,
        realm: Option<&Realm>,
        place: impl Fn(Entity) -> Option<Vec3>,
    ) {
        self.pieces.append(&mut self.born);
        let mut pieces = std::mem::take(&mut self.pieces);
        let flow = self.flow;
        pieces.retain_mut(|piece| {
            piece.age += step;
            if piece.age < 0.0 {
                return true;
            }
            match piece.what {
                What::Praise { who } => piece.at = place(who).unwrap_or(piece.at),
                What::Jaguar { who, seconds, .. } => {
                    let hero = place(who).filter(|_| piece.age <= seconds);
                    piece.at = hero.unwrap_or(piece.at + piece.toward * 9.0 * step);
                }
                _ => {}
            }
            self.draw(piece, step, canvas, realm);
            self.flow = flow;
            piece.age < piece.lasts
        });
        self.pieces = pieces;
        if let Some(mut awakening) = self.awakening.take()
            && let Some(realm) = realm
            && awakening.go_on(step, self, canvas, realm)
        {
            self.awakening = Some(awakening);
        }
        self.cloud.go_on(step, canvas);
    }

    fn draw(&mut self, piece: &Piece, step: f32, canvas: &mut Canvas, realm: Option<&Realm>) {
        let Piece {
            what,
            at,
            toward,
            age,
            lasts,
            ink,
            seed,
        } = *piece;
        let share = (age / lasts).clamp(0.0, 1.0);
        let fade = 1.0 - smooth(0.5, 1.0, share);
        // Quick at first, like everything that bursts.
        let open = 1.0 - (1.0 - share).powi(3);
        match what {
            What::Floor {
                shape,
                from,
                to,
                turn,
                spin,
            } => {
                let size = from + (to - from) * open;
                let fade = if shape == Shape::Cracks { 1.0 } else { fade };
                floor(
                    canvas,
                    realm,
                    shape,
                    at,
                    size,
                    turn + spin * share,
                    share,
                    seed,
                    ink.at(fade),
                );
            }
            What::Facing {
                shape,
                from,
                to,
                turn,
                behind,
            } => {
                let at = canvas.behind(at, behind);
                canvas.facing(shape, at, from.lerp(to, open), turn, share, seed, ink.at(fade));
            }
            What::Upright { shape, size } => {
                let size = Vec2::new(size.x, size.y * (0.4 + 0.6 * open));
                upright(canvas, shape, at, size, share, seed, ink.at(fade));
            }
            What::Praise { .. } => {
                // Everything big stands behind the hero, and what surrounds him are only small lights.
                let foot = Vec3::new(at.x, self.below(at, realm), at.z);
                floor(
                    canvas,
                    realm,
                    Shape::Circle,
                    foot,
                    0.5 + 1.5 * open,
                    0.8 * share,
                    share,
                    seed,
                    ink.at(0.8 * fade),
                );
                let light = ink.at(0.8 * fade * smooth(0.0, 0.08, share));
                let pillar = Vec2::new(1.25, 2.5 * (0.5 + 0.5 * open));
                upright(
                    canvas,
                    Shape::Pillar,
                    at - Vec3::Y * 0.9,
                    pillar,
                    share,
                    seed,
                    light.at(0.55),
                );
                let back = canvas.behind(at + Vec3::Y * 0.3, 1.0);
                let rays = Vec2::splat(1.3 + 1.3 * open);
                canvas.facing(Shape::Rays, back, rays, 0.0, share, seed, light.at(0.55));
                canvas.facing(Shape::Glow, back, Vec2::splat(1.5), 0.0, 0.0, 0.0, light.at(0.3));
            }
            What::Jaguar { side, .. } => {
                let size = 0.65 + 0.35 * smooth(0.0, 0.12, age);
                let at = canvas.behind(at, 0.9) + Vec3::Y * 0.15;
                let (right, up) = (side * 2.2 * size, Vec3::Y * 1.21 * size);
                let fade = 1.0 - smooth(0.55, 1.0, share);
                canvas.plane(Shape::Jaguar, at, right, up, share, seed, ink.at(fade));
            }
            What::Line { shape, width } => canvas.line(shape, at, at + toward, width, share, seed, ink.at(fade)),
            What::Shockwave { radius, speed } => self.shockwave(piece, radius, speed, canvas, realm),
            What::Rain { radius, delay, seconds } => self.rain(at, radius, delay, seconds, age, realm),
            What::Pulse { radius, speed } => Self::pulse(piece, radius, speed, canvas, realm),
            What::Serpent { length, speed } => self.serpent(piece, length, speed, step, canvas, realm),
        }
    }

    /// A low wave of earth runs outwards over the ground, with fire at its foot. It reaches up to the knees of whoever it strikes.
    fn shockwave(&mut self, piece: &Piece, radius: f32, speed: f32, canvas: &mut Canvas, realm: Option<&Realm>) {
        let height = ground(realm, piece.at);
        let front = (piece.age * speed).min(radius);
        let after = ((piece.age - radius / speed) / 0.35).clamp(0.0, 1.0);
        let count = (9.0 + 4.0 * front) as u32;
        let width = (PI * front / count as f32 * 1.7).max(0.3);
        let tall = 0.36 * (0.45 + 0.55 * smooth(0.0, 0.35, front / radius)) * (1.0 - 0.5 * after);
        for i in 0..count {
            let turn = TAU * i as f32 / count as f32;
            let away = Vec3::new(libm::cosf(turn), 0.0, libm::sinf(turn));
            let side = Vec3::new(-away.z, 0.0, away.x) * width;
            let mut foot = piece.at + away * front;
            foot.y = height(foot);
            let seed = piece.seed + 0.37 * i as f32;
            let up = (Vec3::Y + away * 0.45) * tall;
            let dust = Ink {
                light: Vec3::new(0.40, 0.30, 0.19),
                cover: 0.7,
            };
            canvas.plane(
                Shape::Front,
                foot + up * 0.92,
                side,
                up,
                after,
                seed,
                dust.at(1.0 - after),
            );
            // The glow on the ground in front of the wall
            let slope = height(foot + away * 0.5) - height(foot - away * 0.5);
            let along = (away + Vec3::Y * slope) * 0.75;
            canvas.plane(
                Shape::Glow,
                foot + Vec3::Y * 0.1,
                side * 1.3,
                along,
                0.0,
                0.0,
                piece.ink.at(0.45 * (1.0 - after)),
            );
        }
        if front < radius {
            let at = piece.at;
            self.spray(5, |dice| {
                let away = dice.around();
                let mut from = at + away * front;
                from.y = height(from) + 0.15;
                Mote {
                    shape: Shape::Splinter,
                    at: from,
                    velocity: away * dice.range(1.0, 4.0) + Vec3::Y * dice.range(3.0, 7.0),
                    weight: 16.0,
                    lasts: dice.range(0.5, 0.9),
                    size: Vec2::new(0.06, 0.11) * dice.range(0.7, 1.7),
                    turn: dice.angle(),
                    spin: dice.range(-12.0, 12.0),
                    ink: dice.pick(&WOODS),
                    seed: dice.unit(),
                    floor: from.y - 0.1,
                    ..default()
                }
            });
            self.spray(1, |dice| {
                let away = dice.around();
                let mut from = at + away * front;
                from.y = height(from);
                Mote {
                    shape: Shape::Puff,
                    at: from,
                    velocity: away * 3.0,
                    drag: 3.0,
                    lasts: dice.range(0.25, 0.45),
                    size: Vec2::splat(dice.range(0.14, 0.24)),
                    grows: 1.6,
                    turn: dice.angle(),
                    ink: EARTH.at(0.6),
                    seed: dice.unit(),
                    floor: from.y,
                    ..default()
                }
            });
        }
    }

    /// Thorns come down slantwise, stick in the ground for a moment and throw up leaves.
    fn rain(&mut self, at: Vec3, radius: f32, delay: f32, seconds: f32, age: f32, realm: Option<&Realm>) {
        const FALL: f32 = 11.0;
        const SPEED: f32 = 34.0;
        /// Thorns per second and square metre.
        const DENSE: f32 = 1.9;
        // The first ones land when the first wave strikes.
        let begin = delay - FALL / SPEED;
        if age < begin || age > begin + seconds {
            return;
        }
        let height = ground(realm, at);
        let count = DENSE * PI * radius * radius / 60.0;
        let count = count as u32 + u32::from(self.dice.unit() < count.fract());
        self.spray(count, |dice| {
            let mut foot = at + dice.around() * radius * dice.unit().sqrt() * 0.97;
            foot.y = height(foot);
            let down = Vec3::new(0.22, -1.0, 0.1).normalize() + dice.ball() * 0.05;
            Mote {
                shape: Shape::Thorn,
                pose: Pose::Along(0.0),
                at: foot - down * FALL,
                velocity: down * SPEED,
                lasts: FALL / SPEED + dice.range(0.35, 0.8),
                size: Vec2::new(0.07, 0.42) * dice.range(0.8, 1.25),
                ink: Ink::solid(1.0, 1.0, 1.0),
                floor: foot.y + 0.02,
                ..default()
            }
        });
        self.spray(count, |dice| {
            let mut foot = at + dice.around() * radius * dice.unit().sqrt() * 0.97;
            foot.y = height(foot) + 0.1;
            let down = Vec3::new(0.22, -1.0, 0.1).normalize();
            Mote {
                shape: Shape::Streak,
                pose: Pose::Along(0.07),
                at: foot - down * FALL,
                velocity: down * SPEED,
                lasts: FALL / SPEED,
                size: Vec2::new(0.03, 0.1),
                ink: LIME,
                ..default()
            }
        });
        // Twenty times a second
        if self.dice.unit() < 20.0 / 60.0 {
            let mut foot = at + self.dice.around() * radius * self.dice.unit().sqrt();
            foot.y = height(foot);
            self.puffs(1, foot + Vec3::Y * 0.12, 0.7, 0.13, foot.y, EARTH.at(0.6));
            self.leaves(1, foot + Vec3::Y * 0.2, 0.7, 2.6, foot.y + 0.03);
            self.sparks(2, foot + Vec3::Y * 0.1, Vec3::Y, 4.0, LIME);
        }
    }

    /// A sphere of hexagons that grows until it breaks.
    fn pulse(piece: &Piece, radius: f32, speed: f32, canvas: &mut Canvas, realm: Option<&Realm>) {
        let front = (piece.age * speed).min(radius);
        let after = ((piece.age - radius / speed) / 0.4).clamp(0.0, 1.0);
        let size = Vec2::splat(front * (1.0 + 0.06 * after));
        let shine = piece.ink.at(1.0 - 0.6 * after);
        canvas.facing(
            Shape::Shell,
            piece.at,
            size,
            0.0,
            0.45 + 0.55 * after,
            piece.seed,
            shine,
        );
        let mut foot = piece.at;
        foot.y = ground(realm, piece.at - Vec3::Y * 0.9)(piece.at);
        floor(
            canvas,
            realm,
            Shape::Ring,
            foot,
            front * 1.12,
            0.0,
            0.3,
            piece.seed,
            piece.ink.at(1.0 - after),
        );
        floor(
            canvas,
            realm,
            Shape::Glow,
            foot,
            front,
            0.0,
            0.0,
            0.0,
            piece.ink.at(0.12 * (1.0 - after)),
        );
        // Lightning runs away from the feet, over the ground and through the air, and jumps thirty times a second.
        let mut dice = Dice::of(piece.seed, (piece.age * 30.0) as u32);
        for i in 0..7 {
            let turn = TAU * (i as f32 + piece.seed) / 7.0 + 0.5 * dice.unit();
            let away = Vec3::new(libm::cosf(turn), 0.0, libm::sinf(turn));
            let mut to = piece.at + away * front;
            to.y = foot.y + if i % 2 == 0 { 0.1 } else { 1.6 };
            let ink = if i % 3 == 0 { VIOLET } else { SHOCK };
            canvas.line(
                Shape::Lightning,
                foot + away * 0.5 + Vec3::Y * 0.15,
                to,
                0.4,
                0.0,
                dice.unit(),
                ink.at(0.9 * (1.0 - after)),
            );
        }
    }

    /// The water serpent winds its way along the line and bursts at the end.
    fn serpent(
        &mut self,
        piece: &Piece,
        length: f32,
        speed: f32,
        step: f32,
        canvas: &mut Canvas,
        realm: Option<&Realm>,
    ) {
        const PARTS: usize = 64;
        let height = ground(realm, piece.at);
        let side = Vec3::new(-piece.toward.z, 0.0, piece.toward.x);
        let head = piece.age * speed;
        // The place of the body so many metres after the start: it comes out of the ground, winds, and dives in again.
        let body = |far: f32| {
            // Not under the hero: it would hide him.
            let rise = smooth(0.7, 2.8, far) * (1.0 - smooth(length - 0.8, length + 1.4, far));
            let wave = libm::sinf(far * 1.15 + piece.seed * 6.0) * 0.62 * smooth(0.0, 2.5, far);
            let mut at = piece.at + piece.toward * far + side * wave;
            at.y = height(at) - 0.5 + rise * (1.25 + 0.28 * libm::sinf(far * 1.9 + 1.0));
            at
        };
        let part = SERPENT / PARTS as f32;
        let water = |cover: f32| Ink {
            cover,
            light: Vec3::ONE,
        };
        let way = |far: f32| (body(far + 0.15) - body(far - 0.15)).normalize_or(piece.toward);
        for i in 0..PARTS {
            let far = head - part * i as f32;
            if far < -0.4 || far > length + 1.2 {
                continue;
            }
            // Slim neck, strong middle, thin tail
            let along = i as f32 / PARTS as f32;
            let width = 0.46 * (0.66 + 0.34 * smooth(0.0, 0.18, along)) * (1.0 - 0.92 * smooth(0.42, 1.0, along));
            if width < 0.7 * part {
                // Thinner than their distance, slices would look like beads.
                break;
            }
            canvas.slice(
                Shape::Serpent,
                body(far),
                way(far),
                Vec2::splat(width),
                far,
                water(0.96),
            );
        }
        if head < length {
            let snout = body(head + 0.60);
            let size = Vec2::new(0.66, 0.86);
            canvas.slice(Shape::SerpentHead, snout, way(head + 0.45), size, 0.0, water(1.0));
            canvas.facing(Shape::Glow, snout, Vec2::splat(1.4), 0.0, 0.0, 0.0, piece.ink.at(0.22));
            // Spray at its flanks
            let (at, toward) = (body(head - 0.5), piece.toward);
            self.drops(
                3,
                at,
                toward + Vec3::Y * 0.4,
                5.0,
                Ink {
                    cover: 0.4,
                    ..WATER.at(0.6)
                },
            );
            if head + step * speed >= length {
                self.flow = 1.0;
                let end = body(length);
                self.floor(Shape::Ring, end.with_y(height(end)), [0.4, 3.2], 0.0, 0.6, WATER);
                self.drops(
                    34,
                    end,
                    Vec3::Y * 0.8,
                    8.0,
                    Ink {
                        cover: 0.4,
                        ..WATER.at(0.6)
                    },
                );
                self.puffs(6, end, 2.0, 0.24, height(end), FOAM);
            }
        }
    }
}

/// Length of the water serpent in metres.
const SERPENT: f32 = 8.0;

/// Draws light that stands upright behind a place on the ground.
pub(crate) fn upright(canvas: &mut Canvas, shape: Shape, foot: Vec3, size: Vec2, age: f32, seed: f32, ink: Ink) {
    let at = canvas.behind(foot, 0.9);
    let side = (at - canvas.eye).cross(Vec3::Y).normalize_or(Vec3::X);
    canvas.plane(
        shape,
        at + Vec3::Y * size.y,
        side * size.x,
        Vec3::Y * size.y,
        age,
        seed,
        ink,
    );
}

/// Draws something flat that follows the slope of the ground, turned by some radians.
#[expect(clippy::too_many_arguments, reason = "place and looks of a single sprite")]
pub(crate) fn floor(
    canvas: &mut Canvas,
    realm: Option<&Realm>,
    shape: Shape,
    at: Vec3,
    size: f32,
    turn: f32,
    age: f32,
    seed: f32,
    ink: Ink,
) {
    let height = ground(realm, at);
    let reach = (0.7 * size).max(0.3);
    let slope = |way: Vec3| (height(at + way * reach) - height(at - way * reach)) / (2.0 * reach);
    let (x, z) = (Vec3::new(1.0, slope(Vec3::X), 0.0), Vec3::new(0.0, slope(Vec3::Z), 1.0));
    let (sin, cos) = (libm::sinf(turn), libm::cosf(turn));
    let (right, up) = ((x * cos + z * sin) * size, (x * sin - z * cos) * size);
    canvas.plane(shape, at + Vec3::Y * 0.08, right, up, age, seed, ink);
}
