//! Damaging structures (`docs/design/projectiles.md`, decision 11): the
//! one rule every attack on a tile goes through, guns first, melee and
//! thrown items later.
//!
//! An [`Attack`] carries damage, its kind and a demolition multiplier that
//! counts only against structures. The tile's kind, or its material, has a
//! [`crate::game::defs::Toughness`]: the attack's damage, times its
//! demolition, less what the tile resists, must pass the tile's threshold
//! to count at all, however often it lands. What counts comes off the
//! tile's integrity (kept on its `TileMap`, see
//! [`crate::game::world::TileMap::damage`]); at none left the tile breaks
//! ([`crate::game::construction::break_tile`]). A kind with no toughness
//! never breaks. A powered one may throw sparks that burn as it breaks
//! ([`crate::game::fire::spread`]).

pub mod auto;
mod stage;

pub use stage::DamageStage;

use bevy_ecs::world::World;

use crate::game::attack::Attack;
use crate::game::defs::{Defs, Toughness};
use crate::game::grid::Grids;
use crate::game::workplace::level_of;
use crate::game::world::{Position, TileKind};

/// What a hit did to a tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileHit {
    /// Its kind never breaks (or there is no tile there).
    Unbreakable,
    /// Too weak to pass its threshold: nothing happened.
    Deflected,
    /// It took damage and has `left` integrity.
    Damaged {
        /// Integrity it has left.
        left: u32,
    },
    /// It broke: it was `was`, and is now what it leaves.
    Broken {
        /// The kind it was.
        was: TileKind,
    },
}

/// The damage `attack` does against `toughness`: its damage times its
/// demolition, less the resisted percent; nothing when that is at or below
/// the threshold.
pub fn damage_against(toughness: &Toughness, attack: &Attack) -> u32 {
    let raw = u64::from(attack.damage) * u64::from(attack.demolition_pct) / 100;
    let resist = u64::from(toughness.resist_pct(attack.kind).min(100));
    let dealt = raw * (100 - resist) / 100;
    if dealt <= u64::from(toughness.threshold) {
        0
    } else {
        u32::try_from(dealt).unwrap_or(u32::MAX)
    }
}

/// Hit the tile at `at` with `attack`. A tile it breaks becomes its
/// wreck or what deconstructing it leaves; its debris, what lay on a subfloor that went
/// and the cost of wall fixtures that came down are left on the ground
/// there with what a construction site on it cost, and items are pushed
/// off it if it now blocks. On the player's grid its mending is planned
/// ([`auto`]).
pub fn hit_tile(world: &mut World, grids: &mut Grids, at: Position, attack: Attack) -> TileHit {
    let map = level_of(grids, at).map(|l| &l.tile_map);
    let material = map.and_then(|m| m.material(at.x, at.y));
    let made = map.and_then(|m| m.made_top(at.x, at.y)).cloned();
    let shape = map.and_then(|m| m.shape(at.x, at.y));
    let hit = harm_tile(world, grids, at, attack);
    if let TileHit::Broken { was } = hit {
        let name = world.resource::<Defs>().tile_name_of(was, material);
        let name = name.to_string();
        crate::game::activity::build::destroyed(world, at, &name);
        crate::game::fire::spread::broke(world, grids, at, was);
    }
    auto::plan_mending(world, grids, at, hit, (material, made, shape));
    hit
}

/// [`hit_tile`]'s harm to the tile.
fn harm_tile(world: &mut World, grids: &mut Grids, at: Position, attack: Attack) -> TileHit {
    let Some(grid) = grids.get_mut(at.grid) else {
        return TileHit::Unbreakable;
    };
    let below = grid
        .level(at.z - 1)
        .and_then(|l| l.tile_map.tile(at.x, at.y));
    let Some(level) = grid.level_mut(at.z) else {
        return TileHit::Unbreakable;
    };
    let map = &mut level.tile_map;
    let Some(kind) = map.tile(at.x, at.y) else {
        return TileHit::Unbreakable;
    };
    let defs = world.resource::<Defs>();
    let Some(toughness) = defs.toughness_at(map, at.x, at.y) else {
        return TileHit::Unbreakable;
    };
    let dealt = damage_against(&toughness, &attack);
    if dealt == 0 {
        return TileHit::Deflected;
    }
    let lost = map.damage(at.x, at.y).saturating_add(dealt);
    if lost < toughness.integrity {
        let left = toughness.integrity - lost;
        let _ = map.set_damage(at.x, at.y, lost);
        return TileHit::Damaged { left };
    }
    let mut left_behind = crate::game::construction::break_tile(defs, map, at.x, at.y, below);
    left_behind.extend(crate::game::systems::settle_changed_tile(world, map, at));
    let (cost, fitted) = crate::game::systems::clear_site(world, at);
    left_behind.extend(cost);
    // Ground under the broken tile: it may now block (taken down to Space).
    crate::game::systems::put_down_near(world, map, at, left_behind);
    crate::game::crafting::parts::put_near_on(world, map, at, fitted);
    TileHit::Broken { was: kind }
}

#[cfg(test)]
mod tests;
