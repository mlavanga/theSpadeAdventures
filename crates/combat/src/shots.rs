//! Arrows, bolts and drops of water on their way, and the ropes that pull somebody in.

use bevy::prelude::*;
use ts_arsenal::{Blow, Form, Look, Matter, Splash, flat, steer};
use ts_collision::{Nearby, graze};
use ts_contracts::{Body, Burst, Effect, Enemy, Harm, Hero, Life, PlaySound, Realm, Sound, Strike};

use super::aim::gap;
use super::attack::harm_of;
use super::effects::Flourish;
use super::harm::HitStop;

/// Every shot in the air.
#[derive(Resource, Debug)]
pub(crate) struct Shots(pub Vec<Shot>);

impl Default for Shots {
    fn default() -> Self {
        Self(Vec::with_capacity(32))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Shot {
    pub by: Entity,
    /// What it does to whomever it meets, as strong as its charge has made it.
    pub blow: Blow,
    pub matter: Matter,
    /// How far it was charged, from 0 to 1.
    pub charge: f32,
    pub at: Vec3,
    /// Where it was one step ago, and where it left.
    pub before: Vec3,
    pub from: Vec3,
    pub velocity: Vec3,
    /// Metres that it still flies.
    pub left: f32,
    pub target: Option<Entity>,
    /// Those it has gone through.
    pub hurt: [Option<Entity>; Self::PIERCES],
}

impl Shot {
    /// Most enemies that a charged shot goes through.
    pub const PIERCES: usize = 4;
}

/// Before every step, also in a pause: a shot that no longer flies is shown where it is, and does not tremble between its last two places.
pub(crate) fn rest(mut shots: ResMut<Shots>) {
    for shot in &mut shots.0 {
        shot.before = shot.at;
    }
}

/// Ropes that pull somebody light to the hero.
#[derive(Resource, Debug)]
pub(crate) struct Ropes(pub Vec<Rope>);

impl Default for Ropes {
    fn default() -> Self {
        Self(Vec::with_capacity(8))
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Rope {
    pub by: Entity,
    pub to: Entity,
    harm: Harm,
    /// Seconds for which its victim cannot strike after it has arrived.
    stun: f32,
    /// Metres per second.
    speed: f32,
    /// Seconds after which it gives up. Somebody may hang behind a trunk.
    left: f32,
}

impl Rope {
    /// Free space between the hero's middle and whoever arrives, in metres. Every weapon reaches that far.
    const END: f32 = 1.0;
    /// How fast it slows down before the end, in metres per second and second.
    const BRAKE: f32 = 60.0;
    /// Most that one step adds to a speed, in metres per second. Whoever hangs in the air for a moment does not collect more and more of it.
    const JERK: f32 = 4.0;
    const PATIENCE: f32 = 0.7;
}

/// Pulls whoever is on a rope over the ground until they are in front of the hero. A single push would throw a light one behind him and
/// let a heavier one lie halfway, because only `ts_enemies` knows how much of a push arrives and how it fades. This one looks in
/// every step how fast its victim really is.
pub(crate) fn reel(
    time: Res<Time>,
    heroes: Query<(&Body, &Life), With<Hero>>,
    enemies: Query<(&Body, &Life), (With<Enemy>, Without<Hero>)>,
    mut ropes: ResMut<Ropes>,
    mut strikes: MessageWriter<Strike>,
) {
    ropes.0.retain_mut(|rope| {
        let (Ok((hero, life)), Ok((enemy, other))) = (heroes.get(rope.by), enemies.get(rope.to)) else {
            return false;
        };
        rope.left -= time.delta_secs();
        if life.now <= 0.0 || other.now <= 0.0 || rope.left <= 0.0 {
            return false;
        }
        let along = flat(hero.mover.center() - enemy.mover.center());
        let missing = gap(&hero.mover, &enemy.mover) - Rope::END;
        let is_there = missing <= 0.1;
        let wanted = (2.0 * Rope::BRAKE * missing.max(0.0)).sqrt().min(rope.speed);
        let more = if is_there { 0.0 } else { wanted } - enemy.mover.velocity.dot(along);
        strikes.write(Strike {
            to: rope.to,
            by: Some(rope.by),
            damage: 0.0,
            harm: rope.harm,
            at: enemy.mover.center(),
            push: along
                * if is_there {
                    more
                } else {
                    more.clamp(-Rope::JERK, Rope::JERK)
                },
            stun: rope.stun,
        });
        !is_there
    });
}

/// What a shot leaves in the air that has ended at `to`.
fn trail(shot: &Shot, to: Vec3, look: Look) -> Flourish {
    Flourish::Trail {
        from: shot.from,
        to,
        look,
        charge: shot.charge,
    }
}

/// Shots are a little thicker than they look, for whoever aims with a trackpad.
const THICK: f32 = 0.2;

pub(crate) fn fly(
    time: Res<Time>,
    realm: Option<Res<Realm>>,
    heroes: Query<&Body, With<Hero>>,
    enemies: Query<(Entity, &Body, &Life), (With<Enemy>, Without<Hero>)>,
    mut nearby: Local<Nearby>,
    mut shots: ResMut<Shots>,
    mut ropes: ResMut<Ropes>,
    mut hit_stop: ResMut<HitStop>,
    mut strikes: MessageWriter<Strike>,
    mut bursts: MessageWriter<Burst>,
    mut sounds: MessageWriter<PlaySound>,
    mut flourishes: MessageWriter<Flourish>,
) {
    let step = time.delta_secs();
    shots.0.retain_mut(|shot| {
        // Whoever shot it is gone: a new game has begun.
        let Ok(archer) = heroes.get(shot.by) else { return false };
        let Blow {
            damage,
            push,
            stun,
            form:
                Form::Shot {
                    steer: turn,
                    splash,
                    pull,
                    look,
                    ..
                },
            ..
        } = shot.blow
        else {
            return false;
        };
        let harm = harm_of(shot.matter);
        let living = || enemies.iter().filter(|(_, _, life)| life.now > 0.0);

        let goal = shot
            .target
            .and_then(|target| living().find(|(enemy, ..)| *enemy == target));
        let goal = goal.map(|(_, body, _)| body.mover.center() - shot.at);
        // It never turns back to somebody it has missed.
        match goal.filter(|to| to.dot(shot.velocity) > 0.0) {
            Some(to) => shot.velocity = steer(shot.velocity, to, turn * step),
            None => shot.target = None,
        }
        let path = shot.velocity * step;
        shot.before = shot.at;

        let met = living()
            .filter(|(enemy, ..)| !shot.hurt.contains(&Some(*enemy)))
            .filter_map(|(enemy, body, _)| {
                let share = graze(body.mover.core(), body.mover.shape.radius + THICK, shot.at, path)?;
                Some((enemy, body, share))
            });
        let met = met.min_by(|a, b| a.2.total_cmp(&b.2));
        let wall = realm
            .as_ref()
            .and_then(|realm| realm.solids.cast(&mut nearby, shot.at, path, 0.05));
        let free = wall.map_or(1.0, |hit| hit.time);

        if let Some((enemy, body, share)) = met.filter(|(.., share)| *share <= free) {
            let at = shot.at + path * share;
            let is_caught = pull > 0.0 && !ts_rules::is_heavy(body.mover.shape.height);
            if is_caught {
                ropes.0.push(Rope {
                    by: shot.by,
                    to: enemy,
                    harm,
                    stun,
                    speed: pull,
                    left: gap(&archer.mover, &body.mover) / pull + Rope::PATIENCE,
                });
            }
            let strike = Strike {
                to: enemy,
                by: Some(shot.by),
                damage,
                harm,
                at,
                push: if is_caught {
                    Vec3::ZERO
                } else {
                    flat(shot.velocity) * push.0 + Vec3::Y * push.1
                },
                stun,
            };
            strikes.write(strike);
            hit_stop.ask(HitStop::BRIEF);
            if let Some(Splash { radius, share }) = splash {
                let near = living().filter(|(other, body, _)| {
                    *other != enemy && body.mover.center().distance(at) <= radius + body.mover.shape.radius
                });
                for (other, body, _) in near {
                    strikes.write(Strike {
                        to: other,
                        damage: damage * share,
                        at: body.mover.center(),
                        push: flat(body.mover.center() - at) * push.0,
                        ..strike
                    });
                }
            }
            let place = shot.hurt.iter_mut().find(|place| place.is_none());
            let goes_on = shot.charge >= 1.0 && place.map(|place| *place = Some(enemy)).is_some();
            if goes_on {
                shot.at += path;
                shot.left -= path.length();
            } else {
                flourishes.write(trail(shot, at, look));
            }
            return goes_on;
        }
        if let Some(hit) = wall {
            let at = shot.at + path * hit.time;
            bursts.write(Burst {
                effect: Effect::Hit(harm),
                at,
                toward: hit.normal,
            });
            sounds.write(PlaySound {
                sound: Sound::Scratch,
                at: Some(at),
            });
            flourishes.write(Flourish::Stuck {
                at,
                along: shot.velocity.normalize_or(Vec3::NEG_Z),
                look,
            });
            flourishes.write(trail(shot, at, look));
            return false;
        }
        shot.at += path;
        shot.left -= path.length();
        shot.left > 0.0
    });
}
