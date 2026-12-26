//! The fallen whose things can be taken ([`crate::game::looting`]), and what
//! they have.

use super::order_tile::TileItem;
use crate::game::engine::GameEngine;
use crate::game::equipment::carried;
use crate::game::grid::GridOwner;
use crate::game::looting::is_open_to;
use crate::game::medical::Body;
use crate::game::names::full_name;
use crate::game::read;
use crate::game::world::{PersistId, Position};

/// Someone fallen with something on them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fallen {
    /// Their `PersistId`.
    pub id: u64,
    /// Their name and what they are.
    pub name: String,
    /// What they hold, wear and have in bags and pockets, in carried order.
    pub items: Vec<TileItem>,
}

impl GameEngine {
    /// Those at `at` whose things the player's people may take, by id.
    pub fn fallen_at(&self, at: Position) -> Vec<Fallen> {
        let mut found: Vec<Fallen> = read::with::<Body>(&self.ecs)
            .filter(|(e, _)| e.get::<Position>() == Some(&at))
            .filter(|(e, _)| is_open_to(&self.ecs, GridOwner::Player, e.id()))
            .filter_map(|(e, _)| {
                let items = carried::carried(&self.ecs, e.id());
                Some(Fallen {
                    id: e.get::<PersistId>()?.0,
                    name: full_name(&self.ecs, e.id()),
                    items: items
                        .into_iter()
                        .filter_map(|c| self.tile_item(c.item))
                        .collect(),
                })
            })
            .filter(|fallen| !fallen.items.is_empty())
            .collect();
        found.sort_by_key(|f| f.id);
        found
    }
}
