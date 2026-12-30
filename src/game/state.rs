//! Canonical simulation state for hashing and saving.
//!
//! This module contains the `SimState` struct which represents the complete
//! canonical state of the simulation. It is used for both hashing and
//! save/load operations.

use serde::{Deserialize, Serialize};

/// Record of a tile's dynamic state (door, airlock, machine) in the
/// simulation state. SAVE_VERSION 26+: the [`TileState`] itself, saved by
/// serde under its variant and field names, was a `kind` code and one bool.
///
/// [`TileState`]: crate::game::world::TileState
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TileStateRecord {
    /// X coordinate.
    pub x: u16,
    /// Y coordinate.
    pub y: u16,
    /// The tile's state. A door's state loads only onto a door and an
    /// airlock's only onto an airlock (`persistence::grids`).
    pub state: crate::game::world::TileState,
}

/// A place in a save: `(grid, x, y, z)`.
pub type PlaceRecord = (u16, u16, u16, i16);

/// Record of an entity in the simulation state: its id and the components
/// a save keeps. SAVE_VERSION 20+: a list of [`ComponentRecord`]s, was one
/// field per component.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EntityRecord {
    /// Persistent entity identifier.
    pub id: u64,
    /// Every saved component the entity has, in [`ComponentRecord`]
    /// declaration order, each at most once. The `Player` marker is not
    /// among them: loading gives it to the entity `SimState::player` names.
    pub components: Vec<ComponentRecord>,
}

impl EntityRecord {
    /// The entity's saved position, if it has one.
    pub fn position(&self) -> Option<PlaceRecord> {
        self.components.iter().find_map(|c| match c {
            ComponentRecord::Position(at) => Some(*at),
            _ => None,
        })
    }
}

/// One saved component of an entity. The variants' order is the order an
/// entity's components are written in (and must be read back in); each is
/// written and read by one codec in `persistence::components`.
///
/// A save naming a component this list does not have, or a payload that
/// does not fit, fails to load.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ComponentRecord {
    /// `Position`. An entity with none (a carried item) loads with none:
    /// one is never made up.
    Position(PlaceRecord),
    /// The `Crew` marker.
    Crew,
    /// `Item`: a loose item.
    Item(ItemRecord),
    /// `Contents`: the `PersistId`s of the items inside a container, in
    /// stored order. SAVE_VERSION 28+ (was `Inventory`, a list of slots).
    Contents(Vec<u64>),
    /// `Heading` (characters always have one).
    Heading(crate::game::heading::Heading),
    /// `Path`: remaining steps.
    Path(Vec<PlaceRecord>),
    /// `MoveSpeed`: ticks per step.
    MoveSpeed(u16),
    /// `StepCooldown`: ticks until the next step is allowed.
    StepCooldown(u16),
    /// `OpenedDoor`: the doors this crew member opened and must close, in
    /// the order it opened them.
    OpenedDoor(Vec<PlaceRecord>),
    /// `CrewRole`: 0 = engineer, 1 = quartermaster, 2 = assistant,
    /// 3 = medic.
    CrewRole(u8),
    /// `Routine`: a crew member's routine state.
    Routine(RoutineRecord),
    /// `Decoration`: its kind.
    Decoration(u16),
    /// `ConstructionSite` as `(action, progress)`.
    ConstructionSite(crate::game::construction::SiteAction, u16),
    /// `WorkingOn`: the site the player works on.
    WorkingOn(PlaceRecord),
    /// `Piloting` as `(grid, helm z, helm x, helm y, forward, strafe,
    /// turn)`.
    Piloting(u16, i16, u16, u16, i8, i8, i8),
    /// `StatOverrides`: stats that differ from the entity's definition.
    StatOverrides(crate::game::defs::StatOverrides),
    /// `Equipment`: the active hand and each filled slot's item by
    /// `PersistId`, in slot order. SAVE_VERSION 28+.
    Equipment(EquipmentRecord),
    /// The `StorageUnit` marker: a storage tile's hidden container.
    /// SAVE_VERSION 29+.
    StorageUnit,
    /// `Body`: a person's injuries, as it is. SAVE_VERSION 31+.
    Body(Box<crate::game::medical::Body>),
    /// `GasTank`: the gas left in a tank (one without is full).
    /// SAVE_VERSION 31+.
    GasTank(crate::game::atmosphere::GasMix),
    /// `MedicineContents`: what a bottle or syringe holds (one without
    /// holds what it was made with). SAVE_VERSION 33+.
    Medicine(crate::game::medical::Reagents),
    /// `Treating`: a treatment under way. SAVE_VERSION 34+.
    Treating(crate::game::medical::Treating),
    /// `Pulling`: what a person pulls, by `PersistId`. SAVE_VERSION 37+.
    Pulling(u64),
    /// `Lying`: lying down by choice. SAVE_VERSION 38+.
    Lying,
    /// `BloodLeft`: what is left in a blood bag. SAVE_VERSION 39+.
    BloodLeft(u32),
    /// `IvLine`: a patient hooked up to an IV stand. SAVE_VERSION 39+.
    IvLine(crate::game::medical::IvLine),
    /// `Operation`: surgery under way on a patient. SAVE_VERSION 41+.
    Operation(crate::game::medical::Operation),
    /// `OrganDamage`: an organ item's damage. SAVE_VERSION 41+.
    OrganDamage(u32),
    /// `Rounds`: what is in a magazine or power cell (one without is
    /// full). SAVE_VERSION 47+.
    Rounds(u32),
    /// `GunLoad`: what is in a gun (one without is full). SAVE_VERSION 47+.
    GunLoad(crate::game::guns::GunLoad),
    /// `Stance`: how the gun in the active hand is held. SAVE_VERSION 48+.
    Stance(crate::game::guns::Stance),
    /// `Projectile`: a shot in flight. SAVE_VERSION 49+.
    Projectile(crate::game::guns::Projectile),
    /// `OrderQueue`: the orders, first to last, and whether the first was
    /// acted on. SAVE_VERSION 57+.
    Orders(Vec<crate::game::pawn_orders::PawnOrder>, bool),
    /// `GraceWait`: ticks to stay put after the last order. SAVE_VERSION
    /// 57+.
    GraceWait(u16),
    /// `ReservedFor`: who claimed an item stack, and its hauler.
    /// SAVE_VERSION 58+.
    ReservedFor(crate::game::reservations::ReservedFor),
    /// `Blueprint`: a job planned on a tile, waiting for its materials.
    /// SAVE_VERSION 59+.
    Blueprint(crate::game::blueprint::Blueprint),
    /// `JobAssignment`: the job someone took off the board, and how far
    /// they are. SAVE_VERSION 60+.
    JobAssignment(crate::game::jobs::JobAssignment),
    /// `ReactorFuel`: the fuel left in a reactor. SAVE_VERSION 61+.
    ReactorFuel(u32),
    /// `Allegiance`: whose side a person is on. SAVE_VERSION 63+.
    Allegiance(crate::game::grid::GridOwner),
    /// `ItemCondition`: the ticks of burning an item has left.
    /// SAVE_VERSION 64+.
    ItemCondition(u16),
    /// `Burning`: an item on fire. SAVE_VERSION 64+.
    Burning,
    /// `Skills`: a person's skill levels. SAVE_VERSION 67+.
    Skills(crate::game::skills::Skills),
    /// The `ReactorFault` marker: a reactor leaking heat until it is
    /// repaired. SAVE_VERSION 68+.
    ReactorFault,
    /// `TileFire`: a fire on a tile. SAVE_VERSION 102+.
    TileFire(crate::game::fire::TileFire),
    /// `UnderArms`: who took up arms. SAVE_VERSION 104+.
    UnderArms(crate::game::defence::UnderArms),
    /// `Outing`: who is suited up for work outside. SAVE_VERSION 112+.
    Outing(crate::game::jobs::outside::Outing),
    /// `Looting`: who is taking things off the fallen. SAVE_VERSION 116+.
    Looting(crate::game::looting::Looting),
    /// `Spot`: where on its tile a loose item lies. SAVE_VERSION 119+.
    Spot(crate::game::spots::Spot),
    /// `Practice`: what a person has learnt towards their next levels.
    /// SAVE_VERSION 81+.
    Practice(crate::game::skills::Practice),
    /// `Mood`: how a person feels and what they remember. SAVE_VERSION 117+.
    Mood(crate::game::mood::Mood),
    /// Crew leave it alone. SAVE_VERSION 120+.
    LeftAlone,
    /// `Drifting`: who is adrift in open space, and how. SAVE_VERSION 121+.
    Drifting(crate::game::spacewalk::drift::Drifting),
    /// `InstalledParts`: what is fitted into an object or a site.
    /// SAVE_VERSION 124+.
    InstalledParts(crate::game::crafting::InstalledParts),
    /// Their helmet's visor stands open.
    VisorOpen,
    /// `MadeOf`: what an object or a site is made of. SAVE_VERSION 130+.
    MadeOf(crate::game::building::MadeOf),
    /// `Schedule`: the hours a person keeps. SAVE_VERSION 132+.
    Schedule(crate::game::clock::Schedule),
    /// `Rest`: how rested a person is, and their bunk. SAVE_VERSION 133+.
    Rest(crate::game::sleep::Rest),
    /// `Fun`: how much fun a person has had, and where. SAVE_VERSION 134+.
    Fun(crate::game::fun::Fun),
    /// `Traits`: a person's personality. SAVE_VERSION 135+.
    Traits(crate::game::traits::Traits),
    /// `Encounter`: what someone does about an enemy. SAVE_VERSION 135+.
    Encounter(crate::game::ai::encounter::Encounter),
    /// `TurnedBack`: work left alone for an enemy near it. SAVE_VERSION 135+.
    TurnedBack(crate::game::ai::encounter::danger::TurnedBack),
    /// `Holder`: what a morgue tray, an incinerator or a chute holds.
    /// SAVE_VERSION 137+.
    Holder(crate::game::remains::holder::Holder),
    /// `Remains`: how things stand with a body. SAVE_VERSION 137+.
    Remains(crate::game::remains::Remains),
    /// `Flung`: something flying off into space. SAVE_VERSION 137+.
    Flung(crate::game::remains::flung::Flung),
    /// `MedicalOrders`: what is to be done to someone. SAVE_VERSION 139+.
    MedicalOrders(crate::game::medical::MedicalOrders),
    /// `ArmedCharge`: a breaching charge about to go off. SAVE_VERSION 140+.
    ArmedCharge(crate::game::breach::ArmedCharge),
    /// `Swing`: ticks until someone can strike again. SAVE_VERSION 140+.
    Swing(crate::game::melee::Swing),
}

/// Record of a character's `Equipment`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EquipmentRecord {
    /// The active hand.
    pub active: crate::game::equipment::Hand,
    /// Each filled slot with its item's `PersistId`, in slot order.
    pub worn: Vec<(crate::game::equipment::EquipSlot, u64)>,
}

/// Record of an item in the simulation state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ItemRecord {
    /// Item type identifier.
    pub item_type_id: u16,
    /// Stack count.
    pub stack_count: u16,
    /// Maximum stack size.
    pub max_stack: u16,
    /// Its number in [`SimState::item_variants`]. SAVE_VERSION 123+.
    pub variant: Option<crate::game::crafting::VariantId>,
}

/// Record of a crew member's routine state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoutineRecord {
    /// Index into the routine table.
    pub def_index: u8,
    /// Current phase: 0 = Home, 1 = Work.
    pub phase: u8,
    /// Ticks left idling at the current spot before wandering.
    pub idle_ticks_left: u32,
    /// Ticks left before replanning after a failed path search.
    pub replan_ticks_left: u32,
}

/// One grid (station or ship) in a save: its place in space and its levels.
///
/// Power and light are derived each tick and are not saved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GridRecord {
    /// Grid id (`GridId`).
    pub id: u16,
    /// `GridTransform` as `(x, y, angle, world level)`. SAVE_VERSION 16+:
    /// holds the world level.
    pub transform: (i64, i64, u16, i16),
    /// Which sector it is in. SAVE_VERSION 70+.
    pub sector: crate::game::sector::SectorId,
    /// Whether the grid is anchored (cannot move).
    pub anchored: bool,
    /// `GridVelocity` as `(x, y, angle)`. SAVE_VERSION 12+.
    pub velocity: (i64, i64, i16),
    /// The `z` of `levels[0]`. SAVE_VERSION 16+.
    pub lowest: i16,
    /// Every level, lowest first, all the same size. SAVE_VERSION 16+: the
    /// tile fields below were on the grid record before.
    pub levels: Vec<LevelRecord>,
    /// Whose grid it is (`GridOwner`). SAVE_VERSION 58+.
    pub owner: crate::game::grid::GridOwner,
    /// Whether its mining modules are switched on. SAVE_VERSION 75+.
    pub mining_on: bool,
    /// Whether they mine what is not marked, and what they have brought in
    /// this trip. SAVE_VERSION 148+.
    pub auto_mine: bool,
    pub mined: crate::game::mining::Trip,
    /// Whether it is a ship not launched yet.
    pub unfinished: bool,
    /// Its pipes and tanks in nets, with their gas. SAVE_VERSION 91+.
    pub pipes: Vec<crate::game::pipes::PipeNet>,
    /// What it is called, empty for none. SAVE_VERSION 65+.
    pub name: String,
    /// Its machines over time. SAVE_VERSION 151+.
    pub machine_log: crate::game::machine_log::MachineLog,
}

/// One level of a grid in a save: its tiles and air.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LevelRecord {
    /// Tiles whose stats differ from their definitions. SAVE_VERSION 13+.
    pub tile_overrides: std::collections::BTreeMap<(u16, u16), crate::game::grid::TileOverride>,
    /// Tiles not at the default heading (south), by `(x, y)`. SAVE_VERSION 15+.
    pub tile_headings: std::collections::BTreeMap<(u16, u16), crate::game::heading::Heading>,
    /// Stockpile tiles and what each takes, by `(x, y)`. SAVE_VERSION 66+.
    pub stockpiles: std::collections::BTreeMap<(u16, u16), crate::game::defs::StockpileFilter>,
    /// What each battery tile that is not empty holds, by `(x, y)`.
    /// SAVE_VERSION 68+.
    pub batteries: crate::game::power::battery::Charges,
    /// The work each mining module has done on its present rock, by
    /// `(x, y)`. SAVE_VERSION 69+.
    pub mining: crate::game::mining::Drilled,
    /// The ticks each laser turret waits before its next shot, by `(x, y)`.
    /// SAVE_VERSION 71+.
    pub turrets: crate::game::turrets::Cooling,
    /// The ore in each loaded refinery and how far it is, by `(x, y)`.
    /// SAVE_VERSION 79+.
    pub refining: crate::game::refining::Loads,
    /// The ice in its melters, in millilitres.
    pub melters: std::collections::BTreeMap<(u16, u16), u32>,
    /// The trays that grow something or are to, by `(x, y)`.
    pub trays: crate::game::farming::Trays,
    /// What each fabricator is to make and what is in it, by `(x, y)`.
    /// SAVE_VERSION 82+.
    pub fabricators: crate::game::fabricator::Fabricators,
    /// The parts in its machines, by `(x, y)`. SAVE_VERSION 124+.
    pub installed_parts: crate::game::crafting::parts::TileParts,
    /// The active radars that ping or cool down, by `(x, y)`.
    /// SAVE_VERSION 84+.
    pub radars: crate::game::sensors::Radars,
    /// How its pumps, valves and tanks are set, by `(x, y)`.
    /// SAVE_VERSION 91+.
    pub fittings: std::collections::BTreeMap<(u16, u16), crate::game::pipes::Fitting>,
    /// How what is on signal wires is set, and what it sends. SAVE_VERSION 94+.
    pub wired: std::collections::BTreeMap<(u16, u16), crate::game::signals::Wired>,
    /// Integrity each damaged tile has lost, by `(x, y)`. SAVE_VERSION 45+.
    pub tile_damage: std::collections::BTreeMap<(u16, u16), u32>,
    /// What each tile that is not plain is made of, by `(x, y)`.
    /// SAVE_VERSION 51+.
    pub tile_materials: std::collections::BTreeMap<(u16, u16), crate::game::defs::MaterialId>,
    /// What each thing built is made of that is not plain, by place and
    /// layer. SAVE_VERSION 130+.
    pub tile_made:
        std::collections::BTreeMap<crate::game::world::MadeAt, crate::game::building::MadeOf>,
    /// The paint on floor plates, by `(x, y)`. SAVE_VERSION 85+.
    pub tile_paint: std::collections::BTreeMap<(u16, u16), crate::game::world::Paint>,
    /// The walls and windows that fill only part of their tile, by
    /// `(x, y)`. SAVE_VERSION 150+.
    pub tile_shapes: std::collections::BTreeMap<(u16, u16), crate::game::world::TileShape>,
    /// The veins in its rock and what is marked to be mined. SAVE_VERSION
    /// 148+.
    pub veins: crate::game::world::Veins,
    /// What each wreck was, by `(x, y)`. SAVE_VERSION 53+.
    pub tile_wrecks: std::collections::BTreeMap<(u16, u16), crate::game::world::Wreck>,
    /// Wall fixtures, by where they hang (`(x, y, wall)`, see
    /// `crate::game::world::fixtures`). SAVE_VERSION 30+.
    pub fixtures:
        std::collections::BTreeMap<crate::game::world::FixtureAt, crate::game::world::Fixture>,
    /// Tile map width in tiles.
    pub map_width: u16,
    /// Tile map height in tiles.
    pub map_height: u16,
    /// Tile discriminants row-major (y outer, x inner).
    pub tiles: Vec<u8>,
    /// Level-wide underlay: 0 = Ground, 1 = Space, 2 = Open (SAVE_VERSION 17+).
    pub underlay: u8,
    /// Subfloor flag per tile, row-major, `width * height` long.
    pub subfloor: Vec<bool>,
    /// What is laid on each tile's subfloor, row-major, `width * height`
    /// long: one bit per `SubfloorKind` (`SubfloorSet::bits`). SAVE_VERSION
    /// 36+ (cables were `TileKind::Cable` tiles before).
    pub laid: Vec<u16>,
    /// Atmosphere: per-gas amounts, row-major, `GAS_COUNT * width * height` long.
    /// Each gas has its own contiguous array.
    pub atmos_amounts: Vec<Vec<u32>>,
    /// Atmosphere: temperatures, row-major, `width * height` long.
    /// Kept for display/maths; the authoritative temperature is derived from energy.
    pub atmos_temperatures: Vec<u32>,
    /// Atmosphere: exact energy per tile (E = n * T), row-major, `width * height` long.
    /// This is the stored quantity that makes save/load deterministic for mixed temperatures.
    /// SAVE_VERSION 6+.
    pub atmos_energy: Vec<u64>,
    /// Atmosphere: whether the pressure step and the mixing pass still
    /// have work (`Atmosphere::pending`). SAVE_VERSION 62+.
    pub atmos_pending: (bool, bool),
    /// Door and airlock states (sorted by y, then x).
    pub tile_states: Vec<TileStateRecord>,
}

/// Canonical simulation state for hashing and saving.
///
/// This struct contains the complete state of the simulation that is
/// relevant for determinism. It is used by both `canonical_hash()` and
/// the save/load system.
///
/// **Important**: Any new simulation component must be added here, or it
/// won't be hashed or saved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SimState {
    /// The definitions this game started with (the stats of every kind of
    /// thing): a save keeps them, so editing `assets/defs/` changes new
    /// games only. SAVE_VERSION 13+.
    pub defs: crate::game::defs::Defs,
    /// Current simulation tick count.
    pub tick_count: u64,
    /// Next PersistId to assign.
    pub next_persist_id: u64,
    /// Current state of the simulation RNG (`SimRng`). Part of the canonical
    /// state: hashed by `canonical_hash()` and preserved by save/load so runs
    /// replay identically.
    pub rng_state: u64,
    /// PersistId of the person the player possesses, if any.
    pub player: Option<u64>,
    /// Every grid (station or ship), in id order.
    pub grids: Vec<GridRecord>,
    /// Every dock link, sorted by child grid id.
    pub docks: Vec<crate::game::dock::DockLink>,
    /// All entities with PersistId, sorted by id ascending.
    pub entities: Vec<EntityRecord>,
    /// Queued commands: by actor, then oldest first. SAVE_VERSION 26+: each
    /// the [`PlayerCommand`] itself, saved by serde, was a `(code, a, b)`
    /// tuple; 56+: with its actor.
    /// Loading checks each one (`persistence::commands`).
    ///
    /// [`PlayerCommand`]: crate::game::world::PlayerCommand
    pub input_buffer: Vec<crate::game::persistence::CommandRecord>,
    /// The activity log. SAVE_VERSION 73+.
    pub activity: crate::game::activity::ActivityLog,
    /// What goes wrong and what did. SAVE_VERSION 136+.
    pub alerts: crate::game::alert_log::AlertLog,
    /// The system map. SAVE_VERSION 83+.
    pub system_map: crate::game::sector::SectorMap,
    /// The first grid id not used yet, below which some may be gone.
    /// SAVE_VERSION 106+.
    pub first_free_grid: crate::game::GridId,
    /// The raids, and what is brewing. SAVE_VERSION 105+.
    pub raids: crate::game::raid::Raids,
    /// Micrometeoroids, when and which. SAVE_VERSION 141+.
    pub meteoroids: crate::game::meteoroids::Meteoroids,
    /// The player's credits, and the trader here. SAVE_VERSION 111+.
    pub trade: crate::game::trade::Trade,
    /// What made things differ in. SAVE_VERSION 123+.
    pub item_variants: crate::game::crafting::ItemVariants,
    /// Whether the alarm is on. SAVE_VERSION 104+.
    pub alarm: bool,
}

impl SimState {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::{MoveIntent, PlayerCommand};

    #[test]
    fn sim_state_serialization_roundtrip() {
        let state = SimState {
            defs: crate::game::defs::Defs::builtin().clone(),
            tick_count: 100,
            next_persist_id: 5,
            rng_state: 0,
            player: Some(1),
            grids: vec![GridRecord {
                id: 0,
                transform: (0, 0, 0, 0),
                sector: crate::game::sector::SectorId::HOME,
                anchored: true,
                velocity: (0, 0, 0),
                lowest: 0,
                owner: crate::game::grid::GridOwner::Player,
                mining_on: false,
                auto_mine: false,
                mined: Default::default(),
                unfinished: false,
                pipes: Vec::new(),
                name: String::new(),
                machine_log: Default::default(),
                levels: vec![LevelRecord {
                    tile_overrides: Default::default(),
                    tile_headings: Default::default(),
                    stockpiles: Default::default(),
                    batteries: Default::default(),
                    mining: Default::default(),
                    turrets: Default::default(),
                    refining: Default::default(),
                    melters: Default::default(),
                    trays: Default::default(),
                    fabricators: Default::default(),
                    installed_parts: Default::default(),
                    radars: Default::default(),
                    fittings: Default::default(),
                    wired: Default::default(),
                    tile_damage: Default::default(),
                    tile_materials: Default::default(),
                    tile_made: Default::default(),
                    tile_paint: Default::default(),
                    tile_shapes: Default::default(),
                    veins: Default::default(),
                    tile_wrecks: Default::default(),
                    fixtures: Default::default(),
                    map_width: 10,
                    map_height: 10,
                    tiles: vec![0; 100],
                    underlay: 0,
                    subfloor: vec![false; 100],
                    laid: vec![0; 100],
                    atmos_amounts: vec![vec![0; 100]; crate::game::atmosphere::GAS_COUNT],
                    atmos_temperatures: vec![0; 100],
                    atmos_energy: vec![0; 100],
                    atmos_pending: (false, false),
                    tile_states: vec![TileStateRecord {
                        x: 3,
                        y: 4,
                        state: crate::game::world::TileState::Door { open: true },
                    }],
                }],
            }],
            docks: vec![],
            entities: vec![
                EntityRecord {
                    id: 1,
                    components: vec![
                        ComponentRecord::Position((0, 5, 5, 0)),
                        ComponentRecord::Heading(crate::game::heading::Heading::S),
                    ],
                },
                EntityRecord {
                    id: 2,
                    components: vec![
                        ComponentRecord::Position((0, 6, 5, 0)),
                        ComponentRecord::Crew,
                    ],
                },
                EntityRecord {
                    id: 3,
                    components: vec![
                        ComponentRecord::Position((0, 7, 5, 0)),
                        ComponentRecord::Item(ItemRecord {
                            item_type_id: 1,
                            stack_count: 5,
                            max_stack: 10,
                            variant: None,
                        }),
                    ],
                },
            ],
            input_buffer: [
                PlayerCommand::Move(MoveIntent::right()),
                PlayerCommand::Interact,
                PlayerCommand::PickUp { item: 0, count: 0 },
                PlayerCommand::Drop { item: 0, count: 0 },
            ]
            .map(|command| crate::game::persistence::CommandRecord { actor: 1, command })
            .to_vec(),
            activity: Default::default(),
            alerts: Default::default(),
            first_free_grid: Default::default(),
            raids: Default::default(),
            meteoroids: Default::default(),
            trade: Default::default(),
            item_variants: Default::default(),
            alarm: false,
            system_map: Default::default(),
        };

        let ron = ron::ser::to_string(&state).unwrap();
        let parsed: SimState = ron::de::from_str(&ron).unwrap();
        assert_eq!(state, parsed);
    }
}
