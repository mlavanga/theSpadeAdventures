//! What one enemy decides in every step: notice the hero, come closer, wait for its turn, warn, strike, back off.

use glam::Vec3;
use ts_collision::{Mover, Nearby, STEP_SECONDS, Solids};
use ts_core::{EnemyKind, Rng};
use ts_rules::Trial;

use crate::attack::{Actor, Blow, Mark, Strike, Throw};
use crate::field::Field;
use crate::species::{Attack, CLOSE, Comes, Form, Gait, HIGH, Species, species};
use crate::turns::Turns;
use crate::way::Way;
use crate::{flat, heading};

/// Share of a strike at which its blow lands or its shot leaves: the same number as `ts_contracts::Act::LANDS`.
pub const LANDS: f32 = 0.35;

/// Time between two looks around, in seconds.
const LOOK: f32 = 0.15;
/// How long it still knows where the hero is after it has lost sight of him.
const GUESS: f32 = 2.5;
/// Longest run-up to an attack, and for how long it prefers other attacks after one that led nowhere.
const RUN_UP: f32 = 2.6;
const BARRED: f32 = 8.0;
/// Share of the warning in which it still turns with the hero. Afterwards he can dodge.
const FOLLOWS: f32 = 0.8;
/// A stun that is not longer than this delays a blow, but does not prevent it, neither before nor after it has begun.
const SHOCK: f32 = 0.22;
/// For how long a blow holds it up.
const FLINCH: f32 = 0.2;
/// How quickly a turn begins, compared with how quickly it gets up to its full speed on the way.
const NIMBLE: f32 = 2.2;
/// Free space between two enemies, and how close they come in the middle of a strike.
const ELBOW_ROOM: f32 = 0.9;
const TOUCH: f32 = 0.35;
/// Nobody leaps or dives when another enemy is closer to its way than this, and how far beyond the hero a dive leads.
const LANE: f32 = 0.25;
const BEYOND: f32 = 3.0;
/// What is lower than this does not stop anybody on foot.
const STEP: f32 = 0.35;
/// Enemies within this distance of the hero share the place around him. One that has less than this part of its share hurries to a
/// free side.
const AROUND: f32 = 14.0;
const CROWDED: f32 = 0.5;
/// Whoever stalks prowls within this angle to either side of the hero's back, in radians, and goes so far around him at once to get there.
/// If he looks at it from more than the second angle away, either way around is right.
const BACK: f32 = 1.0;
const ARC: f32 = 0.9;
const EITHER: f32 = 2.7;
/// It does not wait until he looks somewhere else if he is closer than this share of its usual distance.
const CORNERED: f32 = 0.6;
/// It looks for a way to his back for so many seconds without seeing him. In a thicket or before a hollow tree there may be none.
const DETOUR: f32 = 3.5;
/// A hero who is closer to its post than this share of the leash is not left alone.
const STAYS: f32 = 0.8;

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
    /// Comes out of the ground.
    Rise,
    /// A boss roars, and this phase begins.
    Roar(u8),
}

/// The upright body of another enemy.
#[derive(Clone, Copy, Debug)]
pub struct Neighbour {
    pub id: u32,
    pub feet: Vec3,
    pub radius: f32,
    pub height: f32,
}

impl Neighbour {
    pub fn new(id: u32, body: &Mover) -> Self {
        Self {
            id,
            feet: body.feet,
            radius: body.shape.radius,
            height: body.shape.height,
        }
    }

    /// Free space between two upright bodies, and the direction that leads away from this one to the body of a species that stands
    /// at `feet`. The direction is horizontal as long as their heights overlap.
    fn gap(&self, species: &Species, feet: Vec3) -> (f32, Vec3) {
        // The axes of the two capsules, between their round ends.
        let (low, high) = (feet.y + species.radius, feet.y + species.height - species.radius);
        let (bottom, top) = (self.feet.y + self.radius, self.feet.y + self.height - self.radius);
        let above = (low - top).max(0.0) - (bottom - high).max(0.0);
        let away = flat(feet - self.feet).with_y(above);
        (away.length() - species.radius - self.radius, away)
    }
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
    /// Where he looks. Horizontal, of length 1.
    pub gaze: Vec3,
    /// All enemies, itself included.
    pub others: &'a [Neighbour],
    /// Share of its life that is left.
    pub life: f32,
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
    /// From now on it stands open to every blow for so many seconds.
    pub opens: f32,
    /// This phase of a boss begins, with a roar. Phase 0 is the beginning of the fight.
    pub roars: Option<u8>,
    /// It stalks the hero and is hardly to be seen in this step.
    pub fades: bool,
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
    /// For how long it takes the way to the hero for barred, after a run-up that led nowhere.
    barred: f32,
    /// For how long it has been stunned.
    stunned: f32,
    /// For how long a blow that has hit it still holds it up.
    flinch: f32,
    /// For how long it still stands open after an attack that has missed.
    open: f32,
    /// For how long it could have attacked if the hero had not looked at it.
    watched: f32,
    /// For how long it has not seen him while it looked for a way to his back, since its last attack or since it was there.
    detour: f32,
    /// How far the fight against a boss has got. Before it begins there is no phase, and none for everybody else.
    phase: Option<u8>,
    post: Option<Vec3>,
    /// Seconds since it last noticed the hero, where he was, and whether it sees him now.
    unseen: f32,
    place: Vec3,
    sees: bool,
    look: f32,
    way: Way,
    velocity: Vec3,
    /// How fast it turns, in radians per second.
    spin: f32,
    /// Direction in which it circles.
    side: f32,
    rng: Rng,
}

impl Brain {
    /// `id` tells it apart from the others. A guard and a boss have a post. Nobody but an [`alarm`](Self::alarm) wakes a boss up. Whoever
    /// has no post and comes out of the ground begins with that.
    pub fn new(kind: EnemyKind, id: u32, seed: u64, post: Option<Vec3>) -> Self {
        let mut rng = Rng::new(seed ^ (u64::from(id) << 32), "brain");
        let (mood, lasts) = match (post, species(kind).comes) {
            (Some(_), _) => (Mood::Guard, 0.0),
            (None, Comes::Rises { lasts, .. }) => (Mood::Rise, lasts),
            (None, Comes::Runs) => (Mood::Chase, 0.0),
        };
        Self {
            kind,
            id,
            mood,
            seconds: 0.0,
            lasts,
            strike: Strike::new(0),
            mark: Mark::default(),
            pause: rng.range(0.3, 1.2),
            barred: 0.0,
            stunned: 0.0,
            flinch: 0.0,
            open: 0.0,
            watched: 0.0,
            detour: 0.0,
            phase: None,
            post,
            unseen: f32::INFINITY,
            place: Vec3::ZERO,
            sees: false,
            look: rng.range(0.0, LOOK),
            way: Way::default(),
            velocity: Vec3::ZERO,
            spin: 0.0,
            side: if rng.chance(0.5) { 1.0 } else { -1.0 },
            rng,
        }
    }

    pub fn mood(&self) -> Mood {
        self.mood
    }

    /// How long its warning, strike, recovery, staggering, rising or roaring lasts if nothing holds it up, or 0 if that is not known.
    pub fn lasts(&self) -> f32 {
        match self.mood {
            Mood::Strike(index) => self.attack(index).lasts,
            _ => self.lasts,
        }
    }

    /// How much of that is over, from 0 to 1.
    pub fn share(&self) -> f32 {
        let seconds = match self.mood {
            Mood::Strike(_) => self.strike.seconds,
            _ => self.seconds,
        };
        let lasts = self.lasts();
        if lasts > 0.0 { (seconds / lasts).min(1.0) } else { 0.0 }
    }

    pub fn species(&self) -> &'static Species {
        species(self.kind)
    }

    /// Where its attack will land, as long as it warns or strikes: there the player sees a ring or the end of a ray. It goes with the hero
    /// for the greater part of the warning and then stays where it is.
    pub fn mark(&self) -> Option<Vec3> {
        matches!(self.mood, Mood::Windup(_) | Mood::Strike(_)).then_some(self.mark.lands)
    }

    fn attack(&self, index: u8) -> &'static Attack {
        &self.species().attacks[usize::from(index)]
    }

    /// Whether it knows about the hero.
    pub fn is_alert(&self) -> bool {
        self.unseen < self.species().memory
    }

    /// Whether it still knows where the hero is, also behind a trunk. Later it only knows where he was.
    fn knows_his_place(&self) -> bool {
        self.unseen < GUESS
    }

    /// Tells it where the hero is: an ambush, a companion that calls, a blow out of the dark.
    pub fn alarm(&mut self, place: Vec3) {
        self.unseen = 0.0;
        self.place = place;
    }

    /// A blow that hurts, but does not make it stagger, holds up the one that it announces. It bounces off armour.
    pub fn flinch(&mut self) {
        if !self.is_guarded() {
            self.flinch = FLINCH;
        }
    }

    /// `Plan::blow` of this step has done nothing to the hero, because he has rolled through it. So it has missed, and whoever stands
    /// open after a miss does so now.
    pub fn dodged(&mut self) {
        self.strike.has_hit = false;
    }

    /// Whether its armour holds: blows do little to it and nothing stuns it.
    pub fn is_guarded(&self) -> bool {
        self.species().armour && self.open <= 0.0
    }

    /// Nothing interrupts whoever comes out of the ground or roars. A stun only makes it last longer.
    fn is_unmoved(&self) -> bool {
        matches!(self.mood, Mood::Rise | Mood::Roar(_))
    }

    /// A hard blow interrupts it.
    pub fn stagger(&mut self, seconds: f32, turns: &mut Turns) {
        if self.is_unmoved() {
            return;
        }
        turns.give_back(self.id);
        // It has to collect itself before it strikes again.
        self.pause = self.pause.max(seconds + 0.3);
        self.velocity = Vec3::ZERO;
        if self.open > seconds {
            self.stay_down();
        } else {
            self.enter(Mood::Reel, seconds);
        }
    }

    /// Gives up what it was about to do, for example because it is stunned.
    fn break_off(&mut self, turns: &mut Turns) {
        if self.is_unmoved() {
            return;
        }
        turns.give_back(self.id);
        self.velocity = Vec3::ZERO;
        if self.open > 0.0 {
            self.stay_down();
        } else if !matches!(self.mood, Mood::Guard | Mood::Return) {
            self.enter(Mood::Chase, 0.0);
        }
    }

    /// No blow and no stun helps whoever stands open to his feet before the time is over.
    fn stay_down(&mut self) {
        if self.mood != Mood::Recover {
            self.enter(Mood::Recover, self.open);
        }
    }

    /// From now on it stands open for so many seconds, unless there are none.
    fn open_up(&mut self, seconds: f32, plan: &mut Plan) {
        if seconds > 0.0 {
            plan.opens = seconds;
            self.open = self.open.max(seconds);
            self.lasts = self.lasts.max(self.seconds + seconds);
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
        self.barred = (self.barred - STEP_SECONDS).max(0.0);
        self.open = (self.open - STEP_SECONDS).max(0.0);
        if scene.life >= 1.0 && matches!(self.mood, Mood::Guard | Mood::Return) {
            // Whole again, at its post or on the way there: whoever comes now has a new fight before him.
            self.phase = None;
        }
        self.perceive(scene, nearby, &mut plan);
        if scene.pace <= 0.0 {
            // A short shock only makes it lose time, in a warning as in a strike. A longer one also ends what it was about to do.
            // The time in which it stands open goes on.
            if self.open <= 0.0 {
                self.seconds -= STEP_SECONDS;
            }
            self.stunned += STEP_SECONDS;
            if self.stunned > SHOCK {
                self.break_off(turns);
            }
            self.spin = 0.0;
            return plan;
        }
        self.stunned = 0.0;
        if self.flinch > 0.0 {
            self.flinch -= STEP_SECONDS;
            if matches!(self.mood, Mood::Windup(_)) {
                self.seconds -= STEP_SECONDS;
            }
        }
        if scene.is_distracted && self.open <= 0.0 && !self.is_unmoved() {
            self.break_off(turns);
            // Snaps at what circles around its head.
            plan.look = heading(scene.yaw + 0.8 * self.side);
            plan.turn = 0.7 * self.species().turn * STEP_SECONDS;
            self.swing(scene, &mut plan);
            return plan;
        }
        if let Some(phase) = self.next_phase(scene) {
            self.roar(phase, turns, &mut plan);
        }
        self.decide(scene, field, nearby, turns, &mut plan);
        // Its veil falls with the warning.
        plan.fades = self.species().stalks && matches!(self.mood, Mood::Chase | Mood::Close(_) | Mood::Retreat);
        self.shove(scene, &mut plan);
        plan.turn *= scene.pace;
        self.swing(scene, &mut plan);
        self.way.check(scene.body.feet, plan.wish, &mut self.rng);
        plan
    }

    /// Gives a turn weight: it begins gently and ends so.
    fn swing(&mut self, scene: &Scene, plan: &mut Plan) {
        let species = self.species();
        let quickness = species.turn * species.haste / species.speed * NIMBLE;
        let most = plan.turn / STEP_SECONDS;
        let wanted = if plan.look == Vec3::ZERO {
            0.0
        } else {
            let look = libm::atan2f(-plan.look.x, -plan.look.z);
            let left = libm::remainderf(look - scene.yaw, std::f32::consts::TAU);
            // As fast as it can still stop where it wants to look.
            let speed = (2.0 * quickness * left.abs()).sqrt().min(left.abs() / STEP_SECONDS);
            left.signum() * speed.min(most)
        };
        self.spin += (wanted - self.spin).clamp(-quickness * STEP_SECONDS, quickness * STEP_SECONDS);
        let turn = self.spin * STEP_SECONDS;
        (plan.look, plan.turn) = (heading(scene.yaw + turn), turn.abs());
    }

    /// Looks and listens.
    fn perceive(&mut self, scene: &Scene, nearby: &mut Nearby, plan: &mut Plan) {
        self.unseen += STEP_SECONDS;
        let Some(prey) = scene.prey else {
            self.sees = false;
            return;
        };
        if self.knows_his_place() {
            self.place = prey.feet;
        }
        self.look -= STEP_SECONDS;
        if self.look > 0.0 {
            return;
        }
        self.look = LOOK;
        let was_alert = self.is_alert();
        let waits = self.kind.is_boss() && self.mood == Mood::Guard;
        if (scene.is_at_altar || waits) && !was_alert {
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
                    return;
                }
                self.hover(scene, plan);
                if let Some(prey) = scene.prey.filter(|_| self.kind.is_boss()) {
                    // It waits for him, turned to where he is.
                    plan.look = flat(prey.feet - me);
                    plan.turn = turn;
                }
            }
            Mood::Return => {
                let post = self.post.unwrap_or(me);
                if self.is_alert() && self.is_near_the_post() {
                    self.enter(Mood::Chase, 0.0);
                } else if flat(post - me).length() < 1.5 {
                    self.enter(Mood::Guard, 0.0);
                    if self.kind.is_boss() {
                        // It has peace until he comes back to it.
                        self.unseen = f32::INFINITY;
                    }
                } else {
                    self.go(scene, field, nearby, post, species.speed * 0.7, plan);
                }
            }
            Mood::Chase => {
                // A charge may carry it far away. It comes back if the hero is still there.
                let is_away = self.post.is_some_and(|post| flat(me - post).length() > species.leash);
                let is_far = is_away && !self.is_near_the_post();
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
                    && let Some(index) = self.choose(scene, field, nearby)
                    && self.dares(scene)
                {
                    if self.kind.is_boss() || turns.take(self.id, scene.trial) {
                        (self.watched, self.detour) = (0.0, 0.0);
                        self.enter(Mood::Close(index), 0.0);
                        return;
                    }
                    if species.stalks {
                        // Those before it are in its way most of the time.
                        turns.keep(self.id);
                    }
                }
                self.chase(scene, field, nearby, plan);
            }
            Mood::Close(index) => {
                let attack = self.attack(index);
                let gap = self.gap(scene);
                let fits = scene.prey.is_some() && self.sees && self.suits(attack, scene);
                let is_near = !matches!(attack.form, Form::Swipe { .. }) || gap <= CLOSE * attack.reach.1;
                if !fits || self.seconds > RUN_UP {
                    if fits && !is_near && flat(scene.prey.map_or(Vec3::ZERO, |prey| prey.velocity)).length() < 1.0 {
                        // He stands still and yet it does not get to him.
                        self.barred = BARRED;
                    }
                    turns.give_back(self.id);
                    self.pause = 0.5;
                    self.enter(Mood::Chase, 0.0);
                    return;
                }
                plan.look = flat(self.place - me);
                plan.turn = turn;
                let is_ahead = plan.look.normalize_or_zero().dot(heading(scene.yaw)) > 0.85;
                if is_near && is_ahead {
                    let warning = attack.warning * scene.trial.warning;
                    self.enter(Mood::Windup(index), warning);
                    self.take_aim(attack, scene, nearby);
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
                    self.take_aim(self.attack(index), scene, nearby);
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
                let actor = self.actor(scene);
                let stroke = self.strike.step(attack, &actor, nearby);
                (plan.leap, plan.blow, plan.throw) = (stroke.leap, stroke.blow, stroke.throw);
                let missed = self.strike.opens(attack, stroke.is_over);
                self.open_up(stroke.crash.max(missed), plan);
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
                    self.pause = attack.pause * scene.trial.cooldown * self.rng.range(0.85, 1.35) / self.haste();
                    self.enter(Mood::Recover, attack.recovery.max(self.open));
                }
            }
            Mood::Recover => {
                self.hover(scene, plan);
                // The hero may have rolled through the last moment of the strike.
                let missed = self.strike.opens(self.attack(self.strike.attack), true);
                self.open_up(missed, plan);
                if self.open <= 0.0 {
                    plan.look = flat(self.place - me);
                    plan.turn = 0.4 * turn;
                }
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
                // Whoever shares its side of the hero with others backs off to where there is more room, and whoever stalks to where he
                // does not look.
                let is_wrong_here = if species.stalks {
                    self.sneak(scene) > BACK
                } else {
                    self.spread(scene, away)
                };
                let aside = if is_wrong_here { 1.6 } else { 0.6 };
                let goal = me + (away + away.cross(Vec3::Y) * (aside * self.side)) * 4.0;
                self.go(scene, field, nearby, goal, 0.7 * species.speed, plan);
                plan.look = flat(self.place - me);
                plan.turn = turn;
                if self.seconds >= self.lasts || self.gap(scene) > species.circle {
                    if self.rng.chance(0.4) {
                        self.side = -self.side;
                    }
                    self.enter(Mood::Chase, 0.0);
                }
            }
            Mood::Reel | Mood::Rise | Mood::Roar(_) => {
                self.hover(scene, plan);
                if self.mood != Mood::Reel {
                    plan.look = flat(self.place - me);
                    plan.turn = turn;
                }
                if self.mood == Mood::Rise && self.seconds <= STEP_SECONDS {
                    plan.begins = Some((self.mood, self.lasts));
                }
                if self.seconds >= self.lasts {
                    self.enter(Mood::Chase, 0.0);
                }
            }
        }
    }

    /// The hero is where it does not leave him alone.
    fn is_near_the_post(&self) -> bool {
        let reach = STAYS * self.species().leash;
        self.post.is_none_or(|post| self.place.distance(post) < reach)
    }

    /// The phase of a boss that begins now: the first one when somebody wakes it up or comes back to it when it is whole again, the others
    /// when it has lost enough of its life. It ends its strike first, and whoever has brought it down may use that.
    fn next_phase(&self, scene: &Scene) -> Option<u8> {
        let is_new = self.kind.is_boss() && self.phase.is_none() && self.is_alert();
        match self.mood {
            Mood::Guard => is_new.then_some(0),
            Mood::Return => (is_new && self.is_near_the_post()).then_some(0),
            Mood::Strike(_) | Mood::Rise | Mood::Roar(_) => None,
            _ if self.open > 0.0 => None,
            _ => {
                let now = self.phase.unwrap_or(0);
                let next = self.species().phases.get(usize::from(now))?;
                (scene.life < next.below).then_some(now + 1)
            }
        }
    }

    fn roar(&mut self, phase: u8, turns: &mut Turns, plan: &mut Plan) {
        turns.give_back(self.id);
        self.phase = Some(phase);
        self.enter(Mood::Roar(phase), self.species().roars);
        plan.begins = Some((self.mood, self.lasts));
        plan.roars = Some(phase);
    }

    /// Factor of its speed, and of how often it attacks.
    fn haste(&self) -> f32 {
        let phase = self.phase.and_then(|phase| usize::from(phase).checked_sub(1));
        let phase = phase.and_then(|index| self.species().phases.get(index));
        phase.map_or(1.0, |phase| phase.haste)
    }

    fn actor<'a>(&self, scene: &Scene<'a>) -> Actor<'a> {
        Actor {
            solids: scene.solids,
            body: scene.body,
            forward: heading(scene.yaw),
            prey: scene.prey,
            mark: self.mark,
            hand: self.species().eyes + 0.15,
            foresight: scene.trial.foresight,
        }
    }

    /// Follows the hero with the attack that it announces. Nothing that happens later changes where it lands.
    fn take_aim(&mut self, attack: &Attack, scene: &Scene, nearby: &mut Nearby) {
        self.mark = Mark {
            feet: self.place,
            velocity: scene.prey.map_or(Vec3::ZERO, |prey| prey.velocity),
            age: 0.0,
            lands: self.place,
        };
        // As if it stopped following him now.
        let seconds = (1.0 - FOLLOWS) * self.lasts + LANDS * attack.lasts;
        self.mark.lands = self.actor(scene).lands(attack, seconds, nearby);
    }

    /// Horizontal distance between its middle and that of the hero.
    fn gap(&self, scene: &Scene) -> f32 {
        flat(self.place - scene.body.feet).length()
    }

    /// Whether an attack makes sense from here, perhaps after a run-up.
    fn suits(&self, attack: &Attack, scene: &Scene) -> bool {
        let below = if attack.form.is_on_ground() {
            scene.solids.ground(self.place.x, self.place.z)
        } else {
            scene.body.feet.y
        };
        self.species()
            .span(attack, self.place.y - below, self.barred > 0.0)
            .is_some_and(|(near, far)| (near..=far).contains(&self.gap(scene)))
    }

    /// Whether no other enemy is in the way of an attack that carries it through the air.
    fn has_a_lane(&self, attack: &Attack, scene: &Scene) -> bool {
        let beyond = match attack.form {
            Form::Swipe { .. } | Form::Throw { .. } | Form::Erupt { .. } | Form::Beam { .. } => return true,
            Form::Leap { .. } => 0.0,
            Form::Dive { .. } | Form::Charge { .. } => BEYOND,
        };
        let species = self.species();
        let me = scene.body.feet;
        let way = self.place - me;
        let way = way + way.normalize_or_zero() * beyond;
        let pieces = (way.length() / species.radius).ceil().max(1.0) as u32;
        scene.others.iter().filter(|other| other.id != self.id).all(|other| {
            let (now, _) = other.gap(species, me);
            // Whoever is beside it already is passed.
            (1..=pieces).all(|i| {
                let (gap, _) = other.gap(species, me + way * (i as f32 / pieces as f32));
                gap > LANE.min(now)
            })
        })
    }

    /// Whether somebody who attacks on foot fits through up to the hero. What stands behind him is another matter.
    fn has_a_way(&self, attack: &Attack, scene: &Scene, field: &mut Field, nearby: &mut Nearby) -> bool {
        if !matches!(attack.form, Form::Charge { .. }) {
            return true;
        }
        let (me, radius) = (scene.body.feet, self.species().radius);
        let way = self.place - me;
        let apart = flat(way).length();
        // Up to where it touches him.
        let way = way * ((apart - radius - 0.6).max(0.0) / apart.max(radius));
        // The field knows the slopes, but it is too coarse for a trunk that stands half in the way.
        let from = me + Vec3::Y * (radius + STEP);
        let trunk = scene.solids.cast(nearby, from, way, radius);
        trunk.is_none_or(|hit| hit.capsule.is_none()) && field.is_open(scene.solids, me, me + way, radius)
    }

    /// Draws one of the attacks that make sense now.
    fn choose(&mut self, scene: &Scene, field: &mut Field, nearby: &mut Nearby) -> Option<u8> {
        if !self.sees || scene.prey.is_none() {
            return None;
        }
        let mut sum = 0.0;
        let mut chosen = None;
        let phase = self.phase.unwrap_or(0);
        for (index, attack) in self.species().attacks.iter().enumerate() {
            if attack.phase <= phase
                && self.suits(attack, scene)
                && self.has_a_lane(attack, scene)
                && self.has_a_way(attack, scene, field, nearby)
            {
                sum += attack.chance;
                if self.rng.unit() * sum < attack.chance {
                    chosen = Some(index as u8);
                }
            }
        }
        chosen
    }

    /// The angle between it and the back of the hero, from 0 behind him to pi before his eyes. Chooses the side on which it gets there
    /// sooner.
    fn sneak(&mut self, scene: &Scene) -> f32 {
        let (out, back) = (flat(scene.body.feet - self.place), -scene.gaze);
        let turn = libm::atan2f(out.cross(back).y, out.dot(back));
        if (0.5 * BACK..EITHER).contains(&turn.abs()) {
            // `side` is 1 in the direction of falling angles.
            self.side = -turn.signum();
        }
        turn.abs()
    }

    /// Whether it wants to attack now that it can. Whoever stalks waits until the hero looks somewhere else, but not for ever.
    fn dares(&mut self, scene: &Scene) -> bool {
        let species = self.species();
        if !species.stalks || self.detour > DETOUR {
            return true;
        }
        let is_watched = self.sneak(scene) > std::f32::consts::FRAC_PI_2 && self.gap(scene) > CORNERED * species.circle;
        self.watched = if is_watched { self.watched + STEP_SECONDS } else { 0.0 };
        !is_watched || self.watched > species.patience
    }

    /// Goes around the hero as long as he may see it, unless it has found no way to his back. Returns whether it does.
    fn slink(&mut self, scene: &Scene, field: &mut Field, nearby: &mut Nearby, keeps: f32, plan: &mut Plan) -> bool {
        let is_behind = self.sneak(scene) <= BACK;
        if !self.sees {
            self.detour += STEP_SECONDS;
        } else if is_behind {
            self.detour = 0.0;
        }
        if is_behind || self.detour > DETOUR {
            return false;
        }
        let species = self.species();
        let out = flat(scene.body.feet - self.place).normalize_or(-scene.gaze);
        let way = out * libm::cosf(ARC) + out.cross(Vec3::Y) * (self.side * libm::sinf(ARC));
        // Not into a trunk.
        let places = [1.0, 1.25, 0.8].map(|share| self.place + way * (share * keeps));
        let goal = places
            .into_iter()
            .find(|goal| field.is_free(scene.solids, *goal, species.radius));
        self.go(scene, field, nearby, goal.unwrap_or(places[0]), species.speed, plan);
        true
    }

    /// Comes closer until it is near enough, and moves around the hero there.
    fn chase(&mut self, scene: &Scene, field: &mut Field, nearby: &mut Nearby, plan: &mut Plan) {
        let species = self.species();
        let me = scene.body.feet;
        if species.is_rooted() {
            self.hover(scene, plan);
            plan.look = flat(self.place - me);
            plan.turn = species.turn * STEP_SECONDS;
            return;
        }
        let out = flat(me - self.place);
        let gap = out.length();
        let rise = self.place.y - me.y;
        let keeps = species.keeps(rise, self.barred > 0.0, self.phase.unwrap_or(0));
        // From below a platform it does not see who stands on it, so it runs around him until it does.
        let searches = !self.sees && rise > HIGH && !species.flies() && gap < keeps + 3.0;
        if species.stalks && self.knows_his_place() && self.slink(scene, field, nearby, keeps, plan) {
            return;
        }
        if !searches && (gap > keeps + 1.5 || !self.sees) {
            self.go(scene, field, nearby, self.place, species.speed, plan);
            if self.way.is_stuck() || !self.sees {
                return;
            }
            plan.look = plan.wish;
            return;
        }
        let out = out.normalize_or(-heading(scene.yaw));
        // Whoever stalks is behind him now and stays there.
        let is_crowded = (searches || !species.stalks) && self.spread(scene, out);
        let along = out.cross(Vec3::Y) * self.side;
        let goal = me + (along + out * ((keeps - gap) * 0.8).clamp(-1.5, 1.5)) * 2.5;
        if !species.flies() && !field.is_open(scene.solids, me, me + along * 1.2, species.radius) {
            self.side = -self.side;
        }
        let speed = if searches {
            species.speed
        } else if is_crowded {
            0.5 * (species.stroll + species.speed)
        } else {
            species.stroll
        };
        self.go(scene, field, nearby, goal, speed, plan);
        if !searches {
            plan.look = -out;
        }
        plan.turn = species.turn * STEP_SECONDS;
    }

    /// Turns to the side on which there is more room around the hero, so that a group surrounds him instead of standing in a row.
    /// `out` leads from him to it. Returns whether it is crowded here.
    fn spread(&mut self, scene: &Scene, out: Vec3) -> bool {
        use std::f32::consts::TAU;
        // Angles to the next one on either side, and how many share the place.
        let (mut left, mut right) = (TAU, TAU);
        let mut sharing = 1.0;
        for other in scene.others.iter().filter(|other| other.id != self.id) {
            let way = flat(other.feet - self.place);
            if way.length() > AROUND {
                continue;
            }
            sharing += 1.0;
            let way = way.normalize_or(-out);
            let ahead = libm::atan2f(out.cross(way).y, out.dot(way));
            // Of two in the same direction the younger one goes to the left.
            let ahead = if ahead.abs() < 1e-3 {
                if other.id < self.id { -1e-3 } else { 1e-3 }
            } else {
                ahead
            };
            left = left.min(ahead.rem_euclid(TAU));
            right = right.min((-ahead).rem_euclid(TAU));
        }
        // Whoever has most of its share of the circle walks on as it likes.
        let nearest = left.min(right) * sharing / TAU;
        if nearest < 0.8 && (left - right).abs() > 0.4 {
            // `side` is 1 in the direction of falling angles.
            self.side = if left > right { -1.0 } else { 1.0 };
        }
        nearest < CROWDED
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
            Gait::Rooted => Vec3::ZERO,
        };
        self.steer(direction * speed * self.haste() * scene.pace);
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
        if self.species().is_rooted() {
            plan.wish = Vec3::ZERO;
            return;
        }
        if matches!(self.mood, Mood::Strike(_)) {
            self.pass(scene, plan);
            return;
        }
        let species = self.species();
        let me = scene.body.feet;
        let mut push = Vec3::ZERO;
        for other in scene.others.iter().filter(|other| other.id != self.id) {
            let (gap, away) = other.gap(species, me);
            if gap < ELBOW_ROOM {
                let away = if species.flies() { away } else { flat(away) };
                // Two in the same place part in different directions.
                let direction = away.normalize_or(heading(self.id as f32));
                push += direction * ((ELBOW_ROOM - gap) / ELBOW_ROOM).min(1.5);
                // Nobody walks into another one.
                plan.wish -= direction * plan.wish.dot(direction).min(0.0) * (1.0 - gap / ELBOW_ROOM).clamp(0.0, 1.0);
            }
        }
        // Whoever stands open or comes out of the ground does not step aside.
        if self.open <= 0.0 && self.mood != Mood::Rise {
            plan.wish += push * species.stroll;
        }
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

    /// In a dive, a leap or a charge nobody gives way, but it slides past whoever has come into its way.
    fn pass(&self, scene: &Scene, plan: &mut Plan) {
        let species = self.species();
        let runs = matches!(self.attack(self.strike.attack).form, Form::Charge { .. });
        for other in scene.others.iter().filter(|other| other.id != self.id) {
            let (gap, away) = other.gap(species, scene.body.feet);
            if gap > TOUCH {
                continue;
            }
            let direction = away.normalize_or(heading(self.id as f32));
            if species.flies() {
                plan.wish -= direction * plan.wish.dot(direction).min(0.0);
                plan.wish += direction * (4.0 * (TOUCH - gap));
            } else if runs {
                let aside = flat(direction).normalize_or(heading(self.id as f32));
                plan.wish -= aside * plan.wish.dot(aside).min(0.0);
                plan.wish += aside * (4.0 * (TOUCH - gap));
            } else if scene.body.ground.is_none() && plan.leap.is_none() {
                let velocity = scene.body.velocity;
                let toward = velocity.dot(flat(direction));
                if toward < 0.0 {
                    plan.leap = Some(velocity - flat(direction) * toward);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    mod forms;
    mod lords;
    mod stalking;

    use glam::vec3;
    use ts_collision::Capsule;
    use ts_core::Difficulty;
    use ts_rules::trial;

    use super::*;
    use crate::field::tests::{plain, trunk};
    use crate::shot::{Landing, Shot};

    /// Everybody but the lords: `lords` tries those.
    const TRIED: [EnemyKind; 9] = [
        EnemyKind::RagnoTessitore,
        EnemyKind::DroneSegatore,
        EnemyKind::TrollDiFango,
        EnemyKind::GiaguaroDOmbra,
        EnemyKind::SentinellaTrivella,
        EnemyKind::TrollDelleRadici,
        EnemyKind::PiantaCarnivora,
        EnemyKind::TorrettaLaser,
        EnemyKind::TrollDiPietra,
    ];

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
        /// Step, who and for how many seconds he stands open from now on.
        opened: Vec<(u32, u32, f32)>,
        /// Step, who and which phase begins.
        roars: Vec<(u32, u32, u8)>,
        steps: u32,
        /// Velocity of the hero, and where he looks as long as he stands.
        run_to: Vec3,
        gaze: Vec3,
        /// For how long no blow hurts him, as in a roll.
        untouchable: f32,
        is_at_altar: bool,
    }

    struct Foe {
        brain: Brain,
        body: Mover,
        yaw: f32,
        /// Velocity from blows.
        push: Vec3,
        pace: f32,
        is_distracted: bool,
        /// Share of its life, and whether it is veiled in this step.
        life: f32,
        fades: bool,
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
                opened: Vec::new(),
                roars: Vec::new(),
                steps: 0,
                run_to: Vec3::ZERO,
                gaze: Vec3::X,
                untouchable: 0.0,
                is_at_altar: false,
            }
        }

        fn add(&mut self, kind: EnemyKind, at: Vec3, post: Option<Vec3>) -> &mut Foe {
            let id = self.foes.len() as u32;
            self.foes.push(Foe {
                brain: Brain::new(kind, id, 1, post),
                body: Mover::at(species(kind).shape(), at),
                yaw: 0.0,
                push: Vec3::ZERO,
                pace: 1.0,
                is_distracted: false,
                life: 1.0,
                fades: false,
            });
            self.foes.last_mut().expect("just added")
        }

        fn step(&mut self) {
            self.steps += 1;
            self.field.step();
            self.turns.step();
            self.untouchable -= STEP_SECONDS;
            self.hero.walk(&self.solids, &mut self.nearby, self.run_to);
            // Whoever runs looks where he runs.
            self.gaze = flat(self.run_to).normalize_or(self.gaze);
            let others: Vec<Neighbour> = self
                .foes
                .iter()
                .map(|foe| Neighbour::new(foe.brain.id, &foe.body))
                .collect();
            for foe in &mut self.foes {
                let scene = Scene {
                    solids: &self.solids,
                    body: &foe.body,
                    yaw: foe.yaw,
                    prey: Some(&self.hero),
                    is_at_altar: self.is_at_altar,
                    gaze: self.gaze,
                    others: &others,
                    life: foe.life,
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
                    foe.body.fly(&self.solids, &mut self.nearby, plan.wish + foe.push);
                } else {
                    foe.body.walk(&self.solids, &mut self.nearby, plan.wish + foe.push);
                }
                let id = foe.brain.id;
                self.told.extend(plan.begins.map(|(mood, _)| (self.steps, id, mood)));
                if let Some(blow) = plan.blow {
                    if self.untouchable > 0.0 {
                        foe.brain.dodged();
                    } else {
                        self.blows.push((self.steps, id, foe.brain.attack(blow.attack).damage));
                    }
                }
                if plan.opens > 0.0 {
                    self.opened.push((self.steps, id, plan.opens));
                }
                self.roars.extend(plan.roars.map(|phase| (self.steps, id, phase)));
                foe.fades = plan.fades;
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
        for kind in &TRIED {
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
        for kind in &TRIED {
            let mut arena = Arena::new(open(), Vec3::ZERO);
            arena.add(*kind, vec3(12.0, 0.0, 0.0), None).brain.alarm(Vec3::ZERO);
            // From time to time he is somewhere else.
            for place in 0..12 {
                arena.hero = Mover::at(ts_collision::Shape::HERO, vec3([0.0, 13.0][place % 2], 0.02, 0.0));
                arena.run(10.0);
            }
            // The jaguar backs off again after its leap. It strikes with its claws at whoever runs after it.
            if species(*kind).stalks {
                for _ in 0..60 * 20 {
                    arena.run_to = flat(arena.foes[0].body.feet - arena.hero.feet).normalize_or_zero() * 6.0;
                    arena.step();
                }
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
        // Whoever is rooted would stand too far away for its attacks.
        let walks = |kind: &EnemyKind| !species(*kind).is_rooted();
        let new: Vec<EnemyKind> = TRIED[3..].iter().copied().filter(walks).collect();
        for kinds in [&TRIED[..3], &new] {
            let mut arena = Arena::new(open(), Vec3::ZERO);
            for i in 0..6 {
                let kind = kinds[i % kinds.len()];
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
        for kind in &TRIED {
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
        for kind in &TRIED {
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
    fn blows_and_short_shocks_hold_up_a_warning_but_do_not_prevent_the_blow() {
        for kind in &TRIED {
            // Seconds from the warning to the strike when something happens to it a moment after the warning has begun.
            let warned = |shock: f32, is_hit: bool| {
                let mut arena = Arena::new(open(), Vec3::ZERO);
                arena.add(*kind, vec3(5.0, 0.0, 0.0), None).brain.alarm(Vec3::ZERO);
                while !matches!(arena.foes[0].brain.mood, Mood::Windup(_)) {
                    arena.step();
                }
                arena.run(0.1);
                if is_hit {
                    arena.foes[0].brain.flinch();
                }
                arena.foes[0].pace = if shock > 0.0 { 0.0 } else { 1.0 };
                arena.run(shock);
                arena.foes[0].pace = 1.0;
                let mut seconds = 0.1 + shock;
                while matches!(arena.foes[0].brain.mood, Mood::Windup(_)) {
                    arena.step();
                    seconds += STEP_SECONDS;
                }
                (seconds, matches!(arena.foes[0].brain.mood, Mood::Strike(_)))
            };
            let (usual, strikes) = warned(0.0, false);
            assert!(strikes);
            let (hit, strikes) = warned(0.0, true);
            // Blows bounce off armour.
            let held_up = if species(*kind).armour { 0.0 } else { FLINCH };
            assert!(
                strikes && (hit - usual - held_up).abs() < 0.03,
                "{kind:?}: {usual} {hit}"
            );
            let (shocked, strikes) = warned(0.15, false);
            assert!(
                strikes && (shocked - usual - 0.15).abs() < 0.03,
                "{kind:?}: {usual} {shocked}"
            );
            assert!(!warned(0.4, false).1, "{kind:?} strikes in spite of a long shock");
        }
    }

    #[test]
    fn a_short_shock_delays_a_strike_and_only_a_long_one_prevents_it() {
        for kind in &TRIED {
            // How often it hits a hero who stands still, of so many strikes with each of its attacks, when something happens to it
            // in the middle of the strike.
            let hits = |happens: &dyn Fn(&mut Foe, &mut Turns) -> f32| {
                let attacks = species(*kind).attacks.len();
                let (mut strikes, mut hits) = (vec![0; attacks], vec![0; attacks]);
                for round in 0..60 {
                    let mut arena = Arena::new(open(), Vec3::ZERO);
                    // It begins where one attack after the other makes sense.
                    let (near, far) = species(*kind).attacks[round % attacks].reach;
                    let foe = arena.add(*kind, vec3(0.5 * (near + far), 0.0, 0.0), None);
                    foe.brain = Brain::new(*kind, 0, round as u64, None);
                    foe.brain.alarm(Vec3::ZERO);
                    let index = loop {
                        arena.step();
                        match arena.foes[0].brain.mood {
                            Mood::Strike(index) => break usize::from(index),
                            _ => assert!(arena.steps < 60 * 60, "{kind:?} does not strike"),
                        }
                    };
                    // The moment moves through the first third of the strike: nothing has landed yet.
                    let early = LANDS * species(*kind).attacks[index].lasts * [0.1, 0.4, 0.7, 0.9][round % 4];
                    arena.run(early);
                    if !arena.blows.is_empty() || !arena.shots.is_empty() {
                        continue;
                    }
                    let shock = happens(&mut arena.foes[0], &mut arena.turns);
                    arena.foes[0].pace = if shock > 0.0 { 0.0 } else { 1.0 };
                    arena.run(shock);
                    arena.foes[0].pace = 1.0;
                    strikes[index] += 1;
                    while matches!(arena.foes[0].brain.mood, Mood::Strike(_)) {
                        arena.step();
                    }
                    // What has left its hand is still on the way, but it does not begin again.
                    arena.told.clear();
                    while arena.told.is_empty() && !arena.shots.is_empty() {
                        arena.step();
                    }
                    hits[index] += u32::from(!arena.blows.is_empty());
                }
                assert!(
                    strikes.iter().all(|strikes| *strikes >= 4),
                    "{kind:?} strikes too rarely: {strikes:?}"
                );
                (strikes, hits)
            };
            let share = |(strikes, hits): (Vec<u32>, Vec<u32>)| -> Vec<f32> {
                let each = strikes.iter().zip(&hits);
                each.map(|(strikes, hits)| *hits as f32 / *strikes as f32).collect()
            };
            let usual = share(hits(&|_, _| 0.0));
            // What the glove gives with its two blows, now and before, and the longest one that counts as short.
            for shock in [0.06, 0.1, 0.12, 0.18, 0.2] {
                let shocked = share(hits(&|_, _| shock));
                for (index, (shocked, usual)) in shocked.iter().zip(&usual).enumerate() {
                    assert!(
                        *usual > 0.8 && *shocked > usual - 0.15,
                        "{kind:?}: attack {index} hits {shocked:.2} after a shock of {shock} s, {usual:.2} without one"
                    );
                }
            }
            for shock in [0.3, 0.6] {
                let (strikes, hits) = hits(&|_, _| shock);
                assert_eq!(
                    hits.iter().sum::<u32>(),
                    0,
                    "{kind:?} strikes in spite of {shock} s: {hits:?} of {strikes:?}"
                );
            }
            let (strikes, hits) = hits(&|foe, turns| {
                foe.brain.stagger(0.5, turns);
                0.0
            });
            assert_eq!(
                hits.iter().sum::<u32>(),
                0,
                "{kind:?} strikes although it staggers: {hits:?} of {strikes:?}"
            );
        }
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

    /// How often somebody strikes at a hero who stands still in this place.
    fn strikes(kind: EnemyKind, solids: Solids, hero: Vec3, seconds: f32) -> usize {
        let mut arena = Arena::new(solids, hero);
        // Whoever cannot come closer begins within its reach.
        let share = if species(kind).is_rooted() { 0.5 } else { 1.0 };
        arena.add(kind, vec3(15.0, 0.0, 9.0) * share, None).brain.alarm(hero);
        arena.run(seconds);
        assert!(
            arena.hero.feet.distance(hero) < 1.0,
            "the hero has fallen to {}",
            arena.hero.feet
        );
        let is_strike = |told: &&(u32, u32, Mood)| matches!(told.2, Mood::Strike(_));
        arena.told.iter().filter(is_strike).count()
    }

    #[test]
    fn a_spider_below_a_platform_stays_within_the_reach_of_its_web() {
        // The platforms of the forest are 9 to 12 m high.
        for height in [4.0, 6.0, 8.0, 9.0, 10.0, 11.0, 12.0] {
            let floor = ts_collision::Floor {
                center: vec3(0.0, height, 0.0),
                radius: 3.2,
            };
            let solids = Solids::new(120.0, 121, |_, _| 0.0, vec![trunk(0.0, 0.0, 1.1)], vec![floor]);
            let hero = vec3(2.7, height + 0.02, 0.0);
            let strikes = strikes(EnemyKind::RagnoTessitore, solids, hero, 40.0);
            assert!(strikes >= 5, "{strikes} webs in 40 s at a hero {height} m above it");
        }
    }

    #[test]
    fn at_every_height_everybody_keeps_a_distance_from_which_it_can_strike() {
        let mut dead = Vec::new();
        for kind in &TRIED {
            // Not everybody has an attack that needs no way up to the hero: the drill has none, the jaguar and the root troll have one
            // for low places.
            let species = species(*kind);
            let reaches = |height: &f32| {
                let mut attacks = species.attacks.iter();
                attacks.any(|attack| {
                    !matches!(attack.form, Form::Swipe { .. }) && species.span(attack, *height, true).is_some()
                })
            };
            // On the stump of a tree that nobody climbs, too broad for the arms of a troll.
            let heights = [0.6, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0, 2.2, 2.4, 2.6, 2.8, 3.2, 4.0];
            let tried = heights.iter().filter(|height| reaches(height)).count();
            let wanted = match kind {
                EnemyKind::SentinellaTrivella => 0,
                EnemyKind::GiaguaroDOmbra => 7,
                EnemyKind::TrollDelleRadici => 6,
                _ => heights.len(),
            };
            assert_eq!(tried, wanted, "{kind:?}");
            for height in heights.into_iter().filter(reaches) {
                let broad = 1.7;
                let stump = Capsule::new(vec3(0.0, -4.0, 0.0), vec3(0.0, height - broad, 0.0), broad);
                let strikes = strikes(*kind, plain(vec![stump]), vec3(0.0, height + 0.02, 0.0), 60.0);
                if strikes < 6 {
                    dead.push(format!("{kind:?} {strikes} times at a hero {height} m above it"));
                }
            }
        }
        assert!(dead.is_empty(), "strikes in 60 s: {dead:#?}");
    }

    /// How deep two bodies are in each other.
    fn overlap(one: &Mover, other: &Mover) -> f32 {
        let ([low, high], [bottom, top]) = (one.core(), other.core());
        let above = (bottom.y - high.y).max(low.y - top.y).max(0.0);
        one.shape.radius + other.shape.radius - flat(one.feet - other.feet).with_y(above).length()
    }

    #[test]
    fn nobody_flies_leaps_or_walks_through_another() {
        use EnemyKind::{
            DroneSegatore as Drone, GiaguaroDOmbra as Jaguar, PiantaCarnivora as Plant, RagnoTessitore as Spider,
            SentinellaTrivella as Drill, TorrettaLaser as Turret, TrollDelleRadici as Roots, TrollDiFango as Troll,
            TrollDiPietra as Stone,
        };
        for (round, kinds) in [
            [Troll, Troll, Drone, Drone, Drone],
            [Spider, Spider, Spider, Spider, Troll],
            [Drone, Drone, Spider, Spider, Troll],
            [Drill, Drill, Drill, Jaguar, Stone],
            [Jaguar, Jaguar, Roots, Drill, Plant],
            [Drill, Drone, Turret, Spider, Plant],
        ]
        .iter()
        .cycle()
        .take(24)
        .enumerate()
        {
            let mut arena = Arena::new(open(), Vec3::ZERO);
            for (i, kind) in kinds.iter().enumerate() {
                let turn = 2.4 * i as f32 + round as f32;
                let at = 11.0 * vec3(libm::cosf(turn), 0.0, libm::sinf(turn));
                arena.add(*kind, at, None).brain.alarm(Vec3::ZERO);
            }
            let (mut deepest, mut steps) = (0.0_f32, 0);
            for step in 0..60 * 60 {
                // He runs, stands and turns back.
                arena.run_to = heading(1.3 * (step / 90) as f32) * [5.0, 0.0, -5.0][step as usize / 90 % 3];
                arena.step();
                for (i, one) in arena.foes.iter().enumerate() {
                    for other in &arena.foes[i + 1..] {
                        let deep = overlap(&one.body, &other.body);
                        deepest = deepest.max(deep);
                        steps += u32::from(deep > 0.1);
                    }
                }
            }
            assert!(
                deepest < 0.25 && steps < 30,
                "round {round}: {deepest:.2} m deep in each other, in {steps} steps of 3600"
            );
        }
    }

    /// The widest free angle around the hero, in degrees. 360 if everybody stands in the same direction.
    fn widest_gap(arena: &Arena) -> f32 {
        let mut turns: Vec<f32> = arena
            .foes
            .iter()
            .map(|foe| foe.body.feet - arena.hero.feet)
            .map(|way| libm::atan2f(way.x, way.z).to_degrees())
            .collect();
        turns.sort_by(f32::total_cmp);
        let first = turns[0] + 360.0;
        let next = turns[1..].iter().copied().chain([first]);
        turns.iter().zip(next).map(|(a, b)| b - a).fold(0.0, f32::max)
    }

    #[test]
    fn a_group_that_comes_from_one_place_surrounds_the_hero() {
        use EnemyKind::{DroneSegatore as Drone, RagnoTessitore as Spider, TrollDiFango as Troll};
        for (kinds, most) in [
            (&[Spider, Spider][..], 235.0),
            (&[Spider, Drone, Troll][..], 186.0),
            (&[Spider, Spider, Spider, Drone][..], 160.0),
        ] {
            let mut arena = Arena::new(open(), Vec3::ZERO);
            for (i, kind) in kinds.iter().enumerate() {
                arena
                    .add(*kind, vec3(20.0, 0.0, 1.8 * i as f32), None)
                    .brain
                    .alarm(Vec3::ZERO);
            }
            arena.run(5.0);
            let mut sums = [0.0; 5];
            for sum in &mut sums {
                for _ in 0..5 * 60 {
                    arena.step();
                    *sum += widest_gap(&arena) / (5.0 * 60.0);
                }
            }
            println!("{kinds:?}: {sums:.0?} degrees are free");
            let mean = sums.iter().sum::<f32>() / sums.len() as f32;
            assert!(mean < most, "{kinds:?} leave {mean:.0} degrees free");
        }
    }

    #[test]
    fn turns_begin_and_end_gently() {
        for kind in &TRIED {
            let mut arena = Arena::new(open(), Vec3::ZERO);
            arena.add(*kind, vec3(9.0, 0.0, 0.0), None).brain.alarm(Vec3::ZERO);
            let (mut yaw, mut spin, mut fastest) = (arena.foes[0].yaw, 0.0, 0.0_f32);
            let most = species(*kind).turn;
            for step in 0..60 * 60 {
                // The hero runs around it and turns back.
                arena.run_to = heading(0.9 * (step / 60) as f32) * 6.0;
                arena.step();
                let now = arena.foes[0].yaw;
                let turned = libm::remainderf(now - yaw, std::f32::consts::TAU) / STEP_SECONDS;
                let jump = (turned - spin).abs();
                assert!(jump < 0.2 * most, "{kind:?} turns {jump:.1} rad/s faster in one step");
                fastest = fastest.max(turned.abs());
                (yaw, spin) = (now, turned);
            }
            assert!(fastest > 0.8 * most, "{kind:?} turns with {fastest:.1} rad/s at most");
        }
    }

    #[test]
    fn a_dodge_at_the_end_of_the_warning_saves_the_hero() {
        // The hero leaps aside with 9 m/s for a third of a second when the strike begins.
        for kind in &TRIED {
            // The arms of the root troll are so long that he does not get out of their way. There it helps that nothing hurts him in a
            // roll, for 0.35 s in `assets/data/hero.ron`.
            let rolls = *kind == EnemyKind::TrollDelleRadici;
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
                    arena.untouchable = if rolls { 0.35 } else { 0.0 };
                    let away = flat(arena.hero.feet - arena.foes[0].body.feet).normalize_or(Vec3::X);
                    arena.run_to = (away.cross(Vec3::Y) * side + away * 0.6).normalize() * 9.0;
                }
                left -= STEP_SECONDS;
                if left <= 0.0 {
                    arena.run_to = Vec3::ZERO;
                    // Nobody who is rooted comes after him, so he comes back as soon as nothing flies any more.
                    let is_quiet = arena.shots.is_empty() && arena.foes[0].brain.mood == Mood::Chase;
                    if species(*kind).is_rooted() && is_quiet && flat(arena.hero.feet).length() > 5.0 {
                        arena.hero = Mover::at(ts_collision::Shape::HERO, Vec3::ZERO);
                    }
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
