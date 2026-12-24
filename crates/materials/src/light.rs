//! The light of `assets/data/graphics.ron` as the shaders of this crate get it.

use std::f32::consts::LOG2_E;
use std::path::{Path, PathBuf};

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use bevy::shader::Shader;
use ts_quality::graphics;

use super::coat::Coat;
use super::pictures::CUT_OFF;

/// Metres by which shadow lookups move off a surface, against stripes.
const SHADOW_OFFSET: f32 = 0.05;

/// See `light.wesl` for the meaning of the last part of each line.
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct Light {
    to_sun: Vec4,
    sun: Vec4,
    grain: Vec4,
    sky: Vec4,
    bounce: Vec4,
    haze: Vec4,
    coat: Vec4,
    glow: Vec4,
    cool: Vec4,
    own: Vec4,
    glare: Vec4,
    zenith: Vec4,
    soak: Vec4,
    sharp: Vec4,
}

impl Light {
    pub fn new(coat: Coat) -> Self {
        let light = &graphics().light;
        let with = |color: [f32; 3], last: f32| Vec3::from(color).extend(last);
        Self {
            to_sun: with(light.to_sun, SHADOW_OFFSET),
            sun: with(light.sun, CUT_OFF),
            grain: vec4(coat.again, coat.variety, coat.repeat, 1.0),
            sky: with(light.sky, light.closed),
            bounce: with(light.bounce, light.mist * LOG2_E),
            haze: with(light.haze, light.mist_height),
            coat: vec4(coat.moss, coat.gloss, coat.relief, coat.sway),
            glow: with(coat.glow, light.side),
            cool: with(light.cool, 1.0 / light.clear_at(1.0)),
            own: vec4(coat.tone, coat.foot, coat.stem, light.mist_from),
            glare: with(light.glare, light.glare_focus),
            zenith: with(light.zenith, 1.0),
            soak: vec4(coat.wet.dark, coat.wet.gloss, coat.wet.puddles, coat.whole),
            sharp: vec4(coat.sharper, 0.0, 0.0, 0.0),
        }
    }

    /// `mean` is how bright the picture of the surface is on average, in linear light.
    pub fn balance(&mut self, mean: f32) {
        self.grain.w = 1.0 / mean.max(0.01);
    }

    /// The haze closes where the forest ends, and weak machines have less in the air. Only for a material that few meshes wear, because
    /// the engine prepares all of them again. The forest takes the haze from the camera instead.
    pub fn follow(&mut self, reach: f32) {
        let graphics = graphics();
        self.cool.w = 1.0 / graphics.light.clear_at(reach);
        self.zenith.w = graphics.at(reach).air;
    }
}

/// `light.wesl`, which the other shaders import, has to stay loaded.
#[derive(Resource)]
struct Library(#[expect(dead_code, reason = "held, never read")] Handle<Shader>);

pub fn plugin(app: &mut App) {
    embed(app, "light.wesl", include_str!("light.wesl"));
    let shader = app
        .world()
        .resource::<AssetServer>()
        .load("embedded://ts_materials/light.wesl");
    app.insert_resource(Library(shader));
}

/// Like `embedded_asset!`, but under a name that does not depend on the module.
pub fn embed(app: &mut App, name: &str, text: &'static str) {
    let registry = app.world().resource::<EmbeddedAssetRegistry>();
    let path = Path::new("ts_materials").join(name);
    registry.insert_asset(PathBuf::from(name), &path, text.as_bytes());
}

#[cfg(test)]
mod tests {
    /// Heroes and enemies get their light from `ts_quality`, the forest from the shader.
    #[test]
    fn the_glades_are_at_the_same_places_for_the_forest_and_its_heroes() {
        let shader = include_str!("light.wesl");
        let start = shader.find("fn glade").unwrap();
        let start = start + shader[start..].find('{').unwrap();
        let body = &shader[start..start + shader[start..].find("\n}").unwrap()];
        let words = body.split(|letter: char| !(letter.is_ascii_digit() || letter == '.' || letter == '-'));
        let numbers: Vec<f32> = words.filter_map(|word| word.parse().ok()).collect();
        assert_eq!(numbers, ts_quality::GLADE);
    }

    /// The names of the fields between this beginning and the next closing brace.
    fn fields(text: &str, beginning: &str) -> Vec<String> {
        let start = text.find(beginning).unwrap() + beginning.len();
        let body = &text[start..start + text[start..].find("\n}").unwrap()];
        let lines = body.lines().map(str::trim).filter(|line| !line.starts_with("//"));
        lines
            .filter_map(|line| Some(line.split_once(": ")?.0.to_owned()))
            .collect()
    }

    /// The buffer has no names: a field in another place would be read as another light.
    #[test]
    fn the_shaders_read_the_light_in_the_order_in_which_it_is_written() {
        let written = fields(include_str!("light.rs"), "pub struct Light {");
        assert_eq!(written.len(), 14);
        assert_eq!(written, fields(include_str!("light.wesl"), "struct Light {"));
    }

    /// The mesh says with a number from 0 to 255 which leaf it shows, and the shader gets it as a share of 255: 16 to 31 are the same 16 leaves,
    /// but they have fallen and lie still.
    #[test]
    fn the_last_leaf_that_hangs_is_told_from_the_first_that_has_fallen() {
        let shader = include_str!("light.wesl");
        let line = shader.lines().find(|line| line.contains("return number > ")).unwrap();
        let (numbers, _) = line.split_once("return number > ").unwrap().1.split_once(';').unwrap();
        let (last, all) = numbers.split_once(" / ").unwrap();
        let limit = last.parse::<f32>().unwrap() / all.parse::<f32>().unwrap();
        assert!(15.0 / 255.0 < limit && limit < 16.0 / 255.0, "{limit}");
        // The picture has four leaves in a row and repeats: what lies four rows further down is the same leaf.
        assert!(shader.contains("fn plant(") && shader.contains("floor(index * 0.25)"));
    }

    /// `closed` in `light.wesl` counts how often the haze halves what is seen, which is cheaper than exp(-far (1 + 0.35 far)) and must be
    /// the same curve.
    #[test]
    fn the_haze_halves_as_often_as_the_curve_says() {
        let shader = include_str!("light.wesl");
        let start = shader.find("exp2(-far * (").unwrap() + "exp2(-far * (".len();
        let numbers = &shader[start..start + shader[start..].find(" * far)").unwrap()];
        let numbers: Vec<f32> = numbers.split(" + ").map(|number| number.parse().unwrap()).collect();
        let [near, distant] = numbers[..] else {
            panic!("two numbers, not {numbers:?}");
        };
        for far in [0.01, 0.1, 0.5, 1.0, 2.0, 4.0_f32] {
            let left = (-far * (near + distant * far)).exp2();
            let expected = (-far * (1.0 + 0.35 * far)).exp();
            assert!((left - expected).abs() < 1.0e-4, "{far}: {left} instead of {expected}");
        }
    }
}
