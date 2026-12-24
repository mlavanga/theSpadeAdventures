//! What an enemy does while it strikes: one function per form of attack.

use glam::Vec3;
use ts_collision::{Mover, STEP_SECONDS};

use crate::brain::LANDS;
use crate::flat;
use crate::shot::Shot;
use crate::species::{Attack, Form};

/// Height above the soles of the hero at which shots and dives aim.
const CHEST: f32 = 0.9;

/// A blow that hits the hero in this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    /// Number of the attack in the species.
    pub attack: u8,
    pub at: Vec3,
    /// Change of the hero's velocity.
    pub push: Vec3,
}

/// Something leaves the hand in this step.
#[derive(Clone, Debug, PartialEq)]
pub struct Throw {
    pub attack: u8,
    pub shot: Shot,
}

/// Where the hero was and where he was going when the enemy made up its mind. From then on he can dodge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Mark {
    pub feet: Vec3,
    pub velocity: Vec3,
    /// Seconds since then.
    pub age: f32,
}

/// The one who strikes and the one who is to be hit.
pub(crate) struct Actor<'a> {
    pub body: &'a Mover,
    /// Horizontal direction in which it looks.
    pub forward: Vec3,
    pub prey: Option<&'a Mover>,
    /// What it aims at.
    pub mark: Mark,
    /// Height above the soles from which it throws.
    pub hand: f32,
    /// Share of the lead of an attack that the difficulty allows.
    pub foresight: f32,
}

impl Actor<'_> {
    /// Where it expects the feet of the hero in some seconds. `lead` is how well its kind foresees where he runs.
    fn ahead(&self, seconds: f32, lead: f32) -> Vec3 {
        self.mark.feet + self.mark.velocity * ((self.mark.age + seconds) * lead * self.foresight)
    }
}

/// A strike that is under way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Strike {
    pub attack: u8,
    pub seconds: f32,
    /// Direction or velocity that was chosen at the start.
    pub aim: Vec3,
    /// The blow has landed, or the shot has left.
    pub is_spent: bool,
}

/// What a strike does in one step.
#[derive(Clone, Debug, Default)]
pub(crate) struct Stroke {
    /// Velocity of the body, if the attack moves it.
    pub wish: Option<Vec3>,
    pub leap: Option<Vec3>,
    pub blow: Option<Blow>,
    pub throw: Option<Throw>,
    pub is_over: bool,
}

impl Strike {
    pub fn new(attack: u8) -> Self {
        Self {
            attack,
            seconds: 0.0,
            aim: Vec3::ZERO,
            is_spent: false,
        }
    }

    pub fn step(&mut self, attack: &Attack, actor: &Actor) -> Stroke {
        let is_first = self.seconds == 0.0;
        self.seconds += STEP_SECONDS;
        let mut stroke = match attack.form {
            Form::Swipe { arc } => self.swipe(attack, arc, actor),
            Form::Leap { rise, lead } => self.leap(attack, (rise, lead), actor, is_first),
            Form::Dive { speed, lead } => self.dive(attack, (speed, lead), actor, is_first),
            Form::Throw { .. } => self.throw(attack, actor),
            Form::Charge { .. } | Form::Erupt { .. } | Form::Beam { .. } => Stroke {
                is_over: true,
                ..Stroke::default()
            },
        };
        stroke.is_over |= self.seconds >= attack.lasts;
        stroke
    }

    /// The moment in which a blow lands, once.
    fn lands(&mut self, attack: &Attack) -> bool {
        let lands = !self.is_spent && self.seconds >= LANDS * attack.lasts;
        self.is_spent |= lands;
        lands
    }

    fn hit(&self, attack: &Attack, actor: &Actor, prey: &Mover) -> Blow {
        let way = flat(prey.feet - actor.body.feet).normalize_or(actor.forward);
        Blow {
            attack: self.attack,
            at: prey.center() - way * prey.shape.radius,
            push: way * attack.push + Vec3::Y * (0.35 * attack.push),
        }
    }

    fn swipe(&mut self, attack: &Attack, arc: f32, actor: &Actor) -> Stroke {
        let mut stroke = Stroke::default();
        if self.lands(attack)
            && let Some(prey) = actor.prey
        {
            let way = flat(prey.feet - actor.body.feet);
            let is_ahead =
                way.normalize_or(actor.forward).dot(actor.forward) >= libm::cosf(arc.min(std::f32::consts::PI));
            if way.length() <= attack.reach.1 && is_ahead && overlap(actor.body, prey, 0.4) {
                stroke.blow = Some(self.hit(attack, actor, prey));
            }
        }
        stroke
    }

    /// One jump, which only gravity ends. It hits by touch.
    fn leap(&mut self, attack: &Attack, (rise, lead): (f32, f32), actor: &Actor, is_first: bool) -> Stroke {
        let mut stroke = Stroke::default();
        if is_first {
            let gravity = actor.body.shape.gravity;
            let apart = flat(actor.mark.feet - actor.body.feet).length();
            // The top of the arc is `rise` above the middle of the way when the jump is as long as it can be.
            let flight = libm::sqrtf(8.0 * rise * (apart / attack.reach.1).max(0.25) / gravity);
            let way = actor.ahead(flight, lead) - actor.body.feet;
            self.aim = flat(way) / flight + Vec3::Y * (way.y.clamp(-4.0, 2.5) / flight + 0.5 * gravity * flight);
            stroke.leap = Some(self.aim);
        } else {
            stroke.is_over = actor.body.ground.is_some() && self.seconds > 0.15;
        }
        self.touch(attack, actor, 0.25, &mut stroke);
        // The jump lasts as long as it lasts, but not for ever.
        self.seconds = if stroke.is_over {
            attack.lasts
        } else {
            self.seconds.min(0.98 * attack.lasts)
        };
        stroke
    }

    /// Straight through the hero and up again behind him.
    fn dive(&mut self, attack: &Attack, (speed, lead): (f32, f32), actor: &Actor, is_first: bool) -> Stroke {
        if is_first {
            let from = actor.body.center();
            let chest = Vec3::Y * CHEST;
            let flight = (actor.mark.feet + chest).distance(from) / speed;
            self.aim = (actor.ahead(flight, lead) + chest - from).normalize_or(actor.forward);
        }
        let share = self.seconds / attack.lasts;
        let climb = ((share - 0.55) / 0.45).clamp(0.0, 1.0);
        let mut stroke = Stroke {
            wish: Some((self.aim + Vec3::Y * (1.1 * climb)).normalize() * speed * (1.0 - 0.45 * climb)),
            ..Stroke::default()
        };
        self.touch(attack, actor, 0.35, &mut stroke);
        stroke
    }

    /// Hits the hero once as soon as the bodies come close enough.
    fn touch(&mut self, attack: &Attack, actor: &Actor, gap: f32, stroke: &mut Stroke) {
        if let Some(prey) = actor.prey.filter(|_| !self.is_spent) {
            let apart = flat(prey.feet - actor.body.feet).length() - prey.shape.radius - actor.body.shape.radius;
            if apart <= gap && overlap(actor.body, prey, gap) {
                self.is_spent = true;
                stroke.blow = Some(self.hit(attack, actor, prey));
            }
        }
    }

    fn throw(&mut self, attack: &Attack, actor: &Actor) -> Stroke {
        let Form::Throw {
            speed,
            gravity,
            size,
            lead,
            ..
        } = attack.form
        else {
            return Stroke::default();
        };
        let mut stroke = Stroke::default();
        if self.lands(attack) {
            let body = actor.body;
            let from = body.feet + Vec3::Y * actor.hand + actor.forward * (body.shape.radius * 0.6);
            let to = actor.mark.feet + Vec3::Y * CHEST;
            let to = actor.ahead(Shot::flight(from, to, speed), lead) + Vec3::Y * CHEST;
            let shot = Shot::at(from, to, speed, gravity, size);
            stroke.throw = Some(Throw {
                attack: self.attack,
                shot,
            });
        }
        stroke
    }
}

/// Whether the heights of two bodies overlap, or nearly do.
fn overlap(one: &Mover, other: &Mover, gap: f32) -> bool {
    one.feet.y <= other.feet.y + other.shape.height + gap && other.feet.y <= one.feet.y + one.shape.height + gap
}
