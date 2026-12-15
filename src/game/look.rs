//! What the player can see of one tile: the read model behind the mouse's
//! hover tooltip, its left and right clicks and the detailed look window.
//!
//! Read-only: looking never changes the simulation.

use crate::game::defs::{Stat, StatOverrides, Use};
use crate::game::engine::GameEngine;
use crate::game::grid::GridId;
use crate::game::sight::{SightDown, SightEnd};
use crate::game::vertical::SEE_BELOW_LEVELS;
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
    /// It is a container (its kind has `storage`): it can be opened where
    /// it lies.
    pub container: bool,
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
    /// What they hold and wear, one line per filled slot in slot order:
    /// `(slot name, item name)`, e.g. `("Head", "Hard Hat")`.
    pub gear: Vec<(String, String)>,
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
    /// The network's number on its level (in order of its first cable).
    pub index: usize,
    /// What its producers put out, with every network joined to it across
    /// docks and risers.
    pub supply: u32,
    /// What its switched-on consumers ask for, likewise pooled.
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
    /// The tile's kind as it is shown ([`crate::game::sight::shown_as`]):
    /// a hole onto Space is Space here, though it is Open underneath.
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
    /// The `PersistId` of the tile's storage unit (a Storage tile's hidden
    /// container: [`crate::game::storage`]), which can be opened.
    pub storage: Option<u64>,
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
    /// floor lets sight through (an open tile, a ladder, Space), down to
    /// [`SEE_BELOW_LEVELS`] levels ([`crate::game::sight`]).
    pub below: Option<Box<TileLook>>,
    /// The tile is a room seen from above through Space: only its roof
    /// shows, so the decoration, items, crew, player and site are left out.
    pub roof: bool,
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
        let grid = self.grids().get(self.view_grid().id)?;
        let end = SightDown::new(grid, self.defs()).from(x, y, z, SEE_BELOW_LEVELS);
        self.look_at_level(x, y, z, end)
    }

    /// [`Self::look_at`] on level `z` of the view grid, where the view down
    /// through its floor stops `end.depth` levels further down.
    fn look_at_level(&self, x: u16, y: u16, z: i16, end: SightEnd) -> Option<TileLook> {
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
                        container: def.is_some_and(|d| d.storage.is_some()),
                    }
                })
                .collect()
        };
        items.sort_by_key(|i| i.id);

        let mut crew = self.crew_on(at);

        let decoration = {
            let defs = self.defs();
            // Any tile of an object's footprint shows it.
            crate::game::objects::object_at(&self.ecs, at).map(|found| {
                let o = self.ecs.get::<StatOverrides>(found.entity);
                let def = defs.decoration(found.kind);
                LookDecoration {
                    name: def.map_or("Object", |d| d.name.as_str()).to_string(),
                    default_use: def.map_or(Use::Nothing, |d| d.default_use),
                    power_output: StatOverrides::u32_or(
                        o,
                        Stat::PowerOutput,
                        defs.power_output(found.kind),
                    ),
                }
            })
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

        let defs = self.defs();
        let climb = if player {
            let can = |up| crate::game::vertical::climb(self.grids(), defs, at, up).is_some();
            (can(true), can(false))
        } else {
            (false, false)
        };
        let level = self.grids().get(grid_id)?.level(z)?;
        let tile_map = &level.tile_map;
        // Named and described as it is shown: a hole onto Space as Space.
        let tile = crate::game::sight::shown_kind(self.grids().get(grid_id)?, x, y, z)?;
        let def = defs.tile(tile);
        let power_draw =
            StatOverrides::u32_or(level.tile_override(x, y), Stat::PowerDraw, def.power_draw);
        let has_air = crate::game::atmosphere::holds_air(tile_map, x, y);
        let mix = level.atmos.mix(x, y);
        let network = network_at(level, x, y);
        let state = tile_map.state(x, y);
        let powered = level.power.powered.binary_search(&(x, y)).is_ok();
        let light = level.light.light(x, y).level;
        let tile_name = def.name.clone();
        let tile_use = def.default_use;
        let below = if end.depth > 0 {
            let rest = SightEnd {
                depth: end.depth - 1,
                ..end
            };
            self.look_at_level(x, y, z - 1, rest).map(Box::new)
        } else {
            None
        };
        // A roof hides what is on the tile.
        let roof = end.depth == 0 && end.roof;
        if roof {
            items.clear();
            crew.clear();
        }
        let decoration = decoration.filter(|_| !roof);
        let storage = crate::game::storage::unit_at(&self.ecs, at)
            .and_then(|unit| self.ecs.get::<PersistId>(unit))
            .map(|p| p.0)
            .filter(|_| !roof);
        let player = player && !roof;
        let site = site.filter(|_| !roof);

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
            storage,
            crew,
            player,
            climb,
            site,
            light,
            pressure_pa: has_air.then(|| mix.pressure_pa()),
            temperature_ck: has_air.then_some(mix.temperature),
            network,
            below,
            roof,
        })
    }
    /// The crew standing on `at` (its grid, level and tile), by ascending
    /// id. Reads the `Crew` entities themselves, not the view level's
    /// [`GameEngine::crew_debug`], so a look down a hole names the crew on
    /// the level below.
    fn crew_on(&self, at: Position) -> Vec<LookCrew> {
        use crate::game::routine::{CrewRole, Phase};
        use crate::game::world::{Path, Routine};
        let mut crew: Vec<LookCrew> =
            crate::game::read::with::<crate::game::test_room::Crew>(&self.ecs)
                .filter(|(entity, _)| entity.get::<Position>().is_some_and(|p| *p == at))
                .filter_map(|(entity, _)| {
                    let id = entity.get::<PersistId>()?.0;
                    let role = match entity.get::<crate::game::world::CrewRole>().map(|r| r.0) {
                        Some(CrewRole::Engineer) => "Engineer",
                        Some(CrewRole::Quartermaster) => "Quartermaster",
                        None => "Crew",
                    };
                    // Moving: steps left on this level (as the debug overlay counts).
                    let moving = entity
                        .get::<Path>()
                        .is_some_and(|p| p.0.iter().any(|s| s.grid == at.grid && s.z == at.z));
                    let doing = match (entity.get::<Routine>().map(|r| r.phase), moving) {
                        (Some(Phase::Home), false) => "at home",
                        (Some(Phase::Home), true) => "heading home",
                        (Some(Phase::Work), false) => "at work",
                        (Some(Phase::Work), true) => "heading to work",
                        (None, _) => "idle",
                    };
                    let gear = self
                        .equipment_of(entity.id())
                        .into_iter()
                        .map(|v| (v.slot_name, v.item.name))
                        .collect();
                    Some(LookCrew {
                        id,
                        role,
                        doing,
                        gear,
                    })
                })
                .collect();
        crew.sort_by_key(|c| c.id);
        crew
    }
}

/// The power network a tile is part of (a cable or a consumer on it, or a
/// producer beside it), with its totals: pooled across docks and risers,
/// as last tick's power system shared them out.
fn network_at(level: &crate::game::level::Level, x: u16, y: u16) -> Option<LookNetwork> {
    let index = level.power.tiles.network_of(x, y)?;
    let net = level.power.networks.get(index)?;
    Some(LookNetwork {
        index,
        supply: net.supply,
        demand: net.demand,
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
    fn looking_through_space_at_a_room_names_only_its_roof() {
        let mut engine = GameEngine::new_demo_scene();
        let player = engine.player().unwrap();
        let (dx, dy) = crate::game::demo_levels::UPPER_DECK.min;
        *engine.ecs.get_mut::<Position>(player).unwrap() =
            Position::new(GridId::PRIMARY, dx + 2, dy + 2, 1);
        // Engineering's machine, under Space on level +1.
        let look = engine.look_at(95, 76).expect("on the map");
        assert_eq!(look.tile, TileKind::Space);
        let below = look.below.expect("Space shows level 0");
        assert!(below.roof, "engineering is walled in");
        assert_eq!(below.tile, TileKind::Machine);
        assert!(below.crew.is_empty() && below.items.is_empty());
        assert!(below.below.is_none(), "the roof stops the view");
        let space = engine.look_at(2, 2).expect("on the map");
        assert!(space.below.is_none(), "space over space is just space");
    }

    #[test]
    fn looking_down_a_hole_names_the_crew_on_the_level_below() {
        use crate::game::test_room::Crew;
        let mut engine = GameEngine::new_demo_scene();
        let (lx, ly) = crate::game::demo_levels::LOWER_DECK.min;
        let (x, y) = (lx + 3, ly + 3);
        engine
            .grids_mut()
            .primary_mut()
            .level_mut(0)
            .unwrap()
            .tile_map
            .set_tile(x, y, TileKind::Open)
            .unwrap();
        let player = engine.player().unwrap();
        *engine.ecs.get_mut::<Position>(player).unwrap() =
            Position::new(GridId::PRIMARY, x - 1, y, 0);
        let spawn = |engine: &mut GameEngine, z| {
            crate::game::spawn_with_id(
                &mut engine.ecs,
                (Position::new(GridId::PRIMARY, x, y, z), Crew),
            )
        };
        let lower = spawn(&mut engine, -1);
        let upper = spawn(&mut engine, 0);
        let id = |e| engine.ecs.get::<PersistId>(e).unwrap().0;
        let (lower, upper) = (id(lower), id(upper));

        let look = engine.look_at(x, y).expect("on the map");
        assert_eq!(look.tile, TileKind::Open);
        let ids = |l: &TileLook| l.crew.iter().map(|c| c.id).collect::<Vec<_>>();
        assert_eq!(ids(&look), vec![upper], "level 0 shows its own crew");
        let below = look.below.expect("the hole shows level -1");
        assert_eq!(below.z, -1);
        assert_eq!(ids(&below), vec![lower], "level -1 shows only its crew");
    }

    #[test]
    fn a_hole_onto_space_is_named_space_and_shows_nothing_below() {
        let mut engine = GameEngine::new_demo_scene();
        let (x, y) = (10, 10); // Space on level -1, outside the lower deck.
        let player = engine.player().unwrap();
        *engine.ecs.get_mut::<Position>(player).unwrap() = Position::new(GridId::PRIMARY, x, y, 0);
        engine
            .grids_mut()
            .primary_mut()
            .level_mut(0)
            .unwrap()
            .tile_map
            .set_tile(x, y, TileKind::Open)
            .unwrap();
        let look = engine.look_at(x, y).expect("on the map");
        assert_eq!(look.tile, TileKind::Space);
        assert_eq!(look.tile_name, "Space");
        assert!(look.below.is_none(), "nothing but space below");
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
