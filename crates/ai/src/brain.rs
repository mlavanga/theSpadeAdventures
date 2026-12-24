//! What one enemy decides in every step: notice the hero, come closer, wait for its turn, warn, strike, back off.

use glam::Vec3;
use ts_collision::{Mover, Nearby, STEP_SECONDS, Solids};
use ts_core::{EnemyKind, Rng};
use ts_rules::Trial;

use crate::attack::{Actor, Blow, Mark, Strike, Throw};
use crate::field::Field;
use crate::species::{Attack, Form, Gait, Species, species};
use crate::turns::Turns;
use crate::way::Way;
use crate::{flat, heading};

/// Share of a strike at which its blow lands or its shot leaves: the same number as `ts_contracts::Act::LANDS`.
pub const LANDS: f32 = 0.35;

/// Time between two looks around, in seconds.
const LOOK: f32 = 0.15;
/// How long it still knows where the hero is after it has lost sight of him.
const GUESS: f32 = 2.5;
/// A guard goes back when it gets farther away from its post than this.
const LEASH: f32 = 45.0;
/// Longest run-up to an attack.
const RUN_UP: f32 = 2.6;
/// Extra distance at which a swipe is worth a run-up.
const NEARBY: f32 = 3.5;
/// Share of the warning in which it still turns with the hero. Afterwards he can dodge.
const FOLLOWS: f32 = 0.8;
/// Free space between two enemies.
const ELBOW_ROOM: f32 = 0.9;

/// What it is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// Stands at its post and watches.
    Guard,
    /// Goes back there.
    Return,
    /// Comes closer, and circles around the hero while others attack.
    Chase,
    /// It has its turn and runs up to this attack.
    Close(u8),
    /// The warning before this attack.
    Windup(u8),
    Strike(u8),
    /// Out of breath after a strike.
    Recover,
    Retreat,
    /// Staggers after a hard blow.
    Reel,
}

/// Another enemy.
#[derive(Clone, Copy, Debug)]
pub struct Neighbour {
    pub id: u32,
    pub feet: Vec3,
    pub radius: f32,
}

/// What surrounds an enemy in this step.
pub struct Scene<'a> {
    pub solids: &'a Solids,
    pub body: &'a Mover,
    pub yaw: f32,
    /// The hero, as long as he can be fought.
    pub prey: Option<&'a Mover>,
    /// He is at an altar. Whoever does not know of him yet does not notice him there.
    pub is_at_altar: bool,
    /// All enemies, itself included.
    pub others: &'a [Neighbour],
    /// Share of its usual speed, 0 while it is stunned.
    pub pace: f32,
    /// Fights what circles around it instead of the hero.
    pub is_distracted: bool,
    pub trial: &'a Trial,
}

/// What an enemy does in this step.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// Velocity that it asks for. Only those who fly use its height.
    pub wish: Vec3,
    /// Direction to turn to, by at most `turn` radians. Zero leaves it.
    pub look: Vec3,
    pub turn: f32,
    /// It throws itself into the air.
    pub leap: Option<Vec3>,
    /// It begins with something that lasts for so many seconds.
    pub begins: Option<(Mood, f32)>,
    pub blow: Option<Blow>,
    pub throw: Option<Throw>,
    /// It has just noticed the hero.
    pub notices: bool,
}

#[derive(Clone, Debug)]
pub struct Brain {
    kind: EnemyKind,
    id: u32,
    mood: Mood,
    /// Since the mood began, and how long it lasts if that is known.
    seconds: f32,
    lasts: f32,
    strike: Strike,
    mark: Mark,
    /// Until the next attack.
    pause: f32,
    post: Option<Vec3>,
    /// Seconds since it last noticed the hero, where he was, and whether it sees him now.
    unseen: f32,
    place: Vec3,
    sees: bool,
    look: f32,
    way: Way,
    velocity: Vec3,
    /// Direction in which it circles.
    side: f32,
    rng: Rng,
}

impl Brain {
    /// `id` tells it apart from the others. A guard has a post.
    pub fn new(kind: EnemyKind, id: u32, seed: u64, post: Option<Vec3>) -> Self {
        let mut rng = Rng::new(seed ^ (u64::from(id) << 32), "brain");
        Self {
            kind,
            id,
            mood: if post.is_some() { Mood::Guard } else { Mood::Chase },
            seconds: 0.0,
            lasts: 0.0,
            strike: Strike::new(0),
            mark: Mark::default(),
            pause: rng.range(0.3, 1.2),
            post,
            unseen: f32::INFINITY,
            place: Vec3::ZERO,
            sees: false,
            look: rng.range(0.0, LOOK),
            way: Way::default(),
            velocity: Vec3::ZERO,
            side: if rng.chance(0.5) { 1.0 } else { -1.0 },
            rng,
        }
    }

    pub fn mood(&self) -> Mood {
        self.mood
    }

    /// How much of its warning, strike, recovery or staggering is over, from 0 to 1.
    pub fn share(&self) -> f32 {
        match self.mood {
            Mood::Strike(index) => (self.strike.seconds / self.attack(index).lasts).min(1.0),
            _ if self.lasts > 0.0 => (self.seconds / self.lasts).min(1.0),
            _ => 0.0,
        }
    }

    pub fn species(&self) -> &'static Species {
        species(self.kind)
    }

    fn attack(&self, index: u8) -> &'static Attack {
        &self.species().attacks[usize::from(index)]
    }

    /// Whether it knows about the hero.
    pub fn is_alert(&self) -> bool {
        self.unseen < self.species().memory
    }

    /// Tells it where the hero is: an ambush, a companion that calls, a blow out of the dark.
    pub fn alarm(&mut self, place: Vec3) {
        self.unseen = 0.0;
        self.place = place;
    }

    /// A hard blow interrupts it.
    pub fn stagger(&mut self, seconds: f32, turns: &mut Turns) {
        turns.give_back(self.id);
        self.pause = self.pause.max(0.4);
        self.velocity = Vec3::ZERO;
        self.enter(Mood::Reel, seconds);
    }

    /// Gives up what it was about to do, for example because it is stunned.
    fn break_off(&mut self, turns: &mut Turns) {
        turns.give_back(self.id);
        self.velocity = Vec3::ZERO;
        if !matches!(self.mood, Mood::Guard | Mood::Return) {
            self.enter(Mood::Chase, 0.0);
        }
    }

    fn enter(&mut self, mood: Mood, lasts: f32) {
        self.mood = mood;
        self.seconds = 0.0;
        self.lasts = lasts;
    }

    pub fn step(&mut self, scene: &Scene, field: &mut Field, nearby: &mut Nearby, turns: &mut Turns) -> Plan {
        let mut plan = Plan::default();
        self.seconds += STEP_SECONDS;
        self.pause = (self.pause - STEP_SECONDS).max(0.0);
        self.perceive(scene, nearby, &mut plan);
        if scene.pace <= 0.0 {
            self.break_off(turns);
            return plan;
        }
        if scene.is_distracted {
            self.break_off(turns);
            // Snaps at what circles around its head.
            plan.look = heading(scene.yaw + 0.8 * self.side);
            plan.turn = 0.7 * self.species().turn * STEP_SECONDS;
            return plan;
        }
        self.decide(scene, field, nearby, turns, &mut plan);
        self.shove(scene, &mut plan);
        plan.turn *= scene.pace;
        self.way.check(scene.body.feet, plan.wish, &mut self.rng);
        plan
    }

    /// Looks and listens.
    fn perceive(&mut self, scene: &Scene, nearby: &mut Nearby, plan: &mut Plan) {
        self.unseen += STEP_SECONDS;
        let Some(prey) = scene.prey else {
            self.sees = false;
            return;
        };
        if self.unseen < GUESS {
            self.place = prey.feet;
        }
        self.look -= STEP_SECONDS;
        if self.look > 0.0 {
            return;
        }
        self.look = LOOK;
        let was_alert = self.is_alert();
        if scene.is_at_altar && !was_alert {
            // Only an alarm ends his peace, for example after a blow of his.
            self.sees = false;
            return;
        }
        let species = self.species();
        let eyes = scene.body.feet + Vec3::Y * species.eyes;
        let way = prey.center() - eyes;
        let apart = way.length();
        // A guard that suspects nothing does not see what is behind its back.
        let is_in_view = was_alert || flat(way).normalize_or_zero().dot(heading(scene.yaw)) > -0.2;
        let sight = if was_alert { species.sight } else { species.notices };
        self.sees = apart < sight && is_in_view && scene.solids.cast(nearby, eyes, way, 0.05).is_none();
        let hears = apart < species.hearing && flat(prey.velocity).length() > 2.0;
        if self.sees || hears {
            plan.notices = !was_alert;
            self.alarm(prey.feet);
        }
    }

    fn decide(&mut self, scene: &Scene, field: &mut Field, nearby: &mut Nearby, turns: &mut Turns, plan: &mut Plan) {
        let species = self.species();
        let me = scene.body.feet;
        let turn = species.turn * STEP_SECONDS;
        match self.mood {
            Mood::Guard => {
                if self.is_alert() {
                    self.enter(Mood::Chase, 0.0);
                } else {
                    self.hover(scene, plan);
                }
            }
            Mood::Return => {
                let post = self.post.unwrap_or(me);
                if self.is_alert() && self.place.distance(post) < 0.8 * LEASH {
                    self.enter(Mood::Chase, 0.0);
                } else if flat(post - me).length() < 1.5 {
                    self.enter(Mood::Guard, 0.0);
                } else {
                    self.go(scene, field, nearby, post, species.speed * 0.7, plan);
                }
            }
            Mood::Chase => {
                let is_far = self.post.is_some_and(|post| flat(me - post).length() > LEASH);
                if !self.is_alert() || is_far {
                    if is_far {
                        self.unseen = f32::INFINITY;
                    }
                    // Whoever has no post stays where it lost the hero.
                    self.post = self.post.or(Some(me));
                    self.enter(Mood::Return, 0.0);
                    return;
                }
                if self.pause <= 0.0
                    && let Some(index) = self.choose(scene)
                    && turns.take(self.id)
                {
                    self.enter(Mood::Close(index), 0.0);
                    return;
                }
                self.chase(scene, field, nearby, plan);
            }
            Mood::Close(index) => {
                let attack = self.attack(index);
                let gap = self.gap(scene);
                let fits = scene.prey.is_some() && self.sees && self.suits(attack, scene);
                if !fits || self.seconds > RUN_UP {
                    turns.give_back(self.id);
                    self.pause = 0.5;
                    self.enter(Mood::Chase, 0.0);
                    return;
                }
                plan.look = flat(self.place - me);
                plan.turn = turn;
                let is_near = !matches!(attack.form, Form::Swipe { .. }) || gap <= 0.72 * attack.reach.1;
                let is_ahead = plan.look.normalize_or_zero().dot(heading(scene.yaw)) > 0.85;
                if is_near && is_ahead {
                    let warning = attack.warning * scene.trial.warning;
                    self.enter(Mood::Windup(index), warning);
                    plan.begins = Some((self.mood, warning));
                } else if !is_near {
                    self.go(scene, field, nearby, self.place, species.speed, plan);
                }
            }
            Mood::Windup(index) => {
                self.hover(scene, plan);
                self.mark.age += STEP_SECONDS;
                if self.seconds < FOLLOWS * self.lasts {
                    plan.look = flat(self.place - me);
                    plan.turn = turn;
                    self.mark = Mark {
                        feet: self.place,
                        velocity: scene.prey.map_or(Vec3::ZERO, |prey| prey.velocity),
                        age: 0.0,
                    };
                }
                if self.seconds >= self.lasts {
                    self.strike = Strike::new(index);
                    self.enter(Mood::Strike(index), 0.0);
                    plan.begins = Some((self.mood, self.attack(index).lasts));
                }
            }
            Mood::Strike(index) => {
                let attack = self.attack(index);
                self.mark.age += STEP_SECONDS;
                let actor = Actor {
                    body: scene.body,
                    forward: heading(scene.yaw),
                    prey: scene.prey,
                    mark: self.mark,
                    hand: species.eyes + 0.15,
                };
                let stroke = self.strike.step(attack, &actor);
                (plan.leap, plan.blow, plan.throw) = (stroke.leap, stroke.blow, stroke.throw);
                match stroke.wish {
                    Some(wish) => {
                        self.velocity = wish;
                        plan.wish = wish * scene.pace;
                        plan.look = flat(wish);
                        plan.turn = turn;
                    }
                    None if plan.leap.is_none() => self.hover(scene, plan),
                    None => {}
                }
                if stroke.is_over {
                    turns.give_back(self.id);
                    self.pause = attack.pause * scene.trial.cooldown * self.rng.range(0.85, 1.35);
                    self.enter(Mood::Recover, attack.recovery);
                }
            }
            Mood::Recover => {
                self.hover(scene, plan);
                plan.look = flat(self.place - me);
                plan.turn = 0.4 * turn;
                if self.seconds >= self.lasts {
                    let next = if species.retreat > 0.0 {
                        Mood::Retreat
                    } else {
                        Mood::Chase
                    };
                    self.enter(next, species.retreat);
                }
            }
            Mood::Retreat => {
                let away = flat(me - self.place).normalize_or(-heading(scene.yaw));
                let aside = away.cross(Vec3::Y) * (0.6 * self.side);
                let goal = me + (away + aside) * 4.0;
                self.go(scene, field, nearby, goal, 0.7 * species.speed, plan);
                plan.look = flat(self.place - me);
                plan.turn = turn;
                if self.seconds >= self.lasts || self.gap(scene) > species.circle + 2.0 {
                    if self.rng.chance(0.4) {
                        self.side = -self.side;
                    }
                    self.enter(Mood::Chase, 0.0);
                }
            }
            Mood::Reel => {
                self.hover(scene, plan);
                if self.seconds >= self.lasts {
                    self.enter(Mood::Chase, 0.0);
                }
            }
        }
    }

    /// Horizontal distance between its middle and that of the hero.
    fn gap(&self, scene: &Scene) -> f32 {
        flat(self.place - scene.body.feet).length()
    }

    /// Whether an attack makes sense from here, perhaps after a run-up.
    fn suits(&self, attack: &Attack, scene: &Scene) -> bool {
        let species = self.species();
        let (gap, rise) = (self.gap(scene), self.place.y - scene.body.feet.y);
        let apart = (gap * gap + rise * rise).sqrt();
        let (near, far) = attack.reach;
        match attack.form {
            Form::Swipe { .. } => gap <= far + NEARBY && (species.flies() || rise.abs() < 1.3),
            Form::Leap { .. } => (near..=far).contains(&gap) && (-4.0..=2.0).contains(&rise),
            Form::Dive { .. } | Form::Throw { .. } => (near..=far).contains(&apart),
        }
    }

    /// Draws one of the attacks that make sense now.
    fn choose(&mut self, scene: &Scene) -> Option<u8> {
        if !self.sees || scene.prey.is_none() {
            return None;
        }
        let mut sum = 0.0;
        let mut chosen = None;
        for (index, attack) in self.species().attacks.iter().enumerate() {
            if self.suits(attack, scene) {
                sum += attack.chance;
                if self.rng.unit() * sum < attack.chance {
                    chosen = Some(index as u8);
                }
            }
        }
        chosen
    }

    /// Comes closer until it is near enough, and circles around the hero there.
    fn chase(&mut self, scene: &Scene, field: &mut Field, nearby: &mut Nearby, plan: &mut Plan) {
        let species = self.species();
        let me = scene.body.feet;
        let out = flat(me - self.place);
        let gap = out.length();
        // From right below a platform nobody sees who stands on it.
        let rise = self.place.y - me.y;
        let near = if rise > 2.5 && !species.flies() {
            species.circle + 0.8 * rise
        } else {
            species.circle
        };
        if gap > near + 1.5 || !self.sees {
            let goal = if gap < near && !self.sees && rise > 2.5 {
                me + out
            } else {
                self.place
            };
            self.go(scene, field, nearby, goal, species.speed, plan);
            if self.way.is_stuck() || !self.sees {
                return;
            }
            plan.look = plan.wish;
            return;
        }
        let out = out.normalize_or(-heading(scene.yaw));
        let along = out.cross(Vec3::Y) * self.side;
        let goal = me + (along + out * ((near - gap) * 0.8).clamp(-1.5, 1.5)) * 2.5;
        if !species.flies() && !field.is_open(scene.solids, me, me + along * 1.2, species.radius) {
            self.side = -self.side;
        }
        self.go(scene, field, nearby, goal, species.stroll, plan);
        plan.look = -out;
        plan.turn = species.turn * STEP_SECONDS;
    }

    /// Asks for the velocity that leads to a goal.
    fn go(&mut self, scene: &Scene, field: &mut Field, nearby: &mut Nearby, goal: Vec3, speed: f32, plan: &mut Plan) {
        let species = self.species();
        let body = scene.body;
        let direction = match species.gait {
            Gait::Walks => self.way.on_foot(field, scene.solids, body.feet, goal, species.radius),
            Gait::Flies { height } => {
                let middle = goal + Vec3::Y * (height + 0.5 * species.height);
                self.way
                    .in_the_air(field, scene.solids, nearby, body.center(), middle, species.radius)
            }
        };
        self.steer(direction * speed * scene.pace);
        plan.wish = self.velocity;
        plan.look = direction;
        plan.turn = species.turn * STEP_SECONDS;
    }

    /// Stays where it is. Those who fly keep their height.
    fn hover(&mut self, scene: &Scene, plan: &mut Plan) {
        let mut wish = Vec3::ZERO;
        if let Gait::Flies { height } = self.species().gait {
            let feet = scene.body.feet;
            let ground = scene.solids.ground(feet.x, feet.z);
            let wanted = if self.is_alert() { self.place.y } else { ground } + height;
            wish.y = (1.5 * (wanted - feet.y)).clamp(-2.0, 2.0);
        }
        self.steer(wish);
        plan.wish = self.velocity;
    }

    /// Changes its velocity as fast as it can.
    fn steer(&mut self, wish: Vec3) {
        self.velocity += (wish - self.velocity).clamp_length_max(self.species().haste * STEP_SECONDS);
    }

    /// Keeps a distance from the others and does not run into the hero.
    fn shove(&self, scene: &Scene, plan: &mut Plan) {
        if matches!(self.mood, Mood::Strike(_)) {
            return;
        }
        let species = self.species();
        let me = scene.body.feet;
        let mut push = Vec3::ZERO;
        for other in scene.others.iter().filter(|other| other.id != self.id) {
            let away = if species.flies() {
                me - other.feet
            } else {
                flat(me - other.feet)
            };
            let gap = away.length() - species.radius - other.radius;
            if gap < ELBOW_ROOM {
                // Two in the same place part in different directions.
                let direction = away.normalize_or(heading(self.id as f32));
                push += direction * ((ELBOW_ROOM - gap) / ELBOW_ROOM).min(1.5);
            }
        }
        plan.wish += push * species.stroll;
        if let Some(prey) = scene.prey {
            let way = flat(prey.feet - me);
            let gap = way.length() - species.radius - prey.shape.radius;
            let toward = way.normalize_or_zero();
            let is_level = (prey.feet.y - me.y).abs() < species.height.max(prey.shape.height);
            if gap < 0.25 && is_level {
                plan.wish -= toward * plan.wish.dot(toward).max(0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::vec3;
    use ts_core::Difficulty;
    use ts_rules::trial;

    use super::*;
    use crate::field::tests::{plain, trunk};
    use crate::shot::{Landing, Shot};

    /// Some enemies and a hero on open ground, without an engine.
    struct Arena {
        solids: Solids,
        field: Field,
        nearby: Nearby,
        turns: Turns,
        hero: Mover,
        foes: Vec<Foe>,
        shots: Vec<Shot>,
        difficulty: Difficulty,
        /// What has happened: the step, who, and what.
        told: Vec<(u32, u32, Mood)>,
        /// Step, who and damage of every blow.
        blows: Vec<(u32, u32, f32)>,
        steps: u32,
        /// Velocity of the hero.
        run_to: Vec3,
        is_at_altar: bool,
    }

    struct Foe {
        brain: Brain,
        body: Mover,
        yaw: f32,
        pace: f32,
        is_distracted: bool,
    }

    impl Arena {
        fn new(solids: Solids, hero: Vec3) -> Self {
            Self {
                solids,
                field: Field::default(),
                nearby: Nearby::default(),
                turns: Turns::default(),
                hero: Mover::at(ts_collision::Shape::HERO, hero),
                foes: Vec::new(),
                shots: Vec::new(),
                difficulty: Difficulty::Medio,
                told: Vec::new(),
                blows: Vec::new(),
                steps: 0,
                run_to: Vec3::ZERO,
                is_at_altar: false,
            }
        }

        fn add(&mut self, kind: EnemyKind, at: Vec3, post: Option<Vec3>) -> &mut Foe {
            let id = self.foes.len() as u32;
            self.foes.push(Foe {
                brain: Brain::new(kind, id, 1, post),
                body: Mover::at(species(kind).shape(), at),
                yaw: 0.0,
                pace: 1.0,
                is_distracted: false,
            });
            self.foes.last_mut().expect("just added")
        }

        fn step(&mut self) {
            self.steps += 1;
            self.field.step();
            self.turns.step();
            self.hero.walk(&self.solids, &mut self.nearby, self.run_to);
            let others: Vec<Neighbour> = self
                .foes
                .iter()
                .map(|foe| Neighbour {
                    id: foe.brain.id,
                    feet: foe.body.feet,
                    radius: foe.body.shape.radius,
                })
                .collect();
            for foe in &mut self.foes {
                let scene = Scene {
                    solids: &self.solids,
                    body: &foe.body,
                    yaw: foe.yaw,
                    prey: Some(&self.hero),
                    is_at_altar: self.is_at_altar,
                    others: &others,
                    pace: foe.pace,
                    is_distracted: foe.is_distracted,
                    trial: trial(self.difficulty),
                };
                let plan = foe
                    .brain
                    .step(&scene, &mut self.field, &mut self.nearby, &mut self.turns);
                if plan.look != Vec3::ZERO {
                    let wanted = libm::atan2f(-plan.look.x, -plan.look.z);
                    let turn = libm::remainderf(wanted - foe.yaw, std::f32::consts::TAU);
                    foe.yaw += turn.clamp(-plan.turn, plan.turn);
                }
                if let Some(leap) = plan.leap {
                    foe.body.launch(leap);
                }
                if species(foe.brain.kind).flies() {
                    foe.body.fly(&self.solids, &mut self.nearby, plan.wish);
                } else {
                    foe.body.walk(&self.solids, &mut self.nearby, plan.wish);
                }
                let id = foe.brain.id;
                self.told.extend(plan.begins.map(|(mood, _)| (self.steps, id, mood)));
                if let Some(blow) = plan.blow {
                    self.blows.push((self.steps, id, foe.brain.attack(blow.attack).damage));
                }
                self.shots.extend(plan.throw.map(|throw| throw.shot));
            }
            let (solids, nearby, hero) = (&self.solids, &mut self.nearby, &self.hero);
            let (blows, steps) = (&mut self.blows, self.steps);
            self.shots
                .retain_mut(|shot| match shot.step(solids, nearby, Some(hero)) {
                    Some(Landing::Prey) => {
                        blows.push((steps, u32::MAX, 0.0));
                        false
                    }
                    landing => landing.is_none(),
                });
        }

        fn run(&mut self, seconds: f32) {
            (0..(seconds * 60.0) as u32).for_each(|_| self.step());
        }
    }

    fn open() -> Solids {
        plain(Vec::new())
    }

    #[test]
    fn every_attack_warns_first_and_the_warning_follows_the_difficulty() {
        for kind in EnemyKind::ALL {
            for difficulty in Difficulty::ALL {
                let mut arena = Arena::new(open(), Vec3::ZERO);
                arena.difficulty = *difficulty;
                arena.add(*kind, vec3(9.0, 0.0, 0.0), None).brain.alarm(Vec3::ZERO);
                arena.run(40.0);
                assert!(!arena.blows.is_empty(), "{kind:?} never hits");
                let warnings = arena.told.iter().filter(|(_, _, mood)| matches!(mood, Mood::Windup(_)));
                assert!(warnings.count() >= 5, "{kind:?} on {difficulty:?} attacks too rarely");
                for pair in arena.told.windows(2) {
                    if let (Mood::Windup(index), Mood::Strike(then)) = (pair[0].2, pair[1].2) {
                        assert_eq!(index, then);
                        let warned = (pair[1].0 - pair[0].0) as f32 * STEP_SECONDS;
                        let wanted = species(*kind).attacks[usize::from(index)].warning * trial(*difficulty).warning;
                        assert!(
                            (warned - wanted).abs() < 0.04,
                            "{kind:?}: {warned} s instead of {wanted} s"
                        );
                    }
                }
                let strikes = |mood: &Mood| matches!(mood, Mood::Strike(_));
                for (index, (_, _, mood)) in arena.told.iter().enumerate() {
                    let before = index.checked_sub(1).map(|before| arena.told[before].2);
                    assert!(
                        !strikes(mood) || matches!(before, Some(Mood::Windup(_))),
                        "a strike without a warning"
                    );
                }
            }
        }
    }

    #[test]
    fn every_attack_is_used_and_hits_a_hero_who_stands_still() {
        for kind in EnemyKind::ALL {
            let mut arena = Arena::new(open(), Vec3::ZERO);
            arena.add(*kind, vec3(12.0, 0.0, 0.0), None).brain.alarm(Vec3::ZERO);
            // From time to time he is somewhere else.
            for place in 0..12 {
                arena.hero = Mover::at(ts_collision::Shape::HERO, vec3([0.0, 13.0][place % 2], 0.02, 0.0));
                arena.run(10.0);
            }
            for index in 0..species(*kind).attacks.len() as u8 {
                let used = arena
                    .told
                    .iter()
                    .filter(|(_, _, mood)| *mood == Mood::Strike(index))
                    .count();
                assert!(used >= 2, "{kind:?} uses attack {index} {used} times in two minutes");
            }
            let strikes = arena
                .told
                .iter()
                .filter(|(_, _, mood)| matches!(mood, Mood::Strike(_)))
                .count();
            assert!(
                arena.blows.len() as f32 > 0.7 * strikes as f32,
                "{kind:?}: {} of {strikes} strikes hit",
                arena.blows.len()
            );
        }
    }

    #[test]
    fn at_most_two_attack_at_once_and_nobody_stands_in_another() {
        let mut arena = Arena::new(open(), Vec3::ZERO);
        for i in 0..6 {
            let kind = EnemyKind::ALL[i % 3];
            let at = vec3(12.0 + i as f32, 0.0, 3.0 * i as f32 - 8.0);
            arena.add(kind, at, None).brain.alarm(Vec3::ZERO);
        }
        for step in 0..60 * 60 {
            arena.step();
            let attacks = |foe: &&Foe| matches!(foe.brain.mood, Mood::Windup(_) | Mood::Strike(_));
            assert!(
                arena.foes.iter().filter(attacks).count() <= 2,
                "too many attack in step {step}"
            );
        }
        let mut hits: Vec<u32> = arena.told.iter().map(|(_, id, _)| *id).collect();
        hits.sort_unstable();
        hits.dedup();
        assert_eq!(hits.len(), 6, "everybody gets a turn: {hits:?}");
        for (i, one) in arena.foes.iter().enumerate() {
            for other in &arena.foes[i + 1..] {
                let gap = one.body.center().distance(other.body.center());
                assert!(gap > 0.7, "{gap} m between two enemies");
            }
        }
    }

    #[test]
    fn a_guard_stays_at_its_post_until_it_sees_the_hero() {
        let wall = (-8..=8).map(|i| trunk(-10.0, i as f32 * 1.1, 0.6)).collect();
        let mut arena = Arena::new(plain(wall), vec3(-25.0, 0.0, 0.0));
        let post = vec3(4.0, 0.0, 0.0);
        // It looks at the wall, and the hero stands behind it.
        arena.add(EnemyKind::TrollDiFango, post, Some(post)).yaw = std::f32::consts::FRAC_PI_2;
        arena.run(10.0);
        assert_eq!(arena.foes[0].brain.mood, Mood::Guard);
        assert!(arena.foes[0].body.feet.distance(post) < 0.5);
        arena.hero = Mover::at(ts_collision::Shape::HERO, vec3(-6.0, 0.0, 0.0));
        arena.run(1.0);
        assert!(arena.foes[0].brain.is_alert());
        // The hero vanishes: after a while the guard goes back.
        arena.hero = Mover::at(ts_collision::Shape::HERO, vec3(-55.0, 0.0, 40.0));
        arena.run(40.0);
        let foe = &arena.foes[0];
        assert!(
            foe.brain.mood == Mood::Guard && foe.body.feet.distance(post) < 2.0,
            "{:?}",
            foe.brain.mood
        );
    }

    #[test]
    fn a_hero_at_an_altar_has_peace_until_he_strikes_or_leaves_it() {
        for kind in EnemyKind::ALL {
            for strikes in [true, false] {
                let mut arena = Arena::new(open(), Vec3::ZERO);
                arena.is_at_altar = true;
                // It looks at him, and he runs up and down before its eyes and ears.
                let post = vec3(8.0, 0.0, 0.0);
                arena.add(*kind, post, Some(post)).yaw = std::f32::consts::FRAC_PI_2;
                for second in 0..20 {
                    arena.run_to = Vec3::Z * [4.0, -4.0][second % 2];
                    arena.run(1.0);
                }
                arena.run_to = Vec3::ZERO;
                let brain = &mut arena.foes[0].brain;
                assert!(!brain.is_alert() && brain.mood == Mood::Guard, "{kind:?} notices him");
                if strikes {
                    brain.alarm(Vec3::ZERO);
                } else {
                    arena.is_at_altar = false;
                }
                arena.run(1.0);
                assert!(arena.foes[0].brain.is_alert(), "{kind:?} overlooks him");
                // It does not forget him either when he goes back to the altar.
                arena.is_at_altar = true;
                arena.run(20.0);
                assert!(!arena.blows.is_empty(), "{kind:?} puts up with everything");
            }
        }
    }

    #[test]
    fn stunned_and_distracted_enemies_do_not_strike() {
        for kind in EnemyKind::ALL {
            let mut arena = Arena::new(open(), Vec3::ZERO);
            arena.add(*kind, vec3(5.0, 0.0, 0.0), None).brain.alarm(Vec3::ZERO);
            arena.run(3.0);
            arena.foes[0].pace = 0.0;
            let at = arena.foes[0].body.feet;
            // What is under way still falls to the ground.
            arena.run(1.0);
            arena.blows.clear();
            arena.told.clear();
            arena.run(6.0);
            assert!(
                arena.blows.is_empty() && arena.told.is_empty(),
                "{kind:?} strikes while it is stunned"
            );
            assert!(flat(arena.foes[0].body.feet - at).length() < 7.0);
            arena.foes[0].pace = 1.0;
            arena.foes[0].is_distracted = true;
            arena.run(6.0);
            assert!(arena.told.is_empty(), "{kind:?} strikes while it is distracted");
            arena.foes[0].is_distracted = false;
            arena.run(15.0);
            assert!(!arena.told.is_empty(), "{kind:?} does not go on");
        }
    }

    #[test]
    fn a_hard_blow_interrupts_a_warning() {
        let mut arena = Arena::new(open(), Vec3::ZERO);
        arena
            .add(EnemyKind::RagnoTessitore, vec3(5.0, 0.0, 0.0), None)
            .brain
            .alarm(Vec3::ZERO);
        while !matches!(arena.foes[0].brain.mood, Mood::Windup(_)) {
            arena.step();
        }
        let Arena { foes, turns, .. } = &mut arena;
        assert!(turns.is_held_by(0));
        foes[0].brain.stagger(0.5, turns);
        assert!(!turns.is_held_by(0));
        arena.told.clear();
        arena.run(0.6);
        assert!(arena.told.is_empty(), "{:?}", arena.told);
    }

    #[test]
    fn a_hero_high_up_is_reached_by_the_drone_and_by_the_mud() {
        let floor = ts_collision::Floor {
            center: vec3(0.0, 10.0, 0.0),
            radius: 3.2,
        };
        for kind in [EnemyKind::DroneSegatore, EnemyKind::TrollDiFango] {
            let solids = Solids::new(120.0, 121, |_, _| 0.0, vec![trunk(0.0, 0.0, 1.1)], vec![floor]);
            let mut arena = Arena::new(solids, vec3(2.2, 10.1, 0.0));
            arena
                .add(kind, vec3(15.0, 0.0, 9.0), None)
                .brain
                .alarm(vec3(2.2, 10.0, 0.0));
            arena.run(30.0);
            assert!(!arena.blows.is_empty(), "{kind:?} does not reach the platform");
            assert!(arena.hero.feet.y > 9.5);
        }
    }

    #[test]
    fn a_dodge_at_the_end_of_the_warning_saves_the_hero() {
        // The hero leaps aside with 9 m/s for a third of a second when the strike begins.
        for kind in EnemyKind::ALL {
            let mut arena = Arena::new(open(), Vec3::ZERO);
            arena.add(*kind, vec3(7.0, 0.0, 0.0), None).brain.alarm(Vec3::ZERO);
            let (mut strikes, mut side, mut left) = (0, 1.0, 0.0);
            for _ in 0..90 * 60 {
                let told = arena.told.len();
                arena.step();
                if arena.told.len() > told && matches!(arena.told[told].2, Mood::Strike(_)) {
                    strikes += 1;
                    side = -side;
                    left = 0.33;
                    let away = flat(arena.hero.feet - arena.foes[0].body.feet).normalize_or(Vec3::X);
                    arena.run_to = (away.cross(Vec3::Y) * side + away * 0.6).normalize() * 9.0;
                }
                left -= STEP_SECONDS;
                if left <= 0.0 {
                    arena.run_to = Vec3::ZERO;
                }
            }
            let share = arena.blows.len() as f32 / strikes as f32;
            assert!(
                strikes >= 12 && share < 0.25,
                "{kind:?}: {} of {strikes} strikes hit",
                arena.blows.len()
            );
        }
    }
}
