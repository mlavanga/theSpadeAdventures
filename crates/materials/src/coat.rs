//! How the surfaces of the forest behave in the light: `assets/data/surfaces.ron`.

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
}

/// The fields are explained in `surfaces.ron`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Coat {
    pub repeat: f32,
    pub moss: f32,
    pub gloss: f32,
    pub relief: f32,
    pub sway: f32,
    pub again: f32,
    pub variety: f32,
    pub tone: f32,
    pub foot: f32,
    pub stem: f32,
    pub glow: [f32; 3],
}

impl Default for Coat {
    fn default() -> Self {
        Self {
            repeat: 1.0,
            moss: 0.0,
            gloss: 0.0,
            relief: 0.0,
            sway: 0.0,
            again: 0.0,
            variety: 0.0,
            tone: 0.0,
            foot: 0.0,
            stem: 0.0,
            glow: [0.0; 3],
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
