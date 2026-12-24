//! `ts_worldgen` (pure, no engine dependency): the plan of the forest. What is where comes from `assets/data/world.ron`, and
//! from it follow the land, its ridge and mud pools, and the grid in which everything is laid out and drawn.
//!
//! **The next place** is one entry under `places` in `assets/data/world.ron`, with a look of its own under `looks` if it shall look
//! different. Platforms, vines, altars, trees and meshes follow by themselves, for any size of the area and any number of places.
//! A new kind of thing that stands around is one value of [`Kind`], drawn and made solid in `ts_flora`.

mod data;
mod grid;
mod land;
mod noise;

pub use data::{Color, Kind, Level, Look, Place, Role, SeedSpot, Stream, Ways, WorldData};
pub use grid::{BLOCK, CELL, CELLS, Grid};
pub use land::{Land, Pool, Site};
pub use noise::{cell_rng, noise, smooth};
