//! The light of `assets/data/graphics.ron` as the shaders of this crate get it.

use std::f32::consts::{LOG2_E, TAU};
use std::path::{Path, PathBuf};

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use bevy::shader::Shader;
use ts_quality::graphics;

use super::coat::{Coat, coats};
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
    wind: Vec4,
    gusts: Vec4,
    swallow: Vec4,
    murk: Vec4,
    ripples: Vec4,
    trunks: Vec4,
}

impl Light {
    pub fn new(coat: Coat) -> Self {
        let light = &graphics().light;
        let with = |color: [f32; 3], last: f32| Vec3::from(color).extend(last);
        let (wind, water) = (&coats().wind, &coats().water);
        let (gusts, strong) = (wind.gusts, wind.gusts.strong);
        // From one gust to the next it is once around.
        let way = Vec2::from(wind.to).normalize_or(Vec2::X) * (TAU / gusts.apart);
        Self {
            to_sun: with(light.to_sun, SHADOW_OFFSET),
            sun: with(light.sun, CUT_OFF),
            grain: vec4(coat.again, coat.variety, coat.repeat, 1.0),
            sky: with(light.sky, light.closed),
            bounce: with(light.bounce, light.mist * LOG2_E),
            haze: with(light.haze, light.mist_height),
            coat: vec4(coat.moss, coat.gloss, coat.relief, wind.turn),
            glow: with(coat.glow, light.side),
            cool: with(light.cool, 1.0 / light.clear_at(1.0)),
            own: vec4(coat.tone, coat.foot, coat.stem, light.mist_from),
            glare: with(light.glare, light.glare_focus),
            zenith: with(light.zenith, 1.0),
            soak: vec4(coat.wet.dark, coat.wet.gloss, coat.wet.puddles, coat.whole),
            sharp: vec4(coat.sharper, coat.even.powi(-2), coat.clear, 0.0),
            wind: vec4(
                wind.bough.reach * strong,
                wind.bough.often * TAU,
                wind.leaf.reach * strong,
                wind.leaf.often * TAU,
            ),
            gusts: vec4(way.x, way.y, gusts.speed * TAU / gusts.apart, gusts.weak / strong),
            swallow: with(water.swallows, 1.0 / water.relief),
            murk: with(water.murk, water.rings),
            ripples: vec4(1.0 / water.wide, water.still, water.fast, water.breeze),
            trunks: Vec4::ZERO,
        }
    }

    #[cfg(test)]
    pub fn wind(&self) -> [Vec4; 2] {
        [self.wind, self.gusts]
    }

    /// `mean` is how bright the picture of the surface is on average, in linear light.
    pub fn balance(&mut self, mean: f32) {
        self.grain.w = 1.0 / mean.max(0.01);
    }

    /// `map`: where the map of the wood lies that water mirrors, see `light.wesl`.
    pub fn mirror(&mut self, map: Vec4) {
        self.trunks = map;
    }

    /// The haze closes where the forest ends, and weak machines have less in the air. Only for a material that few meshes wear, because
    /// the engine prepares all of them again. The forest takes the haze from the camera instead.
    pub fn follow(&mut self, reach: f32) {
        let graphics = graphics();
        self.cool.w = 1.0 / graphics.light.clear_at(reach);
        self.zenith.w = graphics.at(reach).air;
    }
}

/// The shaders that others import have to stay loaded.
#[derive(Resource)]
struct Library(#[expect(dead_code, reason = "held, never read")] [Handle<Shader>; 2]);

pub fn plugin(app: &mut App) {
    embed(app, "light.wesl", include_str!("light.wesl"));
    embed(app, "leaves.wesl", include_str!("leaves.wesl"));
    let files = app.world().resource::<AssetServer>();
    let shaders = ["light", "leaves"].map(|name| files.load(format!("embedded://ts_materials/{name}.wesl")));
    app.insert_resource(Library(shaders));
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
        assert_eq!(written.len(), 20);
        assert_eq!(written, fields(include_str!("light.wesl"), "struct Light {"));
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
