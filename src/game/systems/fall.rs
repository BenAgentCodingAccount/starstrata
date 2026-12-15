//! fall_system: people, crew and loose items standing on a hole fall to the
//! level below (`docs/design/z-levels.md`, *Ways between levels*).

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Or, With};
use bevy_ecs::world::World;

use crate::game::defs::Defs;
use crate::game::engine::DesignatedPlayer;
use crate::game::medical::{BodyPart, DamageKind};
use crate::game::schedule::with_grids;
use crate::game::test_room::Crew;
use crate::game::vertical::fall_target;
use crate::game::world::{Item, Path, Position, WorkingOn};

/// Moves every player, crew member and loose item whose floor lets a fall
/// through ([`fall_target`]) one level down. One level per tick, so a deep
/// shaft takes several ticks. Runs last in the tick, after everything that
/// moves things, so whatever ends a tick over a hole drops in the same
/// tick.
///
/// A fall stops the player's work on a site and clears a crew member's
/// path: both were on the level left behind. A body that falls takes
/// `medical.ron`'s fall damage on both legs. Each thing falls on its own,
/// so the order they are visited in never changes the result.
pub fn fall_system(world: &mut World) {
    with_grids(world, |world, grids| {
        let player = world.get_resource::<DesignatedPlayer>().and_then(|d| d.0);
        let mut query = world.query_filtered::<(Entity, &Position), Or<(With<Item>, With<Crew>)>>();
        let defs = world.resource::<Defs>();
        let fall = |p: &Position| grids.get(p.grid).and_then(|g| fall_target(g, defs, *p));
        let mut falls: Vec<(Entity, Position)> = query
            .iter(world)
            .filter_map(|(e, p)| fall(p).map(|to| (e, to)))
            .collect();
        if let Some(player) = player {
            if let Some(to) = world.get::<Position>(player).and_then(fall) {
                falls.push((player, to));
            }
        }
        if falls.is_empty() {
            return;
        }
        let def = world.resource::<Defs>().medical.clone();
        for (entity, to) in falls {
            let mut thing = world.entity_mut(entity);
            thing.insert(to);
            // A fall of one level hurts both legs.
            if let Some(mut body) = thing.get_mut::<crate::game::medical::Body>() {
                for leg in [BodyPart::LeftLeg, BodyPart::RightLeg] {
                    body.hurt(&def, DamageKind::Brute, Some(leg), def.fall_brute_per_leg);
                }
                body.check_death(&def);
            }
            // Falling lets go of whatever it was doing: work, the helm.
            thing.remove::<(WorkingOn, crate::game::world::Piloting)>();
            if let Some(mut path) = thing.get_mut::<Path>() {
                path.0.clear();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use crate::game::demo_levels::UPPER_DECK_HOLE;
    use crate::game::test_support::*;
    use crate::game::world::TileKind;

    /// The demo with the player standing on the upper deck's hole.
    fn player_over_the_hole() -> (GameEngine, Position) {
        let mut engine = GameEngine::new_demo_scene();
        let (x, y) = UPPER_DECK_HOLE.min;
        let at = Position::new(GridId::PRIMARY, x, y, 1);
        let player = engine.player().unwrap();
        *engine.ecs.get_mut::<Position>(player).unwrap() = at;
        (engine, at)
    }

    #[test]
    fn the_player_falls_through_a_hole_onto_the_floor_below() {
        let (mut engine, at) = player_over_the_hole();
        engine.tick();
        assert_eq!(player_pos(&engine), Position { z: 0, ..at });
        engine.tick();
        assert_eq!(player_pos(&engine).z, 0, "the floor holds");
    }

    #[test]
    fn a_fall_lets_go_of_the_helm() {
        let (mut engine, at) = player_over_the_hole();
        let player = engine.player().unwrap();
        let piloting = crate::game::world::Piloting::new(at.grid, at.z, (at.x, at.y));
        engine.ecs.entity_mut(player).insert(piloting);
        // Run the fall alone: in a full tick, flight would drop this
        // helmless pilot first.
        super::fall_system(&mut engine.ecs);
        assert_eq!(player_pos(&engine).z, 0);
        assert_eq!(engine.piloting(), None);
    }

    #[test]
    fn items_fall_and_a_blocked_tile_holds_things_up() {
        let (mut engine, at) = player_over_the_hole();
        // Below the hole, level 0 is a hole too, over Space on level −1.
        engine
            .grids_mut()
            .primary_mut()
            .level_mut(0)
            .unwrap()
            .tile_map
            .set_tile(at.x, at.y, TileKind::Open)
            .unwrap();
        let item = engine.defs().new_item(1, 1);
        let next = Position { x: at.x + 1, ..at };
        let id = engine.spawn_with_id((next, item));
        engine.tick();
        assert_eq!(engine.ecs.get::<Position>(id).unwrap().z, 0);
        assert_eq!(player_pos(&engine).z, 0);
        engine.tick();
        // Space below level 0 blocks: the player hangs over it on level 0.
        assert_eq!(player_pos(&engine).z, 0);
    }
}
