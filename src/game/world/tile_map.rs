//! Tiles: `TileKind`, `TileState`, `Underlay`, the `TileMap` of one level,
//! and the save encoding of tile kinds.

use serde::{Deserialize, Serialize};

use crate::game::building::Layer;
use crate::game::heading::Heading;

/// Kind of tile occupying a grid cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileKind {
    /// Blocks movement (`is_blocked` returns true).
    Wall,
    /// Walkable.
    Floor,
    /// Door: blocks movement when closed, walkable when open. State stored in
    /// `TileState` (open/closed).
    Door,
    /// Airlock: blocks movement when sealed, walkable when open. State stored
    /// in `TileState` (sealed/open).
    Airlock,
    /// Machine: generic machinery slot. Not inherently blocking.
    Machine,
    /// Storage: item container. Not inherently blocking.
    Storage,
    /// Ground: the natural surface under a floor. Walkable.
    Ground,
    /// Space: the void outside a station. Blocks movement.
    Space,
    /// Subfloor: a structural layer under a floor. Walkable.
    Subfloor,
    /// Lamp: a powered light source. Walkable and holds air, like Machine.
    /// Built on Floor; deconstructs to Floor.
    Lamp,
    /// Helm: the console a pilot stands at to fly the grid it is on.
    /// Walkable and holds air, like Machine. Built on Floor; deconstructs to
    /// Floor.
    Helm,
    /// Open: no floor, so the level below shows through. The bare tile of
    /// any level above a grid's lowest, the way Space is the bare tile in
    /// space. Not blocking and holds air; what passes down through it is in
    /// its definition's `vertical` rules.
    Open,
    /// Stairs: climb one level within the tile. Their heading is the uphill
    /// direction: stepping off them that way lands on the level above (see
    /// `crate::game::vertical`). Walkable and holds air. Built on Floor;
    /// deconstructs to Floor.
    Stairs,
    /// Ladder: climbed up or down to a ladder on the same tile of the level
    /// above or below. Its top end is a hatch that holds you up. Walkable
    /// and holds air. Built on Floor; deconstructs to Floor.
    Ladder,
    /// Cable riser: carries power to a riser on the same tile of the level
    /// above or below. Cables (laid on the subfloor) meet it like a machine. Walkable and holds air.
    /// Built on Floor; deconstructs to Floor.
    CableRiser,
    /// Window: a pane in a wall frame. Blocks movement and air like a wall
    /// but lets light and sight through. Built on Floor; deconstructs to
    /// Floor.
    Window,
    /// Table: furniture. Walkable and holds air. Built on Floor;
    /// deconstructs to Floor.
    Table,
    /// Bunk: a bed, drawn per heading. Walkable and holds air. Built on
    /// Floor; deconstructs to Floor.
    Bunk,
    /// Locker: a tall personal locker, drawn per heading. Walkable and holds
    /// air. Built on Floor; deconstructs to Floor.
    Locker,
    /// Hydroponics: a plant tray under a grow light. Walkable and holds air.
    /// Built on Floor; deconstructs to Floor.
    Hydroponics,
    /// Operating table: surgery goes best on it. Walkable and holds air.
    /// Built on Floor; deconstructs to Floor.
    OperatingTable,
    /// Medical bed: lying in it heals faster than a bunk. Walkable and holds air.
    /// Built on Floor; deconstructs to Floor.
    MedicalBed,
    /// IV stand: a bag hangs on it and drips into a patient beside it. Walkable and holds air.
    /// Built on Floor; deconstructs to Floor.
    IvStand,
    /// Sleeper: stabilises the patient lying in it and injects reagents; uses power. Walkable and holds air.
    /// Built on Floor; deconstructs to Floor.
    Sleeper,
    /// Body scanner: reads the body of whoever lies on it. Walkable and holds air.
    /// Built on Floor; deconstructs to Floor.
    BodyScanner,
    /// Recharger: charges the power cells and tasers put in it; uses power. Walkable and holds air.
    /// Built on Floor; deconstructs to Floor.
    Recharger,
    /// Scrubber: a floor vent that takes carbon dioxide out of the air
    /// while it has power. Walkable and holds air.
    Scrubber,
    /// Oxygen generator: makes oxygen while it has power, until the air
    /// on it has enough. Walkable and holds air.
    OxygenGenerator,
    /// Battery bank: stores its network's spare power and gives it back
    /// when it runs short ([`crate::game::power::battery`]). Walkable and
    /// holds air.
    Battery,
    /// Asteroid rock, with ore in it for a mining module to take
    /// ([`crate::game::mining`]). Blocks movement.
    AsteroidRock,
    /// A vein of rare ore in an asteroid: rock with better ore in it.
    OreVein,
    /// Mining module: hangs on the outside of a hull, drills the rock in
    /// front of it and passes the ore inside ([`crate::game::mining`]).
    /// Blocks movement.
    MiningModule,
    /// Laser turret: shoots enemies of its grid's owner while it has power
    /// ([`crate::game::turrets`]). Built on Floor, or outside on Space
    /// against a hull. Blocks movement.
    LaserTurret,
    /// Refinery: turns ore into what is built with while someone works at
    /// it, fouling the air ([`crate::game::refining`]). Used from its front,
    /// switched on and off. Built on Floor. Blocks movement.
    Refinery,
    /// Fabricator: makes parts from materials while someone works at it,
    /// as its queue says ([`crate::game::fabricator`]). Used from its
    /// front. Built on Floor. Blocks movement.
    Fabricator,
    /// Telescope: a hull sensor that sees heat and light
    /// ([`crate::game::sensors`]). Hangs on the outside of a hull as a
    /// mining module does. Blocks movement.
    Telescope,
    /// Passive radar: a hull sensor that hears radio. Hangs outside.
    PassiveRadar,
    /// Active radar: a hull sensor that pings when told to. Hangs outside.
    ActiveRadar,
    /// Sensor console: whoever works at it makes the hull sensors of its
    /// grid better. Used from its front. Built on Floor. Blocks movement.
    SensorConsole,
    /// Gas pump: moves gas from the pipe behind it into the pipe ahead ([`crate::game::pipes`]).
    GasPump,
    /// Pipe valve: joins the pipes on two sides of it while open.
    PipeValve,
    /// Gas tank: holds the gas of the pipe beside it.
    GasTank,
    /// Air vent: lets air out of a pipe into the room.
    AirVent,
    /// Air intake: takes stale air from the room into a pipe.
    AirIntake,
    /// Gas filter: a pump that moves one gas only.
    GasFilter,
    /// Air supply: turns stale air from the pipe behind it into good air ahead.
    AirSupply,
    /// Signal button: sends a number for a moment when pressed.
    SignalButton,
    /// Signal switch: sends a number while it is on.
    SignalSwitch,
    /// Signal sensor: sends what it reads.
    SignalSensor,
    /// Logic box: makes one number of two.
    LogicBox,
    /// Ice melter: melts ice into the pipe under or beside it.
    WaterMelter,
    /// Water tank: holds the water of the pipe beside it.
    WaterTank,
    /// Stove: where crops are cooked into meals.
    Stove,
    /// Engine: on the outside of a hull, pushes its ship.
    Engine,
    /// Ship frame: becomes a new ship, docked where it is built.
    ShipFrame,
    /// Card table: people play at it in their free time
    /// ([`crate::game::fun`]).
    CardTable,
    /// Arcade cabinet: a game for one; uses power.
    Arcade,
    /// Morgue tray: three drawers, a body in each
    /// ([`crate::game::remains::holder`]).
    MorgueDrawers,
    /// Morgue slab: the dead are prepared on it.
    MorgueSlab,
    /// Incinerator: burns what is put into it.
    Incinerator,
    /// Ejection chute in a hull wall: shoots what is put into it into space.
    EjectionChute,
    /// Ore bin: a storage unit for ore, which a mining module fills and crew
    /// empty.
    OreBin,
    /// Broken window: the empty frame a window leaves, with jagged glass.
    /// Slow to climb through, and lets air and shots pass. What it was is
    /// in [`TileMap::wreck`]; it deconstructs to Floor.
    BrokenWindow,
    /// Broken machine: what is left of a machine. It does nothing. What it
    /// was is in [`TileMap::wreck`]; it deconstructs to Floor.
    BrokenMachine,
}

impl TileKind {
    /// Whether it is a machine on a power network: it draws its tile's
    /// `power_draw` while on. A plain `Machine` and a refinery can be
    /// switched off ([`TileKind::is_switched`]); the medical machines, the recharger, life support, the
    /// mining module, the engine, the laser turret, the fabricator, the hull sensors and
    /// their console and hydroponics trays are always on.
    pub fn is_machine(self) -> bool {
        matches!(
            self,
            TileKind::Machine
                | TileKind::Sleeper
                | TileKind::BodyScanner
                | TileKind::Recharger
                | TileKind::Scrubber
                | TileKind::OxygenGenerator
                | TileKind::MiningModule
                | TileKind::LaserTurret
                | TileKind::Refinery
                | TileKind::Fabricator
                | TileKind::Telescope
                | TileKind::PassiveRadar
                | TileKind::ActiveRadar
                | TileKind::SensorConsole
                | TileKind::Engine
                | TileKind::Stove
                | TileKind::Arcade
                | TileKind::MorgueDrawers
                | TileKind::Incinerator
                | TileKind::EjectionChute
                | TileKind::WaterMelter
                | TileKind::AirSupply
                | TileKind::GasFilter
                | TileKind::AirIntake
                | TileKind::AirVent
                | TileKind::GasPump
                | TileKind::Hydroponics
        )
    }

    /// Whether people lie in it along its length, their head at its back:
    /// the beds, the sleeper and the operating table.
    pub fn is_lain_in(self) -> bool {
        matches!(
            self,
            TileKind::Bunk
                | TileKind::MedicalBed
                | TileKind::OperatingTable
                | TileKind::Sleeper
                | TileKind::MorgueSlab
        )
    }

    /// Whether it makes things from recipes ([`crate::game::fabricator`]).
    pub fn is_fabricator(self) -> bool {
        matches!(self, TileKind::Fabricator | TileKind::Stove)
    }

    /// Whether it is a sensor on the outside of a hull
    /// ([`crate::game::sensors`]).
    pub fn is_hull_sensor(self) -> bool {
        matches!(
            self,
            TileKind::Telescope | TileKind::PassiveRadar | TileKind::ActiveRadar
        )
    }

    /// Whether it always hangs on the outside of a hull, a wall behind it
    /// and floor behind that ([`crate::game::mining::mount`]).
    pub fn hangs_on_hull(self) -> bool {
        matches!(self, TileKind::MiningModule | TileKind::Engine) || self.is_hull_sensor()
    }

    /// Whether it is switched on and off by hand
    /// ([`TileState::Machine`]); with no state it is on.
    pub fn is_switched(self) -> bool {
        matches!(
            self,
            TileKind::Machine
                | TileKind::Refinery
                | TileKind::WaterMelter
                | TileKind::SignalSwitch
                | TileKind::AirSupply
                | TileKind::GasFilter
                | TileKind::AirIntake
                | TileKind::AirVent
                | TileKind::GasPump
                | TileKind::PipeValve
        )
    }

    /// Every tile kind, in declaration order.
    pub const ALL: [TileKind; 64] = [
        TileKind::Wall,
        TileKind::Floor,
        TileKind::Door,
        TileKind::Airlock,
        TileKind::Machine,
        TileKind::Storage,
        TileKind::Ground,
        TileKind::Space,
        TileKind::Subfloor,
        TileKind::Lamp,
        TileKind::Helm,
        TileKind::Open,
        TileKind::Stairs,
        TileKind::Ladder,
        TileKind::CableRiser,
        TileKind::Window,
        TileKind::Table,
        TileKind::Bunk,
        TileKind::Locker,
        TileKind::Hydroponics,
        TileKind::OperatingTable,
        TileKind::MedicalBed,
        TileKind::IvStand,
        TileKind::Sleeper,
        TileKind::BodyScanner,
        TileKind::Recharger,
        TileKind::Scrubber,
        TileKind::OxygenGenerator,
        TileKind::Battery,
        TileKind::AsteroidRock,
        TileKind::OreVein,
        TileKind::MiningModule,
        TileKind::LaserTurret,
        TileKind::Refinery,
        TileKind::Fabricator,
        TileKind::Telescope,
        TileKind::PassiveRadar,
        TileKind::ActiveRadar,
        TileKind::SensorConsole,
        TileKind::GasPump,
        TileKind::PipeValve,
        TileKind::GasTank,
        TileKind::AirVent,
        TileKind::AirIntake,
        TileKind::GasFilter,
        TileKind::AirSupply,
        TileKind::SignalButton,
        TileKind::SignalSwitch,
        TileKind::SignalSensor,
        TileKind::LogicBox,
        TileKind::WaterMelter,
        TileKind::WaterTank,
        TileKind::Stove,
        TileKind::Engine,
        TileKind::ShipFrame,
        TileKind::CardTable,
        TileKind::Arcade,
        TileKind::MorgueDrawers,
        TileKind::MorgueSlab,
        TileKind::Incinerator,
        TileKind::EjectionChute,
        TileKind::OreBin,
        TileKind::BrokenWindow,
        TileKind::BrokenMachine,
    ];
}

/// What lies underneath every tile on a map-wide basis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Underlay {
    /// Solid ground underneath the floor.
    #[default]
    Ground,
    /// Open space underneath the floor (e.g. a station in orbit).
    Space,
    /// The level below, seen through: the underlay of a level above a
    /// grid's lowest. Taking up a tile's floor and subfloor on any level
    /// with a level beneath leaves Open, whatever the underlay says
    /// (`crate::game::construction::bare_tile`).
    Open,
}

/// Per-tile dynamic state for doors, airlocks, and machines.
///
/// Only doors, airlocks, and machines have state; other tile kinds ignore it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileState {
    /// Door state: `true` = open (walkable), `false` = closed (blocking).
    Door { open: bool },
    /// Airlock state: `true` = sealed (blocking), `false` = open (walkable).
    Airlock { sealed: bool },
    /// Machine state: `true` = on (can receive power), `false` = off.
    ///
    /// For every kind that [`TileKind::is_switched`]; one with no
    /// `TileState` counts as on.
    Machine { on: bool },
    /// Whether a morgue tray has a drawer out, or an incinerator or a chute
    /// is at work (`crate::game::remains::holder`). It has no say in power.
    Working { on: bool },
}

impl TileState {
    /// Returns the tile kind this state belongs to.
    pub fn kind(&self) -> TileKind {
        match self {
            TileState::Door { .. } => TileKind::Door,
            TileState::Airlock { .. } => TileKind::Airlock,
            TileState::Machine { .. } => TileKind::Machine,
            TileState::Working { .. } => TileKind::Incinerator,
        }
    }

    /// Returns true if this state blocks movement.
    pub fn blocks_movement(&self) -> bool {
        match self {
            TileState::Door { open } => !open,
            TileState::Airlock { sealed } => *sealed,
            TileState::Machine { .. } | TileState::Working { .. } => false,
        }
    }
}

/// Fixed-size, row-major tile grid. Width/height fixed at construction.
pub struct TileMap {
    width: u16,
    height: u16,
    tiles: Vec<TileKind>,
    /// Dynamic state for doors and airlocks, keyed by (y * width + x).
    states: Vec<Option<TileState>>,
    /// What lies underneath every tile on this map: Ground or Space.
    underlay: Underlay,
    /// One bool per tile (row-major, `width * height` long): whether a
    /// subfloor lies under that tile.
    subfloor: Vec<bool>,
    /// What is laid on each tile's subfloor (row-major, `width * height`
    /// long): cables and the like ([`super::subfloor`]).
    laid: Vec<super::SubfloorSet>,
    /// Headings of the tiles that are not at the default (south), keyed by
    /// `(x, y)`. Sparse: most tiles have no heading and store nothing.
    headings: std::collections::BTreeMap<(u16, u16), Heading>,
    /// Wall fixtures (wall lights), by where they hang
    /// ([`super::fixtures`]). Sparse.
    fixtures: std::collections::BTreeMap<super::FixtureAt, super::Fixture>,
    /// Integrity each damaged tile has lost ([`super::tile_damage`]).
    /// Sparse; cleared when a tile changes kind.
    pub(super) damage: std::collections::BTreeMap<(u16, u16), u32>,
    /// What each tile that is not plain is made of
    /// ([`super::tile_material`]). Sparse; cleared when a tile changes kind.
    pub(super) materials: std::collections::BTreeMap<(u16, u16), crate::game::defs::MaterialId>,
    /// What each thing built here was made of, where that is not plain
    /// ([`super::tile_made`]). Sparse; goes with the thing.
    pub(super) made: std::collections::BTreeMap<super::MadeAt, crate::game::building::MadeOf>,
    /// The paint on floor plates ([`super::tile_paint`]). Sparse; cleared
    /// when a tile's plate goes.
    pub(super) paint: std::collections::BTreeMap<(u16, u16), super::Paint>,
    /// The ore in the rock ([`super::tile_vein`]). Sparse; an entry goes when
    /// its tile changes kind.
    pub(super) veins: super::Veins,
    /// The shape of each tile that does not fill its square
    /// ([`super::tile_shape`]). Sparse; cleared when a tile changes kind.
    pub(super) shapes: std::collections::BTreeMap<(u16, u16), super::TileShape>,
    /// What each wreck was ([`super::tile_wreck`]). Sparse; cleared when a
    /// tile changes kind.
    pub(super) wrecks: std::collections::BTreeMap<(u16, u16), super::Wreck>,
    /// Incremented whenever a tile, its state, heading, what is laid on its
    /// subfloor or a fixture changes,
    /// so consumers (e.g. the power system) can avoid rescanning an
    /// unchanged grid.
    generation: u64,
    /// How many of those were a door or an airlock opening or shutting.
    door_changes: u64,
    /// How many were any other change of a tile's state: something
    /// switched, or at work.
    switch_changes: u64,
    /// Counts what changes where air can go: [`Self::air_generation`].
    air_generation: u64,
}

impl TileMap {
    /// Fixed dimensions for Phase 1 test rooms: 10x10.
    pub const TEST_ROOM_WIDTH: u16 = 10;
    pub const TEST_ROOM_HEIGHT: u16 = 10;

    /// Demo scene room dimensions: 180x180 for showcasing more entities and camera movement.
    pub const DEMO_ROOM_WIDTH: u16 = 180;
    pub const DEMO_ROOM_HEIGHT: u16 = 180;

    /// Build a map of the given size, every cell initialized to `fill`.
    ///
    /// Defaults to underlay `Ground`, no subfloor anywhere and nothing laid.
    ///
    /// Assumption: `width * height` fits in `usize` (guaranteed for `u16`
    /// dimensions on all supported targets).
    pub fn filled(width: u16, height: u16, fill: TileKind) -> Self {
        let size = usize::from(width) * usize::from(height);
        Self {
            width,
            height,
            tiles: vec![fill; size],
            states: vec![None; size],
            underlay: Underlay::Ground,
            subfloor: vec![false; size],
            laid: vec![super::SubfloorSet::EMPTY; size],
            headings: std::collections::BTreeMap::new(),
            fixtures: std::collections::BTreeMap::new(),
            damage: std::collections::BTreeMap::new(),
            materials: std::collections::BTreeMap::new(),
            made: std::collections::BTreeMap::new(),
            paint: std::collections::BTreeMap::new(),
            veins: super::Veins::default(),
            shapes: std::collections::BTreeMap::new(),
            wrecks: std::collections::BTreeMap::new(),
            generation: 0,
            door_changes: 0,
            switch_changes: 0,
            air_generation: 0,
        }
    }

    /// Build a floor-filled map of the given size.
    ///
    /// Defaults to underlay `Ground` and no subfloor anywhere.
    pub fn new(width: u16, height: u16) -> Self {
        Self::filled(width, height, TileKind::Floor)
    }

    pub fn width(&self) -> u16 {
        self.width
    }

    /// Returns the width as `u32` for use at the render/viewport boundary,
    /// where dimensions are `u32`.
    pub fn width_u32(&self) -> u32 {
        u32::from(self.width)
    }

    pub fn height(&self) -> u16 {
        self.height
    }

    /// Generation counter: incremented whenever a tile or its state changes.
    /// Consumers can use this to avoid rescanning an unchanged grid.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// [`Self::generation`], but for doors and airlocks, which open and shut
    /// all the time: for consumers that never ask about one's state.
    pub fn doorless_generation(&self) -> u64 {
        self.generation - self.door_changes
    }

    /// [`Self::generation`], but for every tile's state: for consumers that
    /// ask only what is built and laid where, and which way it faces.
    pub fn built_generation(&self) -> u64 {
        self.generation - self.door_changes - self.switch_changes
    }

    /// Moves whenever where air can go does: with a tile's kind, or a door
    /// or an airlock opening or shutting. What is laid under a floor,
    /// painted on it or switched on it stops no air.
    pub fn air_generation(&self) -> u64 {
        self.air_generation
    }

    /// Note a change, for consumers comparing [`Self::generation`].
    pub(super) fn changed(&mut self) {
        self.generation += 1;
    }

    /// Note a change of where air can go.
    pub(super) fn air_changed(&mut self) {
        self.changed();
        self.air_generation += 1;
    }

    /// What lies underneath every tile on this map: `Ground` or `Space`.
    pub fn underlay(&self) -> Underlay {
        self.underlay
    }

    /// Sets the map-wide underlay.
    pub fn set_underlay(&mut self, underlay: Underlay) {
        self.underlay = underlay;
    }

    /// Returns whether a subfloor lies under tile `(x, y)`.
    ///
    /// Out-of-bounds reads return `false`.
    pub fn has_subfloor(&self, x: u16, y: u16) -> bool {
        if self.in_bounds(x, y) {
            self.subfloor[self.index(x, y)]
        } else {
            false
        }
    }

    /// Sets the subfloor flag for tile `(x, y)`.
    ///
    /// Returns `Err` out of bounds, like [`TileMap::set_tile`]. Changing the
    /// flag bumps [`generation`].
    pub fn set_subfloor(&mut self, x: u16, y: u16, value: bool) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_subfloor out of bounds");
        }
        let idx = self.index(x, y);
        self.subfloor[idx] = value;
        self.generation += 1;
        Ok(())
    }

    /// What is laid on the subfloor of tile `(x, y)`: empty off the map.
    pub fn laid(&self, x: u16, y: u16) -> super::SubfloorSet {
        if self.in_bounds(x, y) {
            self.laid[self.index(x, y)]
        } else {
            super::SubfloorSet::EMPTY
        }
    }

    /// What is laid on every tile's subfloor, row-major.
    pub fn laid_cells(&self) -> &[super::SubfloorSet] {
        &self.laid
    }

    /// Whether anything is laid anywhere on the map.
    pub fn has_laid(&self) -> bool {
        self.laid.iter().any(|set| !set.is_empty())
    }

    /// Set what is laid on the subfloor of tile `(x, y)`. Checks no rules
    /// (`crate::game::subfloor` does): a test or a scene may lay anything
    /// anywhere.
    pub fn set_laid(
        &mut self,
        x: u16,
        y: u16,
        set: super::SubfloorSet,
    ) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_laid out of bounds");
        }
        let idx = self.index(x, y);
        self.laid[idx] = set;
        let there = |at: &super::MadeAt| match at.2 {
            Layer::Laid(kind) => (at.0, at.1) != (x, y) || set.contains(kind),
            _ => true,
        };
        self.made.retain(|at, _| there(at));
        self.generation += 1;
        Ok(())
    }

    /// Lay one `kind` on the subfloor of tile `(x, y)`, beside whatever is
    /// there ([`Self::set_laid`]).
    pub fn lay(&mut self, x: u16, y: u16, kind: super::SubfloorKind) -> Result<(), &'static str> {
        self.set_laid(x, y, self.laid(x, y).with(kind))
    }

    /// Returns the height as `u32` for use at the render/viewport boundary,
    /// where dimensions are `u32`.
    pub fn height_u32(&self) -> u32 {
        u32::from(self.height)
    }

    /// True when `(x, y)` lies inside the grid.
    pub fn in_bounds(&self, x: u16, y: u16) -> bool {
        x < self.width && y < self.height
    }

    fn index(&self, x: u16, y: u16) -> usize {
        // Row-major layout: y * width + x.
        usize::from(y) * usize::from(self.width) + usize::from(x)
    }

    pub fn tile(&self, x: u16, y: u16) -> Option<TileKind> {
        if self.in_bounds(x, y) {
            Some(self.tiles[self.index(x, y)])
        } else {
            None
        }
    }

    /// Get the dynamic state for a tile, if any.
    pub fn state(&self, x: u16, y: u16) -> Option<TileState> {
        if self.in_bounds(x, y) {
            self.states[self.index(x, y)]
        } else {
            None
        }
    }

    /// Row-major tiles slice and per-cell state slice (same length), for
    /// full-grid scans where bounds are already known.
    pub(crate) fn cells(&self) -> (&[TileKind], &[Option<TileState>]) {
        (&self.tiles, &self.states)
    }

    /// Open the door at (x, y) if it is a closed door. Returns `true` when
    /// it opened one: a step into a closed door opens it instead of moving.
    pub fn open_closed_door(&mut self, x: u16, y: u16) -> bool {
        let closed = matches!(
            (self.tile(x, y), self.state(x, y)),
            (Some(TileKind::Door), Some(TileState::Door { open: false }))
        );
        closed && self.set_state(x, y, TileState::Door { open: true }).is_ok()
    }

    /// Close the door at (x, y) if it is a door; any other tile is left as
    /// it is. Returns `true` when it closed one.
    pub fn close_door(&mut self, x: u16, y: u16) -> bool {
        self.tile(x, y) == Some(TileKind::Door)
            && self
                .set_state(x, y, TileState::Door { open: false })
                .is_ok()
    }

    /// Seal the airlock at (x, y) if it is an unsealed airlock; any other
    /// tile is left as it is. Returns `true` when it sealed one.
    pub fn seal_airlock(&mut self, x: u16, y: u16) -> bool {
        let open = matches!(
            (self.tile(x, y), self.state(x, y)),
            (
                Some(TileKind::Airlock),
                Some(TileState::Airlock { sealed: false })
            )
        );
        open && self
            .set_state(x, y, TileState::Airlock { sealed: true })
            .is_ok()
    }

    /// Set the dynamic state for a tile. One it is in already is no change.
    pub fn set_state(&mut self, x: u16, y: u16, state: TileState) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_state out of bounds");
        }
        let idx = self.index(x, y);
        if self.states[idx].replace(state) == Some(state) {
            return Ok(());
        }
        self.generation += 1;
        match state {
            TileState::Door { .. } | TileState::Airlock { .. } => {
                self.door_changes += 1;
                self.air_generation += 1;
            }
            TileState::Machine { .. } | TileState::Working { .. } => self.switch_changes += 1,
        }
        Ok(())
    }

    /// Set the tile at (x, y) to `kind`. Returns `Err` if out of bounds.
    ///
    /// Setting a Door or Airlock initializes its state if not already present.
    /// Setting any other kind removes the state. Changing the kind resets
    /// the tile's heading to the default and clears its damage, material and wreck:
    /// they belonged to the old thing. Its paint goes only with its floor plate.
    pub fn set_tile(&mut self, x: u16, y: u16, kind: TileKind) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_tile out of bounds");
        }
        let idx = self.index(x, y);
        // The same kind again keeps its heading and its state (a door stays
        // open, a machine stays switched off). A new kind starts afresh:
        // the default heading and its initial state, if it has one.
        if self.tiles[idx] != kind {
            self.headings.remove(&(x, y));
            self.damage.remove(&(x, y));
            self.materials.remove(&(x, y));
            self.forget_made(x, y, kind);
            self.wrecks.remove(&(x, y));
            self.shapes.remove(&(x, y));
            self.veins.tiles.remove(&(x, y));
            self.veins.marked.remove(&(x, y));
            if !kind.has_floor_plate() {
                self.paint.remove(&(x, y));
            }
            self.tiles[idx] = kind;
            self.states[idx] = initial_state(kind);
        }

        self.generation += 1;
        self.air_generation += 1;

        Ok(())
    }

    /// The heading of the tile at `(x, y)`: the default (south) unless one
    /// was set.
    pub fn heading(&self, x: u16, y: u16) -> Heading {
        self.headings.get(&(x, y)).copied().unwrap_or_default()
    }

    /// Set the heading of the tile at `(x, y)`. The default (south) is
    /// stored as nothing. Returns `Err` if out of bounds.
    pub fn set_heading(&mut self, x: u16, y: u16, heading: Heading) -> Result<(), &'static str> {
        if !self.in_bounds(x, y) {
            return Err("set_heading out of bounds");
        }
        let changed = if heading == Heading::default() {
            self.headings.remove(&(x, y)).is_some()
        } else {
            self.headings.insert((x, y), heading) != Some(heading)
        };
        if changed {
            self.generation += 1;
        }
        Ok(())
    }

    /// The fixture hanging at `at`, if any.
    pub fn fixture(&self, at: super::FixtureAt) -> Option<super::Fixture> {
        self.fixtures.get(&at).copied()
    }

    /// Every fixture, by where it hangs (`(x, y, wall)` order).
    pub fn fixtures(&self) -> &std::collections::BTreeMap<super::FixtureAt, super::Fixture> {
        &self.fixtures
    }

    /// Hang `fixture` at `at`, or take the one there down (`None`).
    /// Doesn't check walls: `crate::game::fixtures` does. Returns `Err`
    /// if the tile is out of bounds.
    pub fn set_fixture(
        &mut self,
        at: super::FixtureAt,
        fixture: Option<super::Fixture>,
    ) -> Result<(), &'static str> {
        if !self.in_bounds(at.0, at.1) {
            return Err("set_fixture out of bounds");
        }
        let old = match fixture {
            Some(f) => self.fixtures.insert(at, f),
            None => {
                self.made.remove(&(at.0, at.1, Layer::On(at.2)));
                self.fixtures.remove(&at)
            }
        };
        if old != fixture {
            self.generation += 1;
        }
        Ok(())
    }

    /// Every tile not at the default heading, by `(x, y)`.
    pub fn headings(&self) -> &std::collections::BTreeMap<(u16, u16), Heading> {
        &self.headings
    }

    /// A tile blocks movement if it is out of bounds or [`blocks_movement`]
    /// says its kind in its state does.
    pub fn is_blocked(&self, x: u16, y: u16) -> bool {
        self.tile(x, y)
            .is_none_or(|kind| blocks_movement(kind, self.state(x, y)))
    }

    /// Convenience wrapper: a tile blocks movement if it is out of bounds or
    /// a blocking tile kind, assuming all doors are closed and all airlocks
    /// are sealed (conservative default).
    pub fn is_blocked_default(&self, x: u16, y: u16) -> bool {
        self.is_blocked(x, y)
    }
}

/// The state a tile of `kind` starts in when set: a door closed, an airlock
/// sealed. `None` for kinds without one.
pub fn initial_state(kind: TileKind) -> Option<TileState> {
    match kind {
        TileKind::Door => Some(TileState::Door { open: false }),
        TileKind::SignalSwitch => Some(TileState::Machine { on: false }),
        TileKind::MorgueDrawers | TileKind::Incinerator | TileKind::EjectionChute => {
            Some(TileState::Working { on: false })
        }
        TileKind::Airlock => Some(TileState::Airlock { sealed: true }),
        _ => None,
    }
}

/// Whether a tile of `kind` in `state` blocks movement: a wall, a window,
/// space, rock, a mining module, a turret, a refinery, a fabricator, a hull sensor and its console always, a door or airlock while closed (or with no state), nothing else.
pub fn blocks_movement(kind: TileKind, state: Option<TileState>) -> bool {
    match kind {
        TileKind::Wall
        | TileKind::Window
        | TileKind::Space
        | TileKind::AsteroidRock
        | TileKind::OreVein
        | TileKind::MiningModule
        | TileKind::LaserTurret
        | TileKind::Refinery
        | TileKind::Fabricator
        | TileKind::Telescope
        | TileKind::PassiveRadar
        | TileKind::ActiveRadar
        | TileKind::SensorConsole
        | TileKind::GasTank
        | TileKind::AirSupply
        | TileKind::WaterMelter
        | TileKind::WaterTank
        | TileKind::Stove
        | TileKind::Arcade
        | TileKind::MorgueDrawers
        | TileKind::Incinerator
        | TileKind::EjectionChute
        | TileKind::Engine
        | TileKind::ShipFrame => true,
        TileKind::Door | TileKind::Airlock => state.is_none_or(|s| s.blocks_movement()),
        _ => false,
    }
}

/// Convert a discriminant byte back to a `TileKind`.
///
/// Used for save/load and hashing to convert tile discriminants to `TileKind`.
pub fn discriminant_to_tile(byte: u8) -> Result<TileKind, &'static str> {
    match byte {
        0 => Ok(TileKind::Wall),
        1 => Ok(TileKind::Floor),
        2 => Ok(TileKind::Door),
        3 => Ok(TileKind::Airlock),
        4 => Ok(TileKind::Machine),
        5 => Ok(TileKind::Storage),
        // 6 was Cable, now laid on the subfloor (`SubfloorKind::Cable`).
        7 => Ok(TileKind::Ground),
        8 => Ok(TileKind::Space),
        9 => Ok(TileKind::Subfloor),
        10 => Ok(TileKind::Lamp),
        11 => Ok(TileKind::Helm),
        12 => Ok(TileKind::Open),
        13 => Ok(TileKind::Stairs),
        14 => Ok(TileKind::Ladder),
        15 => Ok(TileKind::CableRiser),
        16 => Ok(TileKind::Window),
        17 => Ok(TileKind::Table),
        18 => Ok(TileKind::Bunk),
        19 => Ok(TileKind::Locker),
        20 => Ok(TileKind::Hydroponics),
        21 => Ok(TileKind::OperatingTable),
        22 => Ok(TileKind::MedicalBed),
        23 => Ok(TileKind::IvStand),
        24 => Ok(TileKind::Sleeper),
        25 => Ok(TileKind::BodyScanner),
        26 => Ok(TileKind::Recharger),
        27 => Ok(TileKind::BrokenWindow),
        28 => Ok(TileKind::BrokenMachine),
        29 => Ok(TileKind::Scrubber),
        30 => Ok(TileKind::OxygenGenerator),
        31 => Ok(TileKind::Battery),
        32 => Ok(TileKind::AsteroidRock),
        33 => Ok(TileKind::MiningModule),
        34 => Ok(TileKind::OreVein),
        35 => Ok(TileKind::LaserTurret),
        36 => Ok(TileKind::Refinery),
        37 => Ok(TileKind::Fabricator),
        38 => Ok(TileKind::Telescope),
        39 => Ok(TileKind::PassiveRadar),
        40 => Ok(TileKind::ActiveRadar),
        41 => Ok(TileKind::SensorConsole),
        42 => Ok(TileKind::GasPump),
        43 => Ok(TileKind::PipeValve),
        44 => Ok(TileKind::GasTank),
        45 => Ok(TileKind::AirVent),
        46 => Ok(TileKind::AirIntake),
        47 => Ok(TileKind::GasFilter),
        48 => Ok(TileKind::AirSupply),
        49 => Ok(TileKind::SignalButton),
        50 => Ok(TileKind::SignalSwitch),
        51 => Ok(TileKind::SignalSensor),
        52 => Ok(TileKind::LogicBox),
        53 => Ok(TileKind::WaterMelter),
        54 => Ok(TileKind::WaterTank),
        55 => Ok(TileKind::Stove),
        56 => Ok(TileKind::Engine),
        57 => Ok(TileKind::ShipFrame),
        58 => Ok(TileKind::CardTable),
        59 => Ok(TileKind::Arcade),
        60 => Ok(TileKind::MorgueDrawers),
        61 => Ok(TileKind::MorgueSlab),
        62 => Ok(TileKind::Incinerator),
        63 => Ok(TileKind::EjectionChute),
        64 => Ok(TileKind::OreBin),
        _ => Err("invalid tile discriminant"),
    }
}

/// Convert a `TileKind` to its on-disk discriminant.
///
/// Used for save/load and hashing to convert `TileKind` to a discriminant.
pub fn tile_to_discriminant(kind: TileKind) -> u8 {
    match kind {
        TileKind::Wall => 0,
        TileKind::Floor => 1,
        TileKind::Door => 2,
        TileKind::Airlock => 3,
        TileKind::Machine => 4,
        TileKind::Storage => 5,
        TileKind::Ground => 7,
        TileKind::Space => 8,
        TileKind::Subfloor => 9,
        TileKind::Lamp => 10,
        TileKind::Helm => 11,
        TileKind::Open => 12,
        TileKind::Stairs => 13,
        TileKind::Ladder => 14,
        TileKind::CableRiser => 15,
        TileKind::Window => 16,
        TileKind::Table => 17,
        TileKind::Bunk => 18,
        TileKind::Locker => 19,
        TileKind::Hydroponics => 20,
        TileKind::OperatingTable => 21,
        TileKind::MedicalBed => 22,
        TileKind::IvStand => 23,
        TileKind::Sleeper => 24,
        TileKind::BodyScanner => 25,
        TileKind::Recharger => 26,
        TileKind::BrokenWindow => 27,
        TileKind::BrokenMachine => 28,
        TileKind::Scrubber => 29,
        TileKind::OxygenGenerator => 30,
        TileKind::Battery => 31,
        TileKind::AsteroidRock => 32,
        TileKind::MiningModule => 33,
        TileKind::OreVein => 34,
        TileKind::LaserTurret => 35,
        TileKind::Refinery => 36,
        TileKind::Fabricator => 37,
        TileKind::Telescope => 38,
        TileKind::PassiveRadar => 39,
        TileKind::ActiveRadar => 40,
        TileKind::SensorConsole => 41,
        TileKind::GasPump => 42,
        TileKind::PipeValve => 43,
        TileKind::GasTank => 44,
        TileKind::AirVent => 45,
        TileKind::AirIntake => 46,
        TileKind::GasFilter => 47,
        TileKind::AirSupply => 48,
        TileKind::SignalButton => 49,
        TileKind::SignalSwitch => 50,
        TileKind::SignalSensor => 51,
        TileKind::LogicBox => 52,
        TileKind::WaterMelter => 53,
        TileKind::WaterTank => 54,
        TileKind::Stove => 55,
        TileKind::Engine => 56,
        TileKind::ShipFrame => 57,
        TileKind::CardTable => 58,
        TileKind::Arcade => 59,
        TileKind::MorgueDrawers => 60,
        TileKind::MorgueSlab => 61,
        TileKind::Incinerator => 62,
        TileKind::EjectionChute => 63,
        TileKind::OreBin => 64,
    }
}
