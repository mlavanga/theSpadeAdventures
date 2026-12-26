//! Whole fights of a scripted player against an ambush or the guards of an ancient seed, without an engine: how many of them does he win?
//! He has won when every enemy has fallen.
//!
//! Plan 5.6 asks for at least 95 % on Facile, 70 to 90 % on Medio and 40 to 70 % on Difficile. The enemies are the real ones: brains, shots
//! and director of this crate. The hero has the weapons, powers and rules of the game, and what `ts_combat`, `ts_powers` and `ts_player` do
//! with them is repeated here in short. The [`Player`] strikes two thirds of the time, uses his powers when they make sense, dodges 60 % of
//! the blows that are announced, and has the level that belongs to his part of the adventure.
//!
//! Whoever changes the data gets the table of all heroes and weapons with
//! `cargo test -p ts_ai --test balance -- --ignored --nocapture`, and with other numbers for one difficulty with
//! `ONLY=Medio LIFE=1.2 DAMAGE=1.1` before it: see [`tried`]. `GUARDS=2` puts so many at every seed, `MIGHT=1.1` makes the blows of all
//! weapons stronger than in `weapons.ron`, and `COUNT=200` lets him fight more often for each number.

use std::f32::consts::{PI, TAU};

use glam::{Vec3, vec3};
use ts_ai::{
    Brain, Comes, Director, Field, Form as Way, Landing, Moment, Mood, Neighbour, Plan, Scene, Shot, Turns, encounters,
    species,
};
use ts_arsenal::{Blow, Form, Push, Spell, faces, flat as level, power, steer, weapon};
use ts_collision::{Capsule, Mover, Nearby, STEP_SECONDS, Shape, Solids, graze};
use ts_core::{Difficulty, EnemyKind, Family, HeroId, Rng};
use ts_rules::{Origin, Trial, trial};

/// `ts_contracts::Act::LANDS`: share of a deed at which a blow lands and a power breaks loose.
const LANDS: f32 = ts_ai::LANDS;
/// From `assets/data/hero.ron`: running, and the dodge.
const RUN: f32 = 6.0;
const BUSY: f32 = 0.35;
const DODGE: (f32, f32) = (4.0, 0.42);
const UNTOUCHABLE: f32 = 0.35;
const REST: f32 = 0.2;
const STRETCH: f32 = 0.9;
/// From `ts_enemies`: how long a hard blow makes an enemy stagger, and the share of a push that is left after a second.
const STAGGERS: f32 = 0.45;
const PUSH_LEFT: f32 = 0.004;
/// Nobody fights for longer.
const LONGEST: f32 = 150.0;

fn flat(way: Vec3) -> Vec3 {
    way.with_y(0.0)
}

fn heading(yaw: f32) -> Vec3 {
    vec3(-libm::sinf(yaw), 0.0, -libm::cosf(yaw))
}

/// `ts_contracts::Conditions`: seconds that are left.
#[derive(Clone, Copy, Default)]
struct Conditions {
    stunned: f32,
    slowed: f32,
    exposed: f32,
    guarded: f32,
    untouchable: f32,
    distracted: f32,
    healing: f32,
}

impl Conditions {
    fn pass(&mut self) {
        for left in [
            &mut self.stunned,
            &mut self.slowed,
            &mut self.exposed,
            &mut self.guarded,
            &mut self.untouchable,
            &mut self.distracted,
            &mut self.healing,
        ] {
            *left = (*left - STEP_SECONDS).max(0.0);
        }
    }

    fn pace(&self) -> f32 {
        match (self.stunned > 0.0, self.slowed > 0.0) {
            (true, _) => 0.0,
            (_, true) => 0.5,
            _ => 1.0,
        }
    }
}

struct Foe {
    kind: EnemyKind,
    id: u32,
    brain: Brain,
    body: Mover,
    yaw: f32,
    life: f32,
    full: f32,
    push: Vec3,
    now: Conditions,
    plan: Plan,
    /// The player has made up his mind about this blow.
    is_noticed: bool,
}

/// Something that an enemy has thrown.
struct Missile {
    shot: Shot,
    kind: EnemyKind,
    attack: u8,
    /// The player will dodge it.
    is_dodged: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    Draw,
    Strike { number: u8, charge: f32, has_landed: bool },
    Cast { slot: usize, is_loose: bool },
    Dodge,
    Stagger,
}

struct Doing {
    what: What,
    seconds: f32,
    lasts: f32,
}

/// An arrow, a bolt or a ball of water.
struct Bolt {
    at: Vec3,
    velocity: Vec3,
    left: f32,
    blow: Blow,
    charge: f32,
    target: Option<u32>,
    hurt: Vec<u32>,
}

/// A power that goes on for a while.
struct Running {
    spell: Spell,
    at: Vec3,
    way: Vec3,
    seconds: f32,
    count: u32,
    struck: Vec<u32>,
    /// Those who are exposed in the next step.
    marked: Vec<u32>,
}

struct Hero {
    id: HeroId,
    held: usize,
    level: u32,
    body: Mover,
    forward: Vec3,
    life: f32,
    full: f32,
    energy: f32,
    recharge: [f32; 2],
    now: Conditions,
    healing_rate: f32,
    is_eager: bool,
    doing: Option<Doing>,
    rush: Option<(Vec3, f32)>,
    /// Until the next dodge.
    rest: f32,
    shove: Vec3,
    next: u8,
    grace: f32,
    steady: f32,
    peace: f32,
}

/// What the player wants in this step.
#[derive(Default)]
struct Wish {
    go: Vec3,
    strikes: bool,
    dodge: Option<Vec3>,
    cast: Option<usize>,
}

struct Fight {
    solids: Solids,
    nearby: Nearby,
    field: Field,
    turns: Turns,
    difficulty: Difficulty,
    trial: Trial,
    hero: Hero,
    foes: Vec<Foe>,
    missiles: Vec<Missile>,
    bolts: Vec<Bolt>,
    spells: Vec<Running>,
    rng: Rng,
    /// The player presses the key for the next blow after so many seconds.
    lazy: f32,
    /// Whom he aims at.
    aims: Option<u32>,
    player: Player,
    /// Life that all blows together have cost.
    taken: f32,
    /// Factor for the blows of his weapons, for trying something out.
    might: f32,
    /// How often the enemies have struck with each of their attacks, and how often one of them stood open.
    used: [u32; 4],
    openings: u32,
}

/// How well somebody plays.
#[derive(Clone, Copy)]
struct Player {
    /// Share of the announced blows that he dodges.
    dodges: f32,
    /// Longest time that he loses between two of his blows, as a share of the blow.
    slow: f32,
    /// How often in a second he thinks of his powers.
    casts: f32,
}

/// Somebody who knows the game, as plan 5.6 has it, and somebody who plays such a game for the first time.
const USUAL: Player = Player {
    dodges: 0.6,
    slow: 1.0,
    casts: 0.5,
};
const NEW: Player = Player {
    dodges: 0.25,
    slow: 2.0,
    casts: 0.25,
};
/// Somebody who has not found out yet that there is more than one key: he runs up to the nearest one and strikes.
const STRIKER: Player = Player {
    dodges: 0.0,
    slow: 2.0,
    casts: 0.0,
};

/// A number from the environment, for trying something out without a change of the data.
fn number(name: &str) -> Option<f32> {
    std::env::var(name).ok()?.parse().ok()
}

/// The rules of a difficulty with the numbers that are being tried out.
fn tried(difficulty: Difficulty) -> Trial {
    let data = trial(difficulty);
    let or = |name: &str, usual: f32| number(name).unwrap_or(usual);
    Trial {
        enemy_life: or("LIFE", data.enemy_life),
        enemy_damage: or("DAMAGE", data.enemy_damage),
        group: (
            or("FEW", data.group.0 as f32) as u32,
            or("MANY", data.group.1 as f32) as u32,
        ),
        warning: or("WARNING", data.warning),
        cooldown: or("COOLDOWN", data.cooldown),
        attackers: or("ATTACKERS", data.attackers as f32) as usize,
        apart: or("APART", data.apart),
        foresight: or("FORESIGHT", data.foresight),
        growth: or("GROWTH", data.growth),
        ..*data
    }
}

/// How a fight ended.
#[derive(Clone, Copy, Default)]
struct End {
    won: f32,
    /// Share of the life that is left, and seconds.
    left: f32,
    seconds: f32,
}

/// Those who come in an ambush.
const KINDS: [EnemyKind; 3] = [
    EnemyKind::RagnoTessitore,
    EnemyKind::DroneSegatore,
    EnemyKind::TrollDiFango,
];

/// Whom the hero has to do with.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Against {
    /// Those whom the director sends.
    Ambush,
    /// Those who guard this ancient seed.
    Guards(usize),
    /// One of these alone.
    Duel(EnemyKind),
}

impl Against {
    fn draw(self, difficulty: Difficulty, trial: &Trial, seed: u64) -> Vec<EnemyKind> {
        match self {
            Self::Ambush => {
                let moment = Moment {
                    trial,
                    hero: Vec3::ZERO,
                    level: 1,
                    altars: &[],
                    homes: [None; 3],
                    ready: &KINDS,
                    wanted: None,
                    enemies: 0,
                    is_fighting: false,
                };
                let mut director = Director::new(seed);
                (0..).find_map(|_| director.step(1.0, &moment)).unwrap_or_default()
            }
            Self::Guards(place) => {
                let mut rng = Rng::new(seed, "guards");
                let guards = encounters().guards.iter().filter(|guard| guard.seed == place);
                guards
                    .flat_map(|guard| {
                        let count =
                            number("GUARDS").map_or_else(|| guard.draw(difficulty, &mut rng), |count| count as u32);
                        vec![guard.kind; count as usize]
                    })
                    .collect()
            }
            Self::Duel(kind) => vec![kind],
        }
    }
}

impl Fight {
    fn new(
        (id, held): (HeroId, usize),
        level: u32,
        difficulty: Difficulty,
        player: Player,
        against: Against,
        seed: u64,
    ) -> Self {
        let mut rng = Rng::new(seed, "balance");
        // Trunks as in the forest, but none right beside the hero.
        let trunks = (0..70)
            .map(|_| (rng.heading() * rng.range(5.0, 45.0), rng.range(0.4, 1.0)))
            .map(|(at, radius)| Capsule::new(at - Vec3::Y * 2.0, at + Vec3::Y * 30.0, radius));
        let solids = Solids::new(140.0, 71, |_, _| 0.0, trunks.collect(), Vec::new());
        let trial = tried(difficulty);
        let full = ts_rules::full_life(id, level);
        let mut fight = Self {
            solids,
            nearby: Nearby::default(),
            field: Field::default(),
            turns: Turns::default(),
            difficulty,
            trial,
            hero: Hero {
                id,
                held,
                level,
                body: Mover::at(Shape::HERO, Vec3::Y * 0.02),
                forward: Vec3::NEG_Z,
                life: full,
                full,
                energy: ts_rules::full_energy(id, level),
                recharge: [0.0; 2],
                now: Conditions::default(),
                healing_rate: 0.0,
                is_eager: false,
                doing: None,
                rush: None,
                rest: 0.0,
                shove: Vec3::ZERO,
                next: 0,
                grace: 0.0,
                steady: 0.0,
                peace: 0.0,
            },
            foes: Vec::new(),
            missiles: Vec::new(),
            bolts: Vec::new(),
            spells: Vec::new(),
            rng,
            // First he has to find out where they come from.
            lazy: 1.5,
            aims: None,
            player,
            taken: 0.0,
            might: number("MIGHT").unwrap_or(1.0),
            used: [0; 4],
            openings: 0,
        };
        let group = against.draw(difficulty, &trial, seed);
        // They come out of one hiding place.
        let center = fight.rng.heading() * fight.rng.range(17.0, 30.0);
        for (id, kind) in group.into_iter().enumerate() {
            let body = species(kind);
            let place = loop {
                let mut place = center + fight.rng.heading() * fight.rng.range(0.0, 4.5);
                if let Comes::Rises { ring, .. } = body.comes {
                    // Out of the ground, right before him.
                    place = place.normalize() * fight.rng.range(ring.0, ring.1);
                }
                if fight.field.is_free(&fight.solids, place, body.radius) {
                    break place;
                }
            };
            let mut brain = Brain::new(kind, id as u32, seed, None);
            brain.alarm(Vec3::ZERO);
            let full = (body.life * trial.enemy_life * trial.strength(level)).round();
            fight.foes.push(Foe {
                kind,
                id: id as u32,
                brain,
                body: Mover::at(body.shape(), place + Vec3::Y * if body.flies() { 1.4 } else { 0.05 }),
                yaw: 0.0,
                life: full,
                full,
                push: Vec3::ZERO,
                now: Conditions::default(),
                plan: Plan::default(),
                is_noticed: false,
            });
        }
        fight
    }

    fn play(mut self) -> End {
        let mut seconds = 0.0;
        while seconds < LONGEST && self.hero.life > 0.0 && !self.foes.is_empty() {
            self.step();
            seconds += STEP_SECONDS;
        }
        End {
            // Whoever only gets away until the time is over has not won.
            won: f32::from(u8::from(self.hero.life > 0.0 && self.foes.is_empty())),
            left: self.hero.life / self.hero.full,
            seconds,
        }
    }

    fn step(&mut self) {
        self.aim();
        let wish = self.decide();
        self.think();
        self.move_hero(&wish);
        self.move_foes();
        self.act(&wish);
        self.foes_strike();
        self.fly();
        self.cast();
        self.pass_time();
        let turns = &mut self.turns;
        self.foes.retain(|foe| {
            if foe.life <= 0.0 {
                turns.give_back(foe.id);
            }
            foe.life > 0.0
        });
    }

    // ---- The player ----

    /// Free space between the middle of the hero and the skin of an enemy.
    fn gap(&self, foe: &Foe) -> f32 {
        self.hero.body.center().distance(foe.body.center()) - foe.body.shape.radius
    }

    /// The enemy that he aims at.
    fn target(&self) -> Option<&Foe> {
        self.foes.iter().find(|foe| Some(foe.id) == self.aims)
    }

    /// The nearest one, but another one has to be clearly nearer to take over: `aim` in assets/data/rules.ron. It takes the player a
    /// moment to find the next one, as they come from all sides.
    fn aim(&mut self) {
        let old = self.target().map(|foe| (foe.id, self.gap(foe)));
        let near = self.foes.iter().min_by(|a, b| self.gap(a).total_cmp(&self.gap(b)));
        let near = near.map(|foe| (foe.id, self.gap(foe)));
        let is_kept = matches!((old, near), (Some(old), Some(near)) if old.1 <= near.1 * ts_rules::aim().stick);
        if !is_kept {
            self.aims = near.map(|near| near.0);
            self.lazy = self.lazy.max(self.rng.range(0.2, 0.6));
        }
    }

    fn decide(&mut self) -> Wish {
        let mut wish = Wish::default();
        let me = self.hero.body.feet;
        // Blows that are announced.
        let mut danger = None;
        for foe in &mut self.foes {
            let reach = match foe.brain.mood() {
                Mood::Windup(index) | Mood::Strike(index) => species(foe.kind).attacks[usize::from(index)].reach.1,
                _ => {
                    foe.is_noticed = false;
                    continue;
                }
            };
            if let Some((Mood::Strike(index), _)) = foe.plan.begins
                && !foe.is_noticed
                && !matches!(species(foe.kind).attacks[usize::from(index)].form, Way::Throw { .. })
            {
                foe.is_noticed = true;
                if flat(foe.body.feet - me).length() < reach + 1.5 && self.rng.chance(self.player.dodges) {
                    danger = Some(foe.body.feet);
                }
            }
        }
        for missile in &self.missiles {
            let way = self.hero.body.center() - missile.shot.at;
            let left = way.length() / missile.shot.velocity.length().max(1.0);
            if missile.is_dodged && left < 0.28 && missile.shot.velocity.dot(way) > 0.0 {
                danger = Some(missile.shot.at);
            }
        }
        if let Some(from) = danger {
            let away = level(me - from);
            let side = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            wish.dodge = Some(level(away.cross(Vec3::Y) * side + away * 0.4));
        }
        let Some(target) = self.target() else { return wish };
        let (gap, way) = (self.gap(target), level(target.body.feet - me));
        let held = weapon(self.hero.id.weapons()[self.hero.held]);
        wish.strikes = gap <= held.sight() && self.lazy <= 0.0;
        wish.go = if held.is_ranged() {
            // Keeps them at a distance as far as it goes.
            if gap < 5.0 { -way } else { Vec3::ZERO }
        } else if gap > 1.0 {
            way
        } else {
            Vec3::ZERO
        };
        // Nobody finds the key in the first moment.
        if self.rng.chance(self.player.casts * STEP_SECONDS) {
            wish.cast = (0..2).find(|slot| self.is_worth(*slot));
        }
        wish
    }

    /// Whether a player would use this power now.
    fn is_worth(&self, slot: usize) -> bool {
        let power = power(self.hero.id.powers()[slot]);
        if self.hero.energy < power.energy || self.hero.recharge[slot] > 0.0 {
            return false;
        }
        let near = |far: f32| self.foes.iter().filter(|foe| self.gap(foe) < far).count();
        let life = self.hero.life / self.hero.full;
        match power.form {
            Spell::Rain { sight, .. } => near(sight.min(18.0)) > 0,
            Spell::Leap { .. } => near(4.0) > 1 || (near(4.0) > 0 && life < 0.5),
            Spell::Wave { radius, .. } => near(radius - 1.5) > 0,
            Spell::Armour { .. } => life < 0.75 && near(8.0) > 0,
            Spell::Tide { share, .. } => life < 0.95 - share,
            Spell::Surge { length, .. } => near(length - 5.0) > 0,
            Spell::Pulse { radius, .. } => near(radius - 1.5) > 0,
            Spell::Swarm { radius, .. } => near(radius) > 0,
        }
    }

    // ---- The hero ----

    fn move_hero(&mut self, wish: &Wish) {
        let hero = &mut self.hero;
        hero.rest -= STEP_SECONDS;
        hero.shove -= hero.shove.clamp_length_max(20.0 * STEP_SECONDS);
        if let Some(way) = wish.dodge
            && hero.now.stunned <= 0.0
            && hero.rest <= 0.0
            && hero.rush.is_none()
            && hero.body.ground.is_some()
            && !matches!(&hero.doing, Some(doing) if doing.what == What::Stagger)
        {
            hero.rush = Some((way * DODGE.0 / DODGE.1, DODGE.1));
            hero.rest = DODGE.1 + REST;
            hero.now.untouchable = hero.now.untouchable.max(UNTOUCHABLE);
            hero.doing = Some(Doing {
                what: What::Dodge,
                seconds: 0.0,
                lasts: DODGE.1,
            });
        }
        let is_busy = matches!(&hero.doing, Some(doing) if !matches!(doing.what, What::Dodge));
        let go = match &mut hero.rush {
            Some((way, left)) => {
                *left -= STEP_SECONDS;
                let way = *way;
                if *left <= 0.0 {
                    hero.rush = None;
                }
                way
            }
            None => wish.go * RUN * hero.now.pace() * if is_busy { BUSY } else { 1.0 },
        };
        hero.body.walk(&self.solids, &mut self.nearby, go + hero.shove);
        if go != Vec3::ZERO && !is_busy {
            hero.forward = level(go);
        }
    }

    /// Weapons and powers: what begins and what lands.
    fn act(&mut self, wish: &Wish) {
        self.lazy -= STEP_SECONDS;
        self.hero.grace -= STEP_SECONDS;
        let target = self.target().map(|foe| {
            (
                foe.id,
                foe.body.feet,
                foe.body.center(),
                foe.body.velocity,
                self.gap(foe),
            )
        });
        if self.hero.now.stunned > 0.0 {
            self.hero.doing = None;
            return;
        }
        let held = weapon(self.hero.id.weapons()[self.hero.held]);
        let mut lands = None;
        let mut breaks_loose = None;
        if let Some(doing) = &mut self.hero.doing {
            doing.seconds += STEP_SECONDS;
            let share = doing.seconds / doing.lasts;
            match &mut doing.what {
                What::Strike {
                    number,
                    charge,
                    has_landed,
                } if share >= LANDS && !*has_landed => {
                    *has_landed = true;
                    lands = Some((*number, *charge));
                }
                What::Cast { slot, is_loose } if share >= LANDS && !*is_loose => {
                    *is_loose = true;
                    breaks_loose = Some(*slot);
                }
                _ => {}
            }
            let is_draw = doing.what == What::Draw;
            if is_draw && let Some(charge) = held.charge {
                // Close enemies get quick arrows, the others get one with full force.
                let is_far = target.is_some_and(|(.., gap)| gap > 7.0);
                if !is_far || doing.seconds >= charge.seconds {
                    let share = charge.share(doing.seconds);
                    self.strike(0, share, target.map(|target| (target.2, target.4)));
                }
            } else if share >= 1.0 {
                if matches!(doing.what, What::Strike { .. }) {
                    self.lazy = doing.lasts * self.rng.range(0.0, self.player.slow);
                }
                self.hero.doing = None;
            }
        }
        if let Some((number, charge)) = lands {
            self.land(number, charge);
        }
        if let Some(slot) = breaks_loose {
            self.release(slot);
        }
        if let Some(slot) = wish.cast {
            let gives_way = match &self.hero.doing {
                None => true,
                Some(doing) => match doing.what {
                    What::Draw => true,
                    What::Strike { has_landed, .. } => has_landed,
                    _ => false,
                },
            };
            if gives_way {
                self.hero.doing = Some(Doing {
                    what: What::Cast { slot, is_loose: false },
                    seconds: 0.0,
                    lasts: power(self.hero.id.powers()[slot]).seconds,
                });
            }
        }
        if wish.strikes && self.hero.doing.is_none() {
            let number = if self.hero.grace > 0.0 { self.hero.next } else { 0 };
            if held.charge.is_some() {
                self.hero.doing = Some(Doing {
                    what: What::Draw,
                    seconds: 0.0,
                    lasts: f32::INFINITY,
                });
            } else {
                self.strike(number, 0.0, target.map(|target| (target.2, target.4)));
            }
        }
    }

    /// Begins a blow, with a step towards the target if it is a little too far away.
    fn strike(&mut self, number: u8, charge: f32, target: Option<(Vec3, f32)>) {
        let held = weapon(self.hero.id.weapons()[self.hero.held]);
        let blow = held.blow(number);
        self.hero.doing = Some(Doing {
            what: What::Strike {
                number,
                charge,
                has_landed: false,
            },
            seconds: 0.0,
            lasts: blow.seconds,
        });
        self.hero.next = (number + 1) % held.blows.len() as u8;
        self.hero.grace = blow.seconds + held.grace;
        let Some((center, gap)) = target else { return };
        let to = level(center - self.hero.body.center());
        self.hero.forward = to;
        if let Form::Swing { reach, .. } | Form::Chain { reach, .. } = blow.form {
            let missing = gap - 0.6 * reach;
            if missing > 0.15 && gap <= reach + held.lunge && self.hero.rush.is_none() {
                let seconds = (blow.seconds * LANDS).min(0.2);
                self.hero.rush = Some((to * missing.min(held.lunge) / seconds, seconds));
            }
        }
    }

    fn land(&mut self, number: u8, charge: f32) {
        let held = weapon(self.hero.id.weapons()[self.hero.held]);
        let mut blow = held.charged(number, charge);
        blow.damage *= self.might;
        let middle = self.hero.body.center();
        let target = self
            .target()
            .map(|foe| (foe.id, foe.body.center(), foe.body.velocity, self.gap(foe)));
        let Push(away, up) = blow.push;
        let near = |fight: &Self, reach: f32, arc: f32| -> Vec<u32> {
            let ahead = target
                .filter(|target| target.3 <= reach + 0.5)
                .map(|target| level(target.1 - middle));
            let facing = ahead.unwrap_or(fight.hero.forward);
            let feet = fight.hero.body.feet;
            let reaches = |foe: &&Foe| {
                let is_level = foe.body.feet.y <= feet.y + Shape::HERO.height + STRETCH
                    && foe.body.feet.y + foe.body.shape.height >= feet.y - STRETCH;
                let to = foe.body.center() - middle;
                is_level && flat(to).length() - foe.body.shape.radius <= reach && faces(facing, to, arc)
            };
            fight.foes.iter().filter(reaches).map(|foe| foe.id).collect()
        };
        match blow.form {
            Form::Swing { reach, arc } => {
                let hit = near(self, reach, arc);
                self.wound(&hit, blow.damage, |to| to * away + Vec3::Y * up, middle, blow.stun);
            }
            Form::Chain {
                reach,
                arc,
                jump,
                share,
            } => {
                let hit = near(self, reach, arc);
                let first = target.map(|target| target.0).filter(|target| hit.contains(target));
                let Some(first) = first.or(hit.first().copied()) else {
                    return;
                };
                self.wound(&[first], blow.damage, |to| to * away, middle, blow.stun);
                let Some(from) = self
                    .foes
                    .iter()
                    .find(|foe| foe.id == first)
                    .map(|foe| foe.body.center())
                else {
                    return;
                };
                let next = self
                    .foes
                    .iter()
                    .filter(|foe| foe.id != first && foe.life > 0.0)
                    .map(|foe| (foe.id, foe.body.center().distance(from)))
                    .filter(|(_, apart)| *apart <= jump)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((second, _)) = next {
                    self.wound(&[second], blow.damage * share, |to| to * away, middle, blow.stun);
                }
            }
            Form::Shot { speed, range, .. } => {
                let from = self.hero.body.feet + Vec3::Y * 1.4 + self.hero.forward * 0.55;
                let aim = target.map_or(self.hero.forward, |(_, center, velocity, _)| {
                    let to = center - from;
                    to + velocity * (to.length() / speed)
                });
                self.bolts.push(Bolt {
                    at: from,
                    velocity: aim.normalize_or(self.hero.forward) * speed,
                    left: range,
                    blow,
                    charge,
                    target: target.map(|target| target.0),
                    hurt: Vec::new(),
                });
            }
        }
    }

    /// A blow of the hero hits these enemies. `push` makes a velocity of the direction in which each stands from `from`.
    fn wound(&mut self, hit: &[u32], damage: f32, push: impl Fn(Vec3) -> Vec3, from: Vec3, stun: f32) {
        let is_eager = self.hero.is_eager && damage > 0.0 && !hit.is_empty();
        let mut alarmed = false;
        for foe in self
            .foes
            .iter_mut()
            .filter(|foe| hit.contains(&foe.id) && foe.life > 0.0)
        {
            let is_exposed = foe.now.exposed > 0.0;
            let blow = ts_rules::Blow {
                origin: Origin::Hero { level: self.hero.level },
                damage,
                is_critical: damage > 0.0 && (self.rng.chance(ts_rules::critical_chance()) || is_eager),
                is_exposed,
                is_guarded: foe.brain.is_guarded() && !is_exposed,
            };
            let lost = ts_rules::lost_life(&blow, self.difficulty).min(foe.life);
            foe.life -= lost;
            if !blow.is_guarded {
                foe.now.stunned = foe.now.stunned.max(ts_rules::felt_stun(foe.kind, stun));
            }
            let species = species(foe.kind);
            foe.push += push(level(foe.body.center() - from)) * species.weight;
            if lost > 0.0 && lost >= species.poise * self.trial.strength(self.hero.level) {
                foe.brain.stagger(STAGGERS, &mut self.turns);
            } else if lost > 0.0 {
                foe.brain.flinch();
            }
            alarmed = true;
        }
        if alarmed {
            self.hero.peace = 0.0;
            let feet = self.hero.body.feet;
            self.foes.iter_mut().for_each(|foe| foe.brain.alarm(feet));
        }
        if is_eager {
            self.hero.is_eager = false;
        }
    }

    /// A blow of an enemy hits the hero. Returns whether he feels it: he may roll through it.
    fn suffer(&mut self, damage: f32, push: Vec3, stun: f32, slow: f32) -> bool {
        let hero = &mut self.hero;
        if hero.life <= 0.0 || hero.now.untouchable > 0.0 {
            return false;
        }
        let is_guarded = hero.now.guarded > 0.0;
        let blow = ts_rules::Blow {
            origin: Origin::Enemy,
            damage,
            is_critical: false,
            is_exposed: hero.now.exposed > 0.0,
            is_guarded,
        };
        let factor = self.trial.enemy_damage / trial(self.difficulty).enemy_damage * self.trial.strength(hero.level);
        let lost = (ts_rules::lost_life(&blow, self.difficulty) * factor).min(hero.life);
        hero.life -= lost;
        self.taken += lost;
        hero.peace = 0.0;
        hero.now.slowed = hero.now.slowed.max(slow);
        if !is_guarded {
            hero.now.stunned = hero.now.stunned.max(stun);
            if stun > 0.0 || (!ts_rules::shakes_off(lost / hero.full) && hero.steady <= 0.0) {
                hero.doing = Some(Doing {
                    what: What::Stagger,
                    seconds: 0.0,
                    lasts: stun.max(0.35),
                });
                hero.steady = ts_rules::steady_after_stagger();
            }
        }
        if push.y > 3.0 && hero.body.ground.is_some() {
            hero.body.launch(push);
        } else {
            hero.shove += flat(push);
        }
        true
    }

    /// Bolts of the hero and missiles of the enemies on their way.
    fn fly(&mut self) {
        let mut bolts = std::mem::take(&mut self.bolts);
        bolts.retain_mut(|bolt| {
            let Form::Shot {
                steer: turn,
                splash,
                pull,
                ..
            } = bolt.blow.form
            else {
                return false;
            };
            let target = self
                .foes
                .iter()
                .find(|foe| Some(foe.id) == bolt.target && foe.life > 0.0);
            match target
                .map(|foe| foe.body.center() - bolt.at)
                .filter(|to| to.dot(bolt.velocity) > 0.0)
            {
                Some(to) => bolt.velocity = steer(bolt.velocity, to, turn * STEP_SECONDS),
                None => bolt.target = None,
            }
            let path = bolt.velocity * STEP_SECONDS;
            let free = self
                .solids
                .cast(&mut self.nearby, bolt.at, path, 0.05)
                .map_or(1.0, |hit| hit.time);
            let met = self
                .foes
                .iter()
                .filter(|foe| foe.life > 0.0 && !bolt.hurt.contains(&foe.id))
                .filter_map(|foe| {
                    let share = graze(foe.body.core(), foe.body.shape.radius + 0.2, bolt.at, path)?;
                    Some((foe.id, share, foe.body.shape.height))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((id, share, height)) = met.filter(|met| met.1 <= free) {
                let at = bolt.at + path * share;
                let Push(away, up) = bolt.blow.push;
                let along = level(bolt.velocity);
                let is_caught = pull > 0.0 && !ts_rules::is_heavy(height);
                let push = move |_: Vec3| {
                    if is_caught {
                        -along * 9.0
                    } else {
                        along * away + Vec3::Y * up
                    }
                };
                self.wound(&[id], bolt.blow.damage, push, at, bolt.blow.stun);
                if let Some(splash) = splash {
                    let near: Vec<u32> = self
                        .foes
                        .iter()
                        .filter(|foe| {
                            foe.id != id && foe.body.center().distance(at) <= splash.radius + foe.body.shape.radius
                        })
                        .map(|foe| foe.id)
                        .collect();
                    self.wound(
                        &near,
                        bolt.blow.damage * splash.share,
                        |to| to * away,
                        at,
                        bolt.blow.stun,
                    );
                }
                bolt.hurt.push(id);
                bolt.at += path;
                return bolt.charge >= 1.0 && bolt.hurt.len() < 4;
            }
            bolt.at += path;
            bolt.left -= path.length();
            free >= 1.0 && bolt.left > 0.0
        });
        self.bolts = bolts;

        let mut missiles = std::mem::take(&mut self.missiles);
        missiles.retain_mut(|missile| {
            let Some(landing) = missile.shot.step(&self.solids, &mut self.nearby, Some(&self.hero.body)) else {
                return true;
            };
            let attack = &species(missile.kind).attacks[usize::from(missile.attack)];
            let Way::Throw { splash, .. } = attack.form else {
                return false;
            };
            let way = self.hero.body.center() - missile.shot.at;
            let (force, along) = if landing == Landing::Prey {
                (1.0, missile.shot.velocity)
            } else {
                let share = way.length() / (splash + Shape::HERO.radius);
                (if share < 1.0 { 1.0 - 0.5 * share } else { 0.0 }, way)
            };
            if force > 0.0 {
                let push = (level(along) + Vec3::Y * 0.3) * attack.push * force;
                self.suffer(attack.damage * force, push, attack.stun, attack.slow);
            }
            false
        });
        self.missiles = missiles;
    }

    // ---- Powers ----

    fn release(&mut self, slot: usize) {
        let power = power(self.hero.id.powers()[slot]);
        self.hero.energy -= power.energy;
        self.hero.recharge[slot] = power.recharge;
        let feet = self.hero.body.feet;
        let target = self.target().map(|foe| foe.body.feet);
        let way = target.map_or(self.hero.forward, |target| level(target - feet));
        let mut at = feet;
        match power.form {
            Spell::Rain { sight, ahead, .. } => {
                let near = target.filter(|target| target.distance(feet) <= sight);
                at = near.unwrap_or(feet + way * ahead).with_y(0.0);
            }
            Spell::Leap { length, seconds } => {
                // Out of the crowd: where the fewest enemies are.
                let crowd = |way: Vec3| {
                    let near = |foe: &Foe| 1.0 / (1.0 + flat(foe.body.feet - feet - way * length).length());
                    self.foes.iter().map(near).sum::<f32>()
                };
                let ways = (0..8).map(|i| heading(TAU * i as f32 / 8.0));
                let best = ways.min_by(|a, b| crowd(*a).total_cmp(&crowd(*b))).unwrap_or(way);
                self.hero.rush = Some((best * length / seconds, seconds));
                self.hero.now.untouchable = self.hero.now.untouchable.max(seconds);
                self.hero.is_eager = true;
            }
            Spell::Armour { seconds, .. } => self.hero.now.guarded = seconds,
            Spell::Tide { share, seconds } => {
                self.hero.now = Conditions {
                    healing: seconds,
                    ..Conditions::default()
                };
                self.hero.healing_rate = share / seconds;
            }
            Spell::Pulse { .. } => at = self.hero.body.center(),
            _ => {}
        }
        self.spells.push(Running {
            spell: power.form,
            at,
            way,
            seconds: 0.0,
            count: 0,
            struck: Vec::new(),
            marked: Vec::new(),
        });
    }

    fn cast(&mut self) {
        let mut spells = std::mem::take(&mut self.spells);
        spells.retain_mut(|running| {
            running.seconds += STEP_SECONDS;
            self.go_on(running)
        });
        self.spells = spells;
    }

    /// One step of a power, as in `ts_powers`. Says whether it goes on.
    fn go_on(&mut self, running: &mut Running) -> bool {
        let gap = |foe: &Foe, from: Vec3| flat(foe.body.feet - from).length() - foe.body.shape.radius;
        let at = running.at;
        match running.spell {
            Spell::Rain {
                radius,
                delay,
                seconds,
                waves,
                damage,
                slowed,
                ..
            } => {
                let every = seconds / waves.saturating_sub(1).max(1) as f32;
                if running.seconds < delay + running.count as f32 * every {
                    return true;
                }
                running.count += 1;
                let hit: Vec<u32> = self
                    .foes
                    .iter_mut()
                    .filter(|foe| gap(foe, at) <= radius)
                    .map(|foe| {
                        foe.now.slowed = foe.now.slowed.max(slowed);
                        foe.id
                    })
                    .collect();
                self.wound(&hit, damage, |_| Vec3::ZERO, at, 0.0);
                running.count < waves
            }
            Spell::Leap { .. } | Spell::Tide { .. } => false,
            Spell::Wave {
                radius,
                height,
                speed,
                damage,
                push: Push(away, up),
                stun,
            } => {
                let front = running.seconds * speed;
                let hit = self.front(running, |foe| {
                    gap(foe, at) <= front.min(radius) && foe.body.feet.y <= height
                });
                self.wound(&hit, damage, |to| to * away + Vec3::Y * up, at, stun);
                front < radius
            }
            Spell::Armour {
                seconds,
                radius,
                every,
                pull,
            } => {
                if running.seconds >= running.count as f32 * every {
                    running.count += 1;
                    let feet = self.hero.body.feet;
                    for foe in &mut self.foes {
                        let gap = gap(foe, feet);
                        let speed = (gap - 1.2).clamp(0.0, 1.0) * pull;
                        if gap <= radius && speed > 0.0 && !ts_rules::is_heavy(foe.body.shape.height) {
                            let push = level(feet - foe.body.feet) * speed + Vec3::Y * 1.5;
                            foe.push += push * species(foe.kind).weight;
                        }
                    }
                }
                running.seconds < seconds
            }
            Spell::Surge {
                length,
                width,
                speed,
                damage,
                push: Push(away, up),
            } => {
                let front = (running.seconds * speed).min(length);
                let way = running.way;
                let hit = self.front(running, |foe| {
                    let to = foe.body.feet - at;
                    let along = to.dot(way);
                    let aside = flat(to - way * along).length() - foe.body.shape.radius;
                    (-0.5..=front + foe.body.shape.radius).contains(&along) && aside <= width
                });
                self.wound(&hit, damage, |_| way * away + Vec3::Y * up, at, 0.0);
                front < length
            }
            Spell::Pulse {
                radius,
                speed,
                damage,
                stun,
                robot_stun,
                robot_exposed,
            } => {
                for foe in self.foes.iter_mut().filter(|foe| running.marked.contains(&foe.id)) {
                    foe.now.exposed = foe.now.exposed.max(robot_exposed);
                }
                running.marked.clear();
                let front = running.seconds * speed;
                let hit = self.front(running, |foe| {
                    foe.body.center().distance(at) - foe.body.shape.radius <= front.min(radius)
                });
                for id in hit {
                    let is_robot = self
                        .foes
                        .iter()
                        .any(|foe| foe.id == id && foe.kind.family() == Family::Robot);
                    if is_robot {
                        running.marked.push(id);
                    }
                    self.wound(
                        &[id],
                        damage,
                        |_| Vec3::ZERO,
                        at,
                        if is_robot { robot_stun } else { stun },
                    );
                }
                front < radius + 2.0 * speed * STEP_SECONDS
            }
            Spell::Swarm {
                seconds,
                radius,
                groups,
                every,
                damage,
                ..
            } => {
                // The groups need a moment to find somebody, then each keeps to one of the nearest.
                let feet = self.hero.body.feet;
                let mut near: Vec<(u32, f32)> = self.foes.iter().map(|foe| (foe.id, gap(foe, feet))).collect();
                near.retain(|(_, gap)| *gap <= radius);
                near.sort_by(|a, b| a.1.total_cmp(&b.1));
                let hit: Vec<u32> = near.iter().take(groups as usize).map(|(id, _)| *id).collect();
                if running.seconds > 0.6 {
                    for foe in self.foes.iter_mut().filter(|foe| hit.contains(&foe.id)) {
                        foe.now.distracted = foe.now.distracted.max(0.7);
                    }
                    if running.seconds >= 0.6 + running.count as f32 * every {
                        running.count += 1;
                        // Groups without an enemy of their own help the others.
                        let share = if hit.is_empty() {
                            0.0
                        } else {
                            groups as f32 / hit.len() as f32
                        };
                        self.wound(&hit, damage * share, |_| Vec3::ZERO, feet, 0.0);
                    }
                }
                running.seconds < seconds
            }
        }
    }

    /// Those whom the front of a power has reached in this step.
    fn front(&self, running: &mut Running, reaches: impl Fn(&Foe) -> bool) -> Vec<u32> {
        let new = |foe: &&Foe| foe.life > 0.0 && !running.struck.contains(&foe.id) && reaches(foe);
        let hit: Vec<u32> = self.foes.iter().filter(new).map(|foe| foe.id).collect();
        running.struck.extend(&hit);
        hit
    }

    // ---- The enemies, as in `ts_enemies` ----

    fn think(&mut self) {
        self.field.step();
        self.turns.step();
        let others: Vec<Neighbour> = self.foes.iter().map(|foe| Neighbour::new(foe.id, &foe.body)).collect();
        let trial = self.trial;
        for foe in &mut self.foes {
            let scene = Scene {
                solids: &self.solids,
                body: &foe.body,
                yaw: foe.yaw,
                prey: Some(&self.hero.body),
                is_at_altar: false,
                gaze: self.hero.forward,
                others: &others,
                life: foe.life / foe.full,
                pace: foe.now.pace(),
                is_distracted: foe.now.distracted > 0.0,
                trial: &trial,
            };
            foe.plan = foe
                .brain
                .step(&scene, &mut self.field, &mut self.nearby, &mut self.turns);
            foe.now.exposed = foe.now.exposed.max(foe.plan.opens);
            self.openings += u32::from(foe.plan.opens > 0.0);
            if let Some((Mood::Strike(index), _)) = foe.plan.begins {
                self.used[usize::from(index)] += 1;
            }
        }
    }

    fn move_foes(&mut self) {
        for foe in &mut self.foes {
            let species = species(foe.kind);
            if foe.plan.look != Vec3::ZERO {
                let wanted = libm::atan2f(-foe.plan.look.x, -foe.plan.look.z);
                let turn = libm::remainderf(wanted - foe.yaw, 2.0 * PI);
                foe.yaw += turn.clamp(-foe.plan.turn, foe.plan.turn);
            }
            let push = foe.push;
            foe.push *= libm::powf(PUSH_LEFT, STEP_SECONDS);
            if let Some(leap) = foe.plan.leap.take() {
                foe.body.launch(leap);
            }
            if species.flies() {
                let mut wish = foe.plan.wish + push;
                let height = foe.body.feet.y;
                if foe.now.stunned > 0.0 {
                    wish.y -= (1.2 * (height - 0.35)).clamp(0.0, 2.2);
                }
                wish.y = wish.y.max((0.25 - height) * 6.0);
                foe.body.fly(&self.solids, &mut self.nearby, wish);
            } else {
                if push.y > 1.5 && foe.body.ground.is_some() {
                    let velocity = foe.body.velocity + push;
                    foe.body.launch(velocity);
                    foe.push = Vec3::ZERO;
                }
                foe.body
                    .walk(&self.solids, &mut self.nearby, flat(foe.plan.wish + push));
            }
        }
    }

    fn foes_strike(&mut self) {
        for i in 0..self.foes.len() {
            let kind = self.foes[i].kind;
            if let Some(blow) = self.foes[i].plan.blow.take() {
                let attack = &species(kind).attacks[usize::from(blow.attack)];
                if !self.suffer(attack.damage, blow.push, attack.stun, attack.slow) {
                    self.foes[i].brain.dodged();
                }
            }
            if let Some(throw) = self.foes[i].plan.throw.take() {
                self.missiles.push(Missile {
                    shot: throw.shot,
                    kind,
                    attack: throw.attack,
                    is_dodged: self.rng.chance(self.player.dodges),
                });
            }
        }
    }

    fn pass_time(&mut self) {
        let hero = &mut self.hero;
        if hero.now.healing > 0.0 {
            hero.life = (hero.life + hero.healing_rate * hero.full * STEP_SECONDS).min(hero.full);
        }
        hero.now.pass();
        hero.steady -= STEP_SECONDS;
        hero.peace += STEP_SECONDS;
        if hero.life > 0.0 && hero.peace >= ts_rules::peace_after() {
            hero.life = (hero.life + self.trial.recovery * hero.full * STEP_SECONDS).min(hero.full);
        }
        let full = ts_rules::full_energy(hero.id, hero.level);
        hero.energy = (hero.energy + ts_arsenal::energy_per_second() * STEP_SECONDS).min(full);
        for left in &mut hero.recharge {
            *left = (*left - STEP_SECONDS).max(0.0);
        }
        self.foes.iter_mut().for_each(|foe| foe.now.pass());
    }
}

/// Every weapon and the hero who holds it.
fn armed() -> [(HeroId, usize); 8] {
    std::array::from_fn(|row| (HeroId::ALL[row / 2], row % 2))
}

/// The mean of some fights of one hero with one weapon at one level.
fn fights(
    who: (HeroId, usize),
    level: u32,
    difficulty: Difficulty,
    player: Player,
    against: Against,
    count: u64,
) -> End {
    let mut sum = End::default();
    for seed in 0..count {
        let end = Fight::new(who, level, difficulty, player, against, 1000 * u64::from(level) + seed).play();
        sum.won += end.won / count as f32;
        sum.left += end.left / count as f32;
        sum.seconds += end.seconds / count as f32;
    }
    sum
}

/// Levels of the hero at the beginning, in the middle and near the end of an adventure of half an hour, by the experience that the ambushes and
/// guards of this difficulty give.
fn levels(difficulty: Difficulty) -> [u32; 3] {
    let trial = tried(difficulty);
    let mean = KINDS.iter().map(|kind| ts_rules::worth(*kind)).sum::<u32>() as f32 / KINDS.len() as f32;
    let group = 0.5 * (trial.group.0 + trial.group.1) as f32;
    let posts = &encounters().guards;
    let guards = posts.iter().map(|guard| {
        let (fewest, most) = guard.count(difficulty);
        0.5 * (fewest + most) as f32 * ts_rules::worth(guard.kind) as f32
    });
    let guards = guards.sum::<f32>() / posts.len() as f32;
    // An ambush takes half a minute. Ten minutes lead to an ancient seed and its guards.
    let part = 600.0 / (trial.calm + 30.0) * group * mean + guards + ts_rules::seed_worth() as f32;
    [0.25, 1.5, 2.6].map(|parts| {
        let mut progress = ts_core::Progress::new(HeroId::Ambra, difficulty, 1);
        ts_rules::learn(&mut progress, (parts * part) as u32);
        progress.level
    })
}

/// Every weapon against all of these, each at a level of the hero.
fn table<const N: usize>(
    difficulty: Difficulty,
    player: Player,
    fields: [(u32, Against); N],
    count: u64,
) -> [[End; N]; 8] {
    std::thread::scope(|scope| {
        let rows = armed().map(|who| {
            scope.spawn(move || fields.map(|(level, against)| fights(who, level, difficulty, player, against, count)))
        });
        rows.map(|row| row.join().expect("the fights of a hero"))
    })
}

/// The ambushes in every part of the adventure.
fn ambushes(difficulty: Difficulty) -> [(u32, Against); 3] {
    levels(difficulty).map(|level| (level, Against::Ambush))
}

/// The guards of every ancient seed when the hero has this level.
fn guards(level: u32) -> [(u32, Against); 3] {
    [0, 1, 2].map(|seed| (level, Against::Guards(seed)))
}

fn mean(ends: &[End]) -> f32 {
    ends.iter().map(|end| end.won).sum::<f32>() / ends.len() as f32
}

/// The weapons of this table with which fewer or more fights are won than that.
fn outside<const N: usize>(table: &[[End; N]; 8], (least, most): (f32, f32)) -> Vec<String> {
    let rows = armed().into_iter().zip(table).map(|(who, ends)| (who, mean(ends)));
    rows.filter(|(_, won)| !(least..=most).contains(won))
        .map(|((id, held), won)| format!("{} {:.0} %", id.weapons()[held].key(), 100.0 * won))
        .collect()
}

/// The bands of the plan for all weapons together, with four points more at each end for chance and for small changes of the weapons, and
/// wider ones for every single weapon: it may be stronger or weaker, but it does not decide alone. Whoever leaves them has to look at
/// the table of `how_every_hero_fares` and to set `rules.ron`, `enemies.ron` or `weapons.ron` anew.
#[test]
fn fights_are_as_hard_as_the_plan_wants() {
    for (difficulty, player, all, each) in [
        (Difficulty::Facile, USUAL, (0.95, 1.01), (0.9, 1.01)),
        (Difficulty::Facile, NEW, (0.95, 1.01), (0.9, 1.01)),
        (Difficulty::Medio, USUAL, (0.66, 0.94), (0.6, 1.01)),
        (Difficulty::Difficile, USUAL, (0.36, 0.74), (0.25, 0.85)),
    ] {
        let table = table(difficulty, player, ambushes(difficulty), 24);
        let won = mean(table.as_flattened());
        assert!(
            (all.0..=all.1).contains(&won),
            "{difficulty:?}: {:.0} % of the fights are won",
            100.0 * won
        );
        let outside = outside(&table, each);
        assert!(outside.is_empty(), "{difficulty:?}: {outside:?}");
    }
}

/// The guards wait where every player has to go, and he comes to the first of them as a beginner. Whoever plays for the first time wins
/// there on Facile, even if he has not found out yet how to dodge, and on the other difficulties no weapon is without a chance.
#[test]
fn the_guards_of_every_seed_can_be_defeated_with_every_weapon() {
    let middle = |difficulty| levels(difficulty)[1];
    for (difficulty, player, level, least) in [
        (Difficulty::Facile, NEW, 1, 0.95),
        (Difficulty::Facile, STRIKER, 1, 0.75),
        (Difficulty::Medio, USUAL, 1, 0.5),
        (Difficulty::Difficile, USUAL, middle(Difficulty::Difficile), 0.1),
    ] {
        for field in guards(level) {
            let outside = outside(&table(difficulty, player, [field], 40), (least, 1.01));
            assert!(outside.is_empty(), "{difficulty:?}, {field:?}: {outside:?}");
        }
    }
}

/// How much life a hero loses in a minute to an enemy whom he does not fight. `runs`: in circles, or else he stands.
fn loses(kind: EnemyKind, runs: bool, seed: u64) -> f32 {
    let mut fight = Fight::new((HeroId::Ambra, 1), 1, Difficulty::Medio, NEW, Against::Ambush, seed);
    (fight.hero.life, fight.hero.full) = (1e6, 1e6);
    fight.foes.truncate(1);
    let foe = &mut fight.foes[0];
    foe.kind = kind;
    foe.brain = Brain::new(kind, 0, seed, None);
    foe.brain.alarm(Vec3::ZERO);
    foe.body = Mover::at(species(kind).shape(), foe.body.feet);
    for step in 0..60 * 60 {
        fight.think();
        let go = if runs {
            heading(step as f32 / 90.0) * 0.67
        } else {
            Vec3::ZERO
        };
        fight.move_hero(&Wish { go, ..Wish::default() });
        fight.move_foes();
        fight.foes_strike();
        fight.fly();
        fight.pass_time();
    }
    fight.taken
}

#[test]
fn running_in_circles_is_no_way_to_get_away_with_everything() {
    for (kind, share) in [(EnemyKind::RagnoTessitore, 0.2), (EnemyKind::DroneSegatore, 0.1)] {
        let mean = |runs| (0..12).map(|seed| loses(kind, runs, seed)).sum::<f32>() / 12.0;
        let (stands, runs) = (mean(false), mean(true));
        assert!(
            runs > share * stands && runs < 0.8 * stands,
            "{kind:?}: {stands:.0} of life a minute when he stands, {runs:.0} when he runs"
        );
    }
}

#[test]
#[ignore = "prints a table for whoever changes the data"]
fn how_every_hero_fares() {
    let only = std::env::var("ONLY").unwrap_or_default();
    let count = number("COUNT").unwrap_or(60.0) as u64;
    for difficulty in Difficulty::ALL {
        if !format!("{difficulty:?}").contains(&only) {
            continue;
        }
        let [_, middle, _] = levels(*difficulty);
        for (name, player) in [
            ("who knows the game", USUAL),
            ("who is new to it", NEW),
            ("who only strikes", STRIKER),
        ] {
            for fields in [ambushes(*difficulty), guards(1), guards(middle)] {
                let table = table(*difficulty, player, fields, count);
                println!(
                    "\n{difficulty:?}, somebody {name}: {:.0} % won. {fields:?}: won, life that is left, seconds",
                    100.0 * mean(table.as_flattened()),
                );
                for ((id, held), ends) in armed().into_iter().zip(&table) {
                    let each = ends.map(|end| {
                        format!(
                            "{:4.0} % {:3.0} % {:3.0} s",
                            100.0 * end.won,
                            100.0 * end.left,
                            end.seconds
                        )
                    });
                    println!(
                        "{id:?} {:20} {:4.0} %  {}",
                        id.weapons()[held].key(),
                        100.0 * mean(ends),
                        each.join("  ")
                    );
                }
            }
        }
    }
}

#[test]
#[ignore = "prints how every kind fares alone"]
fn duels() {
    let level = number("LEVEL").unwrap_or(4.0) as u32;
    let count = number("COUNT").unwrap_or(12.0) as u64;
    let only = std::env::var("KIND").unwrap_or_default();
    for kind in EnemyKind::ALL.iter().filter(|kind| kind.key().contains(&only)) {
        for (what, held) in [("near", true), ("far", false)] {
            let who: Vec<_> = armed()
                .into_iter()
                .filter(|(id, slot)| weapon(id.weapons()[*slot]).is_ranged() != held)
                .collect();
            let (mut won, mut left, mut seconds, mut used, mut openings) = (0.0, 0.0, 0.0, [0; 4], 0);
            let fights = (who.len() as u64 * count) as f32;
            for who in &who {
                for seed in 0..count {
                    let mut fight = Fight::new(*who, level, Difficulty::Medio, USUAL, Against::Duel(*kind), seed);
                    let mut time = 0.0;
                    while time < LONGEST && fight.hero.life > 0.0 && !fight.foes.is_empty() {
                        fight.step();
                        time += STEP_SECONDS;
                    }
                    won += f32::from(u8::from(fight.hero.life > 0.0 && fight.foes.is_empty())) / fights;
                    left += fight.hero.life / fight.hero.full / fights;
                    seconds += time / fights;
                    openings += fight.openings;
                    for (sum, more) in used.iter_mut().zip(fight.used) {
                        *sum += more;
                    }
                }
            }
            let used = used.map(|used| used as f32 / fights);
            println!(
                "{:22} {what:4}: {:3.0} % won, {:3.0} % life, {:3.0} s, strikes {used:4.1?}, {:.1} openings",
                kind.key(),
                100.0 * won,
                100.0 * left,
                seconds,
                openings as f32 / fights
            );
        }
    }
}
