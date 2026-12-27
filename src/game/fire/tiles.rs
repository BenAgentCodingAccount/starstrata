//! Fires on tiles: furniture that burns (`tiles.ron` `burns`), crops in
//! their trays, and what sparks lit, which burns by itself for a while
//! (`fire.ron` `sparks`).

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use serde::{Deserialize, Serialize};

use super::burn::{burn_air, has_oxygen};
use super::has_what_burns;
use crate::game::activity::other::{tile_fire, Fire};
use crate::game::attack::Attack;
use crate::game::defs::{BurnDef, Defs};
use crate::game::grid::Grids;
use crate::game::level::Level;
use crate::game::medical::exposure::air_at;
use crate::game::medical::DamageKind;
use crate::game::read::with;
use crate::game::structure_damage::hit_tile;
use crate::game::workplace::level_of;
use crate::game::world::{PersistId, Position, TileKind};

/// More damage than any tile takes, to break what burnt through.
const ALL_OF_IT: u32 = 1_000_000;

/// A fire on the tile its entity is at. Saved.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileFire {
    /// Ticks it still burns.
    pub left: u16,
    /// Lit by sparks: it burns without anything there that would.
    pub sparks: bool,
}

/// How what stands on the tile `at` of `level` burns, if it does; a tray
/// only with a crop in it.
pub fn burns(defs: &Defs, level: &Level, at: (u16, u16)) -> Option<BurnDef> {
    let kind = level.tile_map.tile(at.0, at.1)?;
    let def = defs.tile(kind).burns?;
    let bare = kind == TileKind::Hydroponics
        && crate::game::farming::tray(level, at).is_none_or(|t| t.plant.is_none());
    let make = defs.make(level.tile_map.made_top(at.0, at.1));
    (!bare).then(|| make.burns(def))
}

/// The fire on the tile `at`, if there is one.
pub fn fire_at(world: &World, at: Position) -> Option<Entity> {
    let mut here = with::<TileFire>(world).filter(|(e, _)| e.get::<Position>() == Some(&at));
    here.next().map(|(e, _)| e.id())
}

/// Every fire on a tile, by `PersistId`.
pub(super) fn all(world: &World) -> Vec<(Entity, Position, TileFire)> {
    let mut found: Vec<(u64, Entity, Position, TileFire)> = with::<TileFire>(world)
        .filter_map(|(e, fire)| {
            Some((
                e.get::<PersistId>()?.0,
                e.id(),
                *e.get::<Position>()?,
                *fire,
            ))
        })
        .collect();
    found.sort_unstable_by_key(|f| f.0);
    found.into_iter().map(|(_, e, at, f)| (e, at, f)).collect()
}

/// Set light to the tile at `at`: what stands there, else with `sparks` a
/// fire of its own. Whether it caught: not without oxygen, and not twice.
pub fn kindle(world: &mut World, grids: &Grids, at: Position, sparks: bool) -> bool {
    if fire_at(world, at).is_some() || !has_oxygen(world, air_at(grids, at)) {
        return false;
    }
    let defs = world.resource::<Defs>();
    let furniture = level_of(grids, at).and_then(|l| burns(defs, l, at.xy()));
    let def = furniture.or(sparks.then_some(defs.fire.sparks));
    let Some(def) = def else {
        return false;
    };
    let fire = TileFire {
        left: def.burn_ticks,
        sparks: furniture.is_none(),
    };
    crate::game::spawn_with_id(world, (at, fire));
    tile_fire(
        world,
        at,
        name_at(world, grids, at, fire).as_deref(),
        Fire::Caught,
    );
    true
}

/// What burns, for the log; `None` for a fire of its own.
fn name_at(world: &World, grids: &Grids, at: Position, fire: TileFire) -> Option<String> {
    let level = level_of(grids, at).filter(|_| !fire.sparks)?;
    let defs = world.resource::<Defs>();
    let plant = crate::game::farming::tray(level, at.xy()).and_then(|t| t.plant.as_ref());
    if let Some(crop) = plant.and_then(|p| defs.crops.crop(p.crop)) {
        return Some(format!("{} crop", crop.name));
    }
    defs.tile_name_at(&level.tile_map, at.x, at.y)
        .map(|n| n.to_string())
}

/// A tick of the fire `who` on the tile `at`: out without oxygen, or with
/// what burnt gone; burnt through, what stood there is gone.
pub(super) fn burn_tick(
    world: &mut World,
    grids: &mut Grids,
    who: Entity,
    at: Position,
    fire: TileFire,
) {
    let defs = world.resource::<Defs>();
    let def = match fire.sparks {
        true => Some(defs.fire.sparks),
        false => level_of(grids, at).and_then(|l| burns(defs, l, at.xy())),
    };
    let Some(def) = def else {
        world.despawn(who);
        return;
    };
    let name = |world: &World, grids: &Grids| name_at(world, grids, at, fire);
    if !has_oxygen(world, air_at(grids, at)) {
        let name = name(world, grids);
        tile_fire(world, at, name.as_deref(), Fire::WentOut);
        world.despawn(who);
        return;
    }
    burn_air(grids, at, def);
    let left = fire.left.saturating_sub(1);
    if left > 0 {
        world.entity_mut(who).insert(TileFire { left, ..fire });
        return;
    }
    let name = name(world, grids);
    tile_fire(world, at, name.as_deref(), Fire::BurntUp);
    world.despawn(who);
    if !fire.sparks {
        burn_through(world, grids, at);
    }
}

/// What stood at `at` is gone: a crop from its tray, or the furniture,
/// which the player's crew then build again.
fn burn_through(world: &mut World, grids: &mut Grids, at: Position) {
    let level = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z));
    if let Some(tray) = level.and_then(|l| l.trays.get_mut(&at.xy())) {
        tray.plant = None;
        tray.done = 0;
        return;
    }
    let _ = hit_tile(world, grids, at, Attack::new(ALL_OF_IT, DamageKind::Burn));
}

/// Whether anything on the tile `at` could catch fire now: furniture that
/// isn't alight, or a loose item.
pub(super) fn could_catch(world: &World, grids: &Grids, at: Position) -> bool {
    let defs = world.resource::<Defs>();
    let furniture = level_of(grids, at).is_some_and(|l| burns(defs, l, at.xy()).is_some());
    (furniture && fire_at(world, at).is_none()) || has_what_burns(world, at)
}
