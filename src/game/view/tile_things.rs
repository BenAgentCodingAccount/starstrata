//! What lies on a tile and in its containers, as far as the player can
//! know: on their own grids all of it, elsewhere what one of their people
//! has in sight, and in containers only with someone beside them.

use bevy_ecs::entity::Entity;

use super::{OrderTile, StorageUse, StoredItems, TileItem};
use crate::game::allegiance::allegiance_of;
use crate::game::engine::GameEngine;
use crate::game::equipment::carried::used_ml;
use crate::game::equipment::outside;
use crate::game::grid::TRANSFORM_UNITS_PER_TILE as TILE;
use crate::game::people::people;
use crate::game::read;
use crate::game::sight::in_sight_across;
use crate::game::world::{Item, Position};

/// The things on one tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileThings {
    pub at: Position,
    /// The tile's name.
    pub name: String,
    /// Lying loose, by id.
    pub lying: Vec<TileItem>,
    /// Its containers and what is in them; `None` with nobody beside them
    /// to look.
    pub stored: Option<Vec<StoredItems>>,
}

impl GameEngine {
    /// The things on `at`, with something there or a container to have it.
    /// `None` also where nobody can see.
    pub fn tile_things(&self, at: Position) -> Option<TileThings> {
        if !self.sees_things_at(at) {
            return None;
        }
        let lying = self.loose_items(at);
        let containers = outside::containers_at(&self.ecs, at);
        let stored = self.sees_inside_at(at).then(|| self.stored_items(at));
        let something = !lying.is_empty() || !containers.is_empty();
        something.then(|| TileThings {
            at,
            name: self.tile_name(at),
            lying,
            stored: stored.or_else(|| containers.is_empty().then(Vec::new)),
        })
    }

    /// Whether anything lies at `at` or stands there to hold things, seen
    /// or not.
    pub fn has_things_at(&self, at: Position) -> bool {
        let mut items = read::with::<Item>(&self.ecs);
        items.any(|(e, _)| e.get::<Position>() == Some(&at))
            || !outside::containers_at(&self.ecs, at).is_empty()
    }

    /// Whether the player can know what lies at `at`: someone possessed not
    /// in the dark; the free camera on the player's own grids, and
    /// elsewhere what one of their people sees or stands beside.
    pub fn sees_things_at(&self, at: Position) -> bool {
        let level = self.grids().get(at.grid).and_then(|g| g.level(at.z));
        let lit = level.is_some_and(|l| l.light.light(at.x, at.y).level > 0);
        if self.player().is_some() {
            return lit;
        }
        self.is_players(at) || self.beside(at) || lit && self.in_sight_of_ours(at)
    }

    /// Whether one of the player's people has `at` in sight.
    fn in_sight_of_ours(&self, at: Position) -> bool {
        let grids = self.grids();
        let range = i64::from(self.defs().handling.ai.sight_tiles) * TILE;
        let near = |me| {
            let (Some(a), Some(b)) = (grids.middle_of(me), grids.middle_of(at)) else {
                return false;
            };
            (a.0 - b.0).abs() <= range && (a.1 - b.1).abs() <= range
        };
        self.anyone_of_ours(|_, me| near(me) && in_sight_across(self.defs(), grids, me, at))
    }

    /// Whether the player can know what is in the containers at `at`: on
    /// their own grids, or with someone beside them. Someone possessed has
    /// to stand there.
    pub fn sees_inside_at(&self, at: Position) -> bool {
        match self.player() {
            Some(me) => outside::in_reach(&self.ecs, me, &at),
            None => self.is_players(at) || self.beside(at),
        }
    }

    fn is_players(&self, at: Position) -> bool {
        let grid = self.grids().get(at.grid);
        grid.is_some_and(|g| g.owner.is_player())
    }

    fn beside(&self, at: Position) -> bool {
        self.anyone_of_ours(|who, _| outside::in_reach(&self.ecs, who, &at))
    }

    /// Whether `is` holds for one of the player's people who is up and
    /// about, and where they are.
    fn anyone_of_ours(&self, is: impl Fn(Entity, Position) -> bool) -> bool {
        people(&self.ecs)
            .filter(|e| allegiance_of(&self.ecs, e.id()).is_player())
            .filter(|e| self.can_command(e.id()))
            .any(|e| e.get::<Position>().is_some_and(|&at| is(e.id(), at)))
    }

    fn tile_name(&self, at: Position) -> String {
        let level = self.grids().get(at.grid).and_then(|g| g.level(at.z));
        let name = level.and_then(|l| self.defs().tile_name_at(&l.tile_map, at.x, at.y));
        name.unwrap_or_default()
    }

    /// How full `container` is.
    pub(super) fn storage_use(&self, container: Entity) -> StorageUse {
        StorageUse {
            used_ml: used_ml(&self.ecs, container),
            capacity_ml: outside::storage_def(&self.ecs, container).map_or(0, |s| s.capacity_ml),
        }
    }
}

impl OrderTile {
    /// Whether there is a container there, or something lying.
    pub fn has_things(&self) -> bool {
        self.unit.is_some() || !self.items.is_empty() || !self.stored.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::grid::GridOwner;
    use crate::game::items::item_of_kind;
    use crate::game::lighting::LightMap;
    use crate::game::world::TileKind;

    /// The test room lit, someone at one end of it, a wrench 5 tiles off.
    fn room() -> (GameEngine, Position) {
        let mut engine = GameEngine::new_with_test_room();
        engine.base_level_mut().light = LightMap::filled(10, 10, 15);
        let me = engine.player_position().unwrap();
        let far = if me.x < 5 { 8 } else { 1 };
        let at = me.with_xy(far, me.y);
        engine.spawn_with_id((at, item_of_kind(1, 1)));
        engine.release_player();
        engine.tick();
        engine.base_level_mut().light = LightMap::filled(10, 10, 15);
        (engine, at)
    }

    fn give_away(engine: &mut GameEngine) {
        let grid = engine.view_grid().id;
        let grid = engine.grids_mut().get_mut(grid).unwrap();
        grid.owner = GridOwner::Faction(1);
    }

    #[test]
    fn on_ones_own_grid_everything_is_known() {
        let (mut engine, at) = room();
        engine.base_level_mut().light = LightMap::filled(10, 10, 0);
        assert!(engine.sees_things_at(at) && engine.sees_inside_at(at));
        assert_eq!(engine.tile_things(at).unwrap().lying.len(), 1);
    }

    #[test]
    fn elsewhere_it_takes_someone_who_sees_it() {
        let (mut engine, at) = room();
        give_away(&mut engine);
        assert!(engine.sees_things_at(at));
        assert!(!engine.sees_inside_at(at), "nobody beside it");
        let next = at.with_xy(if at.x < 5 { at.x + 1 } else { at.x - 1 }, at.y);
        let map = &mut engine.base_level_mut().tile_map;
        map.set_tile(next.x, next.y, TileKind::Wall).unwrap();
        assert!(!engine.sees_things_at(at), "behind a wall");
        assert!(engine.tile_things(at).is_none());
        assert!(engine.has_things_at(at));
    }
}
