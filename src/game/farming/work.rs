//! What people do at trays.

use bevy_ecs::world::World;

use super::{chore, Chore, Plant, Tray};
use crate::game::activity::other;
use crate::game::defs::{Defs, Work};
use crate::game::equipment::stock;
use crate::game::grid::Grids;
use crate::game::skills;
use crate::game::workplace::{has_site, let_go, workers};
use crate::game::world::{Position, TileKind, WorkingOn};

/// The player's trays with something to do at them, the most pressing
/// first, then by grid, level and tile.
pub fn ready_trays(defs: &Defs, grids: &Grids) -> Vec<Position> {
    let mut found: Vec<(u8, Position)> = Vec::new();
    for grid in grids.iter().filter(|g| g.owner.is_player()) {
        for (z, level) in grid.levels.iter() {
            for (&(x, y), tray) in &level.trays {
                let is_one = level.tile_map.tile(x, y) == Some(TileKind::Hydroponics);
                if let Some(chore) = chore(&defs.crops, tray).filter(|_| is_one) {
                    found.push((chore as u8, Position::new(grid.id, x, y, z)));
                }
            }
        }
    }
    found.sort_by_key(|&(chore, _)| chore);
    found.into_iter().map(|(_, at)| at).collect()
}

/// A tick of work at each tray someone is at.
pub(super) fn work_all(world: &mut World, grids: &mut Grids) {
    let mut at: Vec<Position> = crate::game::read::with::<WorkingOn>(world)
        .map(|(_, on)| on.0)
        .filter(|&at| {
            let level = grids.get(at.grid).and_then(|g| g.level(at.z));
            level.is_some_and(|l| l.tile_map.tile(at.x, at.y) == Some(TileKind::Hydroponics))
        })
        .collect();
    at.sort_unstable_by_key(|at| (at.grid, at.z, at.y, at.x));
    at.dedup();
    for at in at {
        if !has_site(world, at) {
            work_at(world, grids, at);
        }
    }
}

fn work_at(world: &mut World, grids: &mut Grids, at: Position) {
    let def = world.resource::<Defs>().crops.clone();
    let level = grids.get_mut(at.grid).and_then(|g| g.level_mut(at.z));
    let tray = level.and_then(|l| l.trays.get_mut(&at.xy()));
    let Some((tray, chore)) = tray.and_then(|t| chore(&def, t).map(|c| (t, c))) else {
        let_go(world, at);
        return;
    };
    let workers = workers(world, at);
    for &who in &workers {
        tray.done += skills::rate(world, who, Work::Farm);
        skills::practise(world, who, Work::Farm, skills::Amount::Tick);
    }
    let Some(&first) = workers.first() else {
        return;
    };
    if tray.done < def.ticks(chore) * 100 {
        return;
    }
    tray.done = 0;
    let picked = finish(&def, tray, chore);
    if let Some((item, n)) = picked {
        // At the feet of whoever picked it.
        let here = world.get::<Position>(first).copied().unwrap_or(at);
        stock::pile_up(world, here, item, n);
        other::harvested(world, first, item, n);
    }
    for who in workers {
        skills::practise(world, who, Work::Farm, skills::Amount::Done);
        world.entity_mut(who).remove::<WorkingOn>();
    }
}

/// `chore` is done at `tray`; what was picked, and how many.
fn finish(def: &crate::game::defs::CropsDef, tray: &mut Tray, chore: Chore) -> Option<(u16, u16)> {
    match chore {
        Chore::Harvest => {
            let plant = tray.plant.take()?;
            let crop = def.crop(plant.crop)?;
            Some((crop.item, plant.gives(crop)))
        }
        Chore::Clear => {
            tray.plant = None;
            None
        }
        Chore::Plant => {
            tray.plant = tray.sow.map(Plant::new);
            None
        }
        Chore::Tend => {
            if let Some(plant) = &mut tray.plant {
                plant.untended = 0;
            }
            None
        }
    }
}
