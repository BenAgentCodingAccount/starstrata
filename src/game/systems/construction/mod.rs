//! Construction systems: placing, cancelling and working sites.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::construction::{
    apply_build, apply_material, build_blocks, deconstruct, ConstructionSite, SiteAction,
    SITE_WORK_TICKS,
};
use crate::game::engine::DesignatedPlayer;
use crate::game::equipment::stock;
use crate::game::schedule::{with_grids, with_grids_and_commands};
use crate::game::spawn_with_id;
use crate::game::systems::settle_changed_tile;
use crate::game::world::{Heading, PlayerCommand, Position, TileKind, TileMap, WorkingOn};

/// `PlaceSite` system: places a construction site on the faced tile,
/// removing the build cost from the player's inventory.
pub fn place_site_system(world: &mut World) {
    with_grids_and_commands(world, |world, grids, input_buffer| {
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

        // Action must be valid for this tile (or the object covering it),
        // or hang or take down a fixture on the player's side of it.
        let fixture_options =
            crate::game::fixtures::options(defs(world), &level.tile_map, tx, ty, facing.opposite());
        if !crate::game::objects::site_options_at(world, &level.tile_map, here).contains(&command)
            && !fixture_options.contains(&command)
        {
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

        // Player or crew on the tile blocks placement. (An object covering
        // it allows only Deconstruct, checked above.)
        if entity_blocks_placement(world, here) {
            return;
        }

        // A build or a mount costs its materials up front; taking
        // something down costs nothing.
        let cost = command.cost(defs(world)).to_vec();
        if !inventory_affords(world, player_entity, &cost) {
            return;
        }
        for &(item_type_id, count) in &cost {
            take_from_inventory(world, player_entity, item_type_id, count);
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
        world.entity_mut(player_entity).insert(WorkingOn(here));
    });
}

/// `CancelSite` system: removes the site on the faced tile, refunding the
/// cost for a build site (overflow dropped on the player's tile).
pub fn cancel_site_system(world: &mut World) {
    with_grids_and_commands(world, |world, _grids, input_buffer| {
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

        // Refund what placing the site cost (a build or a mount).
        if let Some(action) = site_action {
            let cost = action.cost(defs(world)).to_vec();
            refund_items(world, player_entity, player_pos, &cost);
        }

        // Remove the site.
        world.entity_mut(site_entity).despawn();
    });
}

/// Remove the construction site at `at`, if any, because its tile broke
/// under it. Returns the cost placing it took, for the caller to put down.
/// Whoever worked on it stops on their next tick ([`work_system`]).
pub(crate) fn clear_site(world: &mut World, at: Position) -> Vec<(u16, u16)> {
    let mut query = world.query::<(Entity, &Position, &ConstructionSite)>();
    let Some((entity, action)) = query
        .iter(world)
        .find(|(_, pos, _)| **pos == at)
        .map(|(entity, _, site)| (entity, site.action))
    else {
        return Vec::new();
    };
    world.entity_mut(entity).despawn();
    action.cost(defs(world)).to_vec()
}

/// `work_system`: each tick the player works on a faced site, raising progress
/// by 1. At 20 the site finishes (unless the result blocks a tile the player
/// or a crew member still stands on). A `Move` (handled by
/// `movement_system`) removes `WorkingOn` and keeps progress.
pub fn work_system(world: &mut World) {
    with_grids(world, |world, grids| {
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
        let site_pos = working_on.0;
        let (wx, wy) = site_pos.xy();

        // The player must still face the site, from its own grid and level,
        // to make progress (after a fall to another level it waits).
        if player_pos
            .faced(facing)
            .map(|(x, y)| player_pos.with_xy(x, y))
            != Some(site_pos)
        {
            return;
        }
        let Some(grid) = grids.get_mut(site_pos.grid) else {
            return;
        };
        // The same tile on the level beneath, if any: what a hole opens onto.
        let below = site_pos
            .z
            .checked_sub(1)
            .and_then(|z| grid.level(z))
            .and_then(|l| l.tile_map.tile(wx, wy));
        let Some(level) = grid.level_mut(site_pos.z) else {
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
        let object = crate::game::objects::object_at(world, site_pos);
        let would_block = match action {
            SiteAction::Build(structure) => build_blocks(defs(world).structure(structure).becomes),
            SiteAction::BuildMaterial(id) => {
                defs(world).material(id).is_some_and(|m| build_blocks(m.of))
            }
            // A whole window blocks where a broken one did not.
            SiteAction::Repair(repair) => {
                tile_map.wreck(wx, wy).is_some() && build_blocks(repair.of)
            }
            // Taking an object down never blocks a tile.
            SiteAction::Deconstruct if object.is_some() => false,
            SiteAction::Deconstruct => {
                let top = tile_map.tile(wx, wy).unwrap_or(TileKind::Floor);
                let has_subfloor = tile_map.has_subfloor(wx, wy);
                let kind = crate::game::construction::deconstruct_result_kind(
                    defs(world),
                    top,
                    has_subfloor,
                    crate::game::construction::bare_tile(tile_map.underlay(), below),
                );
                crate::game::world::blocks_movement(kind, None)
            }
            // A fixture or what is laid under the floor leaves its tile
            // walkable.
            SiteAction::Mount { .. }
            | SiteAction::Unmount { .. }
            | SiteAction::Lay(_)
            | SiteAction::TakeUp(_) => false,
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

        match (action, object) {
            (SiteAction::Deconstruct, Some(object)) => {
                remove_object(world, player_entity, player_pos, object, site_pos);
                crate::game::objects::rebuild_blocked(world, grids);
            }
            _ => finish_site(
                world,
                tile_map,
                player_entity,
                (player_pos, facing),
                (wx, wy),
                below,
                action,
            ),
        }
        let _ = world.entity_mut(player_entity).remove::<WorkingOn>();
    });
}

/// Finish a site at progress 20: apply the tile change (a built thing with
/// a heading faces away from the builder), give a storage tile its unit or
/// empty a removed one ([`crate::game::storage::sync_tile`]), move items
/// off a tile that becomes Wall or Space, refund a deconstruct, then
/// remove the site.
/// `below` is the same tile on the level beneath, if any: a deconstruct
/// that takes the last floor off leaves Open over it
/// ([`crate::game::construction::bare_tile`]).
fn finish_site(
    world: &mut World,
    tile_map: &mut TileMap,
    player_entity: bevy_ecs::entity::Entity,
    (player_pos, facing): (Position, Heading),
    (wx, wy): (u16, u16),
    below: Option<TileKind>,
    action: SiteAction,
) {
    match action {
        SiteAction::Build(structure) => {
            let _ = apply_build(defs(world), tile_map, wx, wy, structure);
            let _ =
                crate::game::construction::face_built_tile(defs(world), tile_map, wx, wy, facing);
        }
        SiteAction::BuildMaterial(id) => {
            let _ = apply_material(defs(world), tile_map, wx, wy, id);
            let _ =
                crate::game::construction::face_built_tile(defs(world), tile_map, wx, wy, facing);
        }
        SiteAction::Repair(repair) => {
            let _ = repair.finish(tile_map, wx, wy);
        }
        SiteAction::Deconstruct => {
            let result = deconstruct(defs(world), tile_map, wx, wy, below);
            // Refund the cost: inventory first, overflow dropped on the
            // player's tile.
            refund_items(world, player_entity, player_pos, &result.refund);
        }
        SiteAction::Mount { .. } | SiteAction::Unmount { .. } => {
            let refund = crate::game::fixtures::finish(defs(world), tile_map, wx, wy, action);
            refund_items(world, player_entity, player_pos, &refund);
        }
        SiteAction::Lay(_) | SiteAction::TakeUp(_) => {
            let refund = crate::game::subfloor::finish(defs(world), tile_map, wx, wy, action);
            refund_items(world, player_entity, player_pos, &refund);
        }
    }

    // Fixtures that came down give their cost back.
    let refund = settle_changed_tile(world, tile_map, player_pos.with_xy(wx, wy));
    refund_items(world, player_entity, player_pos, &refund);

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

/// Finish deconstructing an object (a reactor) from its site at `site`,
/// one of its tiles: the object goes, its `cost` is refunded (inventory
/// first, overflow on the player's tile), and the site is removed. Its
/// power and light stop with it: those systems read the objects each tick.
fn remove_object(
    world: &mut World,
    player_entity: Entity,
    player_pos: Position,
    object: crate::game::objects::ObjectAt,
    site: Position,
) {
    let refund = defs(world)
        .decoration(object.kind)
        .map_or(Vec::new(), |d| d.cost.clone());
    world.entity_mut(object.entity).despawn();
    refund_items(world, player_entity, player_pos, &refund);
    let mut site_entity = None;
    let mut query = world.query::<(Entity, &Position, &ConstructionSite)>();
    for (entity, pos, _) in query.iter(world) {
        if *pos == site {
            site_entity = Some(entity);
        }
    }
    if let Some(entity) = site_entity {
        world.entity_mut(entity).despawn();
    }
}

/// True when a player or a crew member stands on tile `at`.
fn entity_blocks_placement(world: &mut World, at: Position) -> bool {
    let mut query = world.query::<(Entity, &Position)>();
    for (entity, pos) in query.iter(world) {
        if *pos == at
            && (world
                .get::<crate::game::test_room::Player>(entity)
                .is_some()
                || world.get::<crate::game::test_room::Crew>(entity).is_some())
        {
            return true;
        }
    }
    false
}

/// True when the player carries at least `cost` (hands, worn and nested).
fn inventory_affords(
    world: &World,
    player_entity: bevy_ecs::entity::Entity,
    cost: &[(u16, u16)],
) -> bool {
    stock::affords(world, player_entity, cost)
}

/// Remove exactly `count` of `item_type_id` from what the player carries,
/// in carried order. Assumes they afford it.
fn take_from_inventory(
    world: &mut World,
    player_entity: bevy_ecs::entity::Entity,
    item_type_id: u16,
    count: u16,
) {
    let taken = stock::take_kind(world, player_entity, item_type_id, count);
    debug_assert!(taken.is_ok(), "the player was checked to afford the cost");
}

/// Give `cost` items to the player: into the hands and worn storage
/// (`stock::give`), anything that does not fit on the ground at the
/// player's tile, in stacks of at most each item's `max_stack`.
fn refund_items(
    world: &mut World,
    player_entity: bevy_ecs::entity::Entity,
    player_pos: Position,
    cost: &[(u16, u16)],
) {
    for &(item_type_id, count) in cost {
        stock::give(world, player_entity, player_pos, item_type_id, count);
    }
}

/// The game's definitions (the `Defs` resource).
fn defs(world: &World) -> &crate::game::defs::Defs {
    world.resource::<crate::game::defs::Defs>()
}

#[cfg(test)]
mod tests;
