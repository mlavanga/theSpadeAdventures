//! The light of `assets/data/graphics.ron` as the shaders of this crate get it.

use std::path::{Path, PathBuf};

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use bevy::shader::Shader;
use ts_quality::{Coat, graphics};

use super::pictures::CUT_OFF;

/// Metres by which shadow lookups move off a surface, against stripes.
const SHADOW_OFFSET: f32 = 0.05;

/// See `light.wesl` for the meaning of the last part of each line.
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct Light {
    to_sun: Vec4,
    sun: Vec4,
    sky: Vec4,
    bounce: Vec4,
    haze: Vec4,
    glare: Vec4,
    zenith: Vec4,
    coat: Vec4,
    grain: Vec4,
    glow: Vec4,
}

impl Light {
    pub fn new(coat: Coat) -> Self {
        let light = &graphics().light;
        let with = |color: [f32; 3], last: f32| Vec3::from(color).extend(last);
        Self {
            to_sun: with(light.to_sun, SHADOW_OFFSET),
            sun: with(light.sun, CUT_OFF),
            sky: with(light.sky, 1.0 / light.clear_at(1.0)),
            bounce: with(light.bounce, light.mist),
            haze: with(light.haze, light.mist_height),
            glare: with(light.glare, light.glare_focus),
            zenith: with(light.zenith, 1.0),
            coat: vec4(coat.moss, coat.gloss, coat.relief, coat.sway),
            grain: vec4(coat.again, coat.variety, coat.repeat, 1.0),
            glow: with(coat.glow, 0.0),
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
        self.sky.w = 1.0 / graphics.light.clear_at(reach);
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
