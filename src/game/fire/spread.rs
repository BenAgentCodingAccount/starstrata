//! Fire spreading over gaps, and what starts one: shots, broken machines
//! and reactors gone wrong. All chances are in `fire.ron`.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use super::tiles::{self, burns, could_catch, kindle};
use super::{set_alight, Burning};
use crate::game::defs::Defs;
use crate::game::grid::Grids;
use crate::game::medical::exposure::air_at;
use crate::game::rng::SimRng;
use crate::game::sight::in_sight;
use crate::game::workplace::level_of;
use crate::game::world::{Position, TileKind};

/// Whether something with a chance of `pct` percent happens.
fn chance(world: &mut World, pct: u32) -> bool {
    pct > 0 && world.resource_mut::<SimRng>().range(1, 100) <= pct
}

/// Set light to everything that burns at `at`. Whether anything caught.
fn light(world: &mut World, grids: &Grids, at: Position, sparks: bool) -> bool {
    let items: Vec<Entity> = super::burn::loose_burnables(world)
        .into_iter()
        .filter(|&(item, p, _)| p == at && world.get::<Burning>(item).is_none())
        .map(|(item, ..)| item)
        .collect();
    let mut caught = kindle(world, grids, at, sparks && items.is_empty());
    if super::burn::has_oxygen(world, air_at(grids, at)) {
        for item in items {
            set_alight(world, item);
            caught = true;
        }
    }
    caught
}

/// Each of the `burning` tiles may set light to what is near and in sight
/// of it, the less likely the farther.
pub(super) fn spread(world: &mut World, grids: &Grids, burning: &[Position]) {
    let (reach, pct) = {
        let def = &world.resource::<Defs>().fire;
        (i32::from(def.spread_reach), def.spread_pct)
    };
    for &from in burning {
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let away = (dx * dx + dy * dy) as u32;
                let to = near(from, dx, dy).filter(|_| away > 0);
                let Some(to) = to.filter(|&to| could_catch(world, grids, to)) else {
                    continue;
                };
                let defs = world.resource::<Defs>();
                let seen =
                    level_of(grids, from).is_some_and(|l| in_sight(defs, l, from.xy(), to.xy()));
                if seen && chance(world, pct / away) {
                    light(world, grids, to, false);
                }
            }
        }
    }
}

fn near(at: Position, dx: i32, dy: i32) -> Option<Position> {
    let x = u16::try_from(i32::from(at.x) + dx).ok()?;
    let y = u16::try_from(i32::from(at.y) + dy).ok()?;
    Some(at.with_xy(x, y))
}

/// Furniture in air hot enough catches fire by itself.
pub(super) fn catch_in_heat(world: &mut World, grids: &Grids) {
    let defs = world.resource::<Defs>();
    let mut hot = Vec::new();
    for grid in grids.iter() {
        let levels = grid.levels.iter();
        for (z, level) in levels.filter(|(_, l)| l.atmos.heat_unsettled()) {
            for y in 0..level.tile_map.height() {
                for x in 0..level.tile_map.width() {
                    let def = burns(defs, level, (x, y));
                    let caught =
                        def.is_some_and(|d| level.atmos.mix(x, y).temperature >= d.ignite_temp);
                    if caught {
                        hot.push(Position::new(grid.id, x, y, z));
                    }
                }
            }
        }
    }
    for at in hot {
        kindle(world, grids, at, false);
    }
}

/// A shot that burns landed at `at`, coming over `before`: it may set light
/// to what is there.
pub fn scorch(world: &mut World, grids: &Grids, at: Position, before: Option<Position>) {
    let mut there = [Some(at), before].into_iter().flatten();
    if let Some(at) = there.find(|&p| could_catch(world, grids, p)) {
        let pct = world.resource::<Defs>().fire.shot_pct;
        if chance(world, pct) {
            light(world, grids, at, false);
        }
    }
}

/// The tile at `at`, a `was`, broke: one that ran on power may throw sparks
/// that burn.
pub fn broke(world: &mut World, grids: &Grids, at: Position, was: TileKind) {
    let fire = &world.resource::<Defs>().fire;
    let pct = fire.breakdown_pct;
    if world.resource::<Defs>().tile(was).power_draw > 0 && chance(world, pct) {
        light(world, grids, at, true);
    }
}

/// Sparks fly from a machine onto one of the tiles `beside` it.
pub fn throw_sparks(world: &mut World, grids: &Grids, beside: &[Position]) {
    let mut open = beside.to_vec();
    open.retain(|&at| super::burn::has_oxygen(world, air_at(grids, at)));
    open.retain(|&at| tiles::fire_at(world, at).is_none());
    if open.is_empty() {
        return;
    }
    let last = open.len() as u32 - 1;
    let pick = world.resource_mut::<SimRng>().range(0, last) as usize;
    light(world, grids, open[pick], true);
}
