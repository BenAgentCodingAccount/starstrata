//! Crew going through a dock's airlocks: a docked port's sealed airlock is
//! a door to them. Stepping into it they unseal it and the port across
//! ([`open_docked_airlocks`]), and once through they seal both again, as
//! they close a door behind them (`crate::game::systems::crew`). An
//! airlock that is no docked port stays sealed to them: it opens on space.

use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::world::{Position, TileKind, TileState};

/// Whether `at` is the sealed airlock of a docked port that crew could
/// stand in once it is unsealed (nothing standing in its way).
pub fn sealed_docked_airlock(grids: &Grids, defs: &Defs, at: Position) -> bool {
    if grids.docks.link_at(at).is_none() {
        return false;
    }
    let Some(level) = grids.get(at.grid).and_then(|g| g.level(at.z)) else {
        return false;
    };
    let map = &level.tile_map;
    map.tile(at.x, at.y) == Some(TileKind::Airlock)
        && matches!(
            map.state(at.x, at.y),
            Some(TileState::Airlock { sealed: true })
        )
        && defs.tile(TileKind::Airlock).walkable
        && !level.blocked_by_object(at.x, at.y)
}

/// If `at` is a docked port's airlock with either side sealed, unseal both
/// it and the port across. Returns the ports it unsealed, for the one
/// going through to seal again behind them; empty for anything else.
pub fn open_docked_airlocks(grids: &mut Grids, at: Position) -> Vec<Position> {
    let Some(link) = grids.docks.link_at(at).copied() else {
        return Vec::new();
    };
    let mut opened = Vec::new();
    for side in [link.parent, link.child] {
        let port = side.position();
        let map = grids
            .get_mut(port.grid)
            .and_then(|g| g.level_mut(port.z))
            .map(|l| &mut l.tile_map);
        let Some(map) = map else {
            continue;
        };
        let sealed = matches!(
            map.state(port.x, port.y),
            Some(TileState::Airlock { sealed: true })
        );
        if sealed
            && map
                .set_state(port.x, port.y, TileState::Airlock { sealed: false })
                .is_ok()
        {
            opened.push(port);
        }
    }
    opened
}
