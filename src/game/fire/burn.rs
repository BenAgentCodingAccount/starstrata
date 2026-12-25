//! Catching fire and burning (see the module docs of `crate::game::fire`).

use std::collections::HashSet;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::world::World;

use super::blast::explode_at;
use super::{spread, tiles, Burning, ItemCondition, TileFire};
use crate::game::activity::other::{fire, Fire};
use crate::game::atmosphere::{Gas, GasMix};
use crate::game::defs::{BurnDef, Defs};
use crate::game::equipment::Contents;
use crate::game::grid::Grids;
use crate::game::medical::exposure::air_at;
use crate::game::read::with;
use crate::game::schedule::{with_grids, TickCount};
use crate::game::world::{Item, PersistId, Position};

/// Fire system: every loose item that burns, by `PersistId`. One on fire
/// burns a tick ([`burn_tick`]). One not on fire catches, with oxygen
/// enough, when its tile's air is at its `ignite_temp`, or when something
/// on its tile was burning at the start of the tick: flames touch what
/// shares their tile, which the tile's air, a whole tile's average,
/// doesn't show. Then the fires on tiles burn, and on the ticks for it
/// (`fire.ron` `spread_every`) fire spreads.
pub fn fire_system(world: &mut World) {
    let mut lit = world.query_filtered::<(), With<Burning>>();
    let mut tiles_lit = world.query_filtered::<(), With<TileFire>>();
    let any_lit = lit.iter(world).next().is_some() || tiles_lit.iter(world).next().is_some();
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    with_grids(world, |world, grids| {
        // Nothing catches without flames or hot air somewhere.
        let any_heat = grids
            .iter()
            .any(|g| g.levels.iter().any(|(_, l)| l.atmos.heat_unsettled()));
        if !any_lit && !any_heat {
            return;
        }
        let found = loose_burnables(world);
        let flames: HashSet<Position> = found
            .iter()
            .filter(|(item, ..)| world.get::<Burning>(*item).is_some())
            .map(|&(_, at, _)| at)
            .chain(tiles::all(world).into_iter().map(|(_, at, _)| at))
            .collect();
        for (item, at, def) in found {
            let air = air_at(grids, at);
            if world.get::<Burning>(item).is_some() {
                burn_tick(world, grids, item, at, def, air);
            } else if (air.temperature >= def.ignite_temp || flames.contains(&at))
                && has_oxygen(world, air)
            {
                set_alight(world, item);
            }
        }
        for (fire, at, state) in tiles::all(world) {
            tiles::burn_tick(world, grids, fire, at, state);
        }
        let every = u64::from(world.resource::<Defs>().fire.spread_every);
        if tick.is_multiple_of(every) {
            let mut burning: Vec<Position> = flames.into_iter().collect();
            burning.sort_unstable_by_key(|p| (p.grid, p.z, p.y, p.x));
            spread::spread(world, grids, &burning);
            spread::catch_in_heat(world, grids);
        }
    });
}

/// Every item lying loose whose kind burns, with where it is and how it
/// burns, by `PersistId`.
pub(super) fn loose_burnables(world: &World) -> Vec<(Entity, Position, BurnDef)> {
    let defs = world.resource::<Defs>();
    // Each kind's, by id: one lookup per item, not a search.
    let mut by_kind: Vec<Option<BurnDef>> = Vec::new();
    for d in &defs.items {
        let at = usize::from(d.id);
        if by_kind.len() <= at {
            by_kind.resize(at + 1, None);
        }
        by_kind[at] = d.burns;
    }
    let mut found: Vec<(u64, Entity, Position, BurnDef)> = with::<Item>(world)
        .filter_map(|(e, item)| {
            let def = (*by_kind.get(usize::from(item.item_type_id))?)?;
            Some((e.get::<PersistId>()?.0, e.id(), *e.get::<Position>()?, def))
        })
        .collect();
    found.sort_unstable_by_key(|f| f.0);
    found
        .into_iter()
        .map(|(_, e, at, def)| (e, at, def))
        .collect()
}

/// Whether `air` has the oxygen a fire needs: its partial pressure at
/// least `fire.ron` `min_oxygen_pa` (and some oxygen at all).
pub(super) fn has_oxygen(world: &World, air: GasMix) -> bool {
    let min = u64::from(world.resource::<Defs>().fire.min_oxygen_pa);
    air.amounts[Gas::O2.index()] > 0 && oxygen_pa(air) >= min
}

/// The partial pressure of oxygen in `air`, in pascals: the pressure
/// the oxygen alone would have ([`GasMix::pressure_pa`]).
fn oxygen_pa(air: GasMix) -> u64 {
    let mut o2 = GasMix::empty();
    o2.amounts[Gas::O2.index()] = air.amounts[Gas::O2.index()];
    o2.temperature = air.temperature;
    o2.pressure_pa()
}

/// Set `item` on fire: it burns from where it left off, or from its
/// kind's whole `burn_ticks`. Nothing for a kind that doesn't burn.
pub fn set_alight(world: &mut World, item: Entity) {
    let kind = world.get::<Item>(item).map(|i| i.item_type_id);
    let Some(def) = kind.and_then(|k| world.resource::<Defs>().burns(k)) else {
        return;
    };
    let condition = world.get::<ItemCondition>(item).copied();
    let condition = condition.unwrap_or(ItemCondition {
        burn_left: def.burn_ticks,
    });
    world.entity_mut(item).insert((condition, Burning));
    if let Some(&at) = world.get::<Position>(item) {
        fire(world, item, at, Fire::Caught);
    }
}

/// What a tick of burning does to the air at `at`.
pub(super) fn burn_air(grids: &mut Grids, at: Position, def: BurnDef) {
    let level = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z));
    if let Some(level) = level {
        level
            .atmos
            .convert_gas(at.x, at.y, Gas::O2, Gas::CO2, def.oxygen);
        level.atmos.add_heat(at.x, at.y, def.heat);
    }
}

/// One tick of `item` burning at `at`: out without oxygen; else its
/// oxygen turns into carbon dioxide, its heat warms the tile, and a tick
/// of it is gone. Burnt through, it is gone ([`burn_out`]).
fn burn_tick(
    world: &mut World,
    grids: &mut Grids,
    item: Entity,
    at: Position,
    def: BurnDef,
    air: GasMix,
) {
    if !has_oxygen(world, air) {
        world.entity_mut(item).remove::<Burning>();
        fire(world, item, at, Fire::WentOut);
        return;
    }
    burn_air(grids, at, def);
    let left = world.get::<ItemCondition>(item).map_or(0, |c| c.burn_left);
    let left = left.saturating_sub(1);
    world
        .entity_mut(item)
        .insert(ItemCondition { burn_left: left });
    if left == 0 {
        burn_out(world, grids, item, at);
    }
}

/// `item` has burnt through at `at`: what it held falls out onto the
/// tile, it is gone, and if its kind `explodes`, it blows up. A stack
/// claimed for a blueprint goes with its claim, so the blueprint needs
/// it again (`crate::game::blueprint::missing_materials`).
fn burn_out(world: &mut World, grids: &mut Grids, item: Entity, at: Position) {
    let held = world
        .get::<Contents>(item)
        .map_or(Vec::new(), |c| c.0.clone());
    for inside in held {
        world.entity_mut(inside).insert(at);
    }
    let kind = world.get::<Item>(item).map(|i| i.item_type_id);
    let blast = kind.and_then(|k| world.resource::<Defs>().explodes(k));
    let end = match blast {
        Some(_) => Fire::Exploded,
        None => Fire::BurntUp,
    };
    fire(world, item, at, end);
    world.despawn(item);
    if let Some(blast) = blast {
        explode_at(world, grids, at, blast);
    }
}
