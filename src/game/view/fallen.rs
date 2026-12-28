//! The fallen whose things can be taken ([`crate::game::looting`]), and what
//! they have.

use bevy_ecs::entity::Entity;

use super::order_tile::TileItem;
use crate::game::engine::GameEngine;
use crate::game::equipment::carried;
use crate::game::grid::GridOwner;
use crate::game::looting::is_open_to;
use crate::game::medical::Body;
use crate::game::names::full_name;
use crate::game::persist_index::by_id;
use crate::game::read;
use crate::game::remains::{errand, holder, is_dead};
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

/// One of the dead, for what is to be done with them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyView {
    /// Their `PersistId`.
    pub id: u64,
    pub name: String,
    /// They have something on them that would come off.
    pub gear: bool,
}

impl GameEngine {
    /// The dead who lie at `at`, by id.
    pub fn dead_at(&self, at: Position) -> Vec<BodyView> {
        let dead = holder::dead_at(&self.ecs, at).into_iter();
        dead.filter_map(|e| self.body_view(e)).collect()
    }

    /// The body `id`, if someone dead lies somewhere by that.
    pub fn dead(&self, id: u64) -> Option<BodyView> {
        let body = by_id(&self.ecs, id).filter(|&b| is_dead(&self.ecs, b))?;
        self.ecs.get::<Position>(body)?;
        self.body_view(body)
    }

    fn body_view(&self, body: Entity) -> Option<BodyView> {
        Some(BodyView {
            id: self.persist_id(body)?,
            name: full_name(&self.ecs, body),
            gear: errand::has_gear(&self.ecs, body),
        })
    }

    /// How far `who` is with preparing or stripping one of the dead: the
    /// ticks left, of how many.
    pub fn body_work(&self, who: Entity) -> Option<(u16, u16)> {
        errand::progress(&self.ecs, who)
    }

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
