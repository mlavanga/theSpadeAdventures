//! Arrows, bolts and drops of water on their way.

use bevy::prelude::*;
use ts_arsenal::{Form, Push, Splash, flat, steer, weapon};
use ts_collision::{Nearby, graze};
use ts_contracts::{Body, Burst, Effect, Enemy, Hero, Life, PlaySound, Realm, Sound, Strike};
use ts_core::WeaponId;

use super::attack::harm_of;
use super::effects::Flourish;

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
    pub weapon: WeaponId,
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
    pub damage: f32,
    pub push: Push,
    /// Those it has gone through.
    pub hurt: [Option<Entity>; Self::PIERCES],
}

impl Shot {
    /// Most enemies that a charged shot goes through.
    pub const PIERCES: usize = 4;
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
    mut strikes: MessageWriter<Strike>,
    mut bursts: MessageWriter<Burst>,
    mut sounds: MessageWriter<PlaySound>,
    mut flourishes: MessageWriter<Flourish>,
) {
    let step = time.delta_secs();
    shots.0.retain_mut(|shot| {
        // Whoever shot it is gone: a new game has begun.
        let Ok(archer) = heroes.get(shot.by) else { return false };
        let held = weapon(shot.weapon);
        let Form::Shot {
            steer: turn,
            splash,
            pull,
            look,
            ..
        } = held.blow(0).form
        else {
            return false;
        };
        let harm = harm_of(held.matter);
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
            let away = flat(shot.velocity);
            let push = if pull > 0.0 && !ts_rules::is_heavy(body.mover.shape.height) {
                // As fast as it takes to land in front of the hero.
                let to = archer.mover.center() - body.mover.center();
                let missing = to.with_y(0.0).length() - 1.6;
                flourishes.write(Flourish::Rope {
                    from: shot.by,
                    to: enemy,
                });
                flat(to) * (2.0 * missing).clamp(0.0, pull) + Vec3::Y * 2.5
            } else {
                away * shot.push.0 + Vec3::Y * shot.push.1
            };
            let strike = Strike {
                to: enemy,
                by: Some(shot.by),
                damage: shot.damage,
                harm,
                at,
                push,
                stun: held.blow(0).stun,
            };
            strikes.write(strike);
            if let Some(Splash { radius, share }) = splash {
                let near = living().filter(|(other, body, _)| {
                    *other != enemy && body.mover.center().distance(at) <= radius + body.mover.shape.radius
                });
                for (other, body, _) in near {
                    strikes.write(Strike {
                        to: other,
                        damage: shot.damage * share,
                        at: body.mover.center(),
                        push: flat(body.mover.center() - at) * shot.push.0,
                        ..strike
                    });
                }
            }
            let place = shot.hurt.iter_mut().find(|place| place.is_none());
            let goes_on = shot.charge >= 1.0 && place.map(|place| *place = Some(enemy)).is_some();
            if goes_on {
                shot.at += path;
                shot.left -= path.length();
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
                sound: Sound::Hit,
                at: Some(at),
            });
            flourishes.write(Flourish::Stuck {
                at,
                along: shot.velocity.normalize_or(Vec3::NEG_Z),
                look,
            });
            return false;
        }
        shot.at += path;
        shot.left -= path.length();
        shot.left > 0.0
    });
}
