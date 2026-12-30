//! What must be so however the decks are drawn.

use super::*;
use crate::game::defs::Defs;
use crate::game::dock::{compose, dock, port_normal, undock, DockLink, PortRef};
use crate::game::grid::GridOwner;
use crate::game::objects::{footprint, object_at};
use crate::game::pathfinding::{find_path_across, find_path_out};
use crate::game::routine::{validate_routines, Station};
use crate::game::storage::unit_at;
use crate::game::world::{Heading, Item, Position, StepCooldown};
use crate::game::{pipes, read};

const SHIP: GridId = GridId(1);

fn home() -> GameEngine {
    GameEngine::new_home_station(Defs::builtin().clone(), "")
}

fn ticked(n: u32) -> GameEngine {
    let mut engine = home();
    for _ in 0..n {
        engine.tick();
    }
    engine
}

/// The station's and the shuttle's levels: `(grid, z)`.
const OURS: [(GridId, i16); 4] = [
    (GridId::PRIMARY, -1),
    (GridId::PRIMARY, 0),
    (GridId::PRIMARY, 1),
    (SHIP, 0),
];

fn level(engine: &GameEngine, (grid, z): (GridId, i16)) -> &Level {
    engine.grids().get(grid).unwrap().level(z).unwrap()
}

#[test]
fn all_that_needs_power_has_it_with_some_to_spare() {
    let engine = ticked(2);
    let mut without = Vec::new();
    for on in OURS {
        let level = level(&engine, on);
        let (map, power) = (&level.tile_map, &level.power);
        for &(x, y, wall) in map.fixtures().keys() {
            let kind = map.fixture((x, y, wall)).unwrap().kind;
            let draws = engine.defs().fixture(kind).power_draw > 0;
            if draws && !power.fixture_powered(x, y, wall) {
                without.push(format!("{on:?} ({x}, {y}) {wall:?} {kind:?}"));
            }
        }
        for (x, y) in tiles(map) {
            let kind = map.tile(x, y).unwrap();
            let draws = engine.defs().tile(kind).power_draw > 0;
            let on_now = crate::game::switching::is_on(map, x, y);
            if draws && on_now && !power.powered.contains(&(x, y)) {
                without.push(format!("{on:?} ({x}, {y}) {kind:?}"));
            }
        }
        for net in &power.networks {
            let spare = net.demand * 5 <= net.supply * 4;
            assert!(spare, "{on:?}: {} of {}", net.demand, net.supply);
        }
    }
    assert!(without.is_empty(), "no power: {without:#?}");
    assert_eq!(engine.base_level().power.networks.len(), 1);
}

/// The rooms are light; the tunnels, the morgue and the observation deck
/// dim, but nowhere dark.
#[test]
fn nowhere_is_dark() {
    let engine = ticked(1);
    let mut dark = Vec::new();
    for on in OURS {
        let level = level(&engine, on);
        let map = &level.tile_map;
        for room in wiring::rooms(map) {
            let by_the_trays = |&(x, y): &(u16, u16)| {
                map.tile(x, y) == Some(TileKind::MorgueDrawers)
                    || map.tile(x, y) == Some(TileKind::Incinerator)
            };
            let dim = wiring::is_tunnel(&room) || room.iter().any(by_the_trays);
            // Those under the glass look at the stars.
            let under_glass = on == (GridId::PRIMARY, 1) && room.contains(&(110, 90));
            let least = match (under_glass, dim) {
                (true, _) => 1,
                (_, true) => 1,
                _ => 6,
            };
            for (x, y) in room {
                let walked = engine.defs().tile(map.tile(x, y).unwrap()).walkable;
                let at = Position::new(on.0, x, y, on.1);
                if walked && map.has_subfloor(x, y) && object_at(&engine.ecs, at).is_none() {
                    let lit = level.light.light(x, y).level;
                    dark.extend((lit < least).then_some((on, x, y, lit)));
                }
            }
        }
    }
    assert!(dark.is_empty(), "dark: {dark:?}");
}

#[test]
fn every_vent_and_intake_is_piped_to_an_air_supply() {
    let engine = ticked(1);
    let mut cut_off = Vec::new();
    for id in [GridId::PRIMARY, SHIP] {
        let grid = engine.grids().get(id).unwrap();
        let of = |kind| grid.pipes.devices.iter().filter(move |d| d.kind == kind);
        for d in of(TileKind::AirVent) {
            let fed = of(TileKind::AirSupply).any(|s| s.to == d.from);
            cut_off.extend((!fed).then_some((id, d.z, d.at)));
        }
        for d in of(TileKind::AirIntake) {
            let back = of(TileKind::AirSupply).any(|s| s.from == d.to);
            cut_off.extend((!back).then_some((id, d.z, d.at)));
        }
        assert!(pipes::MOVERS.contains(&TileKind::AirVent));
    }
    assert!(cut_off.is_empty(), "{cut_off:?}");
}

#[test]
fn there_is_a_way_from_the_core_to_everywhere() {
    let engine = home();
    let start = engine.player_position().unwrap();
    let mut lost = Vec::new();
    for on in OURS {
        let map = &level(&engine, on).tile_map;
        for (x, y) in tiles(map) {
            let at = Position::new(on.0, x, y, on.1);
            let stand = matches!(map.tile(x, y), Some(TileKind::Floor | TileKind::Bunk));
            if stand && object_at(&engine.ecs, at).is_none() {
                let way = find_path_across(engine.grids(), engine.defs(), start, at);
                lost.extend(way.is_none().then_some((x, y, on)));
            }
        }
    }
    assert!(lost.is_empty(), "no way to {lost:?}");
}

/// The tunnels are the shorter way between what they join.
#[test]
fn crew_take_the_tunnels_where_they_are_shorter() {
    let engine = home();
    let way = |a: (u16, u16), b: (u16, u16)| {
        let (a, b) = (Position::primary(a.0, a.1), Position::primary(b.0, b.1));
        find_path_across(engine.grids(), engine.defs(), a, b).expect("a way")
    };
    let map = engine.tile_map();
    let tunnels: Vec<_> = wiring::rooms(map)
        .into_iter()
        .filter(wiring::is_tunnel)
        .collect();
    assert!(tunnels.len() >= 4, "{}", tunnels.len());
    for (a, b) in [
        ((63, 69), (77, 67)),    // the office to the dome
        ((105, 71), (113, 85)),  // the quarters to the medbay
        ((92, 101), (117, 104)), // engineering to the cargo bay
        ((81, 104), (75, 91)),   // engineering to the west corridor
    ] {
        let through = way(a, b)
            .iter()
            .any(|p| tunnels.iter().any(|t| t.contains(&p.xy())));
        assert!(through, "{a:?} to {b:?}");
    }
}

#[test]
fn what_is_put_up_hangs_and_what_stands_has_room() {
    let engine = ticked(1);
    let mut wrong = Vec::new();
    for &((z, x, y, wall), kind) in dressing::HUNG {
        let there = level(&engine, (GridId::PRIMARY, z))
            .tile_map
            .fixture((x, y, wall));
        if there.map(|f| f.kind) != Some(kind) {
            wrong.push(format!("sign at {z} ({x}, {y})"));
        }
    }
    for &((z, x, y, wall), shows) in dressing::SCREENS {
        let at = Position::new(GridId::PRIMARY, x, y, z);
        if engine.screen(at, wall) != Some((shows, true)) {
            wrong.push(format!("screen at {z} ({x}, {y})"));
        }
    }
    for &(kind, z, (x, y)) in dressing::FURNISHINGS {
        let level = level(&engine, (GridId::PRIMARY, z));
        for at in footprint(engine.defs(), kind, Position::new(GridId::PRIMARY, x, y, z)) {
            let map = &level.tile_map;
            let floor = map.tile(at.x, at.y) == Some(TileKind::Floor);
            let alone = dressing::FURNISHINGS
                .iter()
                .filter(|f| (f.1, f.2) == (at.z, at.xy()));
            if !floor || map.is_blocked(at.x, at.y) || alone.count() > 1 {
                wrong.push(format!("{kind} on {at:?}"));
            }
        }
    }
    for ((z, x, y), art, color) in dressing::PAINTED {
        let map = &level(&engine, (GridId::PRIMARY, z)).tile_map;
        for ((dx, dy), _) in art.laid(&engine.defs().paint, Heading::N, color) {
            let at = ((i32::from(x) + dx) as u16, (i32::from(y) + dy) as u16);
            if map.tile(at.0, at.1) != Some(TileKind::Floor) {
                wrong.push(format!("{art:?} on {at:?} of {z}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Any name a station may have fits on the arrivals hall's floor.
#[test]
fn every_name_fits_on_the_arrivals_floor() {
    let mut engine = home();
    let names = engine.defs().displays.station_names.clone();
    for name in names {
        let bare = home_paint(&engine);
        engine.grids_mut().primary_mut().name = name.clone();
        dressing::paint_name(&mut engine);
        let letters = name.chars().filter(|c| *c != ' ').count();
        assert_eq!(home_paint(&engine) - bare, 2 * letters, "{name}");
        for x in 100..150 {
            for y in 80..100 {
                let mut paint = engine.tile_map().paint(x, y);
                if matches!(paint.art, Some(a) if is_letter(&a)) {
                    paint.art = None;
                    let _ = engine.tile_map_mut().set_paint(x, y, paint);
                }
            }
        }
    }
}

fn is_letter(art: &crate::game::world::FloorArt) -> bool {
    matches!(art.piece, crate::game::world::ArtPiece::Large { .. })
}

/// How many plates of the main deck have a large letter on them.
fn home_paint(engine: &GameEngine) -> usize {
    let map = engine.tile_map();
    tiles(map)
        .filter(|&(x, y)| matches!(map.paint(x, y).art, Some(a) if is_letter(&a)))
        .count()
}

#[test]
fn what_it_starts_with_is_where_it_is_kept() {
    let engine = home();
    let mut astray = Vec::new();
    for (e, item, at) in read::with_both::<Item, Position>(&engine.ecs) {
        let _ = e;
        let ours = OURS.contains(&(at.grid, at.z));
        let kept = ours.then(|| level(&engine, (at.grid, at.z)).stockpiles.get(&at.xy()));
        let fits = kept.is_none_or(|k| {
            k.is_some_and(|&f| engine.defs().stockpile_takes(f, item.item_type_id))
        });
        astray.extend((!fits).then_some((item.item_type_id, *at)));
    }
    assert!(astray.is_empty(), "{astray:?}");
    for on in OURS {
        let map = &level(&engine, on).tile_map;
        for (x, y) in tiles(map).filter(|&(x, y)| map.tile(x, y) == Some(TileKind::Storage)) {
            let at = Position::new(on.0, x, y, on.1);
            assert!(unit_at(&engine.ecs, at).is_some());
            assert!(
                level(&engine, on).stockpiles.contains_key(&(x, y)),
                "{at:?}"
            );
        }
    }
}

#[test]
fn everyone_has_a_cabin_and_a_way_to_work() {
    let engine = home();
    assert!(validate_routines(
        engine.grids(),
        engine.defs(),
        Station::Home
    ));
    let waits = read::with::<StepCooldown>(&engine.ecs).count();
    assert!(waits >= 6);
}

/// Fly the shuttle `ship` to the station's dock at `tile` and dock it.
fn dock_at(engine: &mut GameEngine, ship: GridId, tile: (u16, u16)) {
    let port = |grid, tile: (u16, u16), map: &TileMap| PortRef {
        grid,
        tile,
        z: 0,
        normal: port_normal(map, tile.0, tile.1).expect("a dock"),
    };
    let station = port(GridId::PRIMARY, tile, engine.tile_map());
    let own = port(ship, SHUTTLE_PORT, &level(engine, (ship, 0)).tile_map);
    let grids = engine.grids_mut();
    let there = DockLink::new(station, own).relative_transform();
    let there = compose(&grids.primary().transform, &there);
    let grid = grids.get_mut(ship).unwrap();
    (grid.transform, grid.previous_transform) = (there, there);
    assert_eq!(dock(grids, ship).expect("docks").parent.tile, tile);
}

#[test]
fn a_shuttle_fits_at_every_dock_at_once_and_the_suit_rooms_still_lead_out() {
    let mut engine = home();
    for tile in &DOCKS[1..] {
        let map = shuttle::build(engine.defs());
        let levels = Levels::single(Level::new(map));
        let grids = engine.grids_mut();
        let id = grids.spawn_grid(levels, shuttle::TRANSFORM, false);
        grids.get_mut(id).unwrap().owner = GridOwner::Player;
        dock_at(&mut engine, id, *tile);
    }
    engine.tick();
    assert_eq!(engine.grids().docks.links().len(), 3);
    for ((x, y), out) in [
        (SUIT_ROOMS[0].outer, (63, 92)),
        (SUIT_ROOMS[1].outer, (137, 98)),
    ] {
        let from = Position::primary(x + 1, y);
        let to = Position::primary(out.0, out.1);
        let way = find_path_out(engine.grids(), engine.defs(), from, to, true);
        assert!(
            way.is_some_and(|w| w.contains(&Position::primary(x, y))),
            "{to:?}"
        );
    }
}

/// A docked ship's power stays its own.
#[test]
fn no_dock_joins_a_ships_power_to_the_stations() {
    let alone = ticked(1).base_level().power.networks[0].supply;
    for tile in DOCKS {
        let mut engine = home();
        let _ = undock(engine.grids_mut(), SHIP, |_| false);
        dock_at(&mut engine, SHIP, tile);
        engine.tick();
        let supply = engine.base_level().power.networks[0].supply;
        assert_eq!(supply, alone, "{tile:?}");
        assert_eq!(engine.base_level().power.networks.len(), 1);
    }
}

/// Five minutes on, everyone is well and the air is as it was.
#[test]
fn the_crew_live_there_well() {
    let engine = ticked(3000);
    assert!(engine.roster().iter().all(|r| r.health == 100));
    for (z, level) in engine.grids().primary().levels.iter() {
        let map = &level.tile_map;
        for (x, y) in (0..map.height()).flat_map(|y| (0..map.width()).map(move |x| (x, y))) {
            if map.tile(x, y) == Some(TileKind::Floor) {
                let pa = level.atmos.air_at(map, x, y).pressure_pa();
                assert!((95_000..=107_000).contains(&pa), "{x}, {y}, {z}: {pa}");
            }
        }
    }
}

/// Robbers after what is aboard the shuttle don't blow up its dock.
#[test]
fn robbers_leave_the_shuttle_docked() {
    use crate::game::raid::{launch_by, Aim, EntryMode};
    let mut engine = ticked(10);
    engine.release_player();
    crate::game::schedule::with_grids(&mut engine.ecs, |world, grids| {
        let who = (None, Aim::Rob, 4);
        launch_by(world, grids, GridId::PRIMARY, who, EntryMode::Dock)
    })
    .expect("a way in");
    for _ in 0..3000 {
        engine.tick();
        assert!(engine.grids().docks.parent_link(SHIP).is_some());
        if crate::game::raid::raids(&engine.ecs).is_empty() {
            return;
        }
    }
    panic!("they never left");
}
