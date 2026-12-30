//! The raiders' ship: a finned dart of a boarding craft with its airlock in
//! its narrow nose, so it fits against any stretch of hull.

use bevy_ecs::entity::Entity;
use bevy_ecs::world::Mut;
use bevy_ecs::world::World;

use crate::game::ai::raiders::{shoddy, spawn_raider};
use crate::game::atmosphere::Atmosphere;
use crate::game::defs::Defs;
use crate::game::demo_scene::{plan::Plan, slant_hull};
use crate::game::dock::PortRef;
use crate::game::equipment::{despawn_tree, Contents, EquipSlot, Equipment};
use crate::game::grid::{GridId, GridOwner, GridTransform, Grids};
use crate::game::level::{Level, Levels};
use crate::game::power::fuel::ReactorFuel;
use crate::game::rng::SimRng;
use crate::game::sector::SectorId;
use crate::game::spawn_with_id;
use crate::game::world::{Decoration, PersistId, Position, TileKind, TileMap, Underlay};

/// What the ship is called.
pub const CRAFT_NAME: &str = "Raider craft";

const PLAN: Plan = Plan {
    origin: (0, 0),
    rows: &[
        "**#A#**", //
        "*##=##*", //
        "*#[=]#*", //
        "*#===#*", //
        "##===##", //
        "#[=H==#", //
        "#S===]#", //
        "##===##", //
        "*#===#*", //
        "*#===#*", //
        "###o###", //
        "J*J*J*J", //
    ],
};

/// The airlock in its nose.
pub(super) const PORT: (u16, u16) = (3, 0);

/// Tiles either side of the port it takes up, and how long it is.
pub(super) const HALF_WIDTH: i64 = 3;
pub(super) const LENGTH: u16 = 12;

/// Its reactor (two tiles by two), and how much fuel is in it: full.
const REACTOR: (u16, u16) = (3, 8);
const FUEL: u32 = 36_000;

/// The backpack.
const BACKPACK: u16 = 18;

/// What those who cross over in the open wear on top: the EVA suit and
/// helmet, and an oxygen tank on the suit, full.
const SUIT: [(EquipSlot, u16); 3] = [
    (EquipSlot::OuterSuit, 27),
    (EquipSlot::Head, 28),
    (EquipSlot::SuitStorage, 22),
];

/// What they break in with: charges, or a cutter and spare cells for it, as
/// (item kind, count). The first [`WITH_TOOLS`] of them carry it on their
/// backs.
const CHARGES: [(u16, u16); 1] = [(167, 2)];
const CUTTER: [(u16, u16); 2] = [(111, 1), (89, 2)];
const WITH_TOOLS: usize = 2;

/// Where the raiders stand, those nearest the airlock first.
pub(super) const PLACES: [(u16, u16); 7] = [(3, 1), (3, 2), (2, 2), (4, 2), (3, 3), (2, 3), (4, 3)];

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
    slant_hull(&mut map);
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

/// Put one at `at` with `people` raiders of `side` in it, `suited` for space
/// or not. Returns it and
/// them, by `PersistId`.
pub(super) fn spawn_raiders(
    world: &mut World,
    grids: &mut Grids,
    at: (SectorId, GridTransform),
    side: GridOwner,
    (people, suited): (u16, bool),
) -> (GridId, Vec<u64>) {
    let id = spawn(world, grids, at, side, (CRAFT_NAME, &PLAN));
    let def = world.resource::<Defs>().threats.raid;
    let blast = world.resource_mut::<SimRng>().range(1, 100) <= def.charge_percent.into();
    let crew = PLACES
        .iter()
        .take(usize::from(people))
        .enumerate()
        .map(|(i, &(x, y))| {
            let who = spawn_raider(world, Position::new(id, x, y, 0), side);
            // Loot goes on their back, so the tank does not.
            give(world, who, EquipSlot::Back, BACKPACK);
            for (slot, kind) in SUIT.into_iter().filter(|_| suited) {
                give(world, who, slot, kind);
            }
            if i < WITH_TOOLS {
                for &(kind, count) in if blast { &CHARGES[..] } else { &CUTTER[..] } {
                    pack(world, who, kind, count);
                }
            }
            world.resource_scope(|world, mut rng: Mut<SimRng>| {
                shoddy(world, who, def.gear, &mut rng);
            });
            who
        })
        .collect::<Vec<_>>();
    let ids = crew
        .into_iter()
        .filter_map(|who| world.get::<PersistId>(who).map(|p| p.0))
        .collect();
    (id, ids)
}

/// Put `count` new `kind`, one by one, in the backpack of `who`.
fn pack(world: &mut World, who: Entity, kind: u16, count: u16) {
    let bag = world
        .get::<Equipment>(who)
        .and_then(|e| e.get(EquipSlot::Back));
    let Some(bag) = bag else { return };
    for _ in 0..count {
        let item = world.resource::<Defs>().new_item(kind, 1);
        let item = spawn_with_id(world, item);
        let held = world.get::<Contents>(bag);
        let mut held = held.map_or(Vec::new(), |c| c.0.clone());
        held.push(item);
        world.entity_mut(bag).insert(Contents(held));
    }
}

/// Put a new `kind` in the `slot` of `who`, in place of what is there.
fn give(world: &mut World, who: Entity, slot: EquipSlot, kind: u16) {
    let item = world.resource::<Defs>().new_item(kind, 1);
    let item = spawn_with_id(world, item);
    let old = world.get_mut::<Equipment>(who).and_then(|mut worn| {
        let old = worn.get(slot);
        worn.set(slot, Some(item));
        old
    });
    if let Some(old) = old {
        despawn_tree(world, old);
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
