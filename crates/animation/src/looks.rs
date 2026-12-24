//! The numbers of `assets/data/looks.ron`. What they mean is written there.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use bevy::math::Vec3;
use serde::Deserialize;
use ts_core::{HeroId, PowerId, WeaponId};

use crate::clips::Clip;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Looks {
    pub heroes: BTreeMap<HeroId, Look>,
    pub steps: Vec<Step>,
    pub weapons: BTreeMap<WeaponId, Handling>,
    pub casts: BTreeMap<PowerId, Blow>,
    pub roll: Blow,
    pub leap: Leap,
    pub flinch: Flinch,
    pub blend: Blend,
    pub vine: Hang,
    pub climb: Ladder,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    pub body: String,
    pub size: f32,
    pub soles: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub clip: Clip,
    pub speed: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handling {
    pub style: Style,
    #[serde(default)]
    pub carry: Option<Carry>,
    #[serde(default)]
    pub second: Option<Vec3>,
    #[serde(default)]
    pub thrust: Option<Thrust>,
    pub blows: Vec<Blow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Style {
    Blade,
    Bow,
    Crossbow,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carry {
    pub place: Vec3,
    pub shaft: Vec3,
    pub ahead: Vec3,
    pub runs: bool,
    pub both: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thrust {
    pub place: Vec3,
    pub shaft: Vec3,
    pub ahead: Vec3,
    pub back: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blow {
    pub clip: Clip,
    pub start: f32,
    pub lands: f32,
    pub end: f32,
    #[serde(default)]
    pub mirrored: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leap {
    pub clip: Clip,
    pub rises: f32,
    pub turns: f32,
    pub falls: f32,
    pub speed: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flinch {
    pub speed: f32,
    pub stiff: f32,
    pub damp: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blend {
    pub usual: f32,
    pub quick: f32,
    pub slow: f32,
    pub steps: f32,
    pub heading: f32,
    pub lean: f32,
    pub widest: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hang {
    pub bend: f32,
    pub ahead: f32,
    pub apart: f32,
    pub trail: f32,
    pub widest: f32,
    pub stiff: f32,
    pub damp: f32,
    pub reach: f32,
    pub palm: f32,
    pub fist: f32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ladder {
    pub cycle: f32,
    pub high: f32,
    pub low: f32,
    pub foot: f32,
    pub lift: f32,
}

static LOOKS: LazyLock<Looks> = LazyLock::new(|| {
    let text = include_str!("../../../assets/data/looks.ron");
    ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/looks.ron: {error}"))
});

pub fn looks() -> &'static Looks {
    &LOOKS
}

impl Looks {
    pub fn of(&self, hero: HeroId) -> &Look {
        &self.heroes[&hero]
    }

    pub fn handling(&self, weapon: WeaponId) -> &Handling {
        &self.weapons[&weapon]
    }
}

impl Blow {
    /// Seconds of the clip that belong to a share of the deed, so that the blow lands at [`Act::LANDS`](ts_contracts::Act).
    pub fn seconds(&self, share: f32) -> f32 {
        let lands = ts_contracts::Act::LANDS;
        if share < lands {
            let share = share / lands;
            // It gathers speed towards the blow.
            self.start + (self.lands - self.start) * share * (0.6 + 0.4 * share)
        } else {
            self.lands + (self.end - self.lands) * (share - lands) / (1.0 - lands)
        }
    }
}

#[cfg(test)]
mod tests {
    use ts_contracts::Act;

    use super::*;

    #[test]
    fn the_file_describes_every_hero_weapon_and_power() {
        let looks = looks();
        assert!(HeroId::ALL.iter().all(|hero| looks.heroes.contains_key(hero)));
        assert!(PowerId::ALL.iter().all(|power| looks.casts.contains_key(power)));
        for weapon in WeaponId::ALL {
            let handling = &looks.weapons[weapon];
            assert!(!handling.blows.is_empty(), "{weapon:?} has no blow");
            for blow in &handling.blows {
                assert!(blow.start < blow.lands && blow.lands < blow.end, "{weapon:?}: {blow:?}");
            }
        }
        assert!(looks.steps.len() > 1 && looks.steps.is_sorted_by(|a, b| a.speed < b.speed));
    }

    #[test]
    fn a_blow_lands_when_the_rules_say() {
        let blow = Blow {
            clip: Clip::SwordAttack,
            start: 0.2,
            lands: 0.6,
            end: 1.1,
            mirrored: false,
        };
        assert!((blow.seconds(0.0) - 0.2).abs() < 1e-6);
        assert!((blow.seconds(Act::LANDS) - 0.6).abs() < 1e-6);
        assert!((blow.seconds(1.0) - 1.1).abs() < 1e-6);
        assert!((0..100).all(|i| blow.seconds(0.01 * i as f32) < blow.seconds(0.01 * (i + 1) as f32)));
    }
}
