//! The weapons. The numbers are in `assets/data/weapons.ron`, which also explains them.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use glam::Vec3;
use serde::Deserialize;
use ts_core::WeaponId;

use crate::{Matter, Push};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weapon {
    pub matter: Matter,
    /// One after the other as long as the player goes on, then again from the first.
    pub blows: Vec<Blow>,
    /// Seconds after a blow within which the next one belongs to the same combination.
    pub grace: f32,
    /// How far the hero steps towards the enemy with a blow.
    pub lunge: f32,
    #[serde(default)]
    pub charge: Option<Charge>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blow {
    /// From the press to the next possible blow.
    pub seconds: f32,
    pub damage: f32,
    pub push: Push,
    pub stun: f32,
    pub form: Form,
    #[serde(default)]
    pub slash: Option<Slash>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// Strikes everybody within reach. `reach` is the free space between the hero's middle and the skin of the enemy.
    Swing { reach: f32, arc: f32 },
    /// Strikes one enemy and jumps on to the next one within `jump` with a `share` of the damage.
    Chain {
        reach: f32,
        arc: f32,
        jump: f32,
        share: f32,
    },
    /// Flies to the target.
    Shot {
        speed: f32,
        range: f32,
        /// Radians a second by which it can turn after its target.
        steer: f32,
        splash: Option<Splash>,
        /// Speed of the rope that brings light enemies in front of the hero, or 0 for none.
        pull: f32,
        look: Look,
    },
}

/// What a shot looks like on its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    Arrow,
    /// Pulls a rope behind it.
    Bolt,
    /// A ball of water.
    Orb,
}

/// Hurts others near the place where a shot bursts.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Splash {
    pub radius: f32,
    pub share: f32,
}

/// How the light of a swung blade is drawn. It follows the weapon in the movement that `ts_animation` shows.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Slash {
    /// Degrees by which it comes down on its way to the other side.
    pub tilt: f32,
    pub from_left: bool,
    /// Red, green and blue. Above 1 it shines.
    pub light: Vec3,
}

impl Slash {
    /// Half of the width and of the depth of its plane around a body that looks along `forward`, for a blade of 1 m. The blade
    /// comes from the negative end of the width and passes the front on its way to the other end.
    pub fn plane(&self, forward: Vec3) -> (Vec3, Vec3) {
        let side = forward.cross(Vec3::Y) * if self.from_left { 1.0 } else { -1.0 };
        let (sin, cos) = libm::sincosf(self.tilt.to_radians());
        // Its front is a little higher, so that whoever looks from behind sees more of it than a line.
        let ahead = (forward + Vec3::Y * 0.30).normalize();
        (side * cos - Vec3::Y * sin, ahead)
    }
}

/// A blow that grows while the key is held. It works for every [`Form`].
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Charge {
    pub seconds: f32,
    /// Factors at full charge.
    pub damage: f32,
    pub push: f32,
}

impl Charge {
    /// From this share on it counts and shines as fully charged. Nobody can tell the last few hundredths of a second.
    pub const FULL: f32 = 0.95;

    /// How far it is charged after so many seconds, from 0 to 1.
    pub fn share(&self, seconds: f32) -> f32 {
        let share = (seconds / self.seconds).max(0.0);
        if share >= Self::FULL { 1.0 } else { share }
    }
}

impl Weapon {
    /// The blow with this number of the combination.
    pub fn blow(&self, number: u8) -> &Blow {
        &self.blows[usize::from(number) % self.blows.len()]
    }

    /// Farthest enemy that it makes sense to aim at, from the hero's middle to the skin of the enemy.
    pub fn sight(&self) -> f32 {
        let reaches = self.blows.iter().map(|blow| match blow.form {
            Form::Swing { reach, .. } | Form::Chain { reach, .. } => reach + self.lunge,
            Form::Shot { range, .. } => range,
        });
        reaches.fold(0.0, f32::max)
    }

    /// The blow with this number after it has been charged by a share from 0 to 1, whatever its form.
    pub fn charged(&self, number: u8, share: f32) -> Blow {
        let mut blow = *self.blow(number);
        if let Some(charge) = self.charge {
            blow.damage *= 1.0 + (charge.damage - 1.0) * share;
            blow.push.0 *= 1.0 + (charge.push - 1.0) * share;
        }
        blow
    }

    pub fn is_ranged(&self) -> bool {
        self.blows.iter().any(|blow| matches!(blow.form, Form::Shot { .. }))
    }

    /// Damage per second against a single enemy when every blow lands, without critical hits.
    pub fn pace(&self) -> f32 {
        let sum = |value: fn(&Blow) -> f32| self.blows.iter().map(value).sum::<f32>();
        sum(|blow| blow.damage) / sum(|blow| blow.seconds)
    }
}

static WEAPONS: LazyLock<BTreeMap<WeaponId, Weapon>> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/weapons.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/weapons.ron: {error}"))
});

pub fn weapon(id: WeaponId) -> &'static Weapon {
    WEAPONS
        .get(&id)
        .unwrap_or_else(|| panic!("assets/data/weapons.ron has no {}", id.key()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_weapon_has_sensible_numbers() {
        assert_eq!(WEAPONS.len(), WeaponId::ALL.len());
        for id in WeaponId::ALL {
            let weapon = weapon(*id);
            let name = id.key();
            assert!(!weapon.blows.is_empty(), "{name}");
            for blow in &weapon.blows {
                assert!((0.2..=1.5).contains(&blow.seconds), "{name} takes {} s", blow.seconds);
                assert!(blow.damage > 0.0 && blow.stun >= 0.0, "{name}");
                match blow.form {
                    Form::Swing { reach, arc } | Form::Chain { reach, arc, .. } => {
                        assert!((1.0..=5.0).contains(&reach) && (60.0..=360.0).contains(&arc), "{name}");
                    }
                    Form::Shot {
                        speed, range, steer, ..
                    } => {
                        assert!(speed > 15.0 && range > 20.0 && steer > 0.0, "{name}");
                    }
                }
            }
        }
    }

    #[test]
    fn an_average_enemy_falls_within_three_to_eight_seconds() {
        for id in WeaponId::ALL {
            let seconds = ts_rules::average_enemy() / weapon(*id).pace();
            assert!((3.5..=6.5).contains(&seconds), "{}: {seconds} s", id.key());
        }
    }

    #[test]
    fn a_charged_blow_is_worth_the_wait() {
        for weapon in WEAPONS.values() {
            let Some(charge) = weapon.charge else {
                assert_eq!(weapon.charged(0, 1.0), weapon.blows[0]);
                continue;
            };
            assert_eq!((charge.share(0.0), charge.share(9.0)), (0.0, 1.0));
            assert_eq!(weapon.charged(0, 0.0), weapon.blows[0]);
            let blow = weapon.charged(0, 1.0);
            assert_eq!(blow.push.0, weapon.blows[0].push.0 * charge.push);
            let charged = blow.damage / (blow.seconds + charge.seconds);
            let quick = weapon.pace();
            assert!(
                charged > quick && charged < 1.4 * quick,
                "{charged} against {quick} a second"
            );
        }
    }

    /// How `ts_animation` shows the blows, as far as their light has to go with it.
    #[derive(Deserialize)]
    struct Looks {
        weapons: BTreeMap<WeaponId, Handling>,
    }

    #[derive(Deserialize)]
    struct Handling {
        blows: Vec<Shown>,
    }

    #[derive(Deserialize)]
    struct Shown {
        clip: Clip,
        #[serde(default)]
        mirrored: bool,
    }

    #[derive(Deserialize)]
    enum Clip {
        #[serde(rename = "Sword_Attack")]
        SwordAttack,
        #[serde(other)]
        Other,
    }

    #[test]
    fn the_light_of_a_blade_ends_where_the_weapon_does() {
        /// The clip comes from above the right shoulder and stops beside the left hip. This is the way there from the middle of
        /// a body that looks along −Z, measured with the models of the heroes.
        const HIP: Vec3 = Vec3::new(-0.83, -0.52, -0.22);
        let looks = include_str!("../../../assets/data/looks.ron");
        let looks: Looks = ron::from_str(looks).expect("ts_animation reads the same file");
        let mut astray = Vec::new();
        for (id, weapon) in WEAPONS.iter() {
            let shown = &looks.weapons[id].blows;
            for (i, blow) in weapon.blows.iter().enumerate() {
                let (Some(slash), Form::Swing { arc, .. }) = (blow.slash, blow.form) else {
                    continue;
                };
                let name = format!("blow {} of {}", i + 1, id.key());
                let Shown { clip, mirrored } = &shown[i % shown.len()];
                assert!(
                    matches!(clip, Clip::SwordAttack),
                    "{name}: measure where its new clip ends"
                );
                let end = HIP * Vec3::new(if *mirrored { -1.0 } else { 1.0 }, 1.0, 1.0);
                let (width, depth) = slash.plane(Vec3::NEG_Z);
                let (sin, cos) = libm::sincosf((0.5 * arc).to_radians());
                let off = (width * sin + depth * cos).angle_between(end).to_degrees();
                // A light that goes all around ends where it began, but it has to turn the same way.
                if slash.from_left != *mirrored || (arc < 360.0 && off > 45.0) {
                    astray.push(format!("{name}: {off:.0} degrees beside the weapon"));
                }
            }
        }
        assert!(astray.is_empty(), "{astray:#?}");
    }

    #[test]
    fn weapons_differ_as_the_plan_says() {
        let [bow, blades, hammer, axe, staff, scythe, glove, crossbow] =
            [0, 1, 2, 3, 4, 5, 6, 7].map(|index| weapon(WeaponId::ALL[index]));
        assert!([bow, staff, crossbow].iter().all(|weapon| weapon.is_ranged()));
        assert!(
            [blades, hammer, axe, scythe, glove]
                .iter()
                .all(|weapon| !weapon.is_ranged())
        );
        assert!(bow.charge.is_some(), "charged shots");
        assert_eq!(blades.blows.len(), 3, "combinations of three quick blows");
        assert!(hammer.blow(0).seconds > axe.blow(0).seconds && axe.blow(0).seconds > blades.blow(0).seconds);
        assert!(hammer.blow(0).stun > 0.0 && hammer.blow(0).push.0 > 5.0, "staggering");
        assert!(scythe.sight() > axe.sight() - 0.1, "mid-range");
        assert!(
            matches!(glove.blow(0).form, Form::Chain { .. }),
            "chains between enemies"
        );
        assert!(
            matches!(crossbow.blow(0).form, Form::Shot { pull, .. } if pull > 0.0),
            "pulls light enemies"
        );
    }
}
