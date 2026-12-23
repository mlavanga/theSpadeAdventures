//! The superpowers. The numbers are in `assets/data/powers.ron`.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use glam::Vec3;
use serde::Deserialize;
use ts_core::PowerId;

use crate::{Matter, Push};

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Power {
    pub energy: f32,
    /// Seconds until it can be cast again.
    pub recharge: f32,
    /// Length of the cast.
    pub seconds: f32,
    pub matter: Matter,
    /// Colour of the magic that gathers around the hero: red, green and blue.
    pub light: Vec3,
    pub form: Spell,
}

/// What a power does. Whoever draws it finds its sizes and times here as well.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Spell {
    /// Comes down in waves on a circle around the target, or `ahead` of the hero if nobody is in `sight`.
    Rain {
        radius: f32,
        sight: f32,
        ahead: f32,
        /// Seconds before the first wave arrives, then seconds from the first to the last one.
        delay: f32,
        seconds: f32,
        waves: u32,
        /// Of a single wave.
        damage: f32,
        /// Seconds for which it slows.
        slowed: f32,
    },
    /// Rushes the hero through its enemies. Nobody can hurt it on the way, and its next blow is critical.
    Leap { length: f32, seconds: f32 },
    /// Runs outwards over the ground.
    Wave {
        radius: f32,
        /// It reaches bodies whose feet are no higher than this above it.
        height: f32,
        speed: f32,
        damage: f32,
        push: Push,
        stun: f32,
    },
    /// Hardens the hero and draws the enemies within `radius` closer, again after `every` so many seconds.
    Armour {
        seconds: f32,
        radius: f32,
        every: f32,
        pull: f32,
    },
    /// Gives back a `share` of the full life and ends whatever harms the hero.
    Tide { share: f32, seconds: f32 },
    /// Rushes along a line and throws enemies aside.
    Surge {
        length: f32,
        width: f32,
        speed: f32,
        damage: f32,
        push: Push,
    },
    /// Runs outwards in all directions. Robots stand still and take double damage for some seconds.
    Pulse {
        radius: f32,
        speed: f32,
        damage: f32,
        stun: f32,
        robot_stun: f32,
        robot_exposed: f32,
    },
    /// Groups of small helpers look for enemies within `radius`, distract them and wear them down.
    Swarm {
        seconds: f32,
        radius: f32,
        groups: u32,
        speed: f32,
        /// Seconds between two stings of a group, and the damage of each.
        every: f32,
        damage: f32,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Powers {
    energy_per_second: f32,
    powers: BTreeMap<PowerId, Power>,
}

static POWERS: LazyLock<Powers> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/powers.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/powers.ron: {error}"))
});

pub fn power(id: PowerId) -> &'static Power {
    let power = POWERS.powers.get(&id);
    power.unwrap_or_else(|| panic!("assets/data/powers.ron has no {}", id.key()))
}

/// Energy that comes back every second.
pub fn energy_per_second() -> f32 {
    POWERS.energy_per_second
}

#[cfg(test)]
mod tests {
    use ts_core::HeroId;

    use super::*;

    #[test]
    fn every_power_costs_and_recharges_as_the_plan_says() {
        assert_eq!(POWERS.powers.len(), PowerId::ALL.len());
        let table = [
            (PowerId::PioggiaDiSpine, 30.0, 12.0),
            (PowerId::BalzoDelGiaguaro, 20.0, 8.0),
            (PowerId::ScossaTellurica, 35.0, 14.0),
            (PowerId::CortecciaDiFerro, 30.0, 20.0),
            (PowerId::MareaCurativa, 40.0, 18.0),
            (PowerId::SpiritoDellAnaconda, 35.0, 12.0),
            (PowerId::ImpulsoEmp, 35.0, 15.0),
            (PowerId::SciameDiLucciole, 30.0, 20.0),
        ];
        assert_eq!(table.len(), PowerId::ALL.len());
        for (id, energy, recharge) in table {
            let power = power(id);
            assert_eq!((power.energy, power.recharge), (energy, recharge), "{}", id.key());
            assert!(
                (0.2..=1.0).contains(&power.seconds),
                "{} takes {} s",
                id.key(),
                power.seconds
            );
        }
    }

    #[test]
    fn the_powers_do_what_the_plan_says() {
        let form = |id| power(id).form;
        assert!(
            matches!(form(PowerId::PioggiaDiSpine), Spell::Rain { radius: 6.0, damage, slowed, .. } if damage > 0.0 && slowed > 0.0)
        );
        assert!(matches!(
            form(PowerId::BalzoDelGiaguaro),
            Spell::Leap { length: 12.0, .. }
        ));
        assert!(matches!(
            form(PowerId::ScossaTellurica),
            Spell::Wave {
                radius: 7.0,
                stun: 1.5,
                ..
            }
        ));
        assert!(matches!(
            form(PowerId::CortecciaDiFerro),
            Spell::Armour { seconds: 8.0, .. }
        ));
        assert!(matches!(
            form(PowerId::MareaCurativa),
            Spell::Tide {
                share: 0.35,
                seconds: 5.0
            }
        ));
        assert!(matches!(
            form(PowerId::SpiritoDellAnaconda),
            Spell::Surge { length: 15.0, .. }
        ));
        assert!(matches!(
            form(PowerId::ImpulsoEmp),
            Spell::Pulse {
                radius: 8.0,
                robot_stun: 3.0,
                ..
            }
        ));
        assert!(matches!(
            form(PowerId::SciameDiLucciole),
            Spell::Swarm { seconds: 10.0, .. }
        ));
    }

    #[test]
    fn a_hero_can_cast_both_powers_at_once_but_not_for_ever() {
        for hero in HeroId::ALL {
            let [first, second] = hero.powers().map(power);
            let full = ts_rules::full_energy(*hero, 1);
            assert!(first.energy + second.energy <= full, "{}", hero.key());
            let spent = first.energy / first.recharge + second.energy / second.recharge;
            assert!(spent > energy_per_second(), "{} never has to choose", hero.key());
        }
    }
}
