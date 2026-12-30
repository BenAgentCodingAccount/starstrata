//! Which picture a tile shows: [`TileVisual`] and its file name.

use super::*;
use crate::game::Defs;

/// The picture of a room's roof seen from above; its variants add to it.
const ROOF_KEY: &str = "tiles/roof";

/// How a tile should appear: a tile kind plus, for doors and airlocks, their
/// dynamic state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileVisual {
    Wall,
    Floor,
    DoorClosed,
    DoorOpen,
    AirlockSealed,
    AirlockOpen,
    Machine,
    MachineOff,
    Storage,
    /// Ground underneath the floor.
    Ground,
    /// Open space (the void outside a station).
    Space,
    /// A subfloor layer under a floor.
    Subfloor,
    /// Lamp: a powered light source.
    Lamp,
    /// Helm: the console a pilot flies the grid from.
    Helm,
    /// Open: a hole down to the level below.
    Open,
    /// Stairs, drawn per heading (the uphill one).
    Stairs,
    /// A ladder's bottom end (or a lone ladder), rising to a hatch.
    LadderUp,
    /// A ladder's top end: a hatch with the ladder going down.
    LadderDown,
    /// A ladder's middle, through a hatch both ways.
    LadderBoth,
    /// A cable riser.
    CableRiser,
    /// The roof of a room seen from above through Space. No tile kind of
    /// its own: it hides the room's tiles (`docs/design/z-levels.md`,
    /// *Drawing*).
    Roof,
    /// A window.
    Window,
    /// A table.
    Table,
    /// A bunk.
    Bunk,
    /// A locker.
    Locker,
    /// A hydroponics.
    Hydroponics,
    /// An operating table.
    OperatingTable,
    /// A medical bed.
    MedicalBed,
    /// An IV stand.
    IvStand,
    /// A sleeper.
    Sleeper,
    /// A body scanner.
    BodyScanner,
    /// A recharger.
    Recharger,
    /// A scrubber's floor vent.
    Scrubber,
    /// An oxygen generator.
    OxygenGenerator,
    /// A battery bank.
    Battery,
    /// Asteroid rock.
    AsteroidRock,
    /// A vein of rare ore.
    OreVein,
    /// A mining module.
    MiningModule,
    /// A laser turret's base.
    LaserTurret,
    /// A refinery.
    Refinery,
    /// A refinery that is not powered.
    RefineryOff,
    /// A fabricator.
    Fabricator,
    /// A fabricator that is not powered.
    FabricatorOff,
    /// A telescope.
    Telescope,
    /// A passive radar.
    PassiveRadar,
    /// An active radar.
    ActiveRadar,
    /// A sensor console.
    SensorConsole,
    /// A sensor console that is not powered.
    SensorConsoleOff,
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
    /// A signal switch that is on.
    SignalSwitchOn,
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
    /// A window's empty frame.
    BrokenWindow,
    /// What is left of a machine, any of them.
    BrokenMachine,
    /// A window at the edge of a roof, from above.
    RoofWindow,
    /// A door at the edge of a roof, from above.
    RoofDoor,
    /// An airlock at the edge of a roof, from above.
    RoofAirlock,
    /// Card table.
    CardTable,
    /// Arcade cabinet.
    Arcade,
    /// Morgue tray, all drawers in.
    MorgueDrawers,
    /// Morgue tray with a drawer out.
    MorgueDrawersOpen,
    /// Morgue slab.
    MorgueSlab,
    /// Incinerator, cold.
    Incinerator,
    /// Incinerator, burning.
    IncineratorLit,
    /// Ejection chute.
    EjectionChute,
    /// Ejection chute about to go off.
    EjectionChuteLit,
    /// Ore bin.
    OreBin,
}

impl TileVisual {
    /// Every visual, in a fixed order used to index per-visual sprite storage.
    pub const ALL: [TileVisual; 80] = [
        TileVisual::Wall,
        TileVisual::Floor,
        TileVisual::DoorClosed,
        TileVisual::DoorOpen,
        TileVisual::AirlockSealed,
        TileVisual::AirlockOpen,
        TileVisual::Machine,
        TileVisual::MachineOff,
        TileVisual::Storage,
        TileVisual::Ground,
        TileVisual::Space,
        TileVisual::Subfloor,
        TileVisual::Lamp,
        TileVisual::Helm,
        TileVisual::Open,
        TileVisual::Stairs,
        TileVisual::LadderUp,
        TileVisual::LadderDown,
        TileVisual::LadderBoth,
        TileVisual::CableRiser,
        TileVisual::Roof,
        TileVisual::Window,
        TileVisual::Table,
        TileVisual::Bunk,
        TileVisual::Locker,
        TileVisual::Hydroponics,
        TileVisual::OperatingTable,
        TileVisual::MedicalBed,
        TileVisual::IvStand,
        TileVisual::Sleeper,
        TileVisual::BodyScanner,
        TileVisual::Recharger,
        TileVisual::BrokenWindow,
        TileVisual::BrokenMachine,
        TileVisual::Scrubber,
        TileVisual::OxygenGenerator,
        TileVisual::Battery,
        TileVisual::AsteroidRock,
        TileVisual::MiningModule,
        TileVisual::OreVein,
        TileVisual::LaserTurret,
        TileVisual::Refinery,
        TileVisual::RefineryOff,
        TileVisual::Fabricator,
        TileVisual::FabricatorOff,
        TileVisual::Telescope,
        TileVisual::PassiveRadar,
        TileVisual::ActiveRadar,
        TileVisual::SensorConsole,
        TileVisual::SensorConsoleOff,
        TileVisual::GasPump,
        TileVisual::PipeValve,
        TileVisual::GasTank,
        TileVisual::AirVent,
        TileVisual::AirIntake,
        TileVisual::GasFilter,
        TileVisual::AirSupply,
        TileVisual::SignalButton,
        TileVisual::SignalSwitch,
        TileVisual::SignalSensor,
        TileVisual::SignalSwitchOn,
        TileVisual::LogicBox,
        TileVisual::WaterMelter,
        TileVisual::WaterTank,
        TileVisual::Stove,
        TileVisual::Engine,
        TileVisual::ShipFrame,
        TileVisual::RoofWindow,
        TileVisual::RoofDoor,
        TileVisual::RoofAirlock,
        TileVisual::CardTable,
        TileVisual::Arcade,
        TileVisual::MorgueDrawers,
        TileVisual::MorgueDrawersOpen,
        TileVisual::MorgueSlab,
        TileVisual::Incinerator,
        TileVisual::IncineratorLit,
        TileVisual::EjectionChute,
        TileVisual::EjectionChuteLit,
        TileVisual::OreBin,
    ];

    /// What this visual adds to its tile kind's sprite key: the state of
    /// a door, an airlock, a machine or a ladder, the base of a turret;
    /// nothing for the rest.
    pub const fn suffix(self) -> &'static str {
        match self {
            TileVisual::DoorClosed => "_closed",
            TileVisual::DoorOpen | TileVisual::AirlockOpen => "_open",
            TileVisual::AirlockSealed => "_sealed",
            TileVisual::MachineOff
            | TileVisual::RefineryOff
            | TileVisual::FabricatorOff
            | TileVisual::SensorConsoleOff => "_off",
            TileVisual::SignalSwitchOn
            | TileVisual::MorgueDrawersOpen
            | TileVisual::IncineratorLit
            | TileVisual::EjectionChuteLit => "_on",
            TileVisual::LadderUp => "_up",
            TileVisual::LadderDown => "_down",
            TileVisual::LadderBoth => "_both",
            // Its head turns: `crate::render::turret_heads`.
            TileVisual::LaserTurret => "_base",
            TileVisual::RoofWindow => "_window",
            TileVisual::RoofDoor => "_door",
            TileVisual::RoofAirlock => "_airlock",
            _ => "",
        }
    }

    /// Its picture under `assets/sprites/`, without the extension or a
    /// heading suffix: its kind's sprite key (`tiles.ron`) plus
    /// [`TileVisual::suffix`], or `None` when the kind names no picture.
    /// A roof, which is no tile kind, is `tiles/roof` plus its suffix.
    pub fn sprite_key(self, defs: &Defs) -> Option<String> {
        let Some(kind) = self.kind() else {
            return Some(format!("{ROOF_KEY}{}", self.suffix()));
        };
        let base = &defs.tile(kind).sprite;
        (!base.is_empty()).then(|| format!("{base}{}", self.suffix()))
    }

    /// Whether a missing picture is expected (no warning): the unpowered
    /// machine and the roof are drawn from other art when theirs is
    /// missing.
    pub const fn optional(self) -> bool {
        matches!(
            self,
            TileVisual::MachineOff
                | TileVisual::RefineryOff
                | TileVisual::FabricatorOff
                | TileVisual::SensorConsoleOff
                | TileVisual::Roof
                | TileVisual::RoofWindow
                | TileVisual::RoofDoor
                | TileVisual::RoofAirlock
        )
    }

    /// The roof's look over a tile of `kind` at its edge.
    pub const fn roof_over(kind: TileKind) -> TileVisual {
        match kind {
            TileKind::Window | TileKind::BrokenWindow => TileVisual::RoofWindow,
            TileKind::Door => TileVisual::RoofDoor,
            TileKind::Airlock => TileVisual::RoofAirlock,
            _ => TileVisual::Roof,
        }
    }

    /// Its look without power, for what has one of its own.
    pub const fn unpowered(self) -> Option<TileVisual> {
        match self {
            TileVisual::Machine => Some(TileVisual::MachineOff),
            TileVisual::Refinery => Some(TileVisual::RefineryOff),
            TileVisual::Fabricator => Some(TileVisual::FabricatorOff),
            TileVisual::SensorConsole => Some(TileVisual::SensorConsoleOff),
            _ => None,
        }
    }

    /// The tile kind this visual draws, whose definition says how it uses
    /// headings. A roof draws no kind (and has no heading).
    pub const fn kind(self) -> Option<TileKind> {
        Some(match self {
            TileVisual::Wall => TileKind::Wall,
            TileVisual::Floor => TileKind::Floor,
            TileVisual::DoorClosed | TileVisual::DoorOpen => TileKind::Door,
            TileVisual::AirlockSealed | TileVisual::AirlockOpen => TileKind::Airlock,
            TileVisual::Machine | TileVisual::MachineOff => TileKind::Machine,
            TileVisual::Storage => TileKind::Storage,
            TileVisual::Ground => TileKind::Ground,
            TileVisual::Space => TileKind::Space,
            TileVisual::Subfloor => TileKind::Subfloor,
            TileVisual::Lamp => TileKind::Lamp,
            TileVisual::Helm => TileKind::Helm,
            TileVisual::Open => TileKind::Open,
            TileVisual::Stairs => TileKind::Stairs,
            TileVisual::LadderUp | TileVisual::LadderDown | TileVisual::LadderBoth => {
                TileKind::Ladder
            }
            TileVisual::CableRiser => TileKind::CableRiser,
            TileVisual::Window => TileKind::Window,
            TileVisual::Table => TileKind::Table,
            TileVisual::Bunk => TileKind::Bunk,
            TileVisual::Locker => TileKind::Locker,
            TileVisual::Hydroponics => TileKind::Hydroponics,
            TileVisual::OperatingTable => TileKind::OperatingTable,
            TileVisual::MedicalBed => TileKind::MedicalBed,
            TileVisual::IvStand => TileKind::IvStand,
            TileVisual::Sleeper => TileKind::Sleeper,
            TileVisual::BodyScanner => TileKind::BodyScanner,
            TileVisual::Recharger => TileKind::Recharger,
            TileVisual::Scrubber => TileKind::Scrubber,
            TileVisual::OxygenGenerator => TileKind::OxygenGenerator,
            TileVisual::Battery => TileKind::Battery,
            TileVisual::AsteroidRock => TileKind::AsteroidRock,
            TileVisual::OreVein => TileKind::OreVein,
            TileVisual::MiningModule => TileKind::MiningModule,
            TileVisual::LaserTurret => TileKind::LaserTurret,
            TileVisual::Refinery | TileVisual::RefineryOff => TileKind::Refinery,
            TileVisual::Fabricator | TileVisual::FabricatorOff => TileKind::Fabricator,
            TileVisual::Telescope => TileKind::Telescope,
            TileVisual::PassiveRadar => TileKind::PassiveRadar,
            TileVisual::ActiveRadar => TileKind::ActiveRadar,
            TileVisual::SensorConsole | TileVisual::SensorConsoleOff => TileKind::SensorConsole,
            TileVisual::GasPump => TileKind::GasPump,
            TileVisual::PipeValve => TileKind::PipeValve,
            TileVisual::GasTank => TileKind::GasTank,
            TileVisual::AirVent => TileKind::AirVent,
            TileVisual::AirIntake => TileKind::AirIntake,
            TileVisual::GasFilter => TileKind::GasFilter,
            TileVisual::AirSupply => TileKind::AirSupply,
            TileVisual::SignalButton => TileKind::SignalButton,
            TileVisual::SignalSwitch | TileVisual::SignalSwitchOn => TileKind::SignalSwitch,
            TileVisual::SignalSensor => TileKind::SignalSensor,
            TileVisual::LogicBox => TileKind::LogicBox,
            TileVisual::WaterMelter => TileKind::WaterMelter,
            TileVisual::WaterTank => TileKind::WaterTank,
            TileVisual::Stove => TileKind::Stove,
            TileVisual::Engine => TileKind::Engine,
            TileVisual::ShipFrame => TileKind::ShipFrame,
            TileVisual::CardTable => TileKind::CardTable,
            TileVisual::Arcade => TileKind::Arcade,
            TileVisual::MorgueDrawers | TileVisual::MorgueDrawersOpen => TileKind::MorgueDrawers,
            TileVisual::MorgueSlab => TileKind::MorgueSlab,
            TileVisual::Incinerator | TileVisual::IncineratorLit => TileKind::Incinerator,
            TileVisual::EjectionChute | TileVisual::EjectionChuteLit => TileKind::EjectionChute,
            TileVisual::OreBin => TileKind::OreBin,
            TileVisual::BrokenWindow => TileKind::BrokenWindow,
            TileVisual::BrokenMachine => TileKind::BrokenMachine,
            TileVisual::Roof
            | TileVisual::RoofWindow
            | TileVisual::RoofDoor
            | TileVisual::RoofAirlock => return None,
        })
    }

    /// Index into a per-visual array, matching [`ALL`].
    pub const fn index(self) -> usize {
        match self {
            TileVisual::Wall => 0,
            TileVisual::Floor => 1,
            TileVisual::DoorClosed => 2,
            TileVisual::DoorOpen => 3,
            TileVisual::AirlockSealed => 4,
            TileVisual::AirlockOpen => 5,
            TileVisual::Machine => 6,
            TileVisual::MachineOff => 7,
            TileVisual::Storage => 8,
            TileVisual::Ground => 9,
            TileVisual::Space => 10,
            TileVisual::Subfloor => 11,
            TileVisual::Lamp => 12,
            TileVisual::Helm => 13,
            TileVisual::Open => 14,
            TileVisual::Stairs => 15,
            TileVisual::LadderUp => 16,
            TileVisual::LadderDown => 17,
            TileVisual::LadderBoth => 18,
            TileVisual::CableRiser => 19,
            TileVisual::Roof => 20,
            TileVisual::Window => 21,
            TileVisual::Table => 22,
            TileVisual::Bunk => 23,
            TileVisual::Locker => 24,
            TileVisual::Hydroponics => 25,
            TileVisual::OperatingTable => 26,
            TileVisual::MedicalBed => 27,
            TileVisual::IvStand => 28,
            TileVisual::Sleeper => 29,
            TileVisual::BodyScanner => 30,
            TileVisual::Recharger => 31,
            TileVisual::BrokenWindow => 32,
            TileVisual::BrokenMachine => 33,
            TileVisual::Scrubber => 34,
            TileVisual::OxygenGenerator => 35,
            TileVisual::Battery => 36,
            TileVisual::AsteroidRock => 37,
            TileVisual::MiningModule => 38,
            TileVisual::OreVein => 39,
            TileVisual::LaserTurret => 40,
            TileVisual::Refinery => 41,
            TileVisual::RefineryOff => 42,
            TileVisual::Fabricator => 43,
            TileVisual::FabricatorOff => 44,
            TileVisual::Telescope => 45,
            TileVisual::PassiveRadar => 46,
            TileVisual::ActiveRadar => 47,
            TileVisual::SensorConsole => 48,
            TileVisual::SensorConsoleOff => 49,
            TileVisual::GasPump => 50,
            TileVisual::PipeValve => 51,
            TileVisual::GasTank => 52,
            TileVisual::AirVent => 53,
            TileVisual::AirIntake => 54,
            TileVisual::GasFilter => 55,
            TileVisual::AirSupply => 56,
            TileVisual::SignalButton => 57,
            TileVisual::SignalSwitch => 58,
            TileVisual::SignalSensor => 59,
            TileVisual::SignalSwitchOn => 60,
            TileVisual::LogicBox => 61,
            TileVisual::WaterMelter => 62,
            TileVisual::WaterTank => 63,
            TileVisual::Stove => 64,
            TileVisual::Engine => 65,
            TileVisual::ShipFrame => 66,
            TileVisual::RoofWindow => 67,
            TileVisual::RoofDoor => 68,
            TileVisual::RoofAirlock => 69,
            TileVisual::CardTable => 70,
            TileVisual::Arcade => 71,
            TileVisual::MorgueDrawers => 72,
            TileVisual::MorgueDrawersOpen => 73,
            TileVisual::MorgueSlab => 74,
            TileVisual::Incinerator => 75,
            TileVisual::IncineratorLit => 76,
            TileVisual::EjectionChute => 77,
            TileVisual::EjectionChuteLit => 78,
            TileVisual::OreBin => 79,
        }
    }
}

/// Pick the visual for a tile kind and optional state.
///
/// A door with no state counts as closed; an airlock with no state counts as
/// sealed — matching the previous style-selection rules. A ladder is its
/// bottom end here; [`ladder_visual`] picks its look by what it joins.
pub fn tile_visual(kind: TileKind, state: Option<TileState>) -> TileVisual {
    match (kind, state) {
        (TileKind::Door, Some(TileState::Door { open: true })) => TileVisual::DoorOpen,
        (TileKind::Door, _) => TileVisual::DoorClosed,
        (TileKind::Airlock, Some(TileState::Airlock { sealed: false })) => TileVisual::AirlockOpen,
        (TileKind::Airlock, _) => TileVisual::AirlockSealed,
        (TileKind::Wall, _) => TileVisual::Wall,
        (TileKind::Floor, _) => TileVisual::Floor,
        (TileKind::Machine, _) => TileVisual::Machine,
        (TileKind::Storage, _) => TileVisual::Storage,
        (TileKind::Ground, _) => TileVisual::Ground,
        (TileKind::Space, _) => TileVisual::Space,
        (TileKind::Subfloor, _) => TileVisual::Subfloor,
        (TileKind::Lamp, _) => TileVisual::Lamp,
        (TileKind::Helm, _) => TileVisual::Helm,
        (TileKind::Open, _) => TileVisual::Open,
        (TileKind::Stairs, _) => TileVisual::Stairs,
        (TileKind::Ladder, _) => TileVisual::LadderUp,
        (TileKind::CableRiser, _) => TileVisual::CableRiser,
        (TileKind::Window, _) => TileVisual::Window,
        (TileKind::Table, _) => TileVisual::Table,
        (TileKind::Bunk, _) => TileVisual::Bunk,
        (TileKind::Locker, _) => TileVisual::Locker,
        (TileKind::Hydroponics, _) => TileVisual::Hydroponics,
        (TileKind::OperatingTable, _) => TileVisual::OperatingTable,
        (TileKind::MedicalBed, _) => TileVisual::MedicalBed,
        (TileKind::IvStand, _) => TileVisual::IvStand,
        (TileKind::Sleeper, _) => TileVisual::Sleeper,
        (TileKind::BodyScanner, _) => TileVisual::BodyScanner,
        (TileKind::Recharger, _) => TileVisual::Recharger,
        (TileKind::Scrubber, _) => TileVisual::Scrubber,
        (TileKind::OxygenGenerator, _) => TileVisual::OxygenGenerator,
        (TileKind::Battery, _) => TileVisual::Battery,
        (TileKind::AsteroidRock, _) => TileVisual::AsteroidRock,
        (TileKind::OreVein, _) => TileVisual::OreVein,
        (TileKind::MiningModule, _) => TileVisual::MiningModule,
        (TileKind::LaserTurret, _) => TileVisual::LaserTurret,
        (TileKind::Refinery, _) => TileVisual::Refinery,
        (TileKind::Fabricator, _) => TileVisual::Fabricator,
        (TileKind::Telescope, _) => TileVisual::Telescope,
        (TileKind::PassiveRadar, _) => TileVisual::PassiveRadar,
        (TileKind::ActiveRadar, _) => TileVisual::ActiveRadar,
        (TileKind::SensorConsole, _) => TileVisual::SensorConsole,
        (TileKind::GasPump, _) => TileVisual::GasPump,
        (TileKind::PipeValve, _) => TileVisual::PipeValve,
        (TileKind::GasTank, _) => TileVisual::GasTank,
        (TileKind::AirVent, _) => TileVisual::AirVent,
        (TileKind::AirIntake, _) => TileVisual::AirIntake,
        (TileKind::GasFilter, _) => TileVisual::GasFilter,
        (TileKind::AirSupply, _) => TileVisual::AirSupply,
        (TileKind::SignalButton, _) => TileVisual::SignalButton,
        (TileKind::SignalSwitch, Some(TileState::Machine { on: true })) => {
            TileVisual::SignalSwitchOn
        }
        (TileKind::SignalSwitch, _) => TileVisual::SignalSwitch,
        (TileKind::SignalSensor, _) => TileVisual::SignalSensor,
        (TileKind::LogicBox, _) => TileVisual::LogicBox,
        (TileKind::WaterMelter, _) => TileVisual::WaterMelter,
        (TileKind::WaterTank, _) => TileVisual::WaterTank,
        (TileKind::Stove, _) => TileVisual::Stove,
        (TileKind::Engine, _) => TileVisual::Engine,
        (TileKind::ShipFrame, _) => TileVisual::ShipFrame,
        (TileKind::CardTable, _) => TileVisual::CardTable,
        (TileKind::Arcade, _) => TileVisual::Arcade,
        (TileKind::MorgueDrawers, Some(TileState::Working { on: true })) => {
            TileVisual::MorgueDrawersOpen
        }
        (TileKind::Incinerator, Some(TileState::Working { on: true })) => {
            TileVisual::IncineratorLit
        }
        (TileKind::EjectionChute, Some(TileState::Working { on: true })) => {
            TileVisual::EjectionChuteLit
        }
        (TileKind::MorgueDrawers, _) => TileVisual::MorgueDrawers,
        (TileKind::MorgueSlab, _) => TileVisual::MorgueSlab,
        (TileKind::Incinerator, _) => TileVisual::Incinerator,
        (TileKind::EjectionChute, _) => TileVisual::EjectionChute,
        (TileKind::OreBin, _) => TileVisual::OreBin,
        (TileKind::BrokenWindow, _) => TileVisual::BrokenWindow,
        (TileKind::BrokenMachine, _) => TileVisual::BrokenMachine,
    }
}

/// The visual of a ladder drawn as `look`.
pub const fn ladder_visual(look: LadderLook) -> TileVisual {
    match look {
        LadderLook::Up => TileVisual::LadderUp,
        LadderLook::Down => TileVisual::LadderDown,
        LadderLook::Both => TileVisual::LadderBoth,
    }
}
