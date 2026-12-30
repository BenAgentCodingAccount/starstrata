//! Collisions between grids (`docs/design/grids.md`, *Collisions and
//! damage*). Pure simulation: no rendering, no frame time.
//!
//! - A tile **collides** when its kind's `collides` def is true (every kind
//!   but Space and Open). Tiles are whole squares, or what a shaped wall
//!   fills of one ([`shaped`]), turned with their grid;
//!   two tiles that only touch along an edge or at a corner do not collide
//!   ([`CONTACT_SLACK`] absorbs the rounding of turned transforms).
//! - Two grids collide only where they have levels on one world level, and
//!   never within one dock tree (it moves as one).
//! - How deep a pose overlaps is the sum, over every pair of colliding
//!   tiles, of how far the two squares overlap along their axis of least
//!   overlap ([`geometry`]). A move is blocked where that sum would grow,
//!   so a ship already overlapping something can still back out of it
//!   ([`motion`]).
//! - Every hit is reported as a [`TileImpact`] on each of the two tiles,
//!   for the tile-damage system ([`crate::game::systems::tile_damage_system`]),
//!   which does nothing with it yet.

pub mod geometry;
pub mod motion;
mod shaped;

use crate::game::defs::Defs;
use crate::game::grid::{GridId, GridTransform, Grids, TRANSFORM_UNITS_PER_TILE};
use crate::game::sector::SectorId;
use crate::game::world::{TileKind, TileMap, TileShape};

pub use motion::{fly, Flown};

/// How much two tile squares may overlap (in 1/65536 tiles) and still only
/// touch: turned transforms round to the nearest unit, so two grids
/// docked edge to edge at an angle can read a few units of overlap.
pub const CONTACT_SLACK: i64 = 8;

/// Whether each tile kind collides, by `kind as usize`.
pub type Collides = [bool; TileKind::ALL.len()];

/// Each tile kind's `collides` def, by `kind as usize`.
pub fn collides_by_kind(defs: &Defs) -> Collides {
    let mut out = [false; TileKind::ALL.len()];
    for kind in TileKind::ALL {
        out[kind as usize] = defs.tile(kind).collides;
    }
    out
}

/// One tile of one grid: the grid, the level and the tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TileRef {
    /// The grid.
    pub grid: GridId,
    /// The level of that grid.
    pub z: i16,
    /// The tile, in that grid's coordinates.
    pub tile: (u16, u16),
}

/// A tile hit in a collision. `strength` is the closing speed of the two
/// grids, in 1/65536 tiles per tick (their velocities' difference; turning
/// is not counted yet), so damage can scale with speed later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TileImpact {
    /// The tile hit.
    pub at: TileRef,
    /// The closing speed, in 1/65536 tiles per tick.
    pub strength: u32,
}

/// The impacts of this tick, in the order the moves were resolved. Filled
/// by flight and drained by the tile-damage system in the same tick, so it
/// is never saved.
#[derive(Debug, Default, Clone, bevy_ecs::system::Resource)]
pub struct TileImpacts(pub Vec<TileImpact>);

/// A pair of colliding tiles: one of the moving tree, one of another grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Contact {
    /// The moving tree's tile.
    pub moving: TileRef,
    /// The other grid's tile.
    pub other: TileRef,
}

/// The colliding tiles of one level of a moving grid, found once per move.
pub(crate) struct SolidLevel {
    grid: GridId,
    z: i16,
    size: (u16, u16),
    /// Each with its shape, if it does not fill its square.
    tiles: Vec<((u16, u16), Option<TileShape>)>,
}

/// Every colliding tile of every grid of `tree`, by grid then level.
pub(crate) fn solid_levels(grids: &Grids, tree: &[GridId], collides: &Collides) -> Vec<SolidLevel> {
    let mut out = Vec::new();
    for &id in tree {
        let Some(grid) = grids.get(id) else { continue };
        for (z, level) in grid.levels.iter() {
            let tiles = solid_tiles(&level.tile_map, collides);
            if !tiles.is_empty() {
                out.push(SolidLevel {
                    grid: id,
                    z,
                    size: (level.tile_map.width(), level.tile_map.height()),
                    tiles,
                });
            }
        }
    }
    out
}

/// The colliding tiles of a map, row-major.
fn solid_tiles(map: &TileMap, collides: &Collides) -> Vec<((u16, u16), Option<TileShape>)> {
    let (tiles, _) = map.cells();
    let w = usize::from(map.width());
    tiles
        .iter()
        .enumerate()
        .filter(|(_, k)| collides[**k as usize])
        .map(|(i, _)| ((i % w) as u16, (i / w) as u16))
        .map(|(x, y)| ((x, y), map.shape(x, y)))
        .collect()
}

/// How deep the moving tree overlaps every other grid of `sector` with its
/// root at `root_pose`, and, when `contacts` is given, every colliding pair.
/// `tree` is every grid of the moving tree; `solids` its colliding tiles.
pub(crate) fn overlap_at(
    grids: &Grids,
    sector: SectorId,
    tree: &[GridId],
    solids: &[SolidLevel],
    root_pose: &GridTransform,
    collides: &Collides,
    mut contacts: Option<&mut Vec<Contact>>,
) -> i128 {
    let mut depth = 0i128;
    for solid in solids {
        let pose = crate::game::dock::pose_under_root(grids, solid.grid, root_pose);
        let world_z = i32::from(pose.level) + i32::from(solid.z);
        for other in grids.in_sector(sector).filter(|g| !tree.contains(&g.id)) {
            let Ok(oz) = i16::try_from(world_z - i32::from(other.transform.level)) else {
                continue;
            };
            let Some(level) = other.level(oz) else {
                continue;
            };
            let rel = pose.relative_to(&other.transform);
            let found = geometry::level_overlap(solid, &rel, &level.tile_map, collides, |m, o| {
                if let Some(out) = contacts.as_deref_mut() {
                    out.push(Contact {
                        moving: TileRef {
                            grid: solid.grid,
                            z: solid.z,
                            tile: m,
                        },
                        other: TileRef {
                            grid: other.id,
                            z: oz,
                            tile: o,
                        },
                    });
                }
            });
            depth += found;
        }
    }
    depth
}

/// Fixed-point units in half a tile.
pub(crate) const HALF_TILE: i64 = TRANSFORM_UNITS_PER_TILE / 2;

#[cfg(test)]
mod tests;
