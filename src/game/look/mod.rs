//! What the player can see of one tile: the read model behind the mouse's
//! hover tooltip, its left and right clicks and the detailed look window.
//!
//! Read-only: looking never changes the simulation.

use crate::game::crafting::{name_of, variant_of};
use crate::game::defs::{StatOverrides, Use};
use crate::game::engine::GameEngine;
use crate::game::front::Access;
use crate::game::grid::GridId;
use crate::game::sight::{SightDown, SightEnd};
use crate::game::structure_damage::DamageStage;
use crate::game::vertical::SEE_BELOW_LEVELS;
use crate::game::view::crafting::{told, Seen};
use crate::game::world::{Item, PersistId, Position, TileKind, TileState};

/// A wall fixture (a wall light) hanging over a looked-at tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookFixture {
    /// Its kind's name ("Wall light").
    pub name: String,
    /// The side of the tile its wall is on.
    pub wall: crate::game::world::Heading,
    /// Switched on.
    pub on: bool,
    /// It has power this tick.
    pub powered: bool,
}

impl LookFixture {
    /// Its name and state: "Wall light (on)", "(off)" or "(no power)".
    pub fn label(&self) -> String {
        let state = match (self.on, self.powered) {
            (false, _) => "off",
            (true, true) => "on",
            (true, false) => "no power",
        };
        format!("{} ({state})", self.name)
    }
}

/// An item stack on a looked-at tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookItem {
    /// The item entity's `PersistId` (what `PlayerCommand::PickUp` takes).
    pub id: u64,
    /// The item kind's name, and whether it burns or is charred.
    pub name: String,
    /// What it is like at a glance, if it is not just any of its kind.
    pub like: Option<String>,
    /// How many are in the stack.
    pub count: u16,
    /// What left-clicking it does.
    pub default_use: Use,
    /// It is a container (its kind has `storage`): it can be opened where
    /// it lies.
    pub container: bool,
}

/// What to add to a burning or burnt item's name.
fn burnt(item: &bevy_ecs::world::EntityRef) -> &'static str {
    if item.contains::<crate::game::fire::Burning>() {
        " (on fire)"
    } else if item.contains::<crate::game::fire::ItemCondition>() {
        " (charred)"
    } else {
        ""
    }
}

/// A crew member on a looked-at tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookCrew {
    /// The crew member's `PersistId`.
    pub id: u64,
    /// Their name ([`crate::game::names`]).
    pub name: String,
    /// Their role, e.g. "Engineer".
    pub role: &'static str,
    /// What they are doing, e.g. "at work" or "heading home".
    pub doing: &'static str,
    /// What they hold and wear, one line per filled slot in slot order:
    /// `(slot name, item name)`, e.g. `("Head", "Hard Hat")`.
    pub gear: Vec<(String, String)>,
    /// What can be seen of their injuries.
    pub injuries: Option<crate::game::view::InjuryView>,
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
    /// It went wrong and leaks heat ([`crate::game::power::fault`]).
    pub faulty: bool,
}

/// Air a person couldn't breathe well, by the `breathing` rules of
/// `medical.ron` (for healthy lungs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadAir {
    /// Too little oxygen for a good breath (`min_oxygen_pa`).
    TooLittleOxygen,
    /// Carbon dioxide at a `hypercapnia` tier.
    TooMuchCarbonDioxide,
}

impl BadAir {
    /// What is wrong with `mix` to breathe, if anything: too little oxygen
    /// first. `None` for a tile with no air (that is vacuum, not bad air).
    pub fn of(
        defs: &crate::game::defs::Defs,
        mix: &crate::game::atmosphere::GasMix,
    ) -> Option<Self> {
        use crate::game::atmosphere::Gas;
        let b = &defs.medical.breathing;
        if mix.total() == 0 {
            return None;
        }
        if mix.partial_pa(Gas::O2) < u64::from(b.min_oxygen_pa) {
            return Some(Self::TooLittleOxygen);
        }
        (b.hypercapnia_per_tick(mix.partial_pa(Gas::CO2)) > 0).then_some(Self::TooMuchCarbonDioxide)
    }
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
    /// What its batteries hold, likewise pooled.
    pub stored: u32,
    /// The most its batteries hold; 0 with none.
    pub storage: u32,
}

/// A mining module on a looked-at tile: what it is doing, and in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookMining {
    pub status: crate::game::mining::Status,
    pub label: String,
}

/// A battery bank on a looked-at tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookBattery {
    /// What it holds.
    pub charge: u32,
    /// The most it holds.
    pub capacity: u32,
    /// What its network's batteries together took last tick, or below 0
    /// what they gave.
    pub flow: i64,
}

impl LookBattery {
    /// "Charge 40%, filling", "Charge 40%, in use" or "Charge 40%".
    pub fn label(&self) -> String {
        let pct = u64::from(self.charge) * 100 / u64::from(self.capacity.max(1));
        let doing = match self.flow.signum() {
            1 => ", filling",
            -1 => ", in use",
            _ => "",
        };
        format!("Charge {pct}%{doing}")
    }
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
    /// The name of the tile's kind or of its material, or what broke there.
    pub tile_name: String,
    /// What left-clicking the tile does.
    pub tile_use: Use,
    /// The sides it is used from ([`crate::game::front`]).
    pub access: Access,
    /// Door, airlock or machine state.
    pub state: Option<TileState>,
    /// How damaged it is; `None` when whole.
    pub damage: Option<DamageStage>,
    /// Power the tile draws while on; 0 when it uses none.
    pub power_draw: u32,
    /// Whether it has power this tick (only meaningful when it draws some).
    pub powered: bool,
    /// The battery bank on the tile, if it is one.
    pub battery: Option<LookBattery>,
    /// What the mining module on the tile is doing, if it is one.
    pub mining: Option<LookMining>,
    /// How good the ores in a rock are: "Iron 4, copper 7".
    pub ores: Option<String>,
    /// What a refinery is doing, in words.
    pub refining: Option<String>,
    /// What grows in a tray, in words.
    pub growing: Option<String>,
    /// What a fabricator is doing, in words.
    pub fabricating: Option<String>,
    /// What a hull sensor or a sensor console there is doing, in words.
    pub sensing: Option<String>,
    /// What is fitted into the machine there, or the one going up, for one
    /// with sockets.
    pub parts: Option<crate::game::view::PartsView>,
    /// The decoration on the tile, if any.
    pub decoration: Option<LookDecoration>,
    /// Item stacks on the tile, by ascending id.
    pub items: Vec<LookItem>,
    /// The `PersistId` of the tile's storage unit (a Storage tile's hidden
    /// container: [`crate::game::storage`]), which can be opened.
    pub storage: Option<u64>,
    /// Wall fixtures hanging over the tile, by wall side.
    pub fixtures: Vec<LookFixture>,
    /// Crew on the tile, by ascending id.
    pub crew: Vec<LookCrew>,
    /// Whether the player stands here.
    pub player: bool,
    /// Who lies here, by `PersistId` (the player or a crew member; the
    /// lowest id when more than one).
    pub lying: Option<u64>,
    /// For whoever lies here: hooked up to an IV (`Some(true)`), or beside
    /// a stand with something hung on it (`Some(false)`); else `None`.
    pub iv: Option<bool>,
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
    /// The pressures of oxygen and carbon dioxide in the air, in pascals,
    /// `None` with no air.
    pub breath_pa: Option<(u64, u64)>,
    /// What is wrong with the air to breathe, if anything.
    pub bad_air: Option<BadAir>,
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

    /// The tile's name with its state and damage, e.g. "Door (open)" or
    /// "Window (badly damaged)".
    pub fn tile_label(&self) -> String {
        let label = self.state_label();
        match self.damage {
            Some(stage) => format!("{label} ({})", stage.words()),
            None => label,
        }
    }

    /// The tile's name with its state.
    fn state_label(&self) -> String {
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
            Some(TileState::Machine { on: false }) if self.tile == TileKind::PipeValve => {
                format!("{} (shut)", self.tile_name)
            }
            _ if self.tile == TileKind::PipeValve => format!("{} (open)", self.tile_name),
            Some(TileState::Machine { on }) => {
                format!("{} ({})", self.tile_name, if on { "on" } else { "off" })
            }
            // A machine with no state counts as on.
            None if self.tile.is_switched() => format!("{} (on)", self.tile_name),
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
                .filter_map(|(entity, item)| {
                    Some((entity.get::<PersistId>()?, item, burnt(&entity)))
                })
                .map(|(id, item, burnt)| {
                    let def = defs.item(item.item_type_id);
                    LookItem {
                        id: id.0,
                        name: format!("{}{burnt}", name_of(&self.ecs, *item)),
                        like: variant_of(&self.ecs, *item)
                            .and_then(|made| told(made, Seen::Glance)),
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
                    faulty: self
                        .ecs
                        .get::<crate::game::power::fault::ReactorFault>(found.entity)
                        .is_some(),
                    name: def.map_or("Object", |d| d.name.as_str()).to_string(),
                    default_use: def.map_or(Use::Nothing, |d| d.default_use),
                    power_output: crate::game::power::output_of(o, defs.power_output(found.kind)),
                }
            })
        };

        let player = self.player_position().is_some_and(|p| here(&p));
        let site = self
            .construction_sites_on(grid_id, z)
            .into_iter()
            .find(|(sx, sy, _, _)| (*sx, *sy) == (x, y))
            .map(|(_, _, action, _)| action.label(self.defs()));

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
        let power_draw = crate::game::power::draw_of(level.tile_override(x, y), def.power_draw);
        let has_air = crate::game::atmosphere::holds_air(tile_map, x, y);
        let mix = level.atmos.mix(x, y);
        let network = network_at(level, x, y);
        let battery = (tile == TileKind::Battery).then(|| LookBattery {
            charge: level.batteries.get(&(x, y)).copied().unwrap_or(0),
            capacity: crate::game::power::battery::of_tile(level, defs.battery(), (x, y)).capacity,
            flow: network.map_or(0, |n| level.power.networks[n.index].flow),
        });
        let state = tile_map.state(x, y);
        let powered = level.power.powered.binary_search(&(x, y)).is_ok();
        let mining = crate::game::mining::status(self.grids(), defs, at);
        let mining = mining.map(|status| LookMining {
            status,
            label: status.label(defs),
        });
        let ores = crate::game::mining::vein_grades(&self.ecs, self.grids(), grid_id, tile);
        let ores = ores
            .iter()
            .map(|&(ore, n)| format!("{} {n}", defs.item_name(ore)));
        let ores = ores.collect::<Vec<_>>().join(", ");
        let ores = (!ores.is_empty()).then(|| format!("Grades: {ores}"));
        let refining = crate::game::refining::status(self.grids(), defs, at);
        let refining = refining.map(|status| status.label(defs));
        let growing = crate::game::farming::label(defs, level, (x, y));
        let fabricating = crate::game::fabricator::status(self.grids(), defs, at);
        let fabricating = fabricating.map(|status| status.label(&self.ecs));
        let sensing = crate::game::sensors::status(&self.ecs, self.grids(), at);
        let light = level.light.light(x, y).level;
        // A tile drawn as another kind (a hole as Space) has that one's name.
        let tile_name = match tile_map.tile(x, y) {
            Some(kind) if kind == tile => defs.tile_name_at(tile_map, x, y)?,
            _ => defs.tile_name(tile).to_string(),
        };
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
        let lying_entity = crate::game::medical::lying_on(&self.ecs, at).filter(|_| !roof);
        let lying = lying_entity
            .and_then(|e| self.ecs.get::<PersistId>(e))
            .map(|p| p.0);
        let iv = lying_entity.and_then(|e| {
            if self.ecs.get::<crate::game::medical::IvLine>(e).is_some() {
                return Some(true);
            }
            crate::game::medical::iv::stand_beside(&self.ecs, self.grids(), e).map(|_| false)
        });
        let site = site.filter(|_| !roof);
        let fixtures = if roof {
            Vec::new()
        } else {
            fixtures_over(defs, level, x, y)
        };

        Some(TileLook {
            grid: grid_id,
            z,
            x,
            y,
            tile,
            tile_name,
            tile_use,
            access: Access::of(defs, tile, tile_map.heading(x, y)),
            state,
            damage: DamageStage::at(defs, tile_map, x, y).filter(|_| !roof),
            power_draw,
            powered,
            battery: battery.filter(|_| !roof),
            mining: mining.filter(|_| !roof),
            ores: ores.filter(|_| !roof),
            refining: refining.filter(|_| !roof),
            growing: growing.filter(|_| !roof),
            fabricating: fabricating.filter(|_| !roof),
            sensing: sensing.filter(|_| !roof),
            parts: self.parts_view(at).filter(|_| !roof),
            decoration,
            items,
            storage,
            fixtures,
            crew,
            player,
            lying,
            iv,
            climb,
            site,
            light,
            pressure_pa: has_air.then(|| mix.pressure_pa()),
            temperature_ck: has_air.then_some(mix.temperature),
            breath_pa: has_air.then(|| {
                use crate::game::atmosphere::Gas;
                (mix.partial_pa(Gas::O2), mix.partial_pa(Gas::CO2))
            }),
            bad_air: has_air.then(|| BadAir::of(defs, &mix)).flatten(),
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
        use crate::game::routine::Phase;
        use crate::game::world::{Path, Routine};
        let mut crew: Vec<LookCrew> = crate::game::people::people(&self.ecs)
            // The possessed person is `TileLook::player`.
            .filter(|entity| Some(entity.id()) != self.player())
            .filter(|entity| entity.get::<Position>().is_some_and(|p| *p == at))
            .filter_map(|entity| {
                let id = entity.get::<PersistId>()?.0;
                // Moving: steps left on this level (as the debug overlay counts).
                let moving = entity
                    .get::<Path>()
                    .is_some_and(|p| p.0.iter().any(|s| s.grid == at.grid && s.z == at.z));
                let asleep = crate::game::sleep::is_asleep(&self.ecs, entity.id());
                let fun = self.fun_of(entity.id()).and_then(|f| f.doing);
                let doing = match (entity.get::<Routine>().map(|r| r.phase), moving) {
                    _ if asleep => "asleep",
                    _ if fun.is_some() => fun.unwrap_or_default(),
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
                    name: self.person_name(entity.id()),
                    role: crate::game::names::role_name(&self.ecs, entity.id()),
                    doing,
                    gear,
                    injuries: self.injuries_of(entity.id()),
                })
            })
            .collect();
        crew.sort_by_key(|c| c.id);
        crew
    }
}

/// The wall fixtures hanging over tile `(x, y)` of `level`, by wall side.
fn fixtures_over(
    defs: &crate::game::defs::Defs,
    level: &crate::game::level::Level,
    x: u16,
    y: u16,
) -> Vec<LookFixture> {
    use crate::game::world::Heading;
    level
        .tile_map
        .fixtures()
        .range((x, y, Heading::S)..=(x, y, Heading::W))
        .map(|(&(_, _, wall), f)| LookFixture {
            name: defs.fixture(f.kind).name.clone(),
            wall,
            on: f.on,
            powered: level.power.fixture_powered(x, y, wall),
        })
        .collect()
}

/// The power network a tile is part of (a cable or a consumer on it, or a
/// producer beside it), with its totals: pooled across docks and risers,
/// as last tick's power system shared them out.
pub(in crate::game) fn network_at(
    level: &crate::game::level::Level,
    x: u16,
    y: u16,
) -> Option<LookNetwork> {
    network(level, level.power.tiles.network_of(x, y)?)
}

/// The network numbered `index` on `level`.
pub(in crate::game) fn network(
    level: &crate::game::level::Level,
    index: usize,
) -> Option<LookNetwork> {
    let net = level.power.networks.get(index)?;
    Some(LookNetwork {
        index,
        supply: net.supply,
        demand: net.demand,
        stored: net.stored,
        storage: net.storage,
    })
}

#[cfg(test)]
mod tests;
