//! `ts_flora` (pure, no engine dependency): everything that grows, stands and lies in the forest. [`Forest::grow`] plants it all
//! at once from the data of `ts_worldgen` along the ways of `ts_routes`. From the same plan follow the solid world and, cell by cell
//! and as finely as wanted, the meshes.
//!
//! **The next kind of thing** is one value of `ts_worldgen::Kind`, its size and its solids in `thing.rs`, and how it is drawn in
//! `props.rs`. A new surface is one value of [`Layer`].

mod draw;
mod forest;
mod geometry;
mod plants;
mod props;
mod thing;
mod tree;
mod vine;

pub use draw::{Cover, Layer, Parts, STEPS};
pub use forest::{Cell, Forest};
pub use geometry::{Geometry, Ring, Tint, tint};
pub use thing::Thing;
pub use tree::{Branch, Hut, Tree, Twig};
pub use ts_worldgen::Leaf;
pub use vine::{Frames, GrabVine, bend};
