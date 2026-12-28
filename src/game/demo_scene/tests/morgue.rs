//! The morgue under the medbay: how one gets there, and that all of it
//! works.

use crate::game::demo_scene::morgue::{MORGUE_LADDER, MORGUE_PLAN};
use crate::game::pawn_orders::steps_to;
use crate::game::remains::holder::{holder, Kind};
use crate::game::remains::places;
use crate::game::world::{PersistId, Position, TileKind};
use crate::game::{GameEngine, GridId};

fn below(x: u16, y: u16) -> Position {
    Position::new(GridId::PRIMARY, x, y, -1)
}

fn find(what: char) -> Position {
    let mut tiles = MORGUE_PLAN.tiles();
    let (x, y, _) = tiles.find(|t| t.2 == what).unwrap();
    below(x, y)
}

#[test]
fn it_is_reached_from_the_medbay_and_all_in_it_works() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    let (x, y) = MORGUE_LADDER;
    assert_eq!(engine.tile_map().tile(x, y), Some(TileKind::Ladder));
    let (grids, defs) = (engine.grids(), engine.defs());
    let medbay = Position::primary(102, 87);
    for (kind, many) in [(Kind::Drawers, 5), (Kind::Incinerator, 1), (Kind::Chute, 1)] {
        let units = places::units(grids, kind);
        assert_eq!(units.len(), many, "{kind:?}");
        for (unit, front) in units {
            let way = steps_to(defs, grids, medbay, front, false);
            assert!(way.is_some(), "{kind:?} at {unit:?}");
        }
    }
    let level = grids.primary().level(-1).unwrap();
    for what in ['I', 'E', 'D'] {
        let at = find(what);
        assert!(level.power.powered.contains(&at.xy()), "{what}");
    }
}

#[test]
fn the_crew_bring_their_own_down_there_by_themselves() {
    let mut engine = GameEngine::new_demo_scene();
    engine.tick();
    engine.release_player();
    let dead = crate::game::test_support::station_crew(&engine)[0];
    let at = Position::primary(90, 90);
    let mut dead = engine.ecs.entity_mut(dead);
    dead.insert(at);
    dead.get_mut::<crate::game::medical::Body>().unwrap().dead = true;
    let id = dead.get::<PersistId>().unwrap().0;
    let units = places::units(engine.grids(), Kind::Drawers);
    let laid = |engine: &GameEngine| {
        let mut drawers = units.iter().map(|&(d, _)| d);
        drawers.any(|d| {
            let kept = holder(&engine.ecs, Kind::Drawers, d);
            kept.slots.iter().any(|s| s.body == Some(id))
        })
    };
    let done = (0..3000).any(|_| {
        engine.tick();
        laid(&engine)
    });
    assert!(done);
}
