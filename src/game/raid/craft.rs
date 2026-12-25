//! The raiders' ship: a narrow boarding craft with its airlock in its nose,
//! so it fits against any stretch of hull.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;

use crate::game::ai::raiders::spawn_raider;
use crate::game::atmosphere::Atmosphere;
use crate::game::defs::Defs;
use crate::game::demo_scene::plan::Plan;
use crate::game::dock::PortRef;
use crate::game::equipment::{EquipSlot, Equipment};
use crate::game::grid::{GridId, GridOwner, GridTransform, Grids};
use crate::game::level::{Level, Levels};
use crate::game::power::fuel::ReactorFuel;
use crate::game::sector::SectorId;
use crate::game::spawn_with_id;
use crate::game::world::{Decoration, PersistId, Position, TileKind, TileMap, Underlay};

/// What the ship is called.
pub const CRAFT_NAME: &str = "Raider craft";

const PLAN: Plan = Plan {
    origin: (0, 0),
    rows: &[
        "##A##", //
        "#[=]#", //
        "#===#", //
        "#=H=#", //
        "#[=]#", //
        "#S==#", //
        "#===#", //
        "##o##", //
        "*J*J*", //
    ],
};

/// The airlock in its nose.
const PORT: (u16, u16) = (2, 0);

/// Tiles either side of the port it takes up, and how long it is.
pub(super) const HALF_WIDTH: i64 = 2;
pub(super) const LENGTH: u16 = 9;

/// Its reactor (two tiles by two), and how much fuel is in it: full.
const REACTOR: (u16, u16) = (2, 5);
const FUEL: u32 = 24_000;

/// The backpack.
const BACKPACK: u16 = 18;

/// Where the raiders stand, those nearest the airlock first.
pub(super) const PLACES: [(u16, u16); 7] = [(2, 1), (1, 1), (3, 1), (2, 2), (1, 2), (3, 2), (2, 4)];

/// The most it carries.
pub const MOST: u16 = PLACES.len() as u16;

/// Its port, were it grid `ship`.
pub(crate) fn port(ship: GridId) -> PortRef {
    PortRef {
        grid: ship,
        tile: PORT,
        z: 0,
        normal: (0, -1),
    }
}

/// Put one at `at`, built by `plan`, called `name`, with nobody in it.
pub(crate) fn spawn(
    world: &mut World,
    grids: &mut Grids,
    (sector, at): (SectorId, GridTransform),
    side: GridOwner,
    (name, plan): (&str, &Plan),
) -> GridId {
    let rows = plan.rows;
    let mut map = TileMap::filled(rows[0].len() as u16, rows.len() as u16, TileKind::Floor);
    map.set_underlay(Underlay::Space);
    plan.draw(&mut map);
    let mut level = Level::new(map);
    level.atmos = Atmosphere::new_filled(&level.tile_map);
    let id = grids.spawn_grid(Levels::single(level), at, false);
    let reactor = Position::new(id, REACTOR.0, REACTOR.1, 0);
    spawn_with_id(world, (reactor, Decoration { kind: 1 }, ReactorFuel(FUEL)));
    if let Some(grid) = grids.get_mut(id) {
        grid.sector = sector;
        grid.owner = side;
        grid.name = name.to_string();
        crate::game::sector::fit_out(world, grid);
    }
    id
}

/// Put one at `at` with `people` raiders of `side` in it. Returns it and
/// them, by `PersistId`.
pub(super) fn spawn_raiders(
    world: &mut World,
    grids: &mut Grids,
    at: (SectorId, GridTransform),
    side: GridOwner,
    people: u16,
) -> (GridId, Vec<u64>) {
    let id = spawn(world, grids, at, side, (CRAFT_NAME, &PLAN));
    let crew = PLACES
        .iter()
        .take(usize::from(people))
        .map(|&(x, y)| {
            let who = spawn_raider(world, Position::new(id, x, y, 0), side);
            give_bag(world, who);
            who
        })
        .collect::<Vec<_>>();
    let ids = crew
        .into_iter()
        .filter_map(|who| world.get::<PersistId>(who).map(|p| p.0))
        .collect();
    (id, ids)
}

/// Something for `who` to carry loot in, on their back.
fn give_bag(world: &mut World, who: Entity) {
    let bag = world.resource::<Defs>().new_item(BACKPACK, 1);
    let bag = spawn_with_id(world, bag);
    if let Some(mut worn) = world.get_mut::<Equipment>(who) {
        worn.set(EquipSlot::Back, Some(bag));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_as_big_as_the_way_in_is_checked_for_and_everyone_fits() {
        let rows = PLAN.rows;
        assert_eq!(rows.len(), usize::from(LENGTH));
        assert!(rows.iter().all(|r| r.len() as i64 == 2 * HALF_WIDTH + 1));
        assert_eq!(rows[0].as_bytes()[usize::from(PORT.0)], b'A');
        for (x, y) in PLACES {
            let tile = rows[usize::from(y)].as_bytes()[usize::from(x)];
            assert!(b"=.[]".contains(&tile));
            assert!(y < REACTOR.1);
        }
    }
}
