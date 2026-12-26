//! How the surfaces of the forest, and the heroes in it, behave in the light: `assets/data/surfaces.ron`.

use std::sync::LazyLock;

use serde::Deserialize;

/// Every surface and its coat.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coats {
    pub ground: Coat,
    pub bark: Coat,
    pub leaves: Coat,
    pub grab_vine: Coat,
    pub planks: Coat,
    pub stone: Coat,
    pub mud: Coat,
    pub metal: Coat,
    pub water: Water,
    pub wind: Wind,
    pub figures: Figures,
}

/// The fields are explained in `surfaces.ron`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Coat {
    pub repeat: f32,
    pub anisotropy: u16,
    pub sharper: f32,
    pub moss: f32,
    pub gloss: f32,
    pub relief: f32,
    pub again: f32,
    pub variety: f32,
    pub whole: f32,
    pub tone: f32,
    pub foot: f32,
    pub stem: f32,
    pub even: f32,
    pub clear: f32,
    pub glow: [f32; 3],
    pub wet: Wet,
}

/// What a surface is like where it is quite wet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wet {
    pub dark: f32,
    pub gloss: f32,
    pub puddles: f32,
}

/// Floods and streams. The fields are explained in `surfaces.ron`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Water {
    pub swallows: [f32; 3],
    pub murk: [f32; 3],
    pub relief: f32,
    pub wide: f32,
    pub still: f32,
    pub fast: f32,
    pub breeze: f32,
    pub rings: f32,
}

/// The wind in the leaves. The fields are explained in `surfaces.ron`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wind {
    pub to: (f32, f32),
    pub bough: Swing,
    pub leaf: Swing,
    pub turn: f32,
    pub gusts: Gusts,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Swing {
    pub reach: f32,
    pub often: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gusts {
    pub speed: f32,
    pub apart: f32,
    pub weak: f32,
    pub strong: f32,
}

/// Heroes and the people of the village. The fields are explained in `surfaces.ron`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Figures {
    pub flesh: Stuff,
    pub cloth: Stuff,
    pub kit: Stuff,
    pub strands: [f32; 4],
    pub shade: (f32, f32),
    pub ground: f32,
    pub edge: f32,
    pub apart: f32,
    pub wide: f32,
}

/// What a mesh of somebody is made of.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stuff {
    pub soft: [f32; 3],
    pub gloss: f32,
    pub relief: f32,
    pub fuzz: f32,
}

impl Default for Coat {
    fn default() -> Self {
        Self {
            repeat: 1.0,
            anisotropy: 2,
            sharper: 0.0,
            moss: 0.0,
            gloss: 0.0,
            relief: 0.0,
            again: 0.0,
            variety: 0.0,
            whole: 0.0,
            tone: 0.0,
            foot: 0.0,
            stem: 0.0,
            even: 1000.0,
            clear: 0.0,
            glow: [0.0; 3],
            wet: Wet::default(),
        }
    }
}

pub fn coats() -> &'static Coats {
    static COATS: LazyLock<Coats> = LazyLock::new(|| {
        let text = include_str!("../../../assets/data/surfaces.ron");
        ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/surfaces.ron: {error}"))
    });
    &COATS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever writes how wet the forest is relies on this: water makes things darker, but not black, and they shine.
    #[test]
    fn what_is_wet_is_darker_and_shines_more() {
        let coats = coats();
        for (name, coat) in [
            ("ground", coats.ground),
            ("bark", coats.bark),
            ("planks", coats.planks),
            ("stone", coats.stone),
            ("metal", coats.metal),
        ] {
            let Wet { dark, gloss, puddles } = coat.wet;
            assert!(dark > 0.0 && dark <= 0.45, "{name}: {dark}");
            assert!(gloss > coat.gloss && gloss <= 1.0, "{name}: {gloss}");
            assert!((0.0..1.0).contains(&puddles), "{name}: {puddles}");
        }
    }

    /// Forest water is brown: it lets the red through best and the blue worst. One sees the bottom at the shore, and nothing of it where it is deep.
    #[test]
    fn water_is_clear_at_the_shore_and_dark_where_it_is_deep() {
        let water = coats().water;
        let [red, green, blue] = water.swallows;
        assert!(blue > red.max(green), "{:?}", water.swallows);
        let left = |often: f32, deep: f32| (-often * deep).exp2();
        assert!(left(green, 0.1) > 0.7 && left(red.min(green), 0.85) < 0.35);
        assert!(water.murk.iter().all(|light| (0.0..0.1).contains(light)));
        assert!((0.0..0.2).contains(&water.still) && water.fast > 0.0 && water.relief > 0.0 && water.wide > 1.0);
    }

    /// From the height of the camera one sees the ground at a flat angle, and there a picture blurs first.
    #[test]
    fn nothing_is_clearer_at_a_flat_angle_than_the_ground() {
        let coats = coats();
        let others = [
            coats.bark,
            coats.leaves,
            coats.grab_vine,
            coats.planks,
            coats.stone,
            coats.mud,
            coats.metal,
        ];
        for coat in others {
            assert!(clearness(coat) < clearness(coats.ground), "{coat:?}");
        }
        for coat in others.into_iter().chain([coats.ground]) {
            // More than 16 samples no graphics card takes. More than 0.6 of a version sharper nobody has tried: too much of it flickers.
            assert!((1..=16).contains(&coat.anisotropy) && coat.anisotropy.is_power_of_two());
            assert!((0.0..1.0).contains(&coat.sharper));
        }
    }

    /// How flat the angle may be until a picture blurs: 1 / its sine.
    fn clearness(coat: Coat) -> f32 {
        f32::from(coat.anisotropy) * coat.sharper.exp2()
    }
}
