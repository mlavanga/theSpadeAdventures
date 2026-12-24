//! `ts_worldgen` (pure, no engine dependency): the plan of the forest. What is where comes from `assets/data/world.ron`, and how it looks
//! there from `assets/data/flora.ron`. From them follow the land with its ridge, its waters and mud pools, and the grid in which everything is
//! laid out and drawn.
//!
//! All of the following are entries in these two files, for any size of the area and any number of them. Platforms, vines, altars, trees and
//! meshes follow by themselves.
//!
//! - **The next place**: `places` in `world.ron`. Its [`Role`] decides whether it has an altar, a seed or an arena.
//! - **The next zone**: `zones`, a large area with a look of its own under its places.
//! - **The next water**: `floods` and `streams`. Whoever wants to draw it or wade through it asks [`Land::water`].
//! - **A thing at a certain spot**: `pieces`, by the name of its place. All of them, with the pillars of the arenas, are in [`Land::pieces`].
//! - **The next look**: `looks` in `flora.ron`. **The next plant of the ground**: `habits` there, and its share in the looks where it grows.
//!
//! A new kind of thing that stands around is one value of [`Kind`], drawn and made solid in `ts_flora`.

mod data;
mod grid;
mod land;
mod noise;
mod water;

pub use data::{
    Color, Course, Flood, Habit, Kind, Leaf, Level, Look, Piece, Place, Role, SeedSpot, Size, Spot, Stream, Trees,
    Ways, WorldData, Zone,
};
pub use grid::{BLOCK, CELL, CELLS, Grid, Near};
pub use land::{HEART_ROOTS, Land, Pool, Site};
pub use noise::{cell_rng, noise, smooth};
pub use water::Water;
