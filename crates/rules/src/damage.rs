//! What a blow costs in the end (plan 5.6 and 5.10).

use serde::Deserialize;
use ts_core::{Difficulty, EnemyKind};

use crate::{NUMBERS, might, trial};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fight {
    average_enemy: f32,
    critical_chance: f32,
    critical_damage: f32,
    exposed: f32,
    guarded: f32,
    peace_after: f32,
    stagger_share: f32,
    steady_after_stagger: f32,
    strong_blow: f32,
    hit_stop: (f32, f32),
    heavy: f32,
    boss_stun: f32,
    press_lasts: f32,
    aim: Aim,
}

/// Which enemy the hero aims at by itself. Lengths in metres.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aim {
    /// Farthest place of an enemy that the player has clicked.
    pub keep: f32,
    /// How far a close fighter looks out. The sight of a weapon can be longer.
    pub watch: f32,
    /// Degrees around the direction in which the hero looks.
    pub ahead: f32,
    /// Nearer than this, it does not matter where the hero looks.
    pub close: f32,
    /// How much nearer another enemy has to be to take over.
    pub stick: f32,
    /// Seconds for which an enemy stays the target that has gone behind something.
    pub lost: f32,
    /// Seconds for which it stays the target even if somebody else is in view.
    pub passing: f32,
    /// How far behind a trunk an enemy still counts that the player clicks. Parts of it can be seen there.
    pub behind: f32,
}

/// Where a blow comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A weapon or a power of a hero of this level.
    Hero {
        level: u32,
    },
    Enemy,
    /// The hero has fallen from a height.
    Fall,
}

/// A blow, and the condition of whoever takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub origin: Origin,
    /// As the data files say: at level 1 on Medio.
    pub damage: f32,
    pub is_critical: bool,
    pub is_exposed: bool,
    pub is_guarded: bool,
}

/// Life that a blow costs. Never negative.
pub fn lost_life(blow: &Blow, difficulty: Difficulty) -> f32 {
    let fight = &NUMBERS.fight;
    let origin = match blow.origin {
        // The difficulty of an enemy is in its life, which it gets when it appears.
        Origin::Hero { level } => might(level),
        Origin::Enemy => trial(difficulty).enemy_damage,
        Origin::Fall => trial(difficulty).fall_damage,
    };
    let when = |holds: bool, factor: f32| if holds { factor } else { 1.0 };
    let factor = origin
        * when(blow.is_critical, fight.critical_damage)
        * when(blow.is_exposed, fight.exposed)
        * when(blow.is_guarded, fight.guarded);
    (blow.damage * factor).max(0.0)
}

/// Share of the hero's blows that are critical by chance. Those of the enemies never are.
pub fn critical_chance() -> f32 {
    NUMBERS.fight.critical_chance
}

/// Life of an average enemy on Medio, the yardstick for weapons and powers.
pub fn average_enemy() -> f32 {
    NUMBERS.fight.average_enemy
}

/// Seconds after the last blow until the hero recovers by [`Trial::recovery`](crate::Trial).
pub fn peace_after() -> f32 {
    NUMBERS.fight.peace_after
}

pub fn aim() -> &'static Aim {
    &NUMBERS.fight.aim
}

/// Seconds for which a press counts that came before the hero could strike.
pub fn press_lasts() -> f32 {
    NUMBERS.fight.press_lasts
}

/// Whether a body of this height is too heavy to be pulled.
pub fn is_heavy(height: f32) -> bool {
    height >= NUMBERS.fight.heavy
}

/// Seconds for which an enemy is stunned by a blow that stuns for `seconds`.
pub fn felt_stun(kind: EnemyKind, seconds: f32) -> f32 {
    if kind.is_boss() {
        seconds * NUMBERS.fight.boss_stun
    } else {
        seconds
    }
}

/// Whether the hero goes on with what it does although a blow has cost this share of its full life.
pub fn shakes_off(share: f32) -> bool {
    share < NUMBERS.fight.stagger_share
}

/// Seconds after a stagger in which the hero does not stagger again.
pub fn steady_after_stagger() -> f32 {
    NUMBERS.fight.steady_after_stagger
}

/// Seconds for which the world nearly stands still when a blow of the hero lands that costs so much life. `None` for a light one.
pub fn hit_stop(lost: f32) -> Option<f32> {
    let Fight {
        strong_blow,
        hit_stop: (least, most),
        ..
    } = NUMBERS.fight;
    (lost >= strong_blow).then(|| (least * lost / strong_blow).min(most))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOW: Blow = Blow {
        origin: Origin::Enemy,
        damage: 20.0,
        is_critical: false,
        is_exposed: false,
        is_guarded: false,
    };

    fn lost(blow: Blow, difficulty: Difficulty) -> f32 {
        lost_life(&blow, difficulty)
    }

    #[test]
    fn the_difficulty_multiplies() {
        let fall = Blow {
            origin: Origin::Fall,
            ..BLOW
        };
        let table = [
            (Difficulty::Facile, 0.75, 12.0, 0.0),
            (Difficulty::Medio, 1.3, 20.0, 10.0),
            // Plan 5.6 began with 1.5 for the blows, the base game had 1.3 and a life of 1.4. The enemies of Medio have become so much
            // stronger since then, and the three lords strike so often, that this was too much.
            (Difficulty::Difficile, 1.35, 21.6, 20.0),
        ];
        for (difficulty, life, by_enemy, by_fall) in table {
            assert_eq!(trial(difficulty).enemy_life, life);
            assert!((lost(BLOW, difficulty) - by_enemy).abs() < 1e-3, "{difficulty:?}");
            assert!((lost(fall, difficulty) - by_fall).abs() < 1e-3, "{difficulty:?}");
            let by_hero = Blow {
                origin: Origin::Hero { level: 1 },
                ..BLOW
            };
            assert_eq!(lost(by_hero, difficulty), 20.0, "the hero is as strong as ever");
        }
    }

    #[test]
    fn a_higher_level_strikes_harder() {
        let by = |level| {
            lost(
                Blow {
                    origin: Origin::Hero { level },
                    ..BLOW
                },
                Difficulty::Medio,
            )
        };
        assert!((by(2) - 21.4).abs() < 1e-3, "{}", by(2));
        assert!(by(20) > 2.0 * by(1));
    }

    #[test]
    fn conditions_and_critical_hits_multiply() {
        let hero = Blow {
            origin: Origin::Hero { level: 1 },
            ..BLOW
        };
        for (blow, expected) in [
            (
                Blow {
                    is_critical: true,
                    ..hero
                },
                35.0,
            ),
            (
                Blow {
                    is_exposed: true,
                    ..hero
                },
                40.0,
            ),
            (
                Blow {
                    is_guarded: true,
                    ..hero
                },
                8.0,
            ),
            (
                Blow {
                    is_exposed: true,
                    is_critical: true,
                    ..hero
                },
                70.0,
            ),
        ] {
            assert!((lost(blow, Difficulty::Medio) - expected).abs() < 1e-3, "{blow:?}");
        }
        assert_eq!(lost(Blow { damage: -5.0, ..hero }, Difficulty::Medio), 0.0);
    }

    #[test]
    fn only_strong_blows_hold_the_world_and_never_for_long() {
        assert_eq!(hit_stop(4.0), None);
        for lost in [10.0, 23.0, 500.0] {
            let seconds = hit_stop(lost).expect("this is strong");
            assert!((0.04..=0.08).contains(&seconds), "{seconds} s for {lost}");
        }
    }
}
