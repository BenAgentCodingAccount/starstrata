//! The shuttle, in its own coordinates: a cockpit between two broad
//! shoulders. In them, right behind the mining modules, is the cargo hold,
//! with room in its bins for all of an asteroid; then the cabin, narrower,
//! and the engine room across the stern.

use super::deck::Deck;
use super::floors;
use crate::game::defs::Defs;
use crate::game::grid::GridTransform;
use crate::game::world::{Heading, TileKind, TileMap, Underlay};

/// How much space its map has round the hull.
const MARGIN: u16 = 2;

const DECK: Deck = Deck {
    origin: (MARGIN, MARGIN),
    drawing: include_str!("decks/shuttle.txt"),
    by_hand: &[],
    underlay: Underlay::Space,
};

const SIZE: (u16, u16) = (17 + 2 * MARGIN, 26 + 2 * MARGIN);

/// Its helm. The pilot stands below it, facing up.
pub const SHUTTLE_HELM: (u16, u16) = (10, 3);

/// Its dock, on its west side, into the hold.
pub const SHUTTLE_PORT: (u16, u16) = (MARGIN, 11);

/// Where it starts: docked at the end of the station's pier, nose up.
pub(super) const TRANSFORM: GridTransform = GridTransform::at_tile(
    super::DOCKS[0].0 as i64 + 1 - SHUTTLE_PORT.0 as i64,
    super::DOCKS[0].1 as i64 - SHUTTLE_PORT.1 as i64,
    0,
);

/// Its reactors (entities), in the engine room.
pub(super) const REACTORS: [(u16, u16); 2] = [(8, 24), (12, 24)];

/// What hangs outside on it, by the way it faces.
const NORTH: [(TileKind, (u16, u16)); 4] = [
    (TileKind::MiningModule, (3, 6)),
    (TileKind::MiningModule, (4, 6)),
    (TileKind::MiningModule, (16, 6)),
    (TileKind::MiningModule, (17, 6)),
];
const SOUTH: [(TileKind, (u16, u16)); 11] = [
    (TileKind::Engine, (3, 27)),
    (TileKind::Engine, (4, 27)),
    (TileKind::Engine, (5, 27)),
    (TileKind::Engine, (6, 27)),
    (TileKind::Telescope, (9, 27)),
    (TileKind::PassiveRadar, (10, 27)),
    (TileKind::ActiveRadar, (11, 27)),
    (TileKind::Engine, (14, 27)),
    (TileKind::Engine, (15, 27)),
    (TileKind::Engine, (16, 27)),
    (TileKind::Engine, (17, 27)),
];

/// Its tiles.
pub(super) fn build(defs: &Defs) -> TileMap {
    let mut map = DECK.build(SIZE);
    let hung = NORTH.map(|m| (m, Heading::N));
    for ((kind, (x, y)), facing) in hung.into_iter().chain(SOUTH.map(|m| (m, Heading::S))) {
        let _ = map.set_tile(x, y, kind);
        let _ = map.set_heading(x, y, facing);
    }
    floors::paint_shuttle(defs, &mut map);
    map
}
