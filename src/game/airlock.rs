//! Sealed airlocks crew go through by themselves: they unseal one, step
//! through and seal it again behind them, as they do a door
//! (`crate::game::systems::crew`).
//!
//! - A docked port's ([`crate::game::dock::sealed_docked_airlock`]), unless
//!   that would let the air out into a ship with none.
//! - One inside a hull, while the air on both sides is safe for someone in
//!   plain clothes ([`safe_inside`]). One that would let a room's air out,
//!   onto space or into a room without any, stays shut to them: only someone in
//!   a suit goes through it, cycling it, so it lets none out
//!   ([`crate::game::spacewalk::through_lock`]).

use crate::game::atmosphere::holds_air;
use crate::game::defs::Defs;
use crate::game::dock::{lets_air_out, open_docked_airlocks, sealed_docked_airlock};
use crate::game::grid::{GridOwner, Grids};
use crate::game::heading::Heading;
use crate::game::medical::hazard::safe_unsuited;
use crate::game::world::{Position, TileKind, TileState};

/// Whether `at` is a sealed airlock crew would open and could stand in.
pub fn crew_would_open(grids: &Grids, defs: &Defs, at: Position) -> bool {
    sealed_docked_airlock(grids, defs, at)
        || (is_sealed(grids, at)
            && defs.tile(TileKind::Airlock).walkable
            && !blocked(grids, at)
            && safe_inside(grids, defs, at))
}

/// Whether the airlock at `at` is sealed against people of `side`: one of
/// the player's, and they are enemies. Nobody opens or cycles it for them;
/// they break in ([`crate::game::breach`]).
pub fn bars(grids: &Grids, at: Position, side: GridOwner) -> bool {
    let owner = grids.get(at.grid).map(|g| g.owner);
    owner.is_some_and(|o| o.is_player() && side.is_hostile_to(o)) && is_sealed(grids, at)
}

/// Unseal the airlock at `at` if crew would open it (a docked port's with
/// the port across, unless that one [`bars`] people of `side`). Returns what was unsealed, to be sealed again behind
/// them; empty for anything else.
pub fn open_for_crew(
    grids: &mut Grids,
    defs: &Defs,
    at: Position,
    side: GridOwner,
) -> Vec<Position> {
    if let Some(link) = grids.docks.link_at(at) {
        if lets_air_out(grids, link) {
            return Vec::new();
        }
        return open_docked_airlocks(grids, at, side);
    }
    if !crew_would_open(grids, defs, at) {
        return Vec::new();
    }
    let level = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z));
    let opened = level.is_some_and(|l| {
        let open = TileState::Airlock { sealed: false };
        l.tile_map.set_state(at.x, at.y, open).is_ok()
    });
    opened.then_some(at).into_iter().collect()
}

fn is_sealed(grids: &Grids, at: Position) -> bool {
    grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .and_then(|l| l.tile_map.state(at.x, at.y))
        .is_some_and(|s| matches!(s, TileState::Airlock { sealed: true }))
}

fn blocked(grids: &Grids, at: Position) -> bool {
    grids
        .get(at.grid)
        .and_then(|g| g.level(at.z))
        .is_none_or(|l| l.blocked_by_object(at.x, at.y))
}

/// Whether an airlock at `at`, sealed or not, joins two sides with safe air
/// and nothing else: no side is space or off the map, and every open side has air that
/// harms nobody.
pub fn safe_inside(grids: &Grids, defs: &Defs, at: Position) -> bool {
    let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) else {
        return false;
    };
    let mut open_sides = 0;
    for way in Heading::ALL {
        let Some((x, y)) = at.faced(way) else {
            return false;
        };
        match level.tile_map.tile(x, y) {
            None | Some(TileKind::Space) => return false,
            // A wall, or shut: nothing comes through.
            Some(_) if !holds_air(&level.tile_map, x, y) => continue,
            Some(_) => {}
        }
        if !safe_unsuited(defs, grids, at.with_xy(x, y)) {
            return false;
        }
        open_sides += 1;
    }
    open_sides >= 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::atmosphere::GasMix;
    use crate::game::pathfinding::find_path_across;
    use crate::game::test_support::spawn_crew_at;
    use crate::game::world::{Path, PersistId};
    use crate::game::GameEngine;
    use bevy_ecs::entity::Entity;

    /// The doorway of the galley, on the corridor's north side.
    const DOORWAY: (u16, u16) = (77, 88);
    const CORRIDOR: (u16, u16) = (77, 89);
    const GALLEY: (u16, u16) = (77, 87);

    /// The demo with a sealed airlock in the galley's doorway.
    fn engine() -> GameEngine {
        let mut engine = GameEngine::new_demo_scene();
        crate::game::test_support::know_every_site(&mut engine);
        let map = engine.tile_map_mut();
        map.set_tile(DOORWAY.0, DOORWAY.1, TileKind::Airlock)
            .unwrap();
        assert!(sealed(&engine), "a new airlock starts sealed");
        engine
    }

    fn at((x, y): (u16, u16)) -> Position {
        Position::primary(x, y)
    }

    fn sealed(engine: &GameEngine) -> bool {
        is_sealed(engine.grids(), at(DOORWAY))
    }

    fn way_in(engine: &GameEngine) -> Option<Vec<Position>> {
        find_path_across(engine.grids(), engine.defs(), at(CORRIDOR), at(GALLEY))
    }

    /// A crew member in the corridor, on their way into the galley.
    fn walker(engine: &mut GameEngine) -> Entity {
        spawn_crew_at(engine, CORRIDOR.0, CORRIDOR.1);
        let (_, who) = engine
            .ecs
            .query::<(&PersistId, Entity)>()
            .iter(&engine.ecs)
            .max_by_key(|(id, _)| id.0)
            .unwrap();
        let path = vec![at(DOORWAY), at(GALLEY), at((77, 86))];
        engine.ecs.entity_mut(who).insert(Path(path));
        who
    }

    #[test]
    fn crew_go_through_an_inside_airlock_and_seal_it_again() {
        let mut engine = engine();
        assert_eq!(way_in(&engine), Some(vec![at(DOORWAY), at(GALLEY)]));
        let who = walker(&mut engine);
        let mut opened = false;
        for _ in 0..40 {
            engine.tick();
            opened |= !sealed(&engine);
        }
        assert!(opened);
        assert_eq!(engine.ecs.get::<Position>(who), Some(&at((77, 86))));
        assert!(sealed(&engine), "sealed behind them");
    }

    #[test]
    fn crew_leave_an_airlock_shut_on_a_room_without_air() {
        let mut engine = engine();
        let atmos = &mut engine.base_level_mut().atmos;
        for (x, y) in (73..=81).flat_map(|x| (79..=87).map(move |y| (x, y))) {
            let _ = atmos.set_mix(x, y, GasMix::empty());
        }
        assert_eq!(way_in(&engine), None);
        // Nor when the air went after they set out.
        let who = walker(&mut engine);
        engine.tick();
        assert!(sealed(&engine));
        assert!(engine.ecs.get::<Path>(who).unwrap().0.is_empty());
    }

    #[test]
    fn crew_leave_an_airlock_onto_space_shut() {
        let engine = GameEngine::new_demo_scene();
        // The spacewalk airlock, and its chamber full of air.
        let out = at((62, 90));
        assert!(is_sealed(engine.grids(), out));
        assert!(!crew_would_open(engine.grids(), engine.defs(), out));
    }
}
