//! Crew going through a dock's airlocks: a docked port's sealed airlock is
//! a door to them. Stepping into it they unseal it and the port across
//! ([`open_docked_airlocks`]), and once through they seal both again, as
//! they close a door behind them (`crate::game::systems::crew`). Which
//! other airlocks they open: `crate::game::airlock`.

use super::{DockLink, PortRef};
use crate::game::airlock::bars;
use crate::game::atmosphere::holds_air;
use crate::game::defs::Defs;
use crate::game::grid::{GridOwner, Grids};
use crate::game::world::{Position, TileKind, TileState};

/// Below this pressure a room counts as having no air.
const AIRLESS_PA: u64 = 20_000;

/// Whether opening both airlocks of `link` would let the air on one side out
/// into the other, which has none: a ship still being built, or holed. Nobody
/// unseals those as a door; the suited cycle them
/// ([`crate::game::spacewalk::through_lock`]).
pub fn lets_air_out(grids: &Grids, link: &DockLink) -> bool {
    airless(grids, &link.parent) != airless(grids, &link.child)
}

/// Whether there is no air just inside `port`. Something shut there keeps
/// what there is.
fn airless(grids: &Grids, port: &PortRef) -> bool {
    let inside = |v: u16, n: i8| v.checked_add_signed(-i16::from(n));
    let (x, y) = (
        inside(port.tile.0, port.normal.0),
        inside(port.tile.1, port.normal.1),
    );
    let level = grids.get(port.grid).and_then(|g| g.level(port.z));
    let (Some(x), Some(y), Some(level)) = (x, y, level) else {
        return true;
    };
    match level.tile_map.tile(x, y) {
        None | Some(TileKind::Space) => true,
        Some(_) if !holds_air(&level.tile_map, x, y) => false,
        Some(_) => level.atmos.air_at(&level.tile_map, x, y).pressure_pa() < AIRLESS_PA,
    }
}

/// Whether `at` is the sealed airlock of a docked port that crew could
/// stand in once it is unsealed (nothing standing in its way, no air let out).
pub fn sealed_docked_airlock(grids: &Grids, defs: &Defs, at: Position) -> bool {
    if grids
        .docks
        .link_at(at)
        .is_none_or(|l| lets_air_out(grids, l))
    {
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
/// it and the port across, but for one that bars people of `side`
/// ([`crate::game::airlock::bars`]). Returns the ports it unsealed, for the one
/// going through to seal again behind them; empty for anything else.
pub fn open_docked_airlocks(grids: &mut Grids, at: Position, side: GridOwner) -> Vec<Position> {
    let Some(link) = grids.docks.link_at(at).copied() else {
        return Vec::new();
    };
    let mut opened = Vec::new();
    for port in [link.parent, link.child].map(|p| p.position()) {
        if bars(grids, port, side) {
            continue;
        }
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
