//! What `assets/data/map.ron` contains.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

/// Red, green and blue as they are seen, from 0 to 255.
pub type Paint = (f32, f32, f32);

/// The fields are explained in `map.ron`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    pub side: usize,
    pub rim: f32,
    pub slices: (f32, f32),
    pub travels: bool,
    pub paper: Paint,
    pub stain: Paint,
    pub ink: Paint,
    pub wild: Paint,
    pub water: Paint,
    pub mountains: Paint,
    pub slopes: Paint,
    pub leaves: (Paint, Paint),
    pub wood: Paint,
    pub vines: Paint,
    pub crowns: [(f32, f32); 2],
    pub apart: f32,
    pub peaks: f32,
    pub places: BTreeMap<String, Look>,
}

/// How a place is drawn, by the name of its landmark.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    pub wash: Paint,
    #[serde(default)]
    pub sketch: Option<Sketch>,
    /// If it is not the usual one.
    #[serde(default)]
    pub water: Option<Paint>,
}

/// A small drawing that tells what a place is like. The next one is a value here and its strokes in `things.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Sketch {
    Huts,
    Reeds,
    Gear,
    Web,
    /// A tree larger than all others.
    Giant,
}

pub fn style() -> &'static Style {
    static STYLE: LazyLock<Style> = LazyLock::new(|| {
        let text = include_str!("../../../../assets/data/map.ron");
        ron::from_str(text).unwrap_or_else(|error| panic!("assets/data/map.ron: {error}"))
    });
    &STYLE
}
