//! What the kinds of enemies are like: `assets/data/enemies.ron`.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;
use ts_collision::Shape;
use ts_core::EnemyKind;

/// One kind of enemy, with its numbers for Medio.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Species {
    pub life: f32,
    /// Size of its capsule.
    pub radius: f32,
    pub height: f32,
    /// Height of its eyes above its soles.
    pub eyes: f32,
    pub gait: Gait,
    /// Speed of a chase and of circling around the hero.
    pub speed: f32,
    pub stroll: f32,
    /// Acceleration.
    pub haste: f32,
    /// Fastest turn in radians per second.
    pub turn: f32,
    /// How far it sees the hero, and how far as long as it suspects nothing. How far it hears him behind trunks, and how long it
    /// remembers him.
    pub sight: f32,
    pub notices: f32,
    pub hearing: f32,
    pub memory: f32,
    /// Distance that it keeps while others attack.
    pub circle: f32,
    /// How long it backs off after an attack.
    pub retreat: f32,
    /// Share of its full life that a single blow has to take to make it stagger.
    pub poise: f32,
    /// How much of a push it takes: 1 for a hero, less for the heavy ones.
    pub weight: f32,
    pub attacks: Vec<Attack>,
}

/// How it gets around.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum Gait {
    Walks,
    /// `height` of its lowest point above the soles of the hero.
    Flies {
        height: f32,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attack {
    pub form: Form,
    pub harm: Harm,
    pub damage: f32,
    /// Nearest and farthest distance from the hero at which it begins. A swipe also lands within the farthest one.
    pub reach: (f32, f32),
    /// How often it is chosen, compared with the others that suit the distance.
    pub chance: f32,
    /// Warning before the strike, the strike itself, and how long the enemy is open to blows after it.
    pub warning: f32,
    pub lasts: f32,
    pub recovery: f32,
    /// Time until its next attack.
    pub pause: f32,
    /// Speed with which the hero is thrown back.
    pub push: f32,
    #[serde(default)]
    pub stun: f32,
    /// For how long the hero is slowed.
    #[serde(default)]
    pub slow: f32,
}

/// What an attack does. Every form is one function in `attack`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum Form {
    /// Hits what is in reach and within `arc` radians to either side.
    Swipe { arc: f32 },
    /// Jumps at the hero. `rise` is how high above the straight line.
    Leap { rise: f32 },
    /// Rushes through the hero in flight.
    Dive { speed: f32 },
    /// Throws something in an arc. It hurts everybody within `splash`, or whom it hits if that is 0. `lead` is how well it
    /// foresees where the hero runs: 0 not at all, 1 exactly.
    Throw {
        speed: f32,
        gravity: f32,
        size: f32,
        splash: f32,
        lead: f32,
    },
}

/// Kind of a blow: the part of `ts_contracts::Harm` that enemies use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Harm {
    Blade,
    Blunt,
    Venom,
    Mud,
    Spark,
    Thorn,
}

static SPECIES: LazyLock<BTreeMap<EnemyKind, Species>> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/enemies.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/enemies.ron: {error}"))
});

pub fn species(kind: EnemyKind) -> &'static Species {
    &SPECIES[&kind]
}

impl Species {
    pub fn shape(&self) -> Shape {
        Shape {
            radius: self.radius,
            height: self.height,
            ..Shape::HERO
        }
    }

    pub fn flies(&self) -> bool {
        matches!(self.gait, Gait::Flies { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_believable_numbers() {
        for kind in EnemyKind::ALL {
            let species = species(*kind);
            assert!(species.life > 0.0 && species.speed > species.stroll, "{kind:?}");
            assert!(species.height >= 2.0 * species.radius, "{kind:?} is no upright capsule");
            assert!(species.eyes < species.height && species.poise > 0.0, "{kind:?}");
            assert!(!species.attacks.is_empty() && species.attacks.len() < 256, "{kind:?}");
            for attack in &species.attacks {
                assert!(
                    attack.reach.0 < attack.reach.1 && attack.chance > 0.0,
                    "{kind:?}: {attack:?}"
                );
                // The warning has to be long enough for a human being, even on Difficile.
                assert!(attack.warning >= 0.45 && attack.lasts > 0.0, "{kind:?}: {attack:?}");
                assert!(attack.damage < 40.0, "{kind:?}: {attack:?} takes too much at once");
            }
        }
    }

    #[test]
    fn somebody_reaches_a_hero_high_up_in_the_trees() {
        let reaches = |kind: &EnemyKind| {
            let species = species(*kind);
            let throws = |attack: &Attack| matches!(attack.form, Form::Throw { .. }) && attack.reach.1 > 15.0;
            species.flies() || species.attacks.iter().any(throws)
        };
        assert!(reaches(&EnemyKind::DroneSegatore) && reaches(&EnemyKind::TrollDiFango));
    }
}
