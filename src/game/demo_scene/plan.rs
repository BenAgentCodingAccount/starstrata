//! Floor plans: a scene's tiles, and the wall lights on them, drawn as rows
//! of text, one character per tile.
//!
//! | Char | Tile | Char | Tile |
//! |------|------|------|------|
//! | `#` | Wall | `.` | Floor |
//! | `o` | Window | `+` | Door |
//! | `A` | Airlock | `M` | Machine |
//! | `S` | Storage | `=` | Floor with a cable under it |
//! | `T` | Table | `b` | Bunk |
//! | `k`, `K`, `<`, `>` | Locker facing south, north, west, east | `p` | Hydroponics tray over cable |
//! | `H` | Helm | `h` | Ladder |
//! | `R` | Cable riser | `_` | Open (a hole: no subfloor) |
//! | `B` | Medical bed | `X` | Operating table |
//! | `i` | IV stand | `Z` | Sleeper |
//! | `Q` | Body scanner | `C` | Recharger |
//! | `V` | Air intake | `G` | Air vent |
//! | `g` | Oxygen generator, to fill tanks | | |
//! | `L` | Air supply facing east, on the run | `O` | Gas tank on the run |
//! | `N` | Refinery | `F` | Fabricator |
//! | `e` | Stove | | |
//! | `W` | Ice melter | `t` | Water tank |
//! | `%` | Wall with a cable under it | `U` | Sensor console |
//! | `P` | Battery bank with a cable under it | `s` | Stairs up, climbing north |
//! | `J` | Engine facing south | `*` | Space |
//! | `c` | Card table | `a` | Arcade cabinet |
//! | `D` | Morgue tray over cable | `Y` | Morgue slab |
//! | `I` | Incinerator over cable | `E` | Ejection chute facing east, over cable |
//! | `u` | Ore bin over cable | | |
//!
//! `^`, `v`, `[` and `]` are Floor with a cable under it and a wall light
//! hanging over it on the wall to its north, south, west or east
//! (`crate::game::fixtures`). Lockers stand against a wall, on the cable run
//! along it. Every tile but `_`, `*` and `J` gets a subfloor; a cable
//! is laid on it ([`crate::game::world::subfloor`]).

use crate::game::world::{
    Fixture, FixtureKind, Heading, SubfloorKind, SubfloorSet, TileKind, TileMap,
};

/// A floor plan: `rows` from the top, the first character of the first row
/// on tile `origin`.
#[derive(Debug, Clone, Copy)]
pub struct Plan {
    /// The tile of the first row's first character.
    pub origin: (u16, u16),
    /// The rows, top first, one character per tile.
    pub rows: &'static [&'static str],
}

/// What a plan character stands for: its tile, what is laid on its
/// subfloor, and the wall of the light hanging over it if it has one.
/// `None` for a character that is no tile.
pub fn glyph(c: char) -> Option<(TileKind, SubfloorSet, Option<Heading>)> {
    let cable = SubfloorSet::only(SubfloorKind::Cable);
    let lit = |wall| Some((TileKind::Floor, cable, Some(wall)));
    let kind = match c {
        '#' => TileKind::Wall,
        '.' => TileKind::Floor,
        'o' => TileKind::Window,
        '+' => TileKind::Door,
        'A' => TileKind::Airlock,
        'M' => TileKind::Machine,
        'N' => TileKind::Refinery,
        'W' => TileKind::WaterMelter,
        't' => TileKind::WaterTank,
        'F' => TileKind::Fabricator,
        'e' => TileKind::Stove,
        'U' => TileKind::SensorConsole,
        'S' => TileKind::Storage,
        '%' => return Some((TileKind::Wall, cable, None)),
        '=' => return Some((TileKind::Floor, cable, None)),
        'P' => return Some((TileKind::Battery, cable, None)),
        's' => TileKind::Stairs,
        'T' => TileKind::Table,
        'b' => TileKind::Bunk,
        'k' | 'K' | '<' | '>' => return Some((TileKind::Locker, cable, None)),
        'H' => TileKind::Helm,
        'h' => TileKind::Ladder,
        'R' => TileKind::CableRiser,
        'B' => TileKind::MedicalBed,
        'X' => TileKind::OperatingTable,
        'i' => TileKind::IvStand,
        'Z' => TileKind::Sleeper,
        'Q' => TileKind::BodyScanner,
        'C' => TileKind::Recharger,
        'V' => TileKind::AirIntake,
        'G' => TileKind::AirVent,
        'g' => TileKind::OxygenGenerator,
        'p' => return Some((TileKind::Hydroponics, cable, None)),
        'L' => return Some((TileKind::AirSupply, cable, None)),
        'O' => return Some((TileKind::GasTank, cable, None)),
        '_' => TileKind::Open,
        'J' => TileKind::Engine,
        'c' => TileKind::CardTable,
        'a' => TileKind::Arcade,
        'D' => return Some((TileKind::MorgueDrawers, cable, None)),
        'I' => return Some((TileKind::Incinerator, cable, None)),
        'E' => return Some((TileKind::EjectionChute, cable, None)),
        'Y' => TileKind::MorgueSlab,
        'u' => return Some((TileKind::OreBin, cable, None)),
        '*' => return Some((TileKind::Space, SubfloorSet::EMPTY, None)),
        '^' => return lit(Heading::N),
        'v' => return lit(Heading::S),
        '[' => return lit(Heading::W),
        ']' => return lit(Heading::E),
        _ => return None,
    };
    Some((kind, SubfloorSet::EMPTY, None))
}

/// The way what a plan character stands for faces.
fn facing(c: char) -> Heading {
    match c {
        'K' | 's' => Heading::N,
        '<' => Heading::W,
        '>' | 'L' | 'E' => Heading::E,
        _ => Heading::S,
    }
}

/// Lay the air pipes of a station or ship along its cable runs: blue for
/// good air, orange for stale. Its vents and intakes stand beside the runs
/// for their power, so they reach the pipes too.
pub fn lay_air_pipes(map: &mut TileMap) {
    for y in 0..map.height() {
        for x in 0..map.width() {
            let laid = map.laid(x, y);
            if laid.contains(SubfloorKind::Cable) {
                let both = laid.with(SubfloorKind::Pipe1).with(SubfloorKind::Pipe4);
                let _ = map.set_laid(x, y, both);
            }
        }
    }
}

/// Lay the green water pipe of a station along its cable runs, for all that
/// needs water beside them.
pub fn lay_water_pipes(map: &mut TileMap) {
    for y in 0..map.height() {
        for x in 0..map.width() {
            let laid = map.laid(x, y);
            if laid.contains(SubfloorKind::Cable) {
                let _ = map.set_laid(x, y, laid.with(SubfloorKind::Pipe2));
            }
        }
    }
}

impl Plan {
    /// Every tile of the plan: `(x, y, char)`, row by row.
    pub fn tiles(&self) -> impl Iterator<Item = (u16, u16, char)> + '_ {
        let (ox, oy) = self.origin;
        self.rows
            .iter()
            .zip(oy..)
            .flat_map(move |(row, y)| row.chars().zip(ox..).map(move |(c, x)| (x, y, c)))
    }

    /// Draw the plan onto `map`: its tiles, their subfloors, what is laid on
    /// them and its wall lights (switched on).
    ///
    /// Panics on a character that is no tile or a tile off the map: plans
    /// are fixed scene data, checked by the scenes' tests.
    pub fn draw(&self, map: &mut TileMap) {
        for (x, y, c) in self.tiles() {
            draw_tile(map, (x, y), c);
        }
    }
}

/// Draw what `c` stands for onto `map` at `(x, y)`, as [`Plan::draw`] does.
pub fn draw_tile(map: &mut TileMap, (x, y): (u16, u16), c: char) {
    let (kind, laid, light) =
        glyph(c).unwrap_or_else(|| panic!("plan character {c:?} at ({x}, {y})"));
    map.set_tile(x, y, kind)
        .unwrap_or_else(|_| panic!("plan tile ({x}, {y}) is off the map"));
    let _ = map.set_heading(x, y, facing(c));
    let bare = matches!(kind, TileKind::Open | TileKind::Space | TileKind::Engine);
    let _ = map.set_subfloor(x, y, !bare);
    let _ = map.set_laid(x, y, laid);
    if let Some(wall) = light {
        let _ = map.set_fixture((x, y, wall), Some(Fixture::new(FixtureKind::WALL_LIGHT)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_draws_tiles_subfloors_and_lights() {
        let mut map = TileMap::filled(4, 3, TileKind::Space);
        Plan {
            origin: (1, 0),
            rows: &["###", "^_o", "#.M"],
        }
        .draw(&mut map);
        assert_eq!(map.tile(1, 0), Some(TileKind::Wall));
        assert_eq!(map.tile(1, 1), Some(TileKind::Floor));
        assert!(map.laid(1, 1).contains(SubfloorKind::Cable));
        assert!(map.laid(3, 2).is_empty());
        assert_eq!(map.tile(2, 1), Some(TileKind::Open));
        assert_eq!(map.tile(3, 1), Some(TileKind::Window));
        assert_eq!(map.tile(3, 2), Some(TileKind::Machine));
        assert_eq!(map.tile(0, 1), Some(TileKind::Space), "left as it was");
        assert!(map.has_subfloor(1, 1));
        assert!(!map.has_subfloor(2, 1));
        assert_eq!(
            map.fixture((1, 1, Heading::N)),
            Some(Fixture::new(FixtureKind::WALL_LIGHT))
        );
        assert_eq!(map.fixtures().len(), 1);
    }

    #[test]
    #[should_panic(expected = "plan character")]
    fn an_unknown_character_panics() {
        let mut map = TileMap::filled(1, 1, TileKind::Space);
        Plan {
            origin: (0, 0),
            rows: &["?"],
        }
        .draw(&mut map);
    }
}
