//! How things, altars, webs and platforms are drawn, one file per group in `props/`.
//!
//! **The next kind of thing** gets a file there if it is large, or joins its like, and one line in [`things`].

mod bones;
mod hut;
mod iron;
mod lily;
mod platform;
mod small;
mod stone;
mod wood;
mod wreck;

use glam::Vec3;
use ts_worldgen::Kind;

use crate::draw::{Layer, Parts, Pen};
use crate::geometry::{Ring, Tint, tint};
use crate::thing::Thing;

pub(crate) use stone::altar_stones;

/// What all things in a cell have in common while they are drawn.
struct Brush<'a> {
    pen: &'a Pen<'a>,
    /// 0 is the nearest level.
    far: usize,
    /// Corners around a log.
    sides: usize,
    light: f32,
    /// Colour of the moss, and how much of it there is.
    moss: Vec3,
    mossy: f32,
    bark: Vec3,
}

impl Brush<'_> {
    /// Old wood, with moss where the rain falls.
    fn wood(&self, shade: f32) -> impl Fn(Vec3, Vec3) -> Tint + use<> {
        let (bark, moss, mossy, light) = (self.bark, self.moss, self.mossy, self.light);
        move |_: Vec3, normal: Vec3| {
            tint(
                bark.lerp(moss, mossy * (normal.y + 0.1).clamp(0.0, 1.0)),
                shade * light * (0.72 + 0.28 * normal.y),
            )
        }
    }
}

pub(crate) fn things(pen: &Pen, parts: &mut Parts) {
    let far = pen.far.min(2);
    let (moss, mossy) = pen.moss();
    let brush = Brush {
        pen,
        far,
        sides: [10, 7, 5][far],
        light: pen.light(0.5),
        moss,
        mossy,
        bark: pen.look.bark.into(),
    };
    for thing in &pen.cell.things {
        let draw: fn(&Brush, &Thing, &mut Parts) = match thing.kind {
            Kind::Rock => stone::rock,
            Kind::Log => wood::log,
            Kind::Stump => wood::stump,
            Kind::Pile => wood::pile,
            Kind::Pillar => wood::pillar,
            Kind::TreeFern => wood::tree_fern,
            Kind::Gear => iron::gear,
            Kind::Blade => iron::blade,
            Kind::Pipe => iron::pipe,
            Kind::Engine => wreck::engine,
            Kind::Cocoon => small::cocoon,
            Kind::Mushroom | Kind::Glowcap => small::mushrooms,
            Kind::WaterLily => lily::lilies,
            Kind::Ribs => bones::ribs,
            Kind::Skull => bones::skull,
            Kind::Bone => bones::bone,
            // The first ones are made of leaves, see `plants.rs`, and the others are trees and webs.
            Kind::Shrub | Kind::Snag | Kind::Web => continue,
        };
        draw(&brush, thing, parts);
    }
    if pen.far < 2 {
        for web in &pen.cell.webs {
            small::web(pen, *web, parts.at(Layer::Stone));
        }
    }
}

pub(crate) fn buildings(pen: &Pen, parts: &mut Parts) {
    for altar in &pen.cell.altars {
        stone::altar(pen, *altar, parts.at(Layer::Stone));
    }
    for stop in &pen.cell.stops {
        platform::platform(pen, *stop, parts);
    }
    for tree in &pen.cell.trees {
        if let Some(hut) = &tree.hut {
            hut::hut(pen, tree, hut, parts);
        }
    }
}

fn straight(from: Vec3, to: Vec3, radius: f32) -> [Ring; 2] {
    let long = from.distance(to);
    [(from, 0.0), (to, long / 2.5)].map(|(center, v)| Ring { center, radius, v })
}
