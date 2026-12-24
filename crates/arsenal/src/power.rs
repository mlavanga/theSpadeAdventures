//! The superpowers and their ranks. The numbers are in `assets/data/powers.ron`.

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
    /// What the player sees of the rank besides a bigger picture.
    #[serde(default)]
    pub echo: Option<Echo>,
    pub form: Spell,
}

/// After its first picture a power shows it again, so many `times`, each `after` so many seconds. That is only something to look at.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Echo {
    pub times: u8,
    pub after: f32,
}

/// What a power is `from` this level of the hero on.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rank {
    pub from: u32,
    pub power: Power,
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
    rank_texts: Vec<String>,
    powers: BTreeMap<PowerId, Vec<Rank>>,
}

static POWERS: LazyLock<Powers> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/powers.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/powers.ron: {error}"))
});

/// All ranks of a power, the first one first.
pub fn ranks(id: PowerId) -> &'static [Rank] {
    let ranks = POWERS.powers.get(&id).filter(|ranks| !ranks.is_empty());
    ranks.unwrap_or_else(|| panic!("assets/data/powers.ron has no {}", id.key()))
}

/// The rank that a power has for a hero of this level: 1, 2 or 3.
pub fn rank_at(id: PowerId, level: u32) -> usize {
    let reached = ranks(id).iter().take_while(|rank| rank.from <= level);
    reached.count().max(1)
}

/// What a power does for a hero of this level.
pub fn power_at(id: PowerId, level: u32) -> &'static Power {
    &ranks(id)[rank_at(id, level) - 1].power
}

/// What a power does at its first rank. Its energy, its colour and the speeds and times that a picture shows are the same at every rank.
pub fn power(id: PowerId) -> &'static Power {
    &ranks(id)[0].power
}

/// Key of the text that greets a rank. The first one is not greeted.
pub fn rank_text(rank: usize) -> Option<&'static str> {
    let text = POWERS.rank_texts.get(rank.checked_sub(2)?)?;
    Some(text)
}

/// Energy that comes back every second.
pub fn energy_per_second() -> f32 {
    POWERS.energy_per_second
}

#[cfg(test)]
mod tests {
    use ts_core::HeroId;
    use ts_rules::MAX_LEVEL;

    use super::*;
    use crate::{Form, weapon};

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
    fn all_powers_grow_at_level_five_and_ten() {
        for id in PowerId::ALL {
            let from: Vec<u32> = ranks(*id).iter().map(|rank| rank.from).collect();
            assert_eq!(from, [1, 5, 10], "{}", id.key());
            for (level, rank) in [
                (0, 1),
                (1, 1),
                (4, 1),
                (5, 2),
                (9, 2),
                (10, 3),
                (MAX_LEVEL, 3),
                (u32::MAX, 3),
            ] {
                assert_eq!(rank_at(*id, level), rank, "{} at level {level}", id.key());
                assert_eq!(power_at(*id, level), &ranks(*id)[rank - 1].power);
            }
            assert_eq!(power(*id), power_at(*id, 1));
        }
        // Whoever begins is told nothing, and there is one text for every rank after that.
        assert_eq!(rank_text(1), None);
        let texts: Vec<_> = (2..=3).filter_map(rank_text).collect();
        assert_eq!(texts, ["avviso-grado-due", "avviso-grado-tre"]);
        assert_eq!(rank_text(4), None);
    }

    /// Only something to look at.
    const ECHOES: &str = "echoes";

    /// What the player wants of a number.
    #[derive(Clone, Copy, PartialEq)]
    enum Wish {
        More,
        Less,
        /// The pictures of `ts_combat` and the display take it from the first rank, whatever rank it is.
        Same,
    }

    /// Every number of a power. Nothing is left out with `..`: whoever adds one says here what the player wants of it.
    fn numbers(power: &Power) -> Vec<(&'static str, f32, Wish)> {
        use Wish::{Less, More, Same};
        let Power {
            energy,
            recharge,
            seconds,
            matter: _,
            light: _,
            echo,
            form,
        } = *power;
        let mut numbers = vec![
            ("energy", energy, Same),
            ("recharge", recharge, Less),
            ("seconds of the cast", seconds, Same),
            (ECHOES, echo.map_or(0.0, |echo| f32::from(echo.times)), More),
        ];
        let shove = |Push(away, up): Push| [("push away", away, Same), ("push up", up, Same)];
        match form {
            Spell::Rain {
                radius,
                sight,
                ahead,
                delay,
                seconds,
                waves,
                damage,
                slowed,
            } => numbers.extend([
                ("radius", radius, More),
                ("sight", sight, More),
                ("ahead", ahead, Same),
                ("delay", delay, Same),
                ("seconds", seconds, Same),
                ("waves", waves as f32, More),
                ("damage", damage, More),
                ("slowed", slowed, More),
            ]),
            Spell::Leap { length, seconds } => {
                numbers.extend([("length", length, More), ("seconds", seconds, Same)]);
            }
            Spell::Wave {
                radius,
                height,
                speed,
                damage,
                push,
                stun,
            } => {
                numbers.extend([
                    ("radius", radius, More),
                    ("height", height, More),
                    ("speed", speed, Same),
                    ("damage", damage, More),
                    ("stun", stun, More),
                ]);
                numbers.extend(shove(push));
            }
            Spell::Armour {
                seconds,
                radius,
                every,
                pull,
            } => numbers.extend([
                ("seconds", seconds, More),
                ("radius", radius, More),
                ("every", every, Less),
                ("pull", pull, More),
            ]),
            Spell::Tide { share, seconds } => {
                numbers.extend([("share", share, More), ("share a second", share / seconds, More)]);
            }
            Spell::Surge {
                length,
                width,
                speed,
                damage,
                push,
            } => {
                numbers.extend([
                    ("length", length, More),
                    ("width", width, More),
                    ("speed", speed, Same),
                    ("damage", damage, More),
                ]);
                numbers.extend(shove(push));
            }
            Spell::Pulse {
                radius,
                speed,
                damage,
                stun,
                robot_stun,
                robot_exposed,
            } => numbers.extend([
                ("radius", radius, More),
                ("speed", speed, Same),
                ("damage", damage, More),
                ("stun", stun, More),
                ("stun of robots", robot_stun, More),
                ("robots open", robot_exposed, More),
            ]),
            Spell::Swarm {
                seconds,
                radius,
                groups,
                speed,
                every,
                damage,
            } => numbers.extend([
                ("seconds", seconds, More),
                ("radius", radius, More),
                ("groups", groups as f32, More),
                ("speed", speed, More),
                ("every", every, Less),
                ("damage", damage, More),
            ]),
        }
        numbers
    }

    #[test]
    fn no_rank_is_weaker_than_the_one_before() {
        for id in PowerId::ALL {
            for (index, pair) in ranks(*id).windows(2).enumerate() {
                let [before, after] = [&pair[0].power, &pair[1].power];
                let name = format!("rank {} of {}", index + 2, id.key());
                assert_eq!((before.matter, before.light), (after.matter, after.light), "{name}");
                let [old, new] = [before, after].map(numbers);
                assert_eq!(old.len(), new.len(), "{name} does something else");
                let mut is_stronger = false;
                for ((what, old, wish), (_, new, _)) in old.into_iter().zip(new) {
                    let is_kept = match wish {
                        Wish::More => new >= old,
                        Wish::Less => new <= old,
                        Wish::Same => new == old,
                    };
                    assert!(is_kept, "{name}: {what} was {old} and is {new}");
                    is_stronger |= new != old && what != ECHOES;
                }
                assert!(is_stronger, "{name} brings nothing");
            }
        }
    }

    /// `ts_audio` tells the hits of a power from those of a weapon by their kind and by how hard they are.
    #[test]
    fn no_rank_strikes_like_a_weapon_of_its_hero() {
        for hero in HeroId::ALL {
            for (id, rank) in hero
                .powers()
                .iter()
                .flat_map(|id| ranks(*id).iter().map(move |rank| (id, rank)))
            {
                let damage = match rank.power.form {
                    Spell::Rain { damage, .. }
                    | Spell::Wave { damage, .. }
                    | Spell::Surge { damage, .. }
                    | Spell::Pulse { damage, .. }
                    | Spell::Swarm { damage, .. } => damage,
                    Spell::Leap { .. } | Spell::Armour { .. } | Spell::Tide { .. } => continue,
                };
                for held in hero.weapons() {
                    let weapon = weapon(held);
                    if weapon.matter != rank.power.matter {
                        continue;
                    }
                    let blows = 0..weapon.blows.len() as u8;
                    let hardest = blows.clone().map(|number| weapon.charged(number, 1.0).damage);
                    let softest = blows.map(|number| {
                        let blow = weapon.blow(number);
                        let share = match blow.form {
                            Form::Swing { .. } => 1.0,
                            Form::Chain { share, .. } => share,
                            Form::Shot { splash, .. } => splash.map_or(1.0, |splash| splash.share),
                        };
                        blow.damage * share
                    });
                    let (least, most) = (softest.fold(f32::INFINITY, f32::min), hardest.fold(0.0, f32::max));
                    assert!(
                        !(least..=most).contains(&damage),
                        "{} from level {} strikes with {damage} like {}",
                        id.key(),
                        rank.from,
                        held.key()
                    );
                }
            }
        }
    }

    #[test]
    fn a_hero_can_cast_both_powers_at_once_but_not_for_ever() {
        for (hero, level) in HeroId::ALL
            .iter()
            .flat_map(|hero| [1, 5, 10].map(|level| (hero, level)))
        {
            let [first, second] = hero.powers().map(|id| power_at(id, level));
            let full = ts_rules::full_energy(*hero, level);
            assert!(first.energy + second.energy <= full, "{}", hero.key());
            let spent = first.energy / first.recharge + second.energy / second.recharge;
            assert!(spent > energy_per_second(), "{} never has to choose", hero.key());
        }
    }
}
