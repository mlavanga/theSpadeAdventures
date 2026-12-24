//! `ts_flora` (pure, no engine dependency): everything that grows, stands and lies in the forest. [`Forest::grow`] plants it all
//! at once from the data of `ts_worldgen` along the ways of `ts_routes`. From the same plan follow the solid world and, cell by cell
//! and as finely as wanted, the meshes.
//!
//! **Large forests** cost no more per square metre than small ones: whoever plants something asks only for what is near (`ways.rs`,
//! `planter.rs`). Leaves come out when their cell is drawn for the first time ([`Forest::leaf_out`], [`Twigs`]).
//!
//! **The next kind of thing** is one value of `ts_worldgen::Kind`, its size and its solids in `thing.rs`, one line in `props.rs`, and how it
//! is drawn in one of the files of `props/`. A new surface is one value of [`Layer`].
//!
//! **Water** lies in the squares of the ground (`water.rs`). Everything solid says in the alpha of its colours how dry it is: 255 dry, 0 wet.

mod draw;
mod forest;
mod geometry;
mod planter;
mod plants;
mod props;
mod thing;
mod tree;
mod vine;
mod water;
mod ways;

pub use draw::{Cover, Layer, Parts, STEPS};
pub use forest::{Cell, Forest};
pub use geometry::{Geometry, Ring, Tint, tint};
pub use thing::Thing;
pub use tree::{Branch, Hut, Tree, Twig, Twigs};
pub use ts_worldgen::Leaf;
pub use vine::{Frames, GrabVine, bend};
