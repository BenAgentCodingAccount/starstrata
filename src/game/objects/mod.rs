//! Placed objects (decorations: the reactor) and the tiles they cover.
//!
//! An object stands on one **anchor** tile (its `Position`) and covers a
//! **footprint**: its kind's `size` (`assets/defs/decorations.ron`), `w`
//! tiles to the right of the anchor and `h` tiles up from it, the way its
//! sprite is drawn. Every tile of the footprint behaves as if the object
//! stood on it: it is looked at, blocks building and walking (when its
//! kind is not `walkable`), takes a Deconstruct site, feeds power to a
//! cable beside it and gives off light. Later, a kind may mark single
//! tiles of its footprint as special (a console used from one tile).
//!
//! Each level keeps the tiles its objects block walking on
//! ([`crate::game::level::Level::blocked_by_object`]), derived from the
//! objects and rebuilt by [`objects_system`] at the start of every tick
//! (and by [`rebuild_blocked`] when an object goes), so walking and crew
//! paths read it in O(log n). It is never saved.
//!
//! Pure simulation: no rendering.

pub mod build;

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::building::{paid, Wares};
use crate::game::construction::{site_options, SiteAction};
use crate::game::defs::Defs;
use crate::game::fast_hash::FastSet;
use crate::game::grid::Grids;
use crate::game::world::{Decoration, Position, TileMap};

/// The tiles an object of `kind` anchored at `anchor` covers, row by row
/// from the anchor's row up, left to right. Tiles past the top or left of
/// the map (coordinates below 0) are left out; the caller's map bounds the
/// rest.
pub fn footprint(defs: &Defs, kind: u16, anchor: Position) -> Vec<Position> {
    let (w, h) = size(defs, kind);
    let mut out = Vec::with_capacity(usize::from(w) * usize::from(h));
    for dy in 0..u16::from(h) {
        let Some(y) = anchor.y.checked_sub(dy) else {
            break;
        };
        for dx in 0..u16::from(w) {
            let Some(x) = anchor.x.checked_add(dx) else {
                break;
            };
            out.push(anchor.with_xy(x, y));
        }
    }
    out
}

/// The footprint size of `kind`, `(w, h)`, at least 1 x 1.
pub fn size(defs: &Defs, kind: u16) -> (u8, u8) {
    let (w, h) = defs.decoration(kind).map_or((1, 1), |d| d.size);
    (w.max(1), h.max(1))
}

/// Whether an object of `kind` anchored at `anchor` covers `at`.
pub fn covers(defs: &Defs, kind: u16, anchor: Position, at: Position) -> bool {
    if (anchor.grid, anchor.z) != (at.grid, at.z) {
        return false;
    }
    let (w, h) = size(defs, kind);
    at.x >= anchor.x
        && at.x - anchor.x < u16::from(w)
        && at.y <= anchor.y
        && anchor.y - at.y < u16::from(h)
}

/// An object found on a tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectAt {
    /// The object's entity.
    pub entity: Entity,
    /// Its decoration kind.
    pub kind: u16,
    /// Its anchor tile.
    pub anchor: Position,
}

/// The object covering `at`, if any. Should two overlap, the one with the
/// lowest anchor `(y, x)` then kind wins, so the answer never depends on
/// query order (AGENTS.md Rule 5).
pub fn object_at(world: &World, at: Position) -> Option<ObjectAt> {
    let defs = defs_of(world);
    crate::game::read::with::<Decoration>(world)
        .filter_map(|(entity, d)| {
            let anchor = *entity.get::<Position>()?;
            covers(defs, d.kind, anchor, at).then_some(ObjectAt {
                entity: entity.id(),
                kind: d.kind,
                anchor,
            })
        })
        .min_by_key(|o| (o.anchor.y, o.anchor.x, o.kind))
}

/// Every tile an object covers: for a pass over many tiles, which would
/// otherwise go through every object for each ([`object_at`]).
pub fn covered_tiles(world: &World) -> FastSet<Position> {
    let defs = defs_of(world);
    crate::game::read::with_both::<Decoration, Position>(world)
        .flat_map(|(_, d, &anchor)| footprint(defs, d.kind, anchor))
        .collect()
}

/// Every site action valid at `at`: on a tile an object covers, repairing
/// it if it is faulty and Deconstruct (which takes the whole object down);
/// elsewhere the tile's
/// own ([`crate::game::construction::site_options`]) and the objects that
/// can be built there ([`build`]).
pub fn site_options_at(world: &World, map: &TileMap, at: Position) -> Vec<SiteAction> {
    if object_at(world, at).is_some() {
        let repair = crate::game::power::fault::repair_at(world, at);
        return repair
            .into_iter()
            .chain([SiteAction::Deconstruct])
            .collect();
    }
    let mut options = site_options(defs_of(world), map, at.x, at.y);
    // With the other things to build, before what takes something down.
    let after = options.iter().rposition(|o| o.is_build());
    let after = after.map_or(0, |i| i + 1);
    options.splice(after..after, build::options(world, map, at));
    options
}

/// The tiles one site at `at` stands for: every tile of the object covering
/// it (taking it down is one job, whichever of its tiles it was ordered
/// on), or `at` alone.
pub fn site_tiles(world: &World, at: Position) -> Vec<Position> {
    match object_at(world, at) {
        Some(o) => footprint(defs_of(world), o.kind, o.anchor),
        None => vec![at],
    }
}

/// What `object` was built from.
pub fn paid_for(world: &World, object: ObjectAt) -> Wares {
    let cost = defs_of(world).decoration(object.kind).map(|d| &d.cost);
    cost.map_or(Vec::new(), |cost| paid(world.get(object.entity), cost))
}

/// What deconstructing at `at` gives back: what the covering object was
/// built from, or the tile's refund.
pub fn deconstruct_refund_at(world: &World, map: &TileMap, at: Position) -> Wares {
    let defs = defs_of(world);
    if let Some(object) = object_at(world, at) {
        return paid_for(world, object);
    }
    let Some(top) = map.tile(at.x, at.y) else {
        return Vec::new();
    };
    let made = map.made_top(at.x, at.y);
    let mut refund = paid(made, defs.tile_cost_of(top, map.material(at.x, at.y)));
    refund.extend(paid(made, defs.salvage_at(map, at.x, at.y)));
    // A bare subfloor takes what lies on it along.
    if top == crate::game::TileKind::Subfloor {
        refund.extend(crate::game::subfloor::laid_cost(defs, map, at.x, at.y));
    }
    refund
}

/// The world's definitions, or the built-in ones in a bare test world.
fn defs_of(world: &World) -> &Defs {
    world
        .get_resource::<Defs>()
        .unwrap_or_else(|| Defs::builtin())
}

/// Objects system: rebuilds every level's tiles blocked by objects from
/// the objects standing now. Runs first each tick, so movement, crew and
/// building see this tick's objects. While the objects that block are the
/// ones of last tick (`last`, sorted) it leaves the levels alone.
pub fn objects_system(
    world: &mut World,
    mut last: bevy_ecs::system::Local<Option<Vec<(Position, u16)>>>,
) {
    crate::game::schedule::with_grids(world, |world, grids| {
        let mut now = blockers(world);
        now.sort_unstable();
        if last.as_ref() != Some(&now) {
            set_blocked(grids, &blocked_tiles(world));
            *last = Some(now);
        }
    });
}

/// Rebuild every level's tiles blocked by objects (see the module docs).
pub fn rebuild_blocked(world: &World, grids: &mut Grids) {
    set_blocked(grids, &blocked_tiles(world));
}

/// Every unwalkable object's anchor and kind, in no set order.
fn blockers(world: &World) -> Vec<(Position, u16)> {
    let defs = defs_of(world);
    crate::game::read::with_both::<Decoration, Position>(world)
        .filter(|(_, d, _)| defs.decoration(d.kind).is_some_and(|def| !def.walkable))
        .map(|(_, d, &anchor)| (anchor, d.kind))
        .collect()
}

/// Every tile an unwalkable object stands on, in no set order.
fn blocked_tiles(world: &World) -> Vec<Position> {
    let defs = defs_of(world);
    let tiles = |(anchor, kind)| footprint(defs, kind, anchor);
    blockers(world).into_iter().flat_map(tiles).collect()
}

/// Give every level of `grids` the tiles of `blocked` on it.
fn set_blocked(grids: &mut Grids, blocked: &[Position]) {
    for grid in grids.iter_mut() {
        let id = grid.id;
        for (z, level) in grid.levels.iter_mut() {
            level.set_blocked_by_objects(
                blocked
                    .iter()
                    .filter(|p| p.grid == id && p.z == z)
                    .map(|p| (p.x, p.y)),
            );
        }
    }
}

#[cfg(test)]
mod tests;
