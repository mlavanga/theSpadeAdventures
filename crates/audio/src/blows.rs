//! Which weapon has struck. The game tells what an enemy suffers, but not from what: powers strike as well, some of them for seconds while the
//! hero goes on with his weapon, and a blow into the air has to stay a miss. So a wound belongs to a weapon only if it is of its kind, as hard
//! as the weapon strikes, and comes when its blow lands. `ts_arsenal` knows all of that, so the next weapon needs nothing here.

use std::ops::RangeInclusive;

use ts_arsenal::{Form, Matter, weapon};
use ts_contracts::{Act, Harm, LONGEST_FRAME, Strike};
use ts_core::WeaponId;

/// Seconds by which a blow on its way can seem to come later than it does: what happens is read once in a frame, and a blow lands with the first
/// step of the game after its time.
const LATE: f32 = LONGEST_FRAME.as_secs_f32() + 1.0 / 60.0;

/// Every weapon, and when it was heard.
pub struct Weapons(Vec<Weapon>);

struct Weapon {
    id: WeaponId,
    /// What is heard when it meets something.
    entry: usize,
    harm: Harm,
    /// From its softest to its hardest blow, before level and luck.
    damage: RangeInclusive<f32>,
    /// Seconds from its sound until it lands, at most. 0 if it is heard when it lands: then both are read in the same frame.
    way: f32,
    /// When it was heard last, in seconds of the game.
    heard: f32,
}

impl Weapons {
    /// `entry` finds what is heard when a weapon meets something.
    pub fn new(entry: impl Fn(WeaponId) -> Option<usize>) -> Self {
        let weapons = WeaponId::ALL.iter();
        Self(weapons.filter_map(|id| Some(Weapon::new(*id, entry(*id)?))).collect())
    }

    /// The hero strikes or shoots with this one.
    pub fn hear(&mut self, id: WeaponId, time: f32) {
        for weapon in self.0.iter_mut().filter(|weapon| weapon.id == id) {
            weapon.heard = time;
        }
    }

    /// What is heard of the weapon that has struck like this, or `None` if it was a power.
    pub fn behind(&self, strike: &Strike, time: f32) -> Option<usize> {
        let mut landing = self.landing(time);
        let weapon = landing.find(|weapon| weapon.harm == strike.harm && weapon.damage.contains(&strike.damage));
        weapon.map(|weapon| weapon.entry)
    }

    /// The same for wood and stone, which only weapons meet. An arrow may still fly while the hero strikes with something else, so it is the one
    /// that was heard last.
    pub fn on_wood(&self, time: f32) -> Option<usize> {
        let last = self.landing(time).max_by(|a, b| a.heard.total_cmp(&b.heard));
        last.map(|weapon| weapon.entry)
    }

    /// Those of which a blow can land now.
    fn landing(&self, time: f32) -> impl Iterator<Item = &Weapon> {
        self.0.iter().filter(move |weapon| time - weapon.heard <= weapon.way)
    }
}

impl Weapon {
    fn new(id: WeaponId, entry: usize) -> Self {
        let weapon = weapon(id);
        let (mut softest, mut hardest, mut way) = (f32::INFINITY, 0.0_f32, 0.0_f32);
        for number in 0..weapon.blows.len() as u8 {
            let blow = weapon.blow(number);
            // What is left for somebody beside the one who is struck, and the seconds that a shot flies.
            let (share, flies) = match blow.form {
                Form::Swing { .. } => (1.0, 0.0),
                Form::Chain { share, .. } => (share, 0.0),
                Form::Shot {
                    speed, range, splash, ..
                } => (splash.map_or(1.0, |splash| splash.share), range / speed),
            };
            // As `ts_contracts::Sound::Weapon` has it: only a blade can be heard before it lands or leaves.
            let swings = if weapon.matter == Matter::Blade {
                Act::LANDS * blow.seconds
            } else {
                0.0
            };
            softest = softest.min(blow.damage * share);
            hardest = hardest.max(weapon.charged(number, 1.0).damage);
            way = way.max(swings + flies);
        }
        Self {
            id,
            entry,
            harm: harm_of(weapon.matter),
            damage: softest..=hardest,
            way: if way > 0.0 { way + LATE } else { 0.0 },
            heard: f32::NEG_INFINITY,
        }
    }
}

/// The same as in `ts_combat` and `ts_powers`.
fn harm_of(matter: Matter) -> Harm {
    match matter {
        Matter::Blade => Harm::Blade,
        Matter::Blunt => Harm::Blunt,
        Matter::Arrow => Harm::Arrow,
        Matter::Water => Harm::Water,
        Matter::Spark => Harm::Spark,
        Matter::Thorn => Harm::Thorn,
    }
}

#[cfg(test)]
mod tests {
    use bevy::prelude::*;
    use ts_arsenal::{Spell, power};
    use ts_core::{HeroId, PowerId};

    use super::*;

    fn weapons() -> Weapons {
        Weapons::new(|id| WeaponId::ALL.iter().position(|other| *other == id))
    }

    fn strike(harm: Harm, damage: f32) -> Strike {
        Strike {
            to: Entity::PLACEHOLDER,
            by: None,
            damage,
            harm,
            at: Vec3::ZERO,
            push: Vec3::ZERO,
            stun: 0.0,
        }
    }

    /// The end of the frame in which a step of the game is seen, if every frame has so many steps.
    fn seen(step: u32, steps: u32) -> f32 {
        (step / steps + 1) as f32 * steps as f32 / 60.0
    }

    /// As `ts_combat` strikes: with a share for the second enemy, harder from a drawn bow, and with every flight from the first step to the
    /// last. And that on fast computers and on the slowest one on which the game keeps its pace: one to six steps in a frame.
    #[test]
    fn every_blow_of_every_weapon_is_known_as_its_own_whenever_it_lands() {
        for (index, id) in WeaponId::ALL.iter().enumerate() {
            let weapon = weapon(*id);
            for (number, charge) in (0..weapon.blows.len() as u8).flat_map(|number| [(number, 0.0), (number, 1.0)]) {
                let blow = weapon.charged(number, charge);
                let (share, flight) = match blow.form {
                    Form::Swing { .. } => (1.0, 0.0),
                    Form::Chain { share, .. } => (share, 0.0),
                    Form::Shot {
                        speed, range, splash, ..
                    } => (splash.map_or(1.0, |splash| splash.share), range / speed),
                };
                // A light blade is heard when it starts to move.
                let is_light = weapon.matter == Matter::Blade && blow.seconds < 0.6;
                let swing = if is_light { Act::LANDS * blow.seconds } else { 0.0 };
                let (first, last) = (libm::ceilf(60.0 * swing) as u32, ((swing + flight) * 60.0) as u32);
                for damage in [blow.damage, blow.damage * share] {
                    let strike = strike(harm_of(weapon.matter), damage);
                    for (steps, step) in (1..=6).flat_map(|steps| (0..steps).map(move |step| (steps, step))) {
                        let mut weapons = weapons();
                        weapons.hear(*id, seen(step, steps));
                        for lands in first..=last.max(first) {
                            let time = seen(step + lands, steps);
                            let found = (weapons.behind(&strike, time), weapons.on_wood(time));
                            let name = format!("blow {number} of {} with {damage}", id.key());
                            assert_eq!(
                                found,
                                (Some(index), Some(index)),
                                "{name}, {lands} steps after its sound, {steps} steps in a frame"
                            );
                        }
                    }
                }
            }
        }
    }

    /// What a power does to an enemy, as `ts_powers` writes it. `None` if it hurts nobody.
    fn strike_of(id: PowerId) -> Option<Strike> {
        let power = power(id);
        let damage = match power.form {
            Spell::Rain { damage, .. }
            | Spell::Wave { damage, .. }
            | Spell::Surge { damage, .. }
            | Spell::Pulse { damage, .. }
            | Spell::Swarm { damage, .. } => damage,
            Spell::Leap { .. } | Spell::Armour { .. } | Spell::Tide { .. } => return None,
        };
        Some(strike(harm_of(power.matter), damage))
    }

    /// R1: thorns and fireflies were heard as hits of the weapon that the hero swung meanwhile.
    #[test]
    fn nothing_that_a_power_does_is_ever_taken_for_a_blow_of_the_weapon() {
        let mut count = 0;
        for hero in HeroId::ALL {
            for (id, strike) in hero.powers().into_iter().filter_map(|id| Some((id, strike_of(id)?))) {
                let mut weapons = weapons();
                hero.weapons().into_iter().for_each(|weapon| weapons.hear(weapon, 0.0));
                for frame in 0..120 {
                    let time = frame as f32 / 60.0;
                    assert_eq!(
                        weapons.behind(&strike, time),
                        None,
                        "{} strikes exactly like a weapon of {}: then the fights have to tell who struck",
                        id.key(),
                        hero.key()
                    );
                }
                count += 1;
            }
        }
        assert!(count >= HeroId::ALL.len(), "every hero has a power that hurts");
    }

    #[test]
    fn an_arrow_is_still_an_arrow_when_the_hero_strikes_with_something_else_meanwhile() {
        let entry = |id| WeaponId::ALL.iter().position(|other| *other == id);
        let (bow, blades) = (entry(WeaponId::ArcoDiOssidiana), entry(WeaponId::LameGemelle));
        let first = |id, harm| strike(harm, weapon(id).blow(0).damage);
        let (arrow, cut) = (
            first(WeaponId::ArcoDiOssidiana, Harm::Arrow),
            first(WeaponId::LameGemelle, Harm::Blade),
        );
        let mut weapons = weapons();
        assert_eq!(weapons.behind(&arrow, 0.0), None, "nobody has shot");
        weapons.hear(WeaponId::ArcoDiOssidiana, 1.0);
        assert_eq!(weapons.behind(&cut, 1.1), None, "that was somebody else");
        weapons.hear(WeaponId::LameGemelle, 1.5);
        assert_eq!((weapons.behind(&cut, 1.6), weapons.behind(&arrow, 1.7)), (blades, bow));
        assert_eq!((weapons.on_wood(1.6), weapons.on_wood(1.9)), (blades, bow));
        assert_eq!(
            (weapons.behind(&arrow, 4.0), weapons.on_wood(4.0)),
            (None, None),
            "long ago"
        );
    }
}
