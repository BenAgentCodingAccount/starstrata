//! Tile map, grid geometry, and core spatial components, by concern:
//! `tile_map` (tiles and levels' maps), `subfloor` (what is laid under the
//! floor), `components` (entity components),
//! `commands` (player commands and moves). Everything is re-exported here,
//! so `crate::game::world::X` paths keep working.
//!
//! Pure simulation data: no rendering, no external input libraries, no delta
//! time (AGENTS.md Rule #1 and #2). Coordinates are row-major `u16` pairs.

pub use crate::game::heading::Heading;

mod commands;
mod components;
mod fixtures;
mod floor_art;
mod shaped_tiles;
mod subfloor;
mod tile_damage;
mod tile_made;
mod tile_map;
mod tile_material;
mod tile_paint;
mod tile_shape;
mod tile_vein;
mod tile_wreck;

pub use commands::*;
pub use components::*;
pub use fixtures::*;
pub use floor_art::{
    is_letter, letters_of, quarters, Art, ArtPiece, FloorArt, LETTERS, MOST_LETTERS,
};
pub use subfloor::*;
pub use tile_made::MadeAt;
pub use tile_map::*;
pub use tile_paint::{Marking, Paint};
pub use tile_shape::{
    corner_turn, side_of, takes_shape, ShapeFacts, ShapeForm, TileShape, BESIDE, PARTS,
};
pub use tile_vein::{Richness, Vein, Veins};
pub use tile_wreck::Wreck;

#[cfg(test)]
mod tests;
