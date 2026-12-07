//! Construction systems: placing, cancelling and working sites.

use std::collections::VecDeque;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::construction::{
    apply_build, build_blocks, deconstruct, site_options, ConstructionSite, SiteAction,
    SITE_WORK_TICKS,
};
use crate::game::engine::DesignatedPlayer;
use crate::game::grid::Grids;
use crate::game::schedule::TickSystem;
use crate::game::spawn_with_id;
use crate::game::systems::nearest_walkable;
use crate::game::world::{
    Heading, Item, ItemContainer, PlayerCommand, Position, TileKind, TileMap, Underlay, WorkingOn,
};

/// `PlaceSite` system: places a construction site on the faced tile,
/// removing the build cost from the player's inventory.
pub struct PlaceSiteSystem;

impl TickSystem for PlaceSiteSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let command = match input_buffer.pop_front() {
            Some(PlayerCommand::PlaceSite { action }) => action,
            Some(other) => {
                input_buffer.push_front(other);
                return;
            }
            None => return,
        };

        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };
        let Some(player_pos) = world.get::<Position>(player_entity).copied() else {
            return;
        };
        let Some(facing) = world.get::<Heading>(player_entity).copied() else {
            return;
        };

        let Some((tx, ty)) = player_pos.faced(facing) else {
            return; // out of bounds: ignored, nothing changes
        };
        let here = player_pos.with_xy(tx, ty);
        let Some(level) = grids.get(here.grid).and_then(|g| g.level(here.z)) else {
            return;
        };

        // Action must be valid for this tile.
        if !site_options(&level.tile_map, tx, ty).contains(&command) {
            return;
        }

        // A site is already there.
        let site_exists = world
            .query::<(&Position, &ConstructionSite)>()
            .iter(world)
            .any(|(pos, _)| *pos == here);
        if site_exists {
            return;
        }

        // Player, crew or a decoration (reactor) on the tile blocks placement.
        if entity_blocks_placement(world, here) {
            return;
        }

        match command {
            SiteAction::Build(structure) => {
                let cost = defs(world).structure_cost(structure).to_vec();
                // Player must afford the full cost.
                if !inventory_affords(world, player_entity, &cost) {
                    return;
                }
                // Remove the cost from the inventory.
                for &(item_type_id, count) in &cost {
                    take_from_inventory(world, player_entity, item_type_id, count);
                }
            }
            SiteAction::Deconstruct => {
                // Deconstruct sites cost nothing to place.
            }
        }

        // Spawn the site with progress 0.
        let _ = spawn_with_id(
            world,
            (
                here,
                ConstructionSite {
                    action: command,
                    progress: 0,
                },
            ),
        );

        // Auto-start work: insert WorkingOn on the player, replacing any existing.
        if let Some(mut player_mut) = world.get_mut::<WorkingOn>(player_entity) {
            player_mut.0 = tx;
            player_mut.1 = ty;
        } else {
            world.entity_mut(player_entity).insert(WorkingOn(tx, ty));
        }
    }
}

/// `CancelSite` system: removes the site on the faced tile, refunding the
/// cost for a build site (overflow dropped on the player's tile).
pub struct CancelSiteSystem;

impl TickSystem for CancelSiteSystem {
    fn run(
        &mut self,
        world: &mut World,
        _grids: &mut Grids,
        _tick: u64,
        input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        match input_buffer.pop_front() {
            Some(PlayerCommand::CancelSite) => {}
            Some(other) => {
                input_buffer.push_front(other);
                return;
            }
            None => return,
        };

        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };
        let Some(player_pos) = world.get::<Position>(player_entity).copied() else {
            return;
        };
        let Some(facing) = world.get::<Heading>(player_entity).copied() else {
            return;
        };

        let Some((tx, ty)) = player_pos.faced(facing) else {
            return;
        };
        let here = player_pos.with_xy(tx, ty);

        // Find the site on the faced tile.
        let mut site_entity = None;
        let mut site_action = None;
        let mut query = world.query::<(Entity, &ConstructionSite)>();
        for (entity, site) in query.iter(world) {
            if let Some(pos) = world.get::<Position>(entity) {
                if *pos == here {
                    site_entity = Some(entity);
                    site_action = Some(site.action);
                }
            }
        }

        let Some(site_entity) = site_entity else {
            return;
        };

        // Refund the cost for a build site only.
        if let Some(SiteAction::Build(structure)) = site_action {
            let cost = defs(world).structure_cost(structure).to_vec();
            refund_items(world, player_entity, player_pos, &cost);
        }

        // Remove the site.
        world.entity_mut(site_entity).despawn();
    }
}

/// `WorkSystem`: each tick the player works on a faced site, raising progress
/// by 1. At 20 the site finishes (unless the result blocks a tile the player
/// or a crew member still stands on). A `Move` (handled by
/// `MovementSystem`) removes `WorkingOn` and keeps progress.
pub struct WorkSystem;

impl TickSystem for WorkSystem {
    fn run(
        &mut self,
        world: &mut World,
        grids: &mut Grids,
        _tick: u64,
        _input_buffer: &mut VecDeque<PlayerCommand>,
    ) {
        let designated_player = world.get_resource::<DesignatedPlayer>();
        let Some(designated_player) = designated_player else {
            return;
        };
        let Some(player_entity) = designated_player.0 else {
            return;
        };
        let Some(player_pos) = world.get::<Position>(player_entity).copied() else {
            return;
        };
        let Some(facing) = world.get::<Heading>(player_entity).copied() else {
            return;
        };
        let Some(working_on) = world.get::<WorkingOn>(player_entity).copied() else {
            return; // not working on anything
        };
        let (wx, wy) = (working_on.0, working_on.1);

        // The player must still be facing the site to make progress.
        if player_pos.faced(facing) != Some((wx, wy)) {
            return;
        }
        let site_pos = player_pos.with_xy(wx, wy);
        let Some(level) = grids
            .get_mut(site_pos.grid)
            .and_then(|g| g.level_mut(site_pos.z))
        else {
            return;
        };
        let tile_map = &mut level.tile_map;

        // Find the site entity at (wx, wy).
        let mut site_entity = None;
        let mut site_progress = 0u16;
        let mut site_action = None;
        let mut query = world.query::<(Entity, &Position, &ConstructionSite)>();
        for (entity, pos, site) in query.iter(world) {
            if *pos == site_pos {
                site_entity = Some(entity);
                site_progress = site.progress;
                site_action = Some(site.action);
            }
        }

        let Some(site_entity) = site_entity else {
            // Site is gone: stop working, keep no progress on a missing site.
            let _ = world.entity_mut(player_entity).remove::<WorkingOn>();
            return;
        };

        let Some(action) = site_action else { return };

        // Progress stops at 20: a finished site that must wait for its tile
        // to clear stays at 20 instead of counting past it.
        let new_progress = site_progress.saturating_add(1).min(SITE_WORK_TICKS);
        if let Some(mut site) = world.get_mut::<ConstructionSite>(site_entity) {
            site.progress = new_progress;
        }

        if new_progress < SITE_WORK_TICKS {
            return;
        }

        // progress == 20: finish unless the result blocks a tile the player
        // or a crew member stands on.
        let would_block = match action {
            SiteAction::Build(structure) => build_blocks(structure),
            SiteAction::Deconstruct => {
                let top = tile_map.tile(wx, wy).unwrap_or(TileKind::Floor);
                let has_subfloor = tile_map.has_subfloor(wx, wy);
                let kind = deconstruct_result_kind(top, has_subfloor, tile_map.underlay());
                matches!(kind, TileKind::Space)
            }
        };

        let occupied = player_pos == site_pos
            || world
                .query::<(Entity, &Position, &crate::game::test_room::Crew)>()
                .iter(world)
                .any(|(_, pos, _)| *pos == site_pos);

        if would_block && occupied {
            // Wait at 20; finishes on the first tick the tile is clear.
            return;
        }

        finish_site(
            world,
            tile_map,
            player_entity,
            (player_pos, facing),
            wx,
            wy,
            action,
        );
        let _ = world.entity_mut(player_entity).remove::<WorkingOn>();
    }
}

/// Finish a site at progress 20: apply the tile change (a built thing with
/// a heading faces away from the builder), move items off a tile that
/// becomes Wall or Space, refund a deconstruct, then remove the site.
fn finish_site(
    world: &mut World,
    tile_map: &mut TileMap,
    player_entity: bevy_ecs::entity::Entity,
    (player_pos, facing): (Position, Heading),
    wx: u16,
    wy: u16,
    action: SiteAction,
) {
    match action {
        SiteAction::Build(structure) => {
            let _ = apply_build(tile_map, wx, wy, structure);
            let _ =
                crate::game::construction::face_built_tile(defs(world), tile_map, wx, wy, facing);
            // Items on a tile that finishes as Wall or Space move to the
            // nearest walkable non-Space tile.
            if matches!(
                tile_map.tile(wx, wy),
                Some(TileKind::Wall | TileKind::Space)
            ) {
                move_items_off_tile(world, player_pos.with_xy(wx, wy), tile_map);
            }
        }
        SiteAction::Deconstruct => {
            let result = deconstruct(defs(world), tile_map, wx, wy);
            // Items on a tile that becomes Wall or Space move to the nearest
            // walkable non-Space tile.
            if matches!(result.kind, TileKind::Wall | TileKind::Space) {
                move_items_off_tile(world, player_pos.with_xy(wx, wy), tile_map);
            }
            // Refund the cost: inventory first, overflow dropped on the
            // player's tile.
            refund_items(world, player_entity, player_pos, &result.refund);
        }
    }

    // Remove the site entity.
    let mut site_entity = None;
    let mut query = world.query::<(Entity, &Position, &ConstructionSite)>();
    for (entity, pos, _site) in query.iter(world) {
        if *pos == player_pos.with_xy(wx, wy) {
            site_entity = Some(entity);
        }
    }
    if let Some(entity) = site_entity {
        world.entity_mut(entity).despawn();
    }
}

/// True when a player, crew member, or decoration (reactor) stands on tile
/// `at`.
fn entity_blocks_placement(world: &mut World, at: Position) -> bool {
    let mut query = world.query::<(Entity, &Position)>();
    for (entity, pos) in query.iter(world) {
        if *pos == at
            && (world
                .get::<crate::game::test_room::Player>(entity)
                .is_some()
                || world.get::<crate::game::test_room::Crew>(entity).is_some()
                || world
                    .get::<crate::game::world::Decoration>(entity)
                    .is_some_and(|d| d.kind == 1))
        {
            return true;
        }
    }
    false
}

/// True when the player's inventory holds at least `cost`.
fn inventory_affords(
    world: &World,
    player_entity: bevy_ecs::entity::Entity,
    cost: &[(u16, u16)],
) -> bool {
    let Some(container) = world.get::<ItemContainer>(player_entity) else {
        return false;
    };
    let inventory = &container.inventory;
    for &(item_type_id, count) in cost {
        let owned = inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == item_type_id)
            .map(|i| i.stack_count)
            .sum::<u16>();
        if owned < count {
            return false;
        }
    }
    true
}

/// Remove exactly `count` of `item_type_id` from the player's inventory.
/// Assumes the inventory affords it.
fn take_from_inventory(
    world: &mut World,
    player_entity: bevy_ecs::entity::Entity,
    item_type_id: u16,
    count: u16,
) {
    let mut remaining = count;
    {
        let mut container = world.get_mut::<ItemContainer>(player_entity).unwrap();
        let inventory = &mut container.inventory;
        for slot in inventory.slots.iter_mut() {
            if remaining == 0 {
                break;
            }
            if let Some(item) = slot {
                if item.item_type_id == item_type_id {
                    let take = remaining.min(item.stack_count);
                    item.stack_count -= take;
                    remaining -= take;
                    if item.stack_count == 0 {
                        *slot = None;
                    }
                }
            }
        }
    }
    debug_assert_eq!(remaining, 0, "inventory was checked to afford the cost");
}

/// Add `cost` items to the player's inventory; drop any overflow as ground
/// items on the player's tile.
fn refund_items(
    world: &mut World,
    player_entity: bevy_ecs::entity::Entity,
    player_pos: Position,
    cost: &[(u16, u16)],
) {
    for &(item_type_id, count) in cost {
        if count == 0 {
            continue;
        }
        let item = defs(world).new_item(item_type_id, count);
        let leftover = {
            let mut container = world.get_mut::<ItemContainer>(player_entity).unwrap();
            container.inventory.add_item(item)
        };
        if let Some(leftover) = leftover {
            // Drop what doesn't fit as ground items on the player's tile.
            drop_ground_items(world, player_pos, leftover);
        }
    }
}

/// The game's definitions (the `Defs` resource).
fn defs(world: &World) -> &crate::game::defs::Defs {
    world.resource::<crate::game::defs::Defs>()
}

/// Spawn `item` as a ground item entity at `at`.
fn drop_ground_items(world: &mut World, at: Position, item: Item) {
    let _ = spawn_with_id(world, (at, item));
}

/// Move every ground item on tile `at` (whose level's map is `tile_map`) to
/// the nearest walkable non-Space tile of that level, searching outward ring
/// by ring with tie order (y, x).
fn move_items_off_tile(world: &mut World, at: Position, tile_map: &TileMap) {
    let target = nearest_walkable(tile_map, at.x, at.y);
    let Some((tx, ty)) = target else {
        return;
    };
    let mut to_move: Vec<bevy_ecs::entity::Entity> = Vec::new();
    let mut query = world.query::<(Entity, &Position, &Item)>();
    for (entity, pos, _item) in query.iter(world) {
        if *pos == at {
            to_move.push(entity);
        }
    }
    for entity in to_move {
        if let Some(mut pos) = world.get_mut::<Position>(entity) {
            pos.x = tx;
            pos.y = ty;
        }
    }
}

/// The tile kind a deconstruct produces, given the current top kind,
/// subfloor flag and map underlay.
fn deconstruct_result_kind(top: TileKind, has_subfloor: bool, underlay: Underlay) -> TileKind {
    match top {
        TileKind::Wall
        | TileKind::Door
        | TileKind::Airlock
        | TileKind::Machine
        | TileKind::Storage
        | TileKind::Cable
        | TileKind::Lamp
        | TileKind::Helm => TileKind::Floor,
        TileKind::Floor => {
            if has_subfloor {
                TileKind::Subfloor
            } else {
                underlay_tile(underlay)
            }
        }
        TileKind::Subfloor => underlay_tile(underlay),
        TileKind::Ground | TileKind::Space => top,
    }
}

fn underlay_tile(underlay: Underlay) -> TileKind {
    match underlay {
        Underlay::Ground => TileKind::Ground,
        Underlay::Space => TileKind::Space,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;

    #[test]
    fn site_options_floor_variety() {
        let engine = GameEngine::new_with_test_room();
        // Floor at (1,1) inside the room.
        let opts = crate::game::construction::site_options(engine.tile_map(), 1, 1);
        assert_eq!(
            opts,
            vec![
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Wall
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Door
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Airlock
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Machine
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Storage
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Cable
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Lamp
                ),
                crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Helm
                ),
                crate::game::construction::SiteAction::Deconstruct,
            ]
        );
    }

    #[test]
    fn site_options_bare_space_subfloor_only() {
        let mut engine = GameEngine::new_with_test_room();
        engine
            .tile_map_mut()
            .set_tile(1, 1, TileKind::Space)
            .expect("set space");
        let opts = crate::game::construction::site_options(engine.tile_map(), 1, 1);
        assert_eq!(
            opts,
            vec![crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Subfloor
            )]
        );
    }

    #[test]
    fn place_site_ignored_when_materials_missing() {
        let mut engine = GameEngine::new_with_test_room();
        // Wall costs 1 Steel Sheet; player inventory empty.
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall,
            ),
        });
        engine.tick();
        // Nothing changed: no site at player+down, inventory empty.
        let pos = engine.player_position().unwrap();
        let site_exists = engine
            .ecs
            .query::<(&Position, &crate::game::construction::ConstructionSite)>()
            .iter(&engine.ecs)
            .any(|(p, _)| p.x == pos.x && p.y == pos.y);
        assert!(!site_exists, "no site placed without materials");
    }

    #[test]
    fn place_site_build_wall_finishes_after_20_work_ticks() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Give the player a Steel Sheet (kind 4, count 1).
        let sheet = crate::game::items::item_of_kind(4, 1);
        let _ = engine
            .ecs
            .entity_mut(player)
            .get_mut::<crate::game::world::ItemContainer>()
            .unwrap()
            .inventory
            .add_item(sheet);
        // Face down, place Wall site at (5, 6) (player is at (5,5)).
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall,
            ),
        });
        engine.tick();
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .any(|(p, _)| p.x == 5 && p.y == 6),
            "site placed at (5,6)"
        );
        // Inventory should now be empty.
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        assert!(
            container.inventory.slots.iter().all(|s| s.is_none()),
            "cost removed"
        );
        // Start working: E on faced site.
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_some());
        // Work 19 more ticks (20 total incl. the one started above): total
        // working ticks = 20 -> finishes.
        for _ in 0..19 {
            engine.tick();
        }
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Wall),
            "wall built after 20 working ticks"
        );
        // No site remains.
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .all(|(p, _)| !(p.x == 5 && p.y == 6)),
            "site removed when finished"
        );
    }

    #[test]
    fn deconstruct_wall_gives_floor_keeps_subfloor_and_refunds_sheet() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Floor at (5,6) with subfloor flag, then turn into a Wall.
        let _ = engine.tile_map_mut().set_subfloor(5, 6, true);
        let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Floor),
            "wall deconstructs to floor"
        );
        assert!(
            engine.tile_map().has_subfloor(5, 6),
            "subfloor flag still set"
        );
        // +1 Steel Sheet in inventory.
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        let sheets: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == 4)
            .map(|i| i.stack_count)
            .sum();
        assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
        // Site gone.
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .all(|(p, _)| !(p.x == 5 && p.y == 6)),
            "site removed"
        );
    }

    #[test]
    fn floor_deconstruct_gives_subfloor_when_flag_set() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        let _ = engine.tile_map_mut().set_subfloor(5, 6, true);
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Subfloor),
            "floor deconstructs to subfloor when flag set"
        );
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        let sheets: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == 4)
            .map(|i| i.stack_count)
            .sum();
        assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
    }

    #[test]
    fn floor_deconstruct_gives_ground_on_ground_underlay() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Floor with no subfloor flag, underlay Ground.
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Ground),
            "floor deconstructs to ground underlay"
        );
        assert!(!engine.tile_map().has_subfloor(5, 6));
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        let sheets: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == 4)
            .map(|i| i.stack_count)
            .sum();
        assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
    }

    #[test]
    fn subfloor_deconstruct_gives_space_clears_flag() {
        // Map with underlay Space.
        let mut map = TileMap::filled(10, 10, TileKind::Floor);
        map.set_underlay(Underlay::Space);
        let _ = map.set_subfloor(5, 6, true);
        let _ = map.set_tile(5, 6, TileKind::Subfloor);
        let mut engine = GameEngine::new(map);
        let player = setup_test_room(&mut engine.ecs);
        engine.set_player(player);
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Space),
            "subfloor deconstructs to space underlay"
        );
        assert!(!engine.tile_map().has_subfloor(5, 6), "flag cleared");
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        let sheets: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == 4)
            .map(|i| i.stack_count)
            .sum();
        assert_eq!(sheets, 1, "refunded 1 Steel Sheet");
    }

    #[test]
    fn cancel_site_removes_site_no_refund_for_deconstruct() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Turn (5,6) into a Wall so deconstruct is valid, place a deconstruct site.
        let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Deconstruct,
        });
        engine.tick();
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .any(|(p, _)| p.x == 5 && p.y == 6),
            "deconstruct site placed"
        );
        // Cancel it.
        engine.enqueue(crate::game::world::PlayerCommand::CancelSite);
        engine.tick();
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .all(|(p, _)| !(p.x == 5 && p.y == 6)),
            "deconstruct site removed"
        );
        // No refund: inventory still empty.
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        assert!(
            container.inventory.slots.iter().all(|s| s.is_none()),
            "deconstruct cancel refunds nothing"
        );
    }

    #[test]
    fn cancel_site_refunds_build_cost() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Give the player a Steel Sheet.
        let sheet = crate::game::items::item_of_kind(4, 1);
        let _ = engine
            .ecs
            .entity_mut(player)
            .get_mut::<crate::game::world::ItemContainer>()
            .unwrap()
            .inventory
            .add_item(sheet);
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall,
            ),
        });
        engine.tick();
        // Cancel: site removed, sheet refunded.
        engine.enqueue(crate::game::world::PlayerCommand::CancelSite);
        engine.tick();
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .all(|(p, _)| !(p.x == 5 && p.y == 6)),
            "build site removed"
        );
        let container = engine
            .ecs
            .get::<crate::game::world::ItemContainer>(player)
            .unwrap();
        let sheets: u16 = container
            .inventory
            .slots
            .iter()
            .filter_map(|s| s.as_ref())
            .filter(|i| i.item_type_id == 4)
            .map(|i| i.stack_count)
            .sum();
        assert_eq!(sheets, 1, "build cost refunded");
    }

    #[test]
    fn full_inventory_refund_drops_overflow_on_player_tile() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Fill all 10 inventory slots with Wrenches (max_stack 1 each).
        let mut container = engine
            .ecs
            .get_mut::<crate::game::world::ItemContainer>(player)
            .unwrap();
        for slot in container.inventory.slots.iter_mut() {
            *slot = Some(crate::game::world::Item::new(1, 1, 1));
        }
        // Deconstruct a Wall that refunds 1 Steel Sheet: inventory full → dropped on player tile.
        let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
        let pos = engine.player_position().unwrap();
        // Player at (5,5), target wall at (5,6) facing down.
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        // A Steel Sheet item entity should now be on the player's tile (5,5).
        let dropped = engine
            .ecs
            .query::<(&Position, &Item, &crate::game::world::PersistId)>()
            .iter(&engine.ecs)
            .any(|(p, item, _)| p.x == pos.x && p.y == pos.y && item.item_type_id == 4);
        assert!(dropped, "overflow dropped on player's tile");
    }

    #[test]
    fn wall_site_waits_at_20_while_crew_on_tile_then_finishes() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Player at (5,5) facing down; Wall site at (5,6) (empty).
        let sheet = crate::game::items::item_of_kind(4, 1);
        let _ = engine
            .ecs
            .entity_mut(player)
            .get_mut::<crate::game::world::ItemContainer>()
            .unwrap()
            .inventory
            .add_item(sheet);
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall,
            ),
        });
        engine.tick();
        assert!(
            engine
                .ecs
                .query::<(&Position, &crate::game::construction::ConstructionSite)>()
                .iter(&engine.ecs)
                .any(|(p, _)| p.x == 5 && p.y == 6),
            "site placed at (5,6)"
        );
        // Start working (now auto-starts on PlaceSite; Interact re-inserts WorkingOn).
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        // Work to progress 19. With auto-start: tick 1 (place) = progress 1, tick 2 (interact) = 2.
        // Need 17 more ticks to reach 19 (2 + 17 = 19).
        for _ in 0..17 {
            engine.tick();
        }
        // Spawn a crew member on (5,6).
        engine.spawn_with_id((
            crate::game::test_room::Crew,
            Position::primary(5, 6),
            crate::game::world::Path(vec![]),
            crate::game::world::MoveSpeed { ticks_per_step: 1 },
            crate::game::world::StepCooldown(0),
            crate::game::world::OpenedDoor(None),
            crate::game::world::Heading::S,
        ));
        // One more tick: progress hits 20 but crew is on the tile → waits.
        engine.tick();
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Floor),
            "wall not built while crew on tile"
        );
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_some());
        // Crew leaves (move to (9, 6)).
        engine
            .ecs
            .query::<(&mut Position, &crate::game::test_room::Crew)>()
            .iter_mut(&mut engine.ecs)
            .for_each(|(mut pos, _)| pos.x = 9);
        // Next tick: finishes.
        engine.tick();
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Wall),
            "wall built after crew leaves"
        );
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_none());
    }

    #[test]
    fn deconstruct_machine_updates_power_status() {
        let mut map = TileMap::filled(10, 10, TileKind::Floor);
        for x in 2..=6 {
            let _ = map.set_tile(x, 5, TileKind::Cable);
        }
        let _ = map.set_tile(4, 4, TileKind::Machine);
        let mut engine = GameEngine::new(map);
        let player = setup_test_room(&mut engine.ecs);
        // Reposition player at (4,3) facing down so Interact targets (4,4).
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 4;
            pos.y = 3;
        }
        engine
            .ecs
            .entity_mut(player)
            .insert(crate::game::world::Heading::S);
        engine.set_player(player);
        // Reactor next to cable powers the machine.
        engine.ecs.spawn((
            Position::primary(4, 6),
            crate::game::world::Decoration { kind: 1 },
        ));
        engine.tick();
        assert!(engine.power_status().powered.contains(&(4, 4)));
        // Deconstruct the machine → Floor.
        place_and_work_site(
            &mut engine,
            player,
            4,
            4,
            crate::game::construction::SiteAction::Deconstruct,
            20,
        );
        assert_eq!(
            engine.tile_map().tile(4, 4),
            Some(TileKind::Floor),
            "machine deconstructed to floor"
        );
        // Next tick: power updates, machine no longer powered.
        engine.tick();
        assert!(!engine.power_status().powered.contains(&(4, 4)));
    }

    #[test]
    fn move_interrupts_work_keeps_progress() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Player at (5,5) facing down; Wall site at (5,6).
        let sheet = crate::game::items::item_of_kind(4, 1);
        let _ = engine
            .ecs
            .entity_mut(player)
            .get_mut::<crate::game::world::ItemContainer>()
            .unwrap()
            .inventory
            .add_item(sheet);
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall,
            ),
        });
        engine.tick();
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        // Work 4 ticks: progress 5.
        for _ in 0..4 {
            engine.tick();
        }
        // A move interrupts: progress kept (5), WorkingOn removed.
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_none());
        // Reposition to face the site again (a turn-only isn't a command, so
        // set position/facing directly as other tests do).
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 5;
            pos.y = 5;
        }
        engine
            .ecs
            .entity_mut(player)
            .insert(crate::game::world::Heading::S);
        // Resume working: progress continues from 5.
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        for _ in 0..14 {
            engine.tick();
        }
        // Total working ticks = 5 + 1 + 14 = 20 → wall built.
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Wall),
            "wall built after 20 working ticks split by a move"
        );
    }

    #[test]
    fn ground_items_move_off_tile_that_becomes_wall() {
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Drop a Wrench on (5,6), then build a Wall there.
        let wrench = crate::game::items::item_of_kind(1, 1);
        engine.spawn_with_id((Position::primary(5, 6), wrench));
        let sheet = crate::game::items::item_of_kind(4, 1);
        let _ = engine
            .ecs
            .entity_mut(player)
            .get_mut::<crate::game::world::ItemContainer>()
            .unwrap()
            .inventory
            .add_item(sheet);
        engine.enqueue(crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall,
            ),
        });
        engine.tick();
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        for _ in 0..19 {
            engine.tick();
        }
        // Tile is now Wall; the wrench moved to nearest walkable non-Space tile.
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Wall),
            "wall built"
        );
        let wrench_moved = engine
            .ecs
            .query::<(&Position, &Item)>()
            .iter(&engine.ecs)
            .any(|(p, item)| item.item_type_id == 1 && !(p.x == 5 && p.y == 6));
        assert!(wrench_moved, "wrench moved off the wall tile");
    }

    #[test]
    fn each_of_the_8_builds_finishes_with_the_right_tile_state_and_cost() {
        use crate::game::construction::{SiteAction, Structure};
        let structure_cost = |s| crate::game::defs::Defs::builtin().structure_cost(s);
        // (structure, tile under the site, expected kind, expected state, expected subfloor)
        let cases = [
            (
                Structure::Subfloor,
                TileKind::Space,
                TileKind::Subfloor,
                None,
                true,
            ),
            (
                Structure::Floor,
                TileKind::Ground,
                TileKind::Floor,
                None,
                false,
            ),
            (
                Structure::Wall,
                TileKind::Floor,
                TileKind::Wall,
                None,
                false,
            ),
            (
                Structure::Door,
                TileKind::Floor,
                TileKind::Door,
                Some(TileState::Door { open: false }),
                false,
            ),
            (
                Structure::Airlock,
                TileKind::Floor,
                TileKind::Airlock,
                Some(TileState::Airlock { sealed: true }),
                false,
            ),
            (
                Structure::Machine,
                TileKind::Floor,
                TileKind::Machine,
                None,
                false,
            ),
            (
                Structure::Storage,
                TileKind::Floor,
                TileKind::Storage,
                None,
                false,
            ),
            (
                Structure::Cable,
                TileKind::Floor,
                TileKind::Cable,
                None,
                false,
            ),
        ];
        for (structure, under, kind, state, subfloor) in cases {
            let mut engine = GameEngine::new_with_test_room();
            let player = engine.player().unwrap();
            engine.tile_map_mut().set_tile(5, 6, under).unwrap();
            give(&mut engine, player, 4, 20);
            give(&mut engine, player, 5, 20);
            give(&mut engine, player, 6, 5);
            place_and_work_site(&mut engine, player, 5, 6, SiteAction::Build(structure), 20);
            assert_eq!(
                engine.tile_map().tile(5, 6),
                Some(kind),
                "{structure:?} tile"
            );
            assert_eq!(engine.tile_map().state(5, 6), state, "{structure:?} state");
            assert_eq!(
                engine.tile_map().has_subfloor(5, 6),
                subfloor,
                "{structure:?} subfloor flag"
            );
            assert_eq!(sites_at(&mut engine, 5, 6), 0, "{structure:?} site removed");
            for (item, full) in [(4u16, 20u16), (5, 20), (6, 5)] {
                let spent: u16 = structure_cost(structure)
                    .iter()
                    .filter(|(id, _)| *id == item)
                    .map(|(_, n)| *n)
                    .sum();
                assert_eq!(
                    held(&engine, player, item),
                    full - spent,
                    "{structure:?} cost of item {item}"
                );
            }
        }
    }

    #[test]
    fn a_built_machine_faces_away_from_its_builder() {
        use crate::game::construction::{SiteAction, Structure};
        use crate::game::heading::Heading;
        for builder in Heading::ALL {
            let mut engine = GameEngine::new_with_test_room();
            let player = engine.player().unwrap();
            engine.ecs.entity_mut(player).insert(builder);
            let (x, y) = (
                (5 + i32::from(builder.dx())) as u16,
                (5 + i32::from(builder.dy())) as u16,
            );
            engine
                .tile_map_mut()
                .set_tile(x, y, TileKind::Floor)
                .unwrap();
            give(&mut engine, player, 6, 1);
            place_and_work_site(
                &mut engine,
                player,
                x,
                y,
                SiteAction::Build(Structure::Machine),
                20,
            );
            assert_eq!(engine.tile_map().tile(x, y), Some(TileKind::Machine));
            assert_eq!(
                engine.tile_map().heading(x, y),
                builder.opposite(),
                "built facing {builder:?}"
            );
        }
    }

    #[test]
    fn a_built_wall_stores_no_heading() {
        use crate::game::construction::{SiteAction, Structure};
        use crate::game::heading::Heading;
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Facing south, a machine would face north; a wall has no heading.
        give(&mut engine, player, 4, 1);
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            SiteAction::Build(Structure::Wall),
            20,
        );
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
        assert_eq!(engine.tile_map().heading(5, 6), Heading::S);
        assert!(engine.tile_map().headings().is_empty());
    }

    #[test]
    fn deconstructing_a_machine_drops_its_heading() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 6, 1);
        place_and_work_site(
            &mut engine,
            player,
            5,
            6,
            SiteAction::Build(Structure::Machine),
            20,
        );
        assert_eq!(
            engine.tile_map().headings().len(),
            1,
            "facing south builds a north machine"
        );
        place_and_work_site(&mut engine, player, 5, 6, SiteAction::Deconstruct, 20);
        assert!(engine.tile_map().headings().is_empty());
    }

    #[test]
    fn place_site_ignored_when_action_not_valid_for_tile() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 5);
        // (5, 6) is Floor, and a Subfloor can only go on Ground or Space.
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Subfloor),
        });
        engine.tick();
        assert_eq!(sites_at(&mut engine, 5, 6), 0);
        assert_eq!(held(&engine, player, 4), 5, "nothing taken");
    }

    #[test]
    fn place_site_ignored_when_a_site_already_exists() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 5);
        for _ in 0..2 {
            engine.enqueue(PlayerCommand::PlaceSite {
                action: SiteAction::Build(Structure::Wall),
            });
            engine.tick();
        }
        assert_eq!(sites_at(&mut engine, 5, 6), 1);
        assert_eq!(held(&engine, player, 4), 4, "charged once");
    }

    #[test]
    fn place_site_ignored_when_crew_or_reactor_on_tile() {
        use crate::game::construction::{SiteAction, Structure};
        for blocker in ["crew", "reactor"] {
            let mut engine = GameEngine::new_with_test_room();
            let player = engine.player().unwrap();
            give(&mut engine, player, 4, 5);
            if blocker == "crew" {
                spawn_crew_at(&mut engine, 5, 6);
            } else {
                crate::game::spawn_with_id(
                    &mut engine.ecs,
                    (
                        Position::primary(5, 6),
                        crate::game::world::Decoration { kind: 1 },
                    ),
                );
            }
            engine.enqueue(PlayerCommand::PlaceSite {
                action: SiteAction::Build(Structure::Wall),
            });
            engine.tick();
            assert_eq!(sites_at(&mut engine, 5, 6), 0, "{blocker} blocks placement");
            assert_eq!(held(&engine, player, 4), 5, "{blocker}: nothing taken");
        }
    }

    #[test]
    fn waiting_site_stays_at_progress_20() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 1);
        spawn_crew_at(&mut engine, 4, 6);
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
        engine.enqueue(PlayerCommand::Interact);
        for _ in 0..30 {
            // Keep the crew member standing on the site.
            engine
                .ecs
                .query::<(&mut Position, &Crew)>()
                .iter_mut(&mut engine.ecs)
                .for_each(|(mut pos, _)| *pos = Position::primary(5, 6));
            engine.tick();
        }
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Floor));
        assert_eq!(site_progress(&mut engine, 5, 6), Some(20));
    }

    #[test]
    fn end_to_end_pickup_place_and_finish_wall() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 1); // Steel Sheet x1
                                         // Player faces down: the faced tile (5, 6) is Floor.
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
        assert_eq!(sites_at(&mut engine, 5, 6), 1, "site placed");
        // Work on the site with E for enough ticks to reach progress 20.
        engine.enqueue(PlayerCommand::Interact);
        for _ in 0..25 {
            engine.tick();
        }
        assert_eq!(
            engine.tile_map().tile(5, 6),
            Some(TileKind::Wall),
            "site finished into a Wall"
        );
        assert_eq!(sites_at(&mut engine, 5, 6), 0, "site removed on finish");
    }

    // --- Review additions for #132: tests for auto-start work on site placement ---

    #[test]
    fn place_site_starts_work_without_interact() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Give the player a Steel Sheet (kind 4, count 1).
        give(&mut engine, player, 4, 1);
        // Player at (5,5) facing down, place Wall site at (5,6).
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick();
        // Site placed and work auto-started (progress 1 on placement tick).
        assert_eq!(site_progress(&mut engine, 5, 6), Some(1));
        assert!(engine.ecs.get::<WorkingOn>(player).is_some());
        // No Interact enqueued - just keep ticking.
        for _ in 0..19 {
            engine.tick();
        }
        // After 20 working ticks total (1 from placement + 19 more), wall is built.
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
        // WorkingOn removed on finish.
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
        // Verify no Interact was ever in the input buffer (it was never enqueued).
        // The test only enqueued PlaceSite, so this is implicit.
    }

    #[test]
    fn face_away_stops_work_and_turning_back_does_not_resume() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        give(&mut engine, player, 4, 1);
        // Player at (5,5) facing down: Wall site at (5,6), work auto-starts.
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        for _ in 0..5 {
            engine.tick();
        }
        assert_eq!(site_progress(&mut engine, 5, 6), Some(5));

        // Turning to the direction already faced keeps working.
        engine.enqueue(PlayerCommand::Face { dx: 0, dy: 1 });
        engine.tick();
        assert!(engine.ecs.get::<WorkingOn>(player).is_some());
        assert_eq!(site_progress(&mut engine, 5, 6), Some(6));

        // Turning away stops the work; the site keeps its progress.
        engine.enqueue(PlayerCommand::Face { dx: 1, dy: 0 });
        engine.tick();
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
        assert_eq!(site_progress(&mut engine, 5, 6), Some(6));

        // Turning back doesn't resume by itself...
        engine.enqueue(PlayerCommand::Face { dx: 0, dy: 1 });
        for _ in 0..3 {
            engine.tick();
        }
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
        assert_eq!(site_progress(&mut engine, 5, 6), Some(6));

        // ...E (Interact) does.
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert!(engine.ecs.get::<WorkingOn>(player).is_some());
        assert_eq!(site_progress(&mut engine, 5, 6), Some(7));
    }

    #[test]
    fn place_deconstruct_site_starts_work_without_interact() {
        use crate::game::construction::SiteAction;
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Turn (5,6) into a Wall with subfloor so deconstruct gives Floor + refund.
        let _ = engine.tile_map_mut().set_subfloor(5, 6, true);
        let _ = engine.tile_map_mut().set_tile(5, 6, TileKind::Wall);
        // Place deconstruct site - no materials needed.
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Deconstruct,
        });
        engine.tick();
        // Site placed and work auto-started (progress 1 on placement tick).
        assert_eq!(site_progress(&mut engine, 5, 6), Some(1));
        assert!(engine.ecs.get::<WorkingOn>(player).is_some());
        // No Interact enqueued - just keep ticking.
        for _ in 0..19 {
            engine.tick();
        }
        // After 20 working ticks total, deconstruct finishes.
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Floor));
        assert!(engine.tile_map().has_subfloor(5, 6), "subfloor kept");
        // WorkingOn removed on finish.
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
        // +1 Steel Sheet refunded.
        assert_eq!(held(&engine, player, 4), 1, "refunded 1 Steel Sheet");
    }

    #[test]
    fn rejected_place_site_keeps_existing_work() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Give Steel Sheet for the first Wall site.
        give(&mut engine, player, 4, 1);
        // Place Wall site at (5,6) and work 3 ticks (progress 4: 1 placement + 3 work).
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick(); // placement tick: progress 1
        for _ in 0..3 {
            engine.tick(); // 3 work ticks: progress 2, 3, 4
        }
        assert_eq!(site_progress(&mut engine, 5, 6), Some(4));
        assert!(engine.ecs.get::<WorkingOn>(player).is_some());
        // Now enqueue a failing PlaceSite (Build Machine with no Machine Parts).
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Machine),
        });
        engine.tick(); // placement fails, but existing work continues
                       // WorkingOn should still be at (5,6) (the Wall site).
        let working_on = engine.ecs.get::<WorkingOn>(player).expect("WorkingOn kept");
        assert_eq!(working_on.0, 5);
        assert_eq!(working_on.1, 6);
        // Progress should have continued (now 5).
        assert_eq!(site_progress(&mut engine, 5, 6), Some(5));
        // No new Machine site should exist.
        assert_eq!(sites_at(&mut engine, 5, 6), 1); // Only the Wall site
                                                    // Machine site not placed at all (invalid action for Floor anyway, but also rejected due to missing materials)
                                                    // Verify by checking no site at another tile - actually Machine can't go on Floor either per site_options,
                                                    // but the key assertion is the existing work wasn't disturbed.
    }

    #[test]
    fn move_pauses_auto_work_and_e_resumes() {
        use crate::game::construction::{SiteAction, Structure};
        let mut engine = GameEngine::new_with_test_room();
        let player = engine.player().unwrap();
        // Give Steel Sheet for Wall site.
        give(&mut engine, player, 4, 1);
        // Place Wall site at (5,6) - auto-starts work.
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Build(Structure::Wall),
        });
        engine.tick(); // placement tick: progress 1 (WorkSystem runs after PlaceSiteSystem)
                       // Work 4 more ticks (total 5 working ticks: 1 auto + 4 explicit).
        for _ in 0..4 {
            engine.tick();
        }
        assert_eq!(site_progress(&mut engine, 5, 6), Some(5));
        // Move right (away from site) - this pauses work, keeps progress.
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        // WorkingOn removed, progress stays at 5.
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
        assert_eq!(site_progress(&mut engine, 5, 6), Some(5));
        // Move back to (5,5) and face down toward the site.
        // (MoveIntent::left would set facing left; we need facing down.)
        if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
            pos.x = 5;
            pos.y = 5;
        }
        engine
            .ecs
            .entity_mut(player)
            .insert(crate::game::world::Heading::S);
        // Resume working with E (Interact).
        engine.enqueue(PlayerCommand::Interact);
        engine.tick(); // progress 6 (Interact re-inserts WorkingOn, WorkSystem increments)
                       // Work 14 more ticks (total working ticks = 5 + 1 + 14 = 20).
        for _ in 0..14 {
            engine.tick();
        }
        // Wall built after 20 working ticks total.
        assert_eq!(engine.tile_map().tile(5, 6), Some(TileKind::Wall));
        assert!(engine.ecs.get::<WorkingOn>(player).is_none());
    }

    #[test]
    fn something_on_another_grid_does_not_block_building_here() {
        let mut engine = GameEngine::new_with_test_room();
        let ship = add_second_grid(&mut engine);
        // A reactor on the ship at the same tile numbers as the faced tile.
        engine.ecs.spawn((
            Position::new(ship, 5, 6, 0),
            crate::game::world::Decoration { kind: 1 },
        ));
        engine.enqueue(PlayerCommand::PlaceSite {
            action: SiteAction::Deconstruct,
        });
        engine.tick();
        let sites = engine.construction_sites();
        assert_eq!(sites.len(), 1, "the site is placed: {sites:?}");
        assert_eq!((sites[0].0, sites[0].1), (5, 6));
    }
}
