//! The station a new game starts at (`docs/design/home-station.md`): three
//! decks round a solid core, grown lopsided over the years, with
//! maintenance tunnels behind its rooms and the shuttle at its pier.
//!
//! Its decks are drawn in `decks/`, one character a tile ([`deck`]), and what
//! follows from the drawing is worked out: cables, pipes and lights
//! ([`wiring`]), borders and stripes ([`floors`]), slanted and rounded
//! corners ([`crate::game::demo_scene::shapes`]). So a room can be redrawn by
//! changing its drawing, and what is named by its tile here: the stores
//! ([`stores`]) and what makes it look lived in ([`dressing`]).
//!
//! Tests are made on another, smaller station that stays as it is
//! ([`crate::game::demo_scene`]).

mod crew;
mod deck;
mod dressing;
mod floors;
mod shuttle;
mod stores;
mod wiring;

use crate::game::defs::Defs;
use crate::game::demo_scene::{airlock, shape_grid, stock_derelict};
use crate::game::grid::GridId;
use crate::game::level::{Level, Levels};
use crate::game::world::{Heading, TileKind, TileMap};
use crate::game::GameEngine;

pub use shuttle::{SHUTTLE_HELM, SHUTTLE_PORT};

/// Its map's size on every deck, with room round it to build.
const SIZE: (u16, u16) = (200, 180);

/// The tiles its hull keeps within, corners included.
pub const MIN: (u16, u16) = (50, 56);
/// The tiles its hull keeps within, corners included.
pub const MAX: (u16, u16) = (150, 115);

/// Its docks: the pier's end, where the shuttle starts, the arrivals hall's
/// roof and the cargo bay's floor. A shuttle fits at each, all at once.
pub const DOCKS: [(u16, u16); 3] = [(147, 90), (128, 83), (125, 112)];

/// The suit room by command, and the one on the pier.
pub const SUIT_ROOMS: [airlock::Automatic; 2] = [
    airlock::SUIT_ROOM.moved((2, 0)),
    airlock::EVA_ROOM.moved((19, 0)),
];

/// The sensors, one of each kind, outside engineering's back.
const SENSORS: [(TileKind, (u16, u16)); 3] = [
    (TileKind::Telescope, (82, 113)),
    (TileKind::PassiveRadar, (83, 113)),
    (TileKind::ActiveRadar, (91, 113)),
];

/// The reactors (entities): their level and tile. One in engineering, the
/// rest in the hall below it.
const REACTORS: [(i16, (u16, u16)); 8] = [
    (0, (87, 104)),
    (-1, (82, 103)),
    (-1, (87, 103)),
    (-1, (91, 103)),
    (-1, (95, 103)),
    (-1, (83, 106)),
    (-1, (87, 106)),
    (-1, (91, 106)),
];

/// The station's decks, by level.
fn levels(defs: &Defs) -> Levels {
    let decks = deck::DECKS.map(|(z, deck)| {
        let mut map = deck.build(SIZE);
        if z == 0 {
            for room in &SUIT_ROOMS {
                room.build(&mut map);
            }
            for (kind, (x, y)) in SENSORS {
                let _ = map.set_tile(x, y, kind);
                let _ = map.set_heading(x, y, Heading::S);
            }
        }
        floors::paint_deck(defs, &mut map, z);
        let mut level = Level::new(map);
        if z == 0 {
            level.wired = airlock::rules(&SUIT_ROOMS);
        }
        level
    });
    Levels::from_levels(-1, decks.into()).expect("the decks have one size")
}

impl GameEngine {
    /// The station a new game starts at, called `name`, with its crew, its shuttle and the
    /// places near by, built with the given definitions.
    pub fn new_home_station(defs: Defs, name: &str) -> Self {
        let mut engine = GameEngine::new_with_defs(levels(&defs), defs);
        engine.grids_mut().primary_mut().name = name.to_string();
        crew::move_in(&mut engine);
        for (z, at) in REACTORS {
            engine.add_reactor(GridId::PRIMARY, at, z);
        }
        stores::plant_crops(&mut engine);
        stores::plan_meals(&mut engine);
        let ship = (shuttle::build(engine.defs()), shuttle::TRANSFORM);
        let shuttle = engine.add_shuttle(ship, &shuttle::REACTORS, &stores::LYING_ON_SHUTTLE);
        let derelict = engine.add_neighbours();
        engine.turn_to_open_sides();
        crate::game::storage::spawn_units(&mut engine.ecs);
        stores::fill(&mut engine, shuttle);
        stock_derelict(&mut engine.ecs, derelict);
        dressing::dress(&mut engine, shuttle);
        dressing::paint_name(&mut engine);
        for grid in [GridId::PRIMARY, shuttle] {
            wiring::light_up(&mut engine, grid);
            shape_grid(&mut engine, grid);
        }
        crate::game::medical::give_bodies(&mut engine.ecs);
        engine.start_station(MIN, MAX);
        engine
    }
}

/// Every tile of `map`, row by row.
fn tiles(map: &TileMap) -> impl Iterator<Item = (u16, u16)> {
    let (w, h) = (map.width(), map.height());
    (0..h).flat_map(move |y| (0..w).map(move |x| (x, y)))
}

#[cfg(test)]
mod tests;
