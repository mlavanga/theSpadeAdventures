//! What blows do: life, conditions, defeat, and the moment in which the world holds its breath.

use bevy::prelude::*;
use ts_contracts::{
    Act, Body, Burst, Conditions, Deed, Defeat, Effect, Enemy, Game, Harm, Hero, Life, Phase, PlaySound, Shake, Sound,
    Strike, Wound,
};
use ts_core::{Difficulty, Rng};
use ts_rules::{Blow, Origin};

use super::effects::Flourish;

/// Chance in fights. It begins anew with every game.
#[derive(Resource, Debug)]
pub(crate) struct Luck(Rng);

impl Default for Luck {
    fn default() -> Self {
        Self(Rng::new(0, "fights"))
    }
}

/// How the hero is doing in the fight.
#[derive(Resource, Debug, Default)]
pub(crate) struct Nerve {
    /// Seconds since the hero has last struck or been struck.
    peace: f32,
    /// Seconds for which no blow makes the hero stagger.
    steady: f32,
}

pub(crate) fn begin_game(game: Option<Res<Game>>, mut luck: ResMut<Luck>, mut nerve: ResMut<Nerve>) {
    luck.0 = Rng::new(game.map_or(0, |game| game.0.seed), "fights");
    *nerve = Nerve::default();
}

fn difficulty(game: Option<&Game>) -> Difficulty {
    game.map_or(Difficulty::Facile, |game| game.0.difficulty)
}

/// Conditions run out, wounds heal, and a hero who has learned something is as fresh as in the morning.
pub(crate) fn pass_time(
    time: Res<Time>,
    game: Option<Res<Game>>,
    mut nerve: ResMut<Nerve>,
    mut bodies: Query<(&mut Conditions, &mut Life, Option<&Hero>)>,
) {
    let step = time.delta_secs();
    nerve.peace += step;
    nerve.steady -= step;
    for (mut conditions, mut life, hero) in &mut bodies {
        if *conditions != Conditions::default() {
            if conditions.healing > 0.0 && life.now > 0.0 {
                life.now = (life.now + conditions.healing_rate * life.full * step).min(life.full);
            }
            let Conditions {
                stunned,
                slowed,
                exposed,
                guarded,
                untouchable,
                healing,
                distracted,
                ..
            } = &mut *conditions;
            for left in [stunned, slowed, exposed, guarded, untouchable, healing, distracted] {
                *left = (*left - step).max(0.0);
            }
            if conditions.healing == 0.0 {
                conditions.healing_rate = 0.0;
            }
        }
        let (Some(_), Some(game)) = (hero, &game) else {
            continue;
        };
        let full = ts_rules::life_of(&game.0);
        if full != life.full {
            // Whoever has fallen in the same moment stays on the ground.
            let is_refreshed = full > life.full && life.now > 0.0;
            life.full = full;
            life.now = if is_refreshed { full } else { life.now.min(full) };
        }
        let recovery = ts_rules::trial(game.0.difficulty).recovery;
        if life.now > 0.0 && life.now < full && recovery > 0.0 && nerve.peace >= ts_rules::peace_after() {
            life.now = (life.now + recovery * full * step).min(full);
        }
    }
}

/// Everything that tells the player about a blow.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Tell<'w> {
    wounds: MessageWriter<'w, Wound>,
    defeats: MessageWriter<'w, Defeat>,
    bursts: MessageWriter<'w, Burst>,
    sounds: MessageWriter<'w, PlaySound>,
    shakes: MessageWriter<'w, Shake>,
    flourishes: MessageWriter<'w, Flourish>,
    hit_stop: ResMut<'w, HitStop>,
}

/// Turns strikes into wounds and defeats. Nobody else takes life.
pub(crate) fn hurt(
    mut strikes: MessageReader<Strike>,
    mut bodies: Query<(
        &Body,
        &mut Life,
        &mut Conditions,
        &mut Act,
        Option<&Hero>,
        Option<&Enemy>,
    )>,
    mut game: Option<ResMut<Game>>,
    mut phase: Option<ResMut<NextState<Phase>>>,
    mut luck: ResMut<Luck>,
    mut nerve: ResMut<Nerve>,
    mut tell: Tell,
) {
    let difficulty = difficulty(game.as_deref());
    let level = game.as_ref().map_or(1, |game| game.0.level);
    let mut eager: Option<Entity> = None;
    let mut has_sounded = false;
    for strike in strikes.read() {
        let by = strike.by.and_then(|by| bodies.get(by).ok());
        let is_by_hero = by.is_some_and(|(.., hero, _)| hero.is_some());
        let is_eager = by.is_some_and(|(_, _, conditions, ..)| conditions.is_eager);
        let Ok((body, mut life, mut conditions, mut act, hero, enemy)) = bodies.get_mut(strike.to) else {
            continue;
        };
        if life.now <= 0.0 {
            continue;
        }
        if conditions.untouchable > 0.0 {
            if hero.is_some() && strike.damage > 0.0 {
                tell.sounds.write(PlaySound {
                    sound: Sound::Evaded,
                    at: Some(strike.at),
                });
            }
            continue;
        }
        let origin = if is_by_hero {
            Origin::Hero { level }
        } else if strike.harm == Harm::Fall {
            Origin::Fall
        } else {
            Origin::Enemy
        };
        // Drawn for every blow of the hero, so that luck does not depend on anything else.
        let is_critical = strike.damage > 0.0 && is_by_hero && (luck.0.chance(ts_rules::critical_chance()) || is_eager);
        let is_guarded = conditions.guarded > 0.0;
        let blow = Blow {
            origin,
            damage: strike.damage,
            is_critical,
            is_exposed: conditions.exposed > 0.0,
            is_guarded,
        };
        let lost = ts_rules::lost_life(&blow, difficulty).min(life.now);
        if lost == 0.0 && strike.push == Vec3::ZERO && strike.stun == 0.0 {
            // A fall that does not matter on Facile.
            continue;
        }
        if is_eager && lost > 0.0 {
            eager = strike.by;
            tell.flourishes.write(Flourish::Claws { at: strike.at });
        }
        if hero.is_some() || is_by_hero {
            nerve.peace = 0.0;
        }
        life.now -= lost;
        if !is_guarded {
            let stun = enemy.map_or(strike.stun, |enemy| ts_rules::felt_stun(enemy.kind, strike.stun));
            conditions.stunned = conditions.stunned.max(stun);
        }
        tell.wounds.write(Wound {
            strike: *strike,
            lost,
            is_critical,
        });

        let is_defeated = life.now <= 0.0;
        // How the blow feels does not change with the level.
        let felt = lost / if is_by_hero { ts_rules::might(level) } else { 1.0 };
        let share = lost / life.full;
        if lost > 0.0 {
            let away = strike.push.with_y(0.0).normalize_or(strike.at - body.mover.center());
            let strength = if is_critical || is_defeated {
                1.6
            } else {
                0.7 + (0.03 * felt).min(0.6)
            };
            tell.bursts.write(Burst {
                effect: Effect::Hit(strike.harm),
                at: strike.at,
                toward: away.normalize_or(Vec3::Y) * strength,
            });
        }
        if hero.is_some() {
            if lost > 0.0 {
                tell.sounds.write(PlaySound {
                    sound: Sound::HeroHurt,
                    at: Some(strike.at),
                });
                tell.shakes.write(Shake((0.2 + 1.6 * share).min(0.8)));
            }
            let is_shaken = strike.stun > 0.0 || (!ts_rules::shakes_off(share) && nerve.steady <= 0.0);
            if is_shaken && !is_guarded && !is_defeated {
                act.begin(Deed::Stagger, strike.stun.max(0.35));
                nerve.steady = ts_rules::steady_after_stagger();
            }
        } else if lost > 0.0 {
            if let Some(enemy) = enemy
                && !std::mem::replace(&mut has_sounded, true)
            {
                tell.sounds.write(PlaySound {
                    sound: Sound::Struck(enemy.kind),
                    at: Some(strike.at),
                });
            }
            let stop = ts_rules::hit_stop(if is_defeated { felt.max(20.0) } else { felt });
            if is_by_hero && let Some(seconds) = stop {
                tell.hit_stop.ask(seconds);
                tell.shakes.write(Shake((0.012 * felt).clamp(0.12, 0.45)));
            }
        }
        if !is_defeated {
            continue;
        }
        *conditions = Conditions::default();
        tell.defeats.write(Defeat {
            who: strike.to,
            enemy: enemy.map(|enemy| enemy.kind),
            at: body.mover.feet,
        });
        if hero.is_some() {
            act.begin(Deed::Down, 1.4);
            tell.sounds.write(PlaySound {
                sound: Sound::Fallen,
                at: Some(strike.at),
            });
            if let Some(phase) = &mut phase {
                phase.set(Phase::Fallen);
            }
        } else {
            if let Some(enemy) = enemy {
                tell.sounds.write(PlaySound {
                    sound: Sound::EnemyDown(enemy.kind),
                    at: Some(strike.at),
                });
            }
            if let Some(game) = &mut game {
                game.0.enemies_defeated += 1;
            }
        }
    }
    if let Some((_, _, mut conditions, ..)) = eager.and_then(|eager| bodies.get_mut(eager).ok()) {
        conditions.is_eager = false;
    }
}

/// A blow that lands nearly stops the world for a moment, a strong one longer. That is what makes it feel strong.
#[derive(Resource, Debug, Default)]
pub(crate) struct HitStop {
    left: f32,
    /// Seconds without another one, so that a wave through a group does not stutter.
    rest: f32,
}

impl HitStop {
    /// For every blow of a weapon that meets somebody, however light. How much more a strong one gets says `ts_rules`.
    pub const BRIEF: f32 = 0.03;
    const SPEED: f32 = 0.05;
    const REST: f32 = 0.25;

    pub fn ask(&mut self, seconds: f32) {
        if self.rest <= 0.0 {
            self.left = self.left.max(seconds);
        }
    }
}

pub(crate) fn hold_breath(real: Res<Time<Real>>, mut time: ResMut<Time<Virtual>>, mut stop: ResMut<HitStop>) {
    let is_held = time.relative_speed() != 1.0;
    if is_held {
        stop.left -= real.delta_secs();
    } else if stop.rest > 0.0 {
        stop.rest -= real.delta_secs();
    }
    if stop.left > 0.0 && !is_held {
        time.set_relative_speed(HitStop::SPEED);
    } else if stop.left <= 0.0 && is_held {
        time.set_relative_speed(1.0);
        *stop = HitStop {
            left: 0.0,
            rest: HitStop::REST,
        };
    }
}
