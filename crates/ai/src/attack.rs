//! What an enemy does while it strikes: one function per form of attack.

use glam::Vec3;
use ts_collision::{Mover, Nearby, STEP_SECONDS, Solids, graze};

use crate::brain::LANDS;
use crate::flat;
use crate::shot::Shot;
use crate::species::{Attack, Form, SPARED};

/// Height above the soles of the hero at which shots, dives and rays aim.
const CHEST: f32 = 0.9;
/// Seconds in which a charge gets up to its speed. In the last part of its time it brakes to a share of that speed.
const STARTS: f32 = 0.15;
const BRAKES: (f32, f32) = (0.88, 0.35);
/// Whoever gets on with less than this share of his speed has run into something solid. Whoever only brushes against a trunk slides past.
const STOPPED: f32 = 0.5;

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
    /// Where the attack lands: the middle of an eruption, the end of a ray, or else the place of the hero.
    pub lands: Vec3,
}

/// The one who strikes and the one who is to be hit.
pub(crate) struct Actor<'a> {
    pub solids: &'a Solids,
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

    /// Where something leaves its hand or its eye.
    fn muzzle(&self) -> Vec3 {
        self.body.feet + Vec3::Y * self.hand + self.forward * (self.body.shape.radius * 0.6)
    }

    /// Where an attack comes down that aims at the mark and lands after so many seconds: what the player is shown.
    pub fn lands(&self, attack: &Attack, seconds: f32, nearby: &mut Nearby) -> Vec3 {
        match attack.form {
            Form::Erupt { lead, .. } => {
                let place = self.ahead(seconds, lead);
                place.with_y(self.solids.ground(place.x, place.z))
            }
            Form::Beam { .. } => {
                let from = self.muzzle();
                let way = (self.mark.feet + Vec3::Y * CHEST - from).normalize_or(self.forward);
                from + self.ray(from, way * attack.reach.1, nearby)
            }
            _ => self.mark.feet,
        }
    }

    /// The part of a way that a ray gets through. It is as thin as the look with which an enemy finds the hero: whom it sees it can hit.
    fn ray(&self, from: Vec3, way: Vec3, nearby: &mut Nearby) -> Vec3 {
        way * self.solids.cast(nearby, from, way, 0.05).map_or(1.0, |hit| hit.time)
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
    /// Somebody has felt it.
    pub has_hit: bool,
    /// It has left whoever strikes open.
    has_opened: bool,
}

/// What a strike does in one step.
#[derive(Clone, Debug, Default)]
pub(crate) struct Stroke {
    /// Velocity of the body, if the attack moves it.
    pub wish: Option<Vec3>,
    pub leap: Option<Vec3>,
    pub blow: Option<Blow>,
    pub throw: Option<Throw>,
    /// It has run into something and stands open for so many seconds.
    pub crash: f32,
    pub is_over: bool,
}

impl Strike {
    pub fn new(attack: u8) -> Self {
        Self {
            attack,
            seconds: 0.0,
            aim: Vec3::ZERO,
            is_spent: false,
            has_hit: false,
            has_opened: false,
        }
    }

    pub fn step(&mut self, attack: &Attack, actor: &Actor, nearby: &mut Nearby) -> Stroke {
        let is_first = self.seconds == 0.0;
        self.seconds += STEP_SECONDS;
        let mut stroke = match attack.form {
            Form::Swipe { arc } => self.swipe(attack, arc, actor),
            Form::Leap { rise, lead } => self.leap(attack, (rise, lead), actor, is_first),
            Form::Dive { speed, lead } => self.dive(attack, (speed, lead), actor, is_first),
            Form::Throw { .. } => self.throw(attack, actor),
            Form::Charge { speed, lead, crash } => self.charge(attack, (speed, lead, crash), actor, nearby, is_first),
            Form::Erupt { radius, .. } => self.erupt(attack, radius, actor),
            Form::Beam { width } => self.beam(attack, width, actor, nearby),
        };
        stroke.is_over |= self.seconds >= attack.lasts;
        self.has_hit |= stroke.blow.is_some();
        stroke
    }

    /// For how long whoever strikes stands open from now on, because this attack has hit nobody and cannot hit anybody any more. It says
    /// so once. A swipe and an eruption have one moment to hit, all others the whole time.
    pub fn opens(&mut self, attack: &Attack, is_over: bool) -> f32 {
        let has_landed = self.is_spent && matches!(attack.form, Form::Swipe { .. } | Form::Erupt { .. });
        if self.has_hit || self.has_opened || !(is_over || has_landed) {
            return 0.0;
        }
        self.has_opened = true;
        attack.exposes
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

    /// Through the hero on foot, in a straight line. A trunk or a rock ends it, a slope and a low step do not.
    fn charge(
        &mut self,
        attack: &Attack,
        (speed, lead, crash): (f32, f32, f32),
        actor: &Actor,
        nearby: &mut Nearby,
        is_first: bool,
    ) -> Stroke {
        let body = actor.body;
        if is_first {
            let run = flat(actor.mark.feet - body.feet).length() / speed;
            self.aim = flat(actor.ahead(run, lead) - body.feet).normalize_or(actor.forward);
        }
        let brakes = ((self.seconds / attack.lasts - BRAKES.0) / (1.0 - BRAKES.0)).clamp(0.0, 1.0);
        let pace = (self.seconds / STARTS).min(1.0) * (1.0 - (1.0 - BRAKES.1) * brakes);
        let wish = self.aim * (speed * pace);
        let mut stroke = Stroke {
            wish: Some(wish),
            ..Stroke::default()
        };
        self.touch(attack, actor, 0.25, &mut stroke);
        // How far this step leads if nobody pushes it.
        let mut ahead = body.clone();
        ahead.walk(actor.solids, nearby, wish);
        let gain = (ahead.feet - body.feet).dot(self.aim);
        if body.ground.is_some() && gain < STOPPED * wish.length() * STEP_SECONDS {
            stroke.wish = Some(Vec3::ZERO);
            stroke.crash = crash;
            stroke.is_over = true;
        }
        stroke
    }

    /// Breaks out of the ground where it was announced, wherever the hero is now.
    fn erupt(&mut self, attack: &Attack, radius: f32, actor: &Actor) -> Stroke {
        let mut stroke = Stroke::default();
        if self.lands(attack)
            && let Some(prey) = actor.prey
        {
            let way = prey.feet - actor.mark.lands;
            if flat(way).length() <= radius && way.y.abs() < SPARED {
                stroke.blow = Some(Blow {
                    attack: self.attack,
                    at: prey.feet + Vec3::Y * prey.shape.radius,
                    push: (Vec3::Y + 0.5 * flat(way).normalize_or_zero()) * attack.push,
                });
            }
        }
        stroke
    }

    /// Burns from the moment in which it lands until the strike is over, from its eye to the end that was announced.
    fn beam(&mut self, attack: &Attack, width: f32, actor: &Actor, nearby: &mut Nearby) -> Stroke {
        let mut stroke = Stroke::default();
        let burns = self.seconds >= LANDS * attack.lasts;
        if let Some(prey) = actor.prey.filter(|_| burns && !self.is_spent) {
            let from = actor.muzzle();
            // A blow may have pushed it since then, so that something stands in between now.
            let path = actor.ray(from, actor.mark.lands - from, nearby);
            if let Some(share) = graze(prey.core(), prey.shape.radius + 0.5 * width, from, path) {
                self.is_spent = true;
                let along = flat(path).normalize_or(actor.forward);
                stroke.blow = Some(Blow {
                    attack: self.attack,
                    at: from + path * share - along * prey.shape.radius,
                    push: along * attack.push,
                });
            }
        }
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
            let from = actor.muzzle();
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
