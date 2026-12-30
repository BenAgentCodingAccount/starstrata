//! The interact system: doors, airlocks, machines and wall lights.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::defs::Use;
use crate::game::equipment::carried;
use crate::game::front::Access;
use crate::game::grid::Grids;
use crate::game::objects::build::site_over;
use crate::game::orders::take_commands;
use crate::game::schedule::with_grids;
use crate::game::switching::{is_on, turn};
use crate::game::systems::notify;
use crate::game::world::{Heading, Piloting, PlayerCommand, Position, TileKind, WorkingOn};

/// Interaction system: processes `PlayerCommand::Interact` (E: the tile
/// straight ahead) and `PlayerCommand::UseTile` (a left click: any tile in
/// reach, see [`Heading::reaches`]).
///
/// Straight ahead, a construction site on the player's own grid is worked
/// on. On a tile whose `default_use` is `Nothing`, a wall fixture switches
/// on or off: the one over the player's tile on the side of the wall they
/// use, or one over the tile they use
/// (`crate::game::fixtures::use_target`). Otherwise the tile's
/// `default_use` from the definitions decides:
/// - A refinery ahead is loaded and worked at first, with E only
///   ([`crate::game::refining::tend`]);
/// - `Toggle`: a door opens or closes (not onto an occupant), an airlock
///   seals or unseals (not onto an occupant), a machine switches on or off
///   ([`turn`]);
/// - `Press`: a signal button is pressed;
/// - `Pilot`: a helm on the player's own grid is taken (`Piloting`);
/// - anything else: no effect here (browsing and picking up are the
///   player's own screens and commands).
///
/// A machine or a helm is used from its front only ([`crate::game::front`]).
///
/// Straight ahead out of a docked port, the target is the port across.
pub fn interact_system(world: &mut World) {
    let orders = take_commands(world, |c| {
        matches!(c, PlayerCommand::Interact | PlayerCommand::UseTile { .. })
    });
    for order in orders {
        let offset = match order.command {
            PlayerCommand::UseTile { dx, dy } => Some((dx, dy)),
            _ => None,
        };
        with_grids(world, |world, grids| {
            use_tile(world, grids, order.actor, offset)
        });
    }
}

/// `actor` uses the tile at `offset` from them, or straight ahead.
fn use_tile(world: &mut World, grids: &mut Grids, actor: Entity, offset: Option<(i8, i8)>) {
    let Some(actor_pos) = world.get::<Position>(actor).copied() else {
        return;
    };
    let Some(facing) = world.get::<Heading>(actor).copied() else {
        return;
    };

    // The target: the faced tile (out of a docked port, the port
    // across the dock), or a clicked tile in reach on the player's grid.
    let ahead = match offset {
        None => true,
        Some(o) => o == facing.offset(),
    };
    let target = if ahead {
        grids.docks.neighbour(actor_pos, facing.offset())
    } else {
        let (dx, dy) = offset.unwrap_or_default();
        if !facing.reaches(dx, dy) {
            return;
        }
        let x = i32::from(actor_pos.x) + i32::from(dx);
        let y = i32::from(actor_pos.y) + i32::from(dy);
        match (u16::try_from(x), u16::try_from(y)) {
            (Ok(x), Ok(y)) => Some(actor_pos.with_xy(x, y)),
            _ => None,
        }
    };
    let Some(target) = target else {
        return; // out of bounds
    };
    let (tx, ty) = target.xy();
    let gid = target.grid;
    let kept_shut = crate::game::sector::trip::kept_shut(grids, target);
    let Some(level) = grids.get_mut(gid).and_then(|g| g.level_mut(target.z)) else {
        return;
    };
    let tile_map = &mut level.tile_map;

    let Some(tile_kind) = tile_map.tile(tx, ty) else {
        return;
    };

    // Fuel in the active hand goes into a fuelled object ahead.
    if ahead {
        if let (Some(object), Some(stack)) = (
            crate::game::power::fuel::faced_fuelled(world, actor),
            carried::active_stack(world, actor),
        ) {
            if crate::game::power::fuel::takes(world, object, stack) > 0 {
                crate::game::power::fuel::refuel(world, actor, object, stack);
                return;
            }
        }
    }

    // Likewise a refinery: ore in the active hand goes in, and one with ore
    // in it is worked at. Clicked, it is switched like any machine.
    let faces_site = |world: &World| site_over(world, target).is_some();
    if tile_kind == TileKind::Refinery && offset.is_none() && !faces_site(world) {
        let stack = carried::active_stack(world, actor);
        if crate::game::refining::tend(world, grids, actor, stack) {
            return;
        }
    }
    // A machine kept stocked takes what it is stocked with from the hand.
    if crate::game::stocking::STOCKED.contains(&tile_kind) && offset.is_none() {
        let stack = carried::active_stack(world, actor);
        let stack = stack.filter(|_| !faces_site(world));
        if stack.is_some_and(|s| crate::game::stocking::stock_faced(world, grids, actor, s)) {
            return;
        }
    }
    // And a fabricator or a stove: it takes what it lacks, or is worked at.
    if tile_kind.is_fabricator() && offset.is_none() && !faces_site(world) {
        let stack = carried::active_stack(world, actor);
        crate::game::fabricator::tend(world, grids, actor, stack);
        return;
    }
    if tile_kind == TileKind::SensorConsole && offset.is_none() && !faces_site(world) {
        crate::game::sensors::tend(world, grids, actor);
        return;
    }
    if tile_kind == TileKind::Hydroponics && offset.is_none() && !faces_site(world) {
        crate::game::farming::tend(world, grids, actor);
        return;
    }
    let Some(level) = grids.get_mut(gid).and_then(|g| g.level_mut(target.z)) else {
        return;
    };
    let tile_map = &mut level.tile_map;

    // If there's a construction site on the faced tile, work on it
    // instead of toggling a door or machine.
    // (Work happens on the player's own grid only.)
    let site = (ahead && gid == actor_pos.grid)
        .then(|| site_over(world, target))
        .flatten();
    if let Some((_, at)) = site {
        world.entity_mut(actor).insert(WorkingOn(at));
        return;
    }

    // The rest follows the tile's default use.
    let default_use = world
        .get_resource::<crate::game::defs::Defs>()
        .map_or(Use::Nothing, |d| d.tile(tile_kind).default_use);

    // On a tile with no use of its own (a wall, a floor), a wall light
    // on the wall used (from below it) or over the tile used switches
    // on or off.
    if default_use == Use::Nothing {
        let defs = world.resource::<crate::game::defs::Defs>();
        if let Some(at) = crate::game::fixtures::use_target(defs, tile_map, actor_pos, target) {
            if let Some(on) = crate::game::fixtures::toggle(tile_map, at) {
                notify(
                    world,
                    actor,
                    if on { "Switched on" } else { "Switched off" },
                );
            }
            return;
        }
    }
    let defs = world.resource::<crate::game::defs::Defs>();
    let access = Access::of(defs, tile_kind, tile_map.heading(tx, ty));
    if !access.reaches((tx, ty), actor_pos.xy()) {
        notify(world, actor, access.wrong_side());
        return;
    }
    if default_use == Use::Pilot {
        // A helm on the player's own grid: take it.
        if tile_kind == TileKind::Helm && gid == actor_pos.grid {
            world
                .entity_mut(actor)
                .insert(Piloting::new(gid, target.z, (tx, ty)));
            notify(world, actor, "At the helm");
        }
        return;
    }
    if default_use == Use::Press {
        crate::game::signals::press(world.resource::<crate::game::Defs>(), level, (tx, ty));
        return;
    }
    if kept_shut {
        notify(world, actor, crate::game::sector::UNDER_WAY);
        return;
    }
    let has_state = tile_kind.is_switched() || tile_map.state(tx, ty).is_some();
    if default_use == Use::Toggle && has_state {
        // Only a person in the way keeps a door open or an airlock
        // unsealed; items are pushed out when it shuts.
        let on = !is_on(tile_map, tx, ty);
        turn(world, tile_map, target, on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::test_support::*;
    use crate::game::world::TileState;

    #[test]
    fn airlock_blocks_and_interact_unseals() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (141, 90) - just west of the Airlock at (142, 90)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 141;
                pos.y = 90;
            }
        }

        // Try to move right into the Airlock at (142, 90) - should be blocked
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(141, 90)));
        assert!(engine.tile_map().is_blocked(142, 90));

        // Face right and interact to unseal
        // (facing is already right from the move attempt)
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert!(!engine.tile_map().is_blocked(142, 90));
        assert_eq!(
            engine.tile_map().state(142, 90),
            Some(crate::game::world::TileState::Airlock { sealed: false })
        );

        // Now move right should work
        engine.enqueue_move(MoveIntent::right());
        engine.tick();
        assert_eq!(engine.player_position(), Some(Position::primary(142, 90)));
    }

    #[test]
    fn interact_closes_open_door() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (94, 91) - just north of the Door at (94, 92)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 94;
                pos.y = 91;
            }
        }

        // Open the door first
        engine.enqueue_move(MoveIntent::down());
        engine.tick();
        assert_eq!(
            engine.tile_map().state(94, 92),
            Some(crate::game::world::TileState::Door { open: true })
        );

        // Interact to close it
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(94, 92),
            Some(crate::game::world::TileState::Door { open: false })
        );
        assert!(engine.tile_map().is_blocked(94, 92));
    }

    #[test]
    fn interact_cannot_close_door_with_entity_on_it() {
        let mut engine = GameEngine::new_demo_scene();

        // Move player to (94, 91)
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 94;
                pos.y = 91;
            }
        }

        // Open the door
        engine.enqueue_move(MoveIntent::down());
        engine.tick();

        // Place a crew entity on the door tile
        engine.spawn_with_id((crate::game::test_room::Crew, Position::primary(94, 92)));

        // Try to close the door by interacting (facing down)
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();

        // Door should remain open because entity is on it
        assert_eq!(
            engine.tile_map().state(94, 92),
            Some(crate::game::world::TileState::Door { open: true })
        );
    }

    #[test]
    fn interact_toggles_machine_off_and_on() {
        let mut engine = GameEngine::new_demo_scene();

        // Place player at the front of the machine at (76, 95), south of it.
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 76;
                pos.y = 96;
            }
            engine.ecs.entity_mut(player).insert(Heading::N);
        }

        // Machine at (76, 95) starts with no state -> counts as on.
        assert_eq!(engine.tile_map().state(76, 95), None);

        // E -> off
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(76, 95),
            Some(TileState::Machine { on: false })
        );

        // E again -> on
        engine.enqueue(PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(76, 95),
            Some(TileState::Machine { on: true })
        );
    }

    #[test]
    fn interact_no_effect_on_floor_or_wall() {
        let mut engine = engine_with_test_room();

        // Player at (5,5), facing down (default)
        // Interact on floor tile at (5,6) - should do nothing
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        let _h1 = engine.canonical_hash();
        engine.tick();
        let h2 = engine.canonical_hash();

        // Hash should only differ by tick_count
        let mut engine2 = engine_with_test_room();
        engine2.tick();
        assert_eq!(h2, engine2.canonical_hash());
    }

    #[test]
    fn e_on_faced_door_without_site_still_toggles() {
        let mut engine = GameEngine::new_demo_scene();
        // Place player just north of the door at (94, 92), facing down.
        if let Some(player) = engine.player() {
            if let Some(mut pos) = engine.ecs.get_mut::<Position>(player) {
                pos.x = 94;
                pos.y = 91;
            }
        }
        // No site on the door: E toggles it.
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(94, 92),
            Some(TileState::Door { open: true }),
            "door toggled open by E"
        );
        // No WorkingOn component.
        let player = engine.player().unwrap();
        assert!(engine
            .ecs
            .get::<crate::game::world::WorkingOn>(player)
            .is_none());
    }

    /// The demo scene with the player at `(x, y)` on the station, facing `f`.
    fn player_at(x: u16, y: u16, f: Heading) -> GameEngine {
        let mut engine = GameEngine::new_demo_scene();
        let player = engine.player().unwrap();
        engine
            .ecs
            .entity_mut(player)
            .insert((Position::primary(x, y), f));
        engine
    }

    #[test]
    fn reach_is_own_tile_and_the_front_cone() {
        let down = Heading::S;
        for (dx, dy) in [(0, 0), (0, 1), (-1, 1), (1, 1)] {
            assert!(down.reaches(dx, dy), "({dx},{dy}) in reach");
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, -1), (1, -1), (-1, -1), (0, 2), (2, 1)] {
            assert!(!down.reaches(dx, dy), "({dx},{dy}) out of reach");
        }
        assert!(Heading::W.reaches(-1, -1));
        assert!(!Heading::W.reaches(1, 0));
    }

    #[test]
    fn click_opens_a_door_on_a_front_diagonal() {
        // Door at (94, 92); player up and left of it, facing down.
        let mut engine = player_at(93, 91, Heading::S);
        engine.enqueue(PlayerCommand::UseTile { dx: 1, dy: 1 });
        engine.tick();
        assert_eq!(
            engine.tile_map().state(94, 92),
            Some(TileState::Door { open: true })
        );
    }

    #[test]
    fn click_out_of_reach_does_nothing() {
        // The door is to the side (facing up): out of reach.
        let mut engine = player_at(93, 92, Heading::N);
        let before = engine.tile_map().state(94, 92);
        engine.enqueue(PlayerCommand::UseTile { dx: 1, dy: 0 });
        engine.tick();
        assert_eq!(engine.tile_map().state(94, 92), before);
    }

    #[test]
    fn click_straight_ahead_matches_e() {
        let mut clicked = player_at(94, 91, Heading::S);
        clicked.enqueue(PlayerCommand::UseTile { dx: 0, dy: 1 });
        clicked.tick();
        let mut pressed = player_at(94, 91, Heading::S);
        pressed.enqueue(PlayerCommand::Interact);
        pressed.tick();
        assert_eq!(
            clicked.tile_map().state(94, 92),
            Some(TileState::Door { open: true })
        );
        assert_eq!(clicked.canonical_hash(), pressed.canonical_hash());
    }

    #[test]
    fn click_on_a_tile_with_no_use_does_nothing() {
        // Floor ahead in the test room: no state change, same as a plain tick.
        let mut engine = engine_with_test_room();
        engine.enqueue(PlayerCommand::UseTile { dx: 1, dy: 1 });
        engine.tick();
        let mut idle = engine_with_test_room();
        idle.tick();
        assert_eq!(engine.canonical_hash(), idle.canonical_hash());
    }

    /// Items in a doorway do not keep the door open: closing it pushes them
    /// to the nearest open tile. (A person still does; see
    /// `interact_cannot_close_door_with_entity_on_it`.)
    #[test]
    fn closing_a_door_on_items_pushes_them_out() {
        let mut engine = GameEngine::new_demo_scene();
        let player = engine.player().unwrap();
        *engine.ecs.get_mut::<Position>(player).unwrap() = Position::primary(94, 91);
        engine.enqueue_move(MoveIntent::down()); // opens the door at (94, 92)
        engine.tick();
        let door = Position::primary(94, 92);
        let item = engine.spawn_with_id((door, crate::game::items::item_of_kind(1, 3)));
        engine.enqueue(crate::game::world::PlayerCommand::Interact);
        engine.tick();
        assert_eq!(
            engine.tile_map().state(94, 92),
            Some(TileState::Door { open: false })
        );
        let at = *engine.ecs.get::<Position>(item).unwrap();
        assert_ne!(at, door);
        assert!(!engine.tile_map().is_blocked(at.x, at.y));
    }
}
