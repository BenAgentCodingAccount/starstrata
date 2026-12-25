//! Not shutting anyone out: the last wall of a hull is built from where its
//! builder still gets in, and not while someone else out there has no other
//! way. A ship built at a station's only free airlock has the way in through
//! itself.

use bevy_ecs::world::World;

use super::Outing;
use crate::game::blueprint::blocks;
use crate::game::construction::{SiteAction, Structure};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::medical::hazard::safe_unsuited;
use crate::game::pathfinding::{find_nearest, MAX_SEARCH_NODES};
use crate::game::pawn_orders::can_stand;
use crate::game::read;
use crate::game::systems::flee::is_door;
use crate::game::world::Position;

/// Whether nobody needs a suit at `at`, and can stay there.
pub(super) fn is_inside(defs: &Defs, grids: &Grids, at: Position) -> bool {
    can_stand(defs, grids, at) && safe_unsuited(defs, grids, at) && !is_door(grids, defs, at)
}

/// Whether someone suited gets inside from `from`, without stepping on
/// `shut`.
pub(crate) fn gets_in(defs: &Defs, grids: &Grids, from: Position, shut: Option<Position>) -> bool {
    let start = (from, true);
    let avoid = |at| Some(at) == shut;
    let inside = |at| is_inside(defs, grids, at);
    find_nearest(grids, defs, start, MAX_SEARCH_NODES, avoid, inside).is_some()
}

/// Whether `action`, done at `at`, would leave someone who is out in a suit
/// without a way in they have now. A ship's frame never does: it takes them
/// aboard ([`crate::game::shipyard`]).
pub(crate) fn shuts_out(world: &World, grids: &Grids, action: SiteAction, at: Position) -> bool {
    let defs = world.resource::<Defs>();
    if !blocks(defs, action) || action == SiteAction::Build(Structure::ShipFrame) {
        return false;
    }
    let mut out = read::with::<Outing>(world).filter_map(|(e, _)| e.get::<Position>().copied());
    out.any(|from| {
        !is_inside(defs, grids, from)
            && !gets_in(defs, grids, from, Some(at))
            && gets_in(defs, grids, from, None)
    })
}
