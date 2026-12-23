//! The effects a run asks for. The browser takes the list from the address (`?fx=shadows:2,fxaa`), the native program from
//! its arguments (`--fx shadows:2,fxaa`) and both from `command({"fx": "shadows:2,fxaa"})`.

use std::fmt;
use std::str::FromStr;

use bevy::prelude::Resource;
use thiserror::Error;

/// More cascades than this exist on no backend (`bevy_pbr`, `MAX_CASCADES_PER_LIGHT`).
pub const MOST_CASCADES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Shadows,
    /// Not in the brief's list: the floating-point target that bloom and the atmosphere switch on. On its own it is the
    /// picture they have to be compared with.
    Hdr,
    Fxaa,
    Smaa,
    Taa,
    Bloom,
    Fog,
    VolumetricFog,
    Ssao,
    ContactShadows,
    Atmosphere,
}

impl Effect {
    pub const ALL: [Self; 11] = [
        Self::Shadows,
        Self::Hdr,
        Self::Fxaa,
        Self::Smaa,
        Self::Taa,
        Self::Bloom,
        Self::Fog,
        Self::VolumetricFog,
        Self::Ssao,
        Self::ContactShadows,
        Self::Atmosphere,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Shadows => "shadows",
            Self::Hdr => "hdr",
            Self::Fxaa => "fxaa",
            Self::Smaa => "smaa",
            Self::Taa => "taa",
            Self::Bloom => "bloom",
            Self::Fog => "fog",
            Self::VolumetricFog => "volumetric",
            Self::Ssao => "ssao",
            Self::ContactShadows => "contact",
            Self::Atmosphere => "atmosphere",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Resource)]
pub struct Effects {
    on: [bool; Effect::ALL.len()],
    /// Shadow cascades of the sun. Meaningful only with shadows.
    pub cascades: usize,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum EffectsError {
    #[error("unknown effect \"{0}\"; known effects: {known}", known = Effect::ALL.map(Effect::name).join(", "))]
    Unknown(String),
    #[error("\"{0}\" is not a number of cascades from 1 to {MOST_CASCADES}")]
    Cascades(String),
}

impl Effects {
    pub const NONE: Self = Self {
        on: [false; Effect::ALL.len()],
        cascades: 1,
    };

    pub const fn has(&self, effect: Effect) -> bool {
        self.on[effect as usize]
    }

    pub const fn with(mut self, effect: Effect) -> Self {
        self.on[effect as usize] = true;
        self
    }

    pub fn iter(&self) -> impl Iterator<Item = Effect> {
        Effect::ALL.into_iter().filter(|&effect| self.has(effect))
    }
}

/// The lowest quality tier of the plan (section 6.4): what this laptop shows in a browser.
impl Default for Effects {
    fn default() -> Self {
        Self::NONE.with(Effect::Shadows).with(Effect::Fog).with(Effect::Fxaa)
    }
}

impl FromStr for Effects {
    type Err = EffectsError;

    fn from_str(list: &str) -> Result<Self, Self::Err> {
        let mut effects = Self::NONE;
        for item in list.split(',').map(str::trim) {
            let (name, cascades) = item.split_once(':').map_or((item, None), |(name, n)| (name, Some(n)));
            if matches!(name, "" | "none") && cascades.is_none() {
                continue;
            }
            let effect = Effect::ALL
                .into_iter()
                .find(|effect| effect.name() == name && (cascades.is_none() || *effect == Effect::Shadows))
                .ok_or_else(|| EffectsError::Unknown(item.to_owned()))?;
            effects = effects.with(effect);
            if let Some(number) = cascades {
                effects.cascades = number
                    .parse()
                    .ok()
                    .filter(|number| (1..=MOST_CASCADES).contains(number))
                    .ok_or_else(|| EffectsError::Cascades(number.to_owned()))?;
            }
        }
        Ok(effects)
    }
}

impl fmt::Display for Effects {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut separator = "";
        for effect in self.iter() {
            write!(f, "{separator}{}", effect.name())?;
            if effect == Effect::Shadows {
                write!(f, ":{}", self.cascades)?;
            }
            separator = ",";
        }
        if separator.is_empty() {
            f.write_str("none")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(list: &str) -> Effects {
        list.parse().unwrap()
    }

    #[test]
    fn every_effect_of_the_brief_can_be_switched_on_alone() {
        for name in [
            "shadows",
            "fxaa",
            "smaa",
            "taa",
            "bloom",
            "fog",
            "volumetric",
            "ssao",
            "contact",
            "atmosphere",
        ] {
            let names: Vec<_> = parse(name).iter().map(Effect::name).collect();
            assert_eq!(names, [name]);
        }
    }

    #[test]
    fn the_order_of_all_is_the_order_of_the_switches() {
        for (index, effect) in Effect::ALL.into_iter().enumerate() {
            assert_eq!(effect as usize, index, "{}", effect.name());
        }
    }

    #[test]
    fn a_list_switches_on_exactly_its_effects() {
        let effects = parse("shadows:3, taa ,bloom");
        assert_eq!(effects.cascades, 3);
        assert!(effects.has(Effect::Shadows) && effects.has(Effect::Taa) && effects.has(Effect::Bloom));
        assert_eq!(effects.iter().count(), 3);
    }

    #[test]
    fn nothing_and_none_mean_no_effect() {
        assert_eq!(parse(""), Effects::NONE);
        assert_eq!(parse("none"), Effects::NONE);
        assert_eq!(Effects::NONE.iter().count(), 0);
    }

    #[test]
    fn shadows_alone_have_one_cascade() {
        assert_eq!(parse("shadows").cascades, 1);
    }

    #[test]
    fn a_wrong_list_is_refused_with_the_reason() {
        let message = "shadows,raytracing".parse::<Effects>().unwrap_err().to_string();
        assert!(
            message.contains("\"raytracing\"") && message.contains("volumetric"),
            "{message}"
        );
        for list in ["shadows:0", "shadows:5", "shadows:many", "shadows:"] {
            assert!(
                matches!(list.parse::<Effects>(), Err(EffectsError::Cascades(_))),
                "{list}"
            );
        }
        for list in ["fxaa:2", "none:2", ":2"] {
            assert!(
                matches!(list.parse::<Effects>(), Err(EffectsError::Unknown(_))),
                "{list}"
            );
        }
    }

    #[test]
    fn a_list_survives_being_printed_and_read_again() {
        for list in ["none", "shadows:1", "shadows:4,fxaa,fog", "hdr,atmosphere"] {
            assert_eq!(parse(list).to_string(), list);
        }
        assert_eq!(parse(&Effects::default().to_string()), Effects::default());
    }

    #[test]
    fn the_default_is_the_lowest_tier_of_the_plan() {
        assert_eq!(Effects::default().to_string(), "shadows:1,fxaa,fog");
    }
}
