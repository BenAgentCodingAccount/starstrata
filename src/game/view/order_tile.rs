//! What there is to order at a tile: for the menu of orders, on any grid.

use bevy_ecs::entity::Entity;

use super::Fallen;
use crate::game::construction::{ConstructionSite, SiteAction};
use crate::game::crafting::name_of;
use crate::game::engine::GameEngine;
use crate::game::equipment::{outside, Location};
use crate::game::grid::TRANSFORM_UNITS_PER_TILE;
use crate::game::heading::Heading;
use crate::game::left_alone::LeftAlone;
use crate::game::pathfinding::crew_can_stand;
use crate::game::read;
use crate::game::storage;
use crate::game::world::{Item, PersistId, Position, TileKind};

/// An item stack at a tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileItem {
    /// Its `PersistId`.
    pub id: u64,
    /// Its kind (`items.ron` id).
    pub kind: u16,
    pub name: String,
    /// The box or kit it is in, inside the container it is listed under.
    pub within: Option<String>,
    /// Crew leave it alone.
    pub left_alone: bool,
    pub count: u16,
}

/// What a container at a tile holds, nested containers' contents too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredItems {
    /// The container's name.
    pub name: String,
    pub items: Vec<TileItem>,
    /// How full it is.
    pub used: super::StorageUse,
}

/// What there is to order at a tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderTile {
    pub at: Position,
    /// The name of the tile's kind or of its material.
    pub name: String,
    /// Someone can walk onto it.
    pub standable: bool,
    /// Things can be put down on its floor: standable, no
    /// doorway and no machine.
    pub floor: bool,
    /// Nothing but floor, with no site on it and nothing to repair: there
    /// is little to order there but to go.
    pub open_floor: bool,
    /// The name of its storage unit, if it has one.
    pub unit: Option<String>,
    /// Loose items, by id, if the player can know of them
    /// ([`GameEngine::sees_things_at`]).
    pub items: Vec<TileItem>,
    /// Its containers with something in them: the storage unit, boxes. None
    /// where nobody can look inside ([`GameEngine::sees_inside_at`]).
    pub stored: Vec<StoredItems>,
    /// The fallen there whose things can be taken.
    pub fallen: Vec<Fallen>,
    /// Whether the machine there is on, on the player's grid; `None` for
    /// what has no switch.
    pub switch: Option<bool>,
    /// The construction site there.
    pub site: Option<SiteAction>,
    /// What can be built, mended or taken down there.
    pub options: Vec<SiteAction>,
}

impl GameEngine {
    /// The tile at point `(x, y)` of the view grid (in 1/65536 tiles), on
    /// whichever grid has something there at the world level in view: the
    /// view grid first, then the others by id. Where none has, the view
    /// grid's empty tile.
    pub fn tile_at_point(&self, x: i64, y: i64) -> Option<Position> {
        let tiles = self.tiles_at_point(x, y);
        let empty = |kind| matches!(kind, TileKind::Space | TileKind::Open);
        let there = tiles.iter().find(|&&(_, kind)| !empty(kind));
        let view = self.view_grid().id;
        there
            .or_else(|| tiles.iter().find(|(at, _)| at.grid == view))
            .map(|&(at, _)| at)
    }

    /// The tile at point `(x, y)` of the view grid where `action`, `turned`
    /// that way, would be planned: like [`Self::tile_at_point`], but where
    /// every grid is empty the first it can be done on. The space beside a
    /// docked ship is the station's as much as the ship's.
    pub fn build_tile_at(
        &self,
        x: i64,
        y: i64,
        action: SiteAction,
        turned: Option<Heading>,
    ) -> Option<Position> {
        let at = self.tile_at_point(x, y)?;
        let tiles = self.tiles_at_point(x, y);
        let empty = |&(_, kind): &(_, TileKind)| matches!(kind, TileKind::Space | TileKind::Open);
        if !tiles.iter().all(empty) {
            return Some(at);
        }
        let plan = |at| self.plan_line(at, at, action, turned).pop();
        let plans = || tiles.iter().filter_map(|&(at, _)| plan(at));
        let best = plans().find(|p| p.can_be_built());
        // Where only the way it is turned stands against it: shown there.
        let best = best.or_else(|| plans().find(|p| p.action.is_some()));
        Some(best.map_or(at, |p| p.at))
    }

    /// Every grid's tile at point `(x, y)` of the view grid at the world
    /// level in view, and what is there: the view grid's first, then the
    /// others' by id.
    fn tiles_at_point(&self, x: i64, y: i64) -> Vec<(Position, TileKind)> {
        let view = self.view_grid();
        let world_level = view.transform.level + self.view_z();
        let others = self.grids().in_sector(view.sector);
        let others = others.filter(|g| g.id != view.id);
        let mut out = Vec::new();
        for grid in std::iter::once(view).chain(others) {
            let z = world_level - grid.transform.level;
            let Some(level) = grid.level(z) else {
                continue;
            };
            let pose = grid.transform.relative_to(&view.transform);
            let (gx, gy) = pose.from_parent(x, y);
            let tile = |v: i64| u16::try_from(v.div_euclid(TRANSFORM_UNITS_PER_TILE)).ok();
            let (Some(tx), Some(ty)) = (tile(gx), tile(gy)) else {
                continue;
            };
            let at = Position::new(grid.id, tx, ty, z);
            out.extend(level.tile_map.tile(tx, ty).map(|kind| (at, kind)));
        }
        out
    }

    /// What there is to order at `at`; `None` off the map.
    pub fn order_tile(&self, at: Position) -> Option<OrderTile> {
        let defs = self.defs();
        let level = self.grids().get(at.grid)?.level(at.z)?;
        let map = &level.tile_map;
        let kind = map.tile(at.x, at.y)?;
        let standable = crew_can_stand(defs, level, at.x, at.y);
        let (mut items, mut stored, mut fallen) = (Vec::new(), Vec::new(), Vec::new());
        if self.sees_things_at(at) {
            items = self.loose_items(at);
            fallen = self.fallen_at(at);
        }
        if self.sees_inside_at(at) {
            stored = self.stored_items(at);
            stored.retain(|s| !s.items.is_empty());
        }
        let site = read::with::<ConstructionSite>(&self.ecs)
            .find(|(e, _)| e.get::<Position>() == Some(&at))
            .map(|(_, site)| site.action);
        let options = crate::game::objects::site_options_at(&self.ecs, map, at);
        let bare = matches!(
            kind,
            TileKind::Floor | TileKind::Subfloor | TileKind::Ground
        );
        let mends =
            |o: &SiteAction| matches!(o, SiteAction::Repair(_) | SiteAction::RepairObject(_));
        let open_floor = standable
            && bare
            && items.is_empty()
            && stored.is_empty()
            && fallen.is_empty()
            && site.is_none()
            && !options.iter().any(mends);
        Some(OrderTile {
            at,
            name: defs.tile_name_at(map, at.x, at.y)?.to_string(),
            standable,
            floor: self.can_put_down_on(at),
            open_floor,
            unit: storage::unit_at(&self.ecs, at).map(|unit| self.container_name(unit)),
            items,
            stored,
            fallen,
            switch: self.switch_at(at),
            site,
            options,
        })
    }

    pub(super) fn loose_items(&self, at: Position) -> Vec<TileItem> {
        let mut items: Vec<TileItem> = read::with::<Item>(&self.ecs)
            .filter(|(e, _)| e.get::<Position>() == Some(&at))
            .filter_map(|(e, _)| self.tile_item(e.id()))
            .collect();
        items.sort_by_key(|i| i.id);
        items
    }

    /// Its containers and what is in them, the empty ones too.
    pub(super) fn stored_items(&self, at: Position) -> Vec<StoredItems> {
        outside::containers_at(&self.ecs, at)
            .into_iter()
            .map(|container| StoredItems {
                name: self.container_name(container),
                items: outside::inside(&self.ecs, container)
                    .into_iter()
                    .filter_map(|c| {
                        let mut item = self.tile_item(c.item)?;
                        item.within = match c.at {
                            Location::In(kit) if kit != container => Some(self.container_name(kit)),
                            _ => None,
                        };
                        Some(item)
                    })
                    .collect(),
                used: self.storage_use(container),
            })
            .collect()
    }

    pub(super) fn tile_item(&self, item: Entity) -> Option<TileItem> {
        let stack = self.ecs.get::<Item>(item)?;
        Some(TileItem {
            id: self.ecs.get::<PersistId>(item)?.0,
            kind: stack.item_type_id,
            name: name_of(&self.ecs, *stack),
            within: None,
            left_alone: self.ecs.get::<LeftAlone>(item).is_some(),
            count: stack.stack_count,
        })
    }

    /// The name of a container item or of a storage unit's tile.
    fn container_name(&self, container: Entity) -> String {
        if let Some(tile) = storage::unit_def(&self.ecs, container) {
            return tile.name.clone();
        }
        let kind = self.ecs.get::<Item>(container).map(|i| i.item_type_id);
        kind.map_or(String::new(), |k| self.defs().item_name(k).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TRANSFORM_UNITS_PER_TILE as TILE;

    #[test]
    fn a_docked_ships_tile_is_found_where_it_is_drawn() {
        let engine = GameEngine::new_demo_scene();
        let view = engine.view_grid();
        let z = view.transform.level + engine.view_z();
        let middle = |v: u16| i64::from(v) * TILE + TILE / 2;
        let ship = engine.grids().iter().nth(1).unwrap();
        let (ship_z, pose) = (
            z - ship.transform.level,
            ship.transform.relative_to(&view.transform),
        );
        let map = &ship.level(ship_z).unwrap().tile_map;
        let floor = (0..map.height())
            .flat_map(|y| (0..map.width()).map(move |x| (x, y)))
            .find(|&(x, y)| map.tile(x, y) == Some(TileKind::Floor))
            .unwrap();
        let (x, y) = pose.to_parent(middle(floor.0), middle(floor.1));
        let at = Position::new(ship.id, floor.0, floor.1, ship_z);
        assert_eq!(engine.tile_at_point(x, y), Some(at));
        // The player's own tile, and a point off every map.
        let here = engine.player_position().unwrap();
        let found = engine.tile_at_point(middle(here.x), middle(here.y));
        assert_eq!(found, Some(here));
        assert_eq!(engine.tile_at_point(-5000 * TILE, 0), None);
    }

    #[test]
    fn open_floor_has_nothing_on_it() {
        let engine = GameEngine::new_demo_scene();
        let open = |x, y| {
            let tile = engine.order_tile(Position::primary(x, y));
            tile.unwrap().open_floor
        };
        assert!(open(76, 90), "the corridor");
        assert!(!open(77, 100), "a wrench lies there");
        assert!(!open(62, 78), "a wall");
        assert!(!open(94, 92), "a door");
    }

    #[test]
    fn items_are_not_seen_in_the_dark() {
        let mut engine = GameEngine::new_with_test_room();
        let at = Position::primary(3, 3);
        engine.spawn_with_id((at, crate::game::items::item_of_kind(2, 1)));
        let seen = |engine: &GameEngine| engine.order_tile(at).unwrap().items.len();
        assert_eq!(seen(&engine), 0);
        engine.base_level_mut().light = crate::game::lighting::LightMap::filled(10, 10, 15);
        assert_eq!(seen(&engine), 1);
    }

    #[test]
    fn the_free_camera_sees_items_in_the_dark() {
        let mut engine = GameEngine::new_with_test_room();
        let at = Position::primary(3, 3);
        engine.spawn_with_id((at, crate::game::items::item_of_kind(2, 1)));
        engine.release_player();
        assert_eq!(engine.order_tile(at).unwrap().items.len(), 1);
    }
}
