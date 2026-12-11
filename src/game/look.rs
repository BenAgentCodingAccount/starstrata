//! What the player can see of one tile: the read model behind the mouse's
//! hover tooltip, its left and right clicks and the detailed look window.
//!
//! Read-only: looking never changes the simulation.

use crate::game::defs::{Stat, StatOverrides, Use};
use crate::game::engine::GameEngine;
use crate::game::grid::GridId;
use crate::game::vertical::{passes, Through, SEE_BELOW_LEVELS};
use crate::game::world::{Item, PersistId, Position, TileKind, TileState};

/// An item stack on a looked-at tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookItem {
    /// The item entity's `PersistId` (what `PlayerCommand::PickUp` takes).
    pub id: u64,
    /// The item kind's name.
    pub name: String,
    /// How many are in the stack.
    pub count: u16,
    /// What left-clicking it does.
    pub default_use: Use,
}

/// A crew member on a looked-at tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookCrew {
    /// The crew member's `PersistId`.
    pub id: u64,
    /// Their role, e.g. "Engineer". Crew have no names yet.
    pub role: &'static str,
    /// What they are doing, e.g. "at work" or "heading home".
    pub doing: &'static str,
}

/// A decoration (a placed object that is not a tile) on a looked-at tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookDecoration {
    /// The decoration kind's name, e.g. "Reactor".
    pub name: String,
    /// What left-clicking it does.
    pub default_use: Use,
    /// Power it puts out each tick (0 for none).
    pub power_output: u32,
}

/// A power network as seen from a looked-at tile (for the F3 extras).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookNetwork {
    /// The network's number on its grid (in order of its first cable).
    pub index: usize,
    /// What its producers put out.
    pub supply: u32,
    /// What its switched-on consumers ask for.
    pub demand: u32,
}

/// Everything the player can see of one tile of the view grid, plus the
/// debug readings the F3 extras show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileLook {
    /// The grid the tile is on (the view grid).
    pub grid: GridId,
    /// The level the tile is on (the view level).
    pub z: i16,
    /// Tile column.
    pub x: u16,
    /// Tile row.
    pub y: u16,
    /// The tile's kind.
    pub tile: TileKind,
    /// The tile kind's name.
    pub tile_name: String,
    /// What left-clicking the tile does.
    pub tile_use: Use,
    /// Door, airlock or machine state.
    pub state: Option<TileState>,
    /// Power the tile draws while on; 0 when it uses none.
    pub power_draw: u32,
    /// Whether it has power this tick (only meaningful when it draws some).
    pub powered: bool,
    /// The decoration on the tile, if any.
    pub decoration: Option<LookDecoration>,
    /// Item stacks on the tile, by ascending id.
    pub items: Vec<LookItem>,
    /// Crew on the tile, by ascending id.
    pub crew: Vec<LookCrew>,
    /// Whether the player stands here.
    pub player: bool,
    /// Whether the player, standing here, can climb a ladder up and down:
    /// `(up, down)`. Both false anywhere the player doesn't stand.
    pub climb: (bool, bool),
    /// A construction site's label ("Wall", "Deconstruct").
    pub site: Option<String>,
    /// Light level, 0 (dark) to 15.
    pub light: u8,
    /// Air pressure in pascals, `None` where the tile holds no air.
    pub pressure_pa: Option<u64>,
    /// Air temperature in hundredths of a kelvin, `None` with no air.
    pub temperature_ck: Option<u32>,
    /// The power network the tile is part of or touches (cables, machines,
    /// lamps and producers).
    pub network: Option<LookNetwork>,
    /// What is seen through the tile's floor on the level below, when the
    /// floor lets sight through (an open tile, a ladder), down to
    /// [`SEE_BELOW_LEVELS`] levels.
    pub below: Option<Box<TileLook>>,
}

impl TileLook {
    /// True when the tile gets no light: only debug can see what is there.
    pub fn dark(&self) -> bool {
        self.light == 0
    }

    /// The tile's name with its state, e.g. "Door (open)" or "Machine (on)".
    pub fn tile_label(&self) -> String {
        match self.state {
            Some(TileState::Door { open }) => {
                format!(
                    "{} ({})",
                    self.tile_name,
                    if open { "open" } else { "closed" }
                )
            }
            Some(TileState::Airlock { sealed }) => format!(
                "{} ({})",
                self.tile_name,
                if sealed { "sealed" } else { "unsealed" }
            ),
            Some(TileState::Machine { on }) => {
                format!("{} ({})", self.tile_name, if on { "on" } else { "off" })
            }
            // A machine with no state counts as on.
            None if self.tile == TileKind::Machine => format!("{} (on)", self.tile_name),
            _ => self.tile_name.clone(),
        }
    }
}

impl GameEngine {
    /// What the player can see of tile `(x, y)` on the view grid
    /// ([`GameEngine::view_grid`]), or `None` off the map.
    pub fn look_at(&self, x: u16, y: u16) -> Option<TileLook> {
        let z = self.view_z();
        self.look_at_level(x, y, z, SEE_BELOW_LEVELS)
    }

    /// [`Self::look_at`] on level `z` of the view grid, looking through
    /// its floor at most `deeper` more levels.
    fn look_at_level(&self, x: u16, y: u16, z: i16, deeper: u8) -> Option<TileLook> {
        let grid_id = self.view_grid().id;
        let at = Position::new(grid_id, x, y, z);
        let here = |p: &Position| *p == at;

        let mut items: Vec<LookItem> = {
            let defs = self.defs();
            crate::game::read::with::<Item>(&self.ecs)
                .filter(|(entity, _)| entity.get::<Position>().is_some_and(here))
                .filter_map(|(entity, item)| Some((entity.get::<PersistId>()?, item)))
                .map(|(id, item)| {
                    let def = defs.item(item.item_type_id);
                    LookItem {
                        id: id.0,
                        name: defs.item_name(item.item_type_id).to_string(),
                        count: item.stack_count,
                        default_use: def.map_or(Use::PickUp, |d| d.default_use),
                    }
                })
                .collect()
        };
        items.sort_by_key(|i| i.id);

        let mut crew: Vec<LookCrew> = self
            .crew_debug()
            .into_iter()
            .filter(|c| c.position == (u32::from(x), u32::from(y)))
            .map(|c| LookCrew {
                id: c.id,
                role: match c.role {
                    "engineer" => "Engineer",
                    "quartermaster" => "Quartermaster",
                    _ => "Crew",
                },
                doing: match (c.phase, c.path.is_empty()) {
                    ("home", true) => "at home",
                    ("home", false) => "heading home",
                    ("work", true) => "at work",
                    ("work", false) => "heading to work",
                    _ => "idle",
                },
            })
            .collect();
        crew.sort_by_key(|c| c.id);

        let decoration = {
            let defs = self.defs();
            let mut found: Vec<(u16, LookDecoration)> =
                crate::game::read::with::<crate::game::world::Decoration>(&self.ecs)
                    .filter(|(entity, _)| entity.get::<Position>().is_some_and(here))
                    .map(|(entity, d)| {
                        let o = entity.get::<StatOverrides>();
                        let def = defs.decoration(d.kind);
                        (
                            d.kind,
                            LookDecoration {
                                name: def.map_or("Object", |d| d.name.as_str()).to_string(),
                                default_use: def.map_or(Use::Nothing, |d| d.default_use),
                                power_output: StatOverrides::u32_or(
                                    o,
                                    Stat::PowerOutput,
                                    defs.power_output(d.kind),
                                ),
                            },
                        )
                    })
                    .collect();
            found.sort_by_key(|(kind, _)| *kind);
            found.into_iter().next().map(|(_, d)| d)
        };

        let player = self.player_position().is_some_and(|p| here(&p));
        let site = self
            .construction_sites_on(grid_id, z)
            .into_iter()
            .find(|(sx, sy, _, _)| (*sx, *sy) == (x, y))
            .map(|(_, _, action, _)| match action {
                crate::game::SiteAction::Build(s) => self.defs().structure_name(s).to_string(),
                crate::game::SiteAction::Deconstruct => "Deconstruct".to_string(),
            });

        let producers: Vec<(Position, u32)> = crate::game::systems::producers(&self.ecs)
            .into_iter()
            .filter(|(p, _)| p.grid == grid_id && p.z == z)
            .collect();
        let defs = self.defs();
        let climb = if player {
            let can = |up| crate::game::vertical::climb(self.grids(), defs, at, up).is_some();
            (can(true), can(false))
        } else {
            (false, false)
        };
        let level = self.grids().get(grid_id)?.level(z)?;
        let tile_map = &level.tile_map;
        let tile = tile_map.tile(x, y)?;
        let def = defs.tile(tile);
        let power_draw =
            StatOverrides::u32_or(level.tile_override(x, y), Stat::PowerDraw, def.power_draw);
        let has_air = crate::game::atmosphere::holds_air(tile_map, x, y);
        let mix = level.atmos.mix(x, y);
        let network = network_at(level, &producers, defs, x, y);
        let state = tile_map.state(x, y);
        let powered = level.power.powered.binary_search(&(x, y)).is_ok();
        let light = level.light.light(x, y).level;
        let sees_down = deeper > 0
            && self.grids().get(grid_id).is_some_and(|g| {
                g.levels.contains(z - 1) && passes(g, defs, x, y, z - 1, Through::Sight)
            });
        let tile_name = def.name.clone();
        let tile_use = def.default_use;
        let below = if sees_down {
            self.look_at_level(x, y, z - 1, deeper - 1).map(Box::new)
        } else {
            None
        };

        Some(TileLook {
            grid: grid_id,
            z,
            x,
            y,
            tile,
            tile_name,
            tile_use,
            state,
            power_draw,
            powered,
            decoration,
            items,
            crew,
            player,
            climb,
            site,
            light,
            pressure_pa: has_air.then(|| mix.pressure_pa()),
            temperature_ck: has_air.then_some(mix.temperature),
            network,
            below,
        })
    }
}

/// The power network a tile is part of or touches. Found afresh from the
/// level (one search, only for the tile being looked at).
fn network_at(
    level: &crate::game::level::Level,
    producers: &[(Position, u32)],
    defs: &crate::game::defs::Defs,
    x: u16,
    y: u16,
) -> Option<LookNetwork> {
    let networks = crate::game::power::grid_networks(&level.tile_map, producers, |cx, cy, kind| {
        StatOverrides::u32_or(
            level.tile_override(cx, cy),
            Stat::PowerDraw,
            defs.tile(kind).power_draw,
        )
    });
    let index = networks.nets.iter().position(|n| {
        n.cables
            .binary_search_by_key(&(y, x), |&(cx, cy)| (cy, cx))
            .is_ok()
            || n.consumers.iter().any(|c| (c.x, c.y) == (x, y))
    });
    let index = index.or_else(|| {
        producers
            .iter()
            .any(|(p, _)| (p.x, p.y) == (x, y))
            .then(|| networks.touching(x, y).first().copied())
            .flatten()
    })?;
    let net = &networks.nets[index];
    Some(LookNetwork {
        index,
        supply: net.supply,
        demand: net.consumers.iter().filter(|c| c.on).map(|c| c.draw).sum(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_at_a_door_names_its_state() {
        let engine = GameEngine::new_demo_scene();
        let look = engine.look_at(103, 93).expect("on the map");
        assert_eq!(look.tile, TileKind::Door);
        assert_eq!(look.tile_use, Use::Toggle);
        assert_eq!(look.tile_label(), "Door (closed)");
    }

    #[test]
    fn look_at_lists_items_and_the_reactor() {
        let mut engine = GameEngine::new_demo_scene();
        let look = engine.look_at(70, 90).expect("on the map");
        assert_eq!(look.items.len(), 1);
        assert_eq!(look.items[0].name, "Wrench");
        assert_eq!(look.items[0].default_use, Use::PickUp);

        let reactor = engine.grids().primary().id;
        let pos = {
            let mut q = engine
                .ecs
                .query::<(&Position, &crate::game::world::Decoration)>();
            q.iter(&engine.ecs)
                .find(|(p, _)| p.grid == reactor)
                .map(|(p, _)| *p)
                .expect("the station has a reactor")
        };
        let look = engine.look_at(pos.x, pos.y).expect("on the map");
        let deco = look.decoration.expect("reactor seen");
        assert_eq!(deco.name, "Reactor");
        assert!(deco.power_output > 0);
        assert!(look.network.is_some(), "the reactor feeds a network");
    }

    #[test]
    fn look_at_a_machine_reports_power() {
        let mut engine = GameEngine::new_demo_scene();
        engine.tick();
        let look = engine.look_at(95, 76).expect("on the map");
        assert_eq!(look.tile, TileKind::Machine);
        assert!(look.power_draw > 0);
        assert_eq!(look.tile_label(), "Machine (on)");
        assert!(look.network.is_some());
    }

    #[test]
    fn looking_into_the_hole_names_what_is_below() {
        let mut engine = GameEngine::new_demo_scene();
        let (hx, hy) = crate::game::demo_levels::UPPER_DECK_HOLE.min;
        let player = engine.player().unwrap();
        *engine.ecs.get_mut::<Position>(player).unwrap() =
            Position::new(GridId::PRIMARY, hx - 1, hy, 1);
        let look = engine.look_at(hx, hy).expect("on the map");
        assert_eq!(look.tile, TileKind::Open);
        let below = look.below.expect("the hole shows level 0");
        assert_eq!((below.z, below.x, below.y), (0, hx, hy));
        assert_ne!(below.tile, TileKind::Open);
        assert!(below.below.is_none(), "level 0's floor stops the view");
        let floor = engine.look_at(hx - 1, hy).expect("on the map");
        assert!(floor.below.is_none(), "a floor hides the level below");
    }

    #[test]
    fn look_off_the_map_is_none() {
        let engine = GameEngine::new_demo_scene();
        assert!(engine.look_at(u16::MAX, u16::MAX).is_none());
    }

    #[test]
    fn looking_changes_nothing() {
        let engine = GameEngine::new_demo_scene();
        let before = engine.canonical_hash();
        let _ = engine.look_at(70, 90);
        assert_eq!(engine.canonical_hash(), before);
    }
}
