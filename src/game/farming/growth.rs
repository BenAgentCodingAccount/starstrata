//! What plants do by themselves: drink, breathe, grow, ail and mend.

use bevy_ecs::world::World;

use super::{Plant, Strain, Tray, FULL_HEALTH};
use crate::game::atmosphere::Gas;
use crate::game::defs::{CropsDef, Defs};
use crate::game::grid::{Grid, Grids};
use crate::game::level::Level;
use crate::game::pipes::water;
use crate::game::schedule::TickCount;
use crate::game::world::TileKind;

/// A step of every tray, by grid, level and tile, on the ticks for it.
pub(super) fn grow_all(world: &World, grids: &mut Grids) {
    let tick = world.get_resource::<TickCount>().map_or(0, |t| t.0);
    let defs = world.resource::<Defs>();
    if !(tick + 1).is_multiple_of(u64::from(defs.crops.tray.step_s) * 10) {
        return;
    }
    for grid in grids.iter_mut() {
        step_grid(defs, grid);
    }
}

fn step_grid(defs: &Defs, grid: &mut Grid) {
    let zs: Vec<i16> = grid.levels.iter().map(|(z, _)| z).collect();
    for z in zs {
        let Some(level) = grid.level_mut(z).filter(|l| !l.trays.is_empty()) else {
            continue;
        };
        let mut trays = std::mem::take(&mut level.trays);
        // A tray taken down or broken takes its plant with it.
        let map = &level.tile_map;
        trays.retain(|&(x, y), _| map.tile(x, y) == Some(TileKind::Hydroponics));
        for (&at, tray) in &mut trays {
            drink(defs, grid, (z, at), tray);
            if let Some(level) = grid.level_mut(z) {
                step(&defs.crops, level, at, tray);
            }
        }
        if let Some(level) = grid.level_mut(z) {
            level.trays = trays;
        }
    }
}

/// The tray fills up from the pipe under or beside it.
fn drink(defs: &Defs, grid: &mut Grid, (z, at): (i16, (u16, u16)), tray: &mut Tray) {
    let room = defs.crops.tray.holds_ml.saturating_sub(tray.water);
    if tray.plant.is_some() && room > 0 {
        let got = water::draw(&mut grid.pipes, &defs.pipes, z, at, u64::from(room));
        tray.water += got as u32;
    }
}

/// A step of the plant in `tray`, at `at` of `level`.
pub(super) fn step(def: &CropsDef, level: &mut Level, at: (u16, u16), tray: &mut Tray) {
    let Some(plant) = tray.plant.as_mut().filter(|p| p.health > 0) else {
        return;
    };
    let Some(crop) = def.crop(plant.crop) else {
        return;
    };
    let rules = &def.tray;
    let ripe = plant.permille(crop) == 1000;
    plant.untended = plant.untended.saturating_add(rules.step_s);
    plant.ripe_for = match ripe {
        true => plant.ripe_for.saturating_add(rules.step_s),
        false => 0,
    };
    let watered = tray.water >= rules.drinks_ml;
    tray.water = tray.water.saturating_sub(rules.drinks_ml);
    plant.strains = strains(def, level, at, plant, watered);
    let costs: u32 = plant.strains.iter().map(|&s| def.cost(s)).sum();
    let health = u32::from(plant.health);
    plant.health = match costs {
        0 => (health + rules.mends).min(u32::from(FULL_HEALTH)),
        costs => health.saturating_sub(costs),
    } as u16;
    let stopped = |s: &Strain| !matches!(s, Strain::Untended | Strain::Rotting);
    if plant.strains.iter().any(stopped) {
        return;
    }
    if !ripe {
        // Half as fast at its worst.
        let pace = 50 + u32::from(plant.health) * 50 / u32::from(FULL_HEALTH);
        plant.grown = plant.grown.saturating_add(rules.step_s * pace);
    }
    let (x, y) = at;
    let gas = rules.breathes;
    level.atmos.convert_gas(x, y, Gas::CO2, Gas::O2, gas);
}

/// What is bad for `plant` now.
fn strains(
    def: &CropsDef,
    level: &Level,
    (x, y): (u16, u16),
    plant: &Plant,
    watered: bool,
) -> Vec<Strain> {
    let rules = &def.tray;
    let air = level.atmos.mix(x, y);
    let airless = air.pressure_pa() < rules.least_pa;
    let lit = level.power.powered.binary_search(&(x, y)).is_ok();
    [
        (!watered, Strain::Dry),
        (plant.untended >= rules.neglected_s, Strain::Untended),
        (!lit, Strain::Dark),
        (!airless && air.temperature < rules.cold_ck, Strain::Cold),
        (!airless && air.temperature > rules.hot_ck, Strain::Hot),
        (airless, Strain::NoAir),
        (plant.ripe_for >= rules.rots_s, Strain::Rotting),
    ]
    .into_iter()
    .filter_map(|(so, strain)| so.then_some(strain))
    .collect()
}
