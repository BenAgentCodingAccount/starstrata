//! Putting the tests' scene together.

use super::*;
use crate::game::demo_levels::{demo_station_levels, HALL_REACTORS};
use crate::game::world::TileKind;
use crate::game::{GameEngine, GridId};

impl GameEngine {
    /// [`GameEngine::new_demo_scene`] with the given definitions.
    pub fn new_demo_scene_with_defs(defs: crate::game::defs::Defs) -> Self {
        let (w, h) = (TileMap::DEMO_ROOM_WIDTH, TileMap::DEMO_ROOM_HEIGHT);
        let mut tile_map = TileMap::filled(w, h, TileKind::Space);
        build_demo_station(&mut tile_map);
        let mut engine = GameEngine::new_with_defs(demo_station_levels(tile_map), defs);
        let demo = setup_demo_scene(&mut engine.ecs);
        engine.set_player(demo.player);
        engine.grids_mut().primary_mut().name = "Station".to_string();
        // The reactor hall on the lower deck.
        for at in HALL_REACTORS {
            engine.add_reactor(GridId::PRIMARY, at, -1);
        }
        plant_crops(&mut engine);
        plan_meals(&mut engine);
        let ship = (build_demo_shuttle(), SHUTTLE_TRANSFORM);
        let shuttle = engine.add_shuttle(ship, &SHUTTLE_REACTORS, &LYING_ON_SHUTTLE);
        let derelict = engine.add_neighbours();
        engine.turn_to_open_sides();
        // Every storage tile of every grid gets its hidden container, and
        // the station's and the derelict's are stocked.
        crate::game::storage::spawn_units(&mut engine.ecs);
        stock_storage(&mut engine.ecs);
        stock_shuttle(&mut engine.ecs, shuttle);
        stock_derelict(&mut engine.ecs, derelict);
        for (z, zones) in STATION_STOCKPILES {
            engine.mark_zones(GridId::PRIMARY, z, zones);
        }
        engine.mark_zones(shuttle, 0, &SHUTTLE_STOCKPILES);
        shape_grid(&mut engine, GridId::PRIMARY);
        decorate_station(&mut engine);
        engine.start_station(
            (STATION_MIN_X, STATION_MIN_Y),
            (STATION_MAX_X, STATION_MAX_Y),
        );
        engine
    }
}
