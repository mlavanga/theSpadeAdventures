//! The fight against the lord of a zone: his arena in the forest, what `ts_enemies` does around him (`crates/enemies/src/boss.rs`), and what a
//! player does there that he does not do elsewhere: he drinks Linfa, and he lets a machine that charges run into a pillar.

use super::*;

/// The arena as `ts_worldgen` lays it out: a flat circle (`Place::ARENA`) with five pillars on a ring, each with this radius and height.
/// The forest begins behind it.
const ARENA: f32 = 18.0;
const PILLARS: usize = 5;
const RING: f32 = 10.0;
const PILLAR: (f32, f32) = (0.7, 5.5);
/// Nobody who fights leaves the arena: the lord would go home and heal.
const EDGE: f32 = 16.0;
/// How far the middle of the hero is from the bark of the pillar before which he waits, and how near a lord has to be to make him forget it.
const BEFORE: f32 = 0.8;
const FORGETS: f32 = 6.0;
/// He thinks of his Linfa below this share of his life.
const THIRSTY: f32 = 0.4;

/// What goes on around a lord.
#[derive(Default)]
pub struct Court {
    /// Whom he has called and who is not there yet.
    calls: Vec<EnemyKind>,
    /// For how long he has let the hero go.
    calm: f32,
}

fn pillars() -> impl Iterator<Item = Vec3> {
    (0..PILLARS).map(|index| heading(TAU * index as f32 / PILLARS as f32) * RING)
}

/// The arena around the origin.
pub fn arena(rng: &mut Rng) -> Solids {
    let stones = pillars().map(|at| Capsule::new(at, at + Vec3::Y * PILLAR.1, PILLAR.0));
    let trunks = (0..70)
        .map(|_| (rng.heading() * rng.range(ARENA + 2.5, 45.0), rng.range(0.4, 1.0)))
        .map(|(at, radius)| Capsule::new(at - Vec3::Y * 2.0, at + Vec3::Y * 30.0, radius));
    Solids::new(140.0, 71, |_, _| 0.0, stones.chain(trunks).collect(), Vec::new())
}

impl Fight {
    /// The lord waits in the middle, and the hero has just come in over the rim.
    pub fn enter(&mut self, lord: EnemyKind) {
        let at = self.rng.heading() * (ARENA - 1.0);
        self.hero.body = Mover::at(Shape::HERO, at + Vec3::Y * 0.02);
        self.hero.forward = level(-at);
        self.hero.flasks = ts_rules::flask().room;
        self.court = Some(Court::default());
        self.join(lord, Vec3::ZERO, Some(Vec3::ZERO));
    }

    /// He roars, calls for help, and heals when the hero is gone.
    pub fn reign(&mut self) {
        let (Some(court), rules) = (&mut self.court, &encounters().lords) else {
            return;
        };
        let Some(lord) = self.foes.iter_mut().find(|foe| foe.kind.is_boss()) else {
            return;
        };
        let is_calm = matches!(lord.brain.mood(), Mood::Guard | Mood::Return);
        court.calm = if is_calm { court.calm + STEP_SECONDS } else { 0.0 };
        if court.calm > rules.calms {
            lord.life = (lord.life + rules.heals * lord.full * STEP_SECONDS).min(lord.full);
            court.calls.clear();
            let turns = &mut self.turns;
            self.foes.retain(|foe| {
                if !foe.kind.is_boss() {
                    turns.give_back(foe.id);
                }
                foe.kind.is_boss()
            });
            return;
        }
        if let Some(phase) = lord.plan.roars {
            court.calls.extend(species(lord.kind).helpers(phase, self.difficulty));
            let away = flat(self.hero.body.feet - lord.body.feet);
            if away.length() < rules.roars {
                let push = level(away) * rules.throws.0 + Vec3::Y * rules.throws.1;
                self.suffer(0.0, push, 0.0, 0.0);
            }
        }
        self.call();
    }

    /// The next one whom he has called comes in at the rim, or out of the ground.
    fn call(&mut self) {
        let Some(court) = &mut self.court else { return };
        let rules = &encounters().lords;
        let helpers = self.foes.iter().filter(|foe| !foe.kind.is_boss()).count();
        let Some(&kind) = court.calls.first().filter(|_| helpers < rules.helpers) else {
            return;
        };
        let body = species(kind);
        let place = match body.comes {
            Comes::Rises { ring, .. } => {
                flat(self.hero.body.feet) + self.rng.heading() * self.rng.range(ring.0, ring.1)
            }
            Comes::Runs => self.rng.heading() * (ARENA + self.rng.range(rules.rim.0, rules.rim.1)),
        };
        // Or else he looks again in the next step.
        if self.field.is_free(&self.solids, place, body.radius) {
            court.calls.remove(0);
            self.join(kind, place, None);
        }
    }

    /// With little life left he drinks. Nobody finds the key in the first moment.
    pub fn drink(&mut self) {
        let hero = &mut self.hero;
        let is_thirsty = hero.life < THIRSTY * hero.full && hero.now.healing <= 0.0 && hero.flasks > 0;
        if is_thirsty && self.rng.chance(self.player.drinks * STEP_SECONDS) {
            let flask = ts_rules::flask();
            hero.flasks -= 1;
            (hero.now.healing, hero.healing_rate) = (flask.seconds, flask.share / flask.seconds);
        }
    }

    /// Where a hero goes in an arena who wants to go so many metres this way: along the rim, but not over it, and whoever has been thrown out
    /// comes back.
    pub fn within(&self, go: Vec3, length: f32) -> Vec3 {
        let me = flat(self.hero.body.feet);
        let out = level(me);
        if self.court.is_none() || (me + go * length).length() < EDGE || go.dot(out) < 0.0 {
            return go;
        }
        let along = go - out * go.dot(out);
        let is_stuck = go != Vec3::ZERO && along.length() < 0.2;
        let along = if is_stuck { out.cross(Vec3::Y) } else { along };
        level(along - out * if me.length() > EDGE { 0.8 } else { 0.2 })
    }

    /// Whether a leap from here to there ends in the arena.
    pub fn is_within(&self, there: Vec3) -> bool {
        self.court.is_none() || flat(there).length() < EDGE
    }

    /// The way to the next pillar before which somebody waits who knows that this lord charges and does not see the pillar.
    pub fn bait(&self, lord: &Foe) -> Option<Vec3> {
        let charges = |attack: &ts_ai::Attack| matches!(attack.form, Way::Charge { .. });
        if self.court.is_none() || !self.player.is_wise || !species(lord.kind).attacks.iter().any(charges) {
            return None;
        }
        let (me, from) = (flat(self.hero.body.feet), flat(lord.body.feet));
        let places = pillars().map(|pillar| pillar + level(from - pillar) * (PILLAR.0 + BEFORE));
        let good = places.filter(|place| place.distance(from) > FORGETS);
        let next = good.min_by(|a, b| a.distance_squared(me).total_cmp(&b.distance_squared(me)))?;
        Some(next - me).filter(|way| way.length() > 0.4).map(level)
    }

    /// Whether a pillar stands between him and this place.
    pub fn is_hidden(&mut self, place: Vec3) -> bool {
        let eyes = self.hero.body.feet + Vec3::Y * 1.4;
        self.court.is_some() && self.solids.cast(&mut self.nearby, eyes, place - eyes, 0.05).is_some()
    }
}
