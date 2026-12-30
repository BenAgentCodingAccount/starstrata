//! Definitions: the stats of every kind of thing, read from human-editable
//! RON files in `assets/defs/`.
//!
//! How definitions flow:
//! - A new game takes a [`Defs`]: the built-in copy of the files
//!   ([`Defs::builtin`], compiled in, used by tests and headless runs) or
//!   the files on disk ([`Defs::load_dir`]). It lives in the ECS world as a
//!   resource and is stored in the save, so a save keeps the definitions it
//!   started with: editing the files changes new games only.
//! - One instance can differ from its definition through [`StatOverrides`]
//!   (an admin edit, or later an item that changes another item's stats).
//!   Entities carry them as a component; tiles carry them per grid
//!   ([`crate::game::level::Level::tile_overrides`]). Reading a stat takes the
//!   override if there is one, otherwise the definition.
//!
//! The tables are a few dozen entries, kept in memory; a lookup is a short
//! scan with no allocation.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::game::construction::Structure;
use crate::game::heading::HeadingDef;
use crate::game::lighting::Light;
use crate::game::routine::RoutineDef;
use crate::game::world::TileKind;

mod alerts;
mod armor;
mod asteroids;
mod blood_bag;
mod bodies;
mod breach;
mod build_menu;
mod characters;
mod crafting;
mod crops;
mod day;
mod displays;
mod encumbrance;
mod fabricator;
mod fire;
mod fixtures;
mod flight;
mod food;
mod glass;
mod guns;
mod handling;
mod hitbox;
mod item_text;
mod items;
mod layers;
mod light_color;
mod materials;
mod medical;
mod medicine;
mod mining;
mod mood;
mod morale;
mod outfits;
mod paint;
mod pipes;
mod power;
mod protection;
mod reagents;
mod recipe_slots;
mod refining;
mod repair;
mod sectors;
mod sensors;
mod sharp;
mod signals;
mod sizes;
mod skills;
mod slots;
mod spacewalk;
mod stockpiles;
mod subfloor;
mod surgery;
mod threats;
mod toughness;
mod trade;
mod turrets;
mod wound_care;
mod wrecks;

pub use alerts::{AlertDef, AlertKind};
pub use armor::{ArmorDef, ArmorRating};
pub use asteroids::{AsteroidsDef, Grain, VeinDef};
pub use blood_bag::BloodBagDef;
pub use bodies::BodiesDef;
pub use breach::{ChargeDef, HotGas};
pub use build_menu::{BuildCategory, BuildGroup, BuildThing, Buildable};
pub use characters::{CharacterDef, Who};
pub use crafting::{
    combined, CraftMaterialDef, CraftStat, CraftingDef, EffectDef, FormulaInput, FormulaTerm,
    GearDef, GradeDef, Host, MachineDef, ProductDef, Prop, Props, StatFormula, WHOLE_WEIGHT,
};
pub use crops::{CropDef, CropsDef, TrayDef};
pub use day::{DayDef, FunDef, RestDef, ShiftDef, Slot, HOURS};
pub use displays::{DepartmentDef, DepartmentId, DisplaysDef, PictureDef, PictureId};
pub use encumbrance::EncumbranceDef;
pub use fabricator::{FabRecipeDef, FabTab, FabricatorDef};
pub use fire::{
    BurnDef, ExplosionDef, ExtinguisherDef, FireDef, MAX_BLAST_RADIUS, MIN_IGNITE_TEMP,
};
pub use fixtures::FixtureDef;
pub use flight::FlightDef;
pub use food::{Boost, FoodDef, HungerDef};
pub use glass::{DamageArt, GlassDef};
pub use guns::{ClipDef, GunDef, GunFeed, ShotDef};
pub use handling::{
    AiAimDef, ClassHandling, HandlingChange, HandlingDef, HandlingTable, HoldChange, HoldDef,
    MAX_SPREAD,
};
pub use hitbox::{HitboxDef, PartBox};
pub use item_text::ItemText;
pub use items::{ItemDef, StartItem, StorageDef};
pub use layers::{HeadingLayers, Layer, LayersDef};
pub use light_color::LightColor;
pub use materials::{MaterialDef, MaterialId};
pub use medical::{
    BleedDef, BloodDef, BreathingDef, HealDef, MedicalDef, OrganDef, OrganStrainDef, PartDef,
    ReactionDef, SpillDef, StaminaDef, VacuumDef,
};
pub use medicine::{MedicineDef, MedicineKind};
pub use mining::MiningDef;
pub use mood::{BreakKind, BreakKindDef, BreakdownDef, Cause, MoodDef, ThoughtDef};
pub use morale::{About, EncounterTimes, MoraleDef, Sound, SoundDef, Trait, TraitDef, TraitsDef};
pub use outfits::{OutfitDef, OutfitItem};
pub use paint::{
    EmblemDef, EmblemId, PaintColorDef, PaintColorId, PaintDefs, PaintPatternDef, PaintPatternId,
};
pub use pipes::{MoverDef, PipesDef};
pub use power::{BatteryDef, FaultDef};
pub use protection::Protection;
pub use reagents::ReagentDef;
pub use recipe_slots::{Bound, RecipeSlot, Takes};
pub use refining::{RecipeDef, RefiningDef};
pub use repair::RepairDef;
pub use sectors::{DerelictDef, LootDef, SectorsDef, SiteKindDef, Span, SurvivorsDef};
pub use sensors::{PingDef, SensorDef, SensorsDef};
pub use sharp::{MeleeDef, SharpDef, ThrownDef};
pub use signals::SignalsDef;
pub use sizes::{SizeBand, SizeClass, SizesDef};
pub use skills::{Scale, Skill, SkillProfile, SkillsDef, Work, WorkDef, MAX_SKILL, SKILL_COUNT};
pub use slots::{SlotDef, SlotFit};
pub use spacewalk::SpacewalkDef;
pub use stockpiles::{StockpileDef, StockpileFilter};
pub use subfloor::SubfloorDef;
pub use surgery::{SurgeryDef, SurgeryToolDef};
pub use threats::{MenaceDef, MeteoroidsDef, OutpostDef, RaidDef, ThreatsDef};
pub use toughness::Toughness;
pub use trade::TradeDef;
pub use turrets::TurretDef;
pub use wound_care::WoundCareDef;

/// What left-clicking a thing does by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Use {
    /// No default action (a wall, a statue).
    #[default]
    Nothing,
    /// Open or close, seal or unseal, switch on or off.
    Toggle,
    /// Take the helm.
    Pilot,
    /// Open the contents and browse them.
    Browse,
    /// Pick it up.
    PickUp,
    /// Read the body of whoever lies on it (the body scanner).
    Scan,
    /// Press it (a signal button).
    Press,
}

fn yes() -> bool {
    true
}

/// One buildable structure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructureDef {
    /// Which structure.
    pub structure: Structure,
    /// Shown in the build menu and on sites.
    pub name: String,
    /// `(item id, count)` taken when a site is placed, refunded when it is
    /// cancelled or deconstructed.
    pub cost: Vec<(u16, u16)>,
    /// Tile kinds it can be built on top of.
    pub builds_on: Vec<TileKind>,
    /// The tile kind it becomes when finished. Each structure becomes its
    /// own kind, so deconstructing a tile finds the structure that built it.
    pub becomes: TileKind,
}

/// One tile kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileDef {
    /// Which tile kind.
    pub kind: TileKind,
    /// Shown in tooltips.
    pub name: String,
    /// What left-clicking it does.
    #[serde(default)]
    pub default_use: Use,
    /// Power used per tick while on (machines and lamps).
    #[serde(default)]
    pub power_draw: u32,
    /// Whether it has a heading, and what for. Default: none.
    #[serde(default)]
    pub heading: HeadingDef,
    /// Light it gives off while powered and not switched off, up to
    /// [`Light::MAX_LIGHT`]. Default 0.
    #[serde(default)]
    pub light: u8,
    /// Light it gives off always, power or not, up to
    /// [`Light::MAX_LIGHT`]. Default 0.
    #[serde(default)]
    pub glow: u8,
    /// The colour its light and glow are drawn in. Default white.
    #[serde(default)]
    pub light_color: LightColor,
    /// It stops light spreading across the level; a kind that opens (a
    /// door, an airlock) only while closed. Default false.
    #[serde(default)]
    pub blocks_light: bool,
    /// Crew can stand on it; a sealed airlock never, whatever this says.
    /// Default true.
    #[serde(default = "yes")]
    pub walkable: bool,
    /// What its floor lets pass down to the level below. Default: nothing.
    #[serde(default)]
    pub vertical: Vertical,
    /// Its part in a room, for telling rooms from the outside
    /// ([`crate::game::sight`]). Default: [`RoomPart::Inside`].
    #[serde(default)]
    pub room: RoomPart,
    /// A ship's tile on it, or it on a ship's tile, is a collision
    /// ([`crate::game::collision`]). Default true; false for Space and
    /// Open (nothing there to hit).
    #[serde(default = "yes")]
    pub collides: bool,
    /// A shot that reaches it stops there ([`crate::game::guns`]); a kind
    /// that opens only while closed. Default false: shots pass.
    #[serde(default)]
    pub stops_shots: bool,
    /// What a storage unit of this kind holds: each such tile has a hidden
    /// container ([`crate::game::storage`]). Default: none.
    #[serde(default)]
    pub storage: Option<StorageDef>,
    /// A recharger: while it has power, every power cell in its storage
    /// gains a shot each time this many ticks pass
    /// ([`crate::game::guns::recharge`]). Default 0: it charges nothing.
    #[serde(default)]
    pub recharge_ticks: u32,
    /// While it has power, how much oxygen it puts each tick into every gas
    /// tank in its storage ([`crate::game::medical::fill_tanks_system`]).
    /// Default 0: it fills none.
    #[serde(default)]
    pub tank_fill: u32,
    /// Life support: what it does to the air on its tile each tick while
    /// it has power ([`crate::game::atmosphere::life_support`]). Default:
    /// nothing.
    #[serde(default)]
    pub life_support: Option<LifeSupport>,
    /// A battery bank: what it stores for its network
    /// ([`crate::game::power::battery`]). Default: none.
    #[serde(default)]
    pub battery: Option<BatteryDef>,
    /// A mining module: how it drills rock ([`crate::game::mining`]).
    /// Default: none.
    #[serde(default)]
    pub mining: Option<MiningDef>,
    /// A laser turret: whom it shoots and how ([`crate::game::turrets`]).
    /// Default: none.
    #[serde(default)]
    pub turret: Option<TurretDef>,
    /// The ores a rock holds, `(item id, share)`: one of them, as likely as
    /// its share, comes out when it is mined. Default: none, no mining it.
    #[serde(default)]
    pub ores: Vec<(u16, u32)>,
    /// How it catches fire and burns (`crate::game::fire`; a hydroponics
    /// tray: the crop in it). Default: it doesn't.
    #[serde(default)]
    pub burns: Option<BurnDef>,
    /// How hard it is to break ([`Toughness`]). Default: none, it never
    /// breaks.
    #[serde(default)]
    pub toughness: Option<Toughness>,
    /// The kind it stays on its tile as when it breaks, remembering what it
    /// was ([`crate::game::world::Wreck`]), until it is repaired or taken
    /// away. Default: none, it breaks down to what deconstructing it leaves.
    #[serde(default)]
    pub wreck: Option<TileKind>,
    /// Ticks a step onto it takes on top of the usual. Default 0.
    #[serde(default)]
    pub cross_ticks: u16,
    /// What a step onto it costs a crew member's path on top of 1 a tile:
    /// how far they go round to avoid it. Default 0.
    #[serde(default)]
    pub path_cost: u32,
    /// Its glass, drawn over its picture. Only viewports read it. Default:
    /// none.
    #[serde(default)]
    pub glass: Option<GlassDef>,
    /// The pictures that show its damage. Only viewports read it. Default:
    /// none, it does not show.
    #[serde(default)]
    pub damage_art: DamageArt,
    /// Its picture: a path under `assets/sprites/` without the extension
    /// (`"tiles/door"`). A viewport adds a state suffix (`_open`) and a
    /// heading suffix (`_s`) where the tile has them. Default: none (the
    /// tile draws its colour).
    #[serde(default)]
    pub sprite: String,
}

/// A tile kind's part in a room (`docs/design/z-levels.md`, *Drawing*):
/// a room is the tiles that the outside cannot reach without crossing a
/// bound. Seen from above through Space, a room shows its roof.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomPart {
    /// Part of a room when bounds shut it in, else part of the outside.
    #[default]
    Inside,
    /// Shuts a room in (a wall, a door or an airlock, open or not).
    Bound,
    /// Always the outside (Space, Ground).
    Outside,
}

/// What a tile's floor lets pass between it and the level below
/// (`docs/design/z-levels.md`, *What passes between levels*). The default
/// is a solid floor that lets nothing through.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vertical {
    /// People, crew and items fall through it.
    #[serde(default)]
    pub fall: bool,
    /// Air flows through it.
    #[serde(default)]
    pub air: bool,
    /// Light passes through it.
    #[serde(default)]
    pub light: bool,
    /// You see the level below through it.
    #[serde(default)]
    pub sight: bool,
}

/// One decoration kind (placed objects that are not tiles).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecorationDef {
    /// Number used in saves (`Decoration::kind`).
    pub kind: u16,
    /// Shown in tooltips.
    pub name: String,
    /// What left-clicking it does.
    #[serde(default)]
    pub default_use: Use,
    /// Power fed into a cable beside it each tick.
    #[serde(default)]
    pub power_output: u32,
    /// Whether it has a heading, and what for. Default: none.
    #[serde(default)]
    pub heading: HeadingDef,
    /// Light it gives off, up to [`Light::MAX_LIGHT`]. Default 0.
    #[serde(default)]
    pub light: u8,
    /// The colour its light is drawn in. Default white.
    #[serde(default)]
    pub light_color: LightColor,
    /// Nothing can be built on its tiles while it stands there. Default
    /// false.
    #[serde(default)]
    pub blocks_building: bool,
    /// Its footprint `(w, h)`: `w` tiles right of the tile it stands on and
    /// `h` tiles up from it, every one behaving as if it stood there
    /// ([`crate::game::objects`]). Default 1 x 1.
    #[serde(default = "one_tile")]
    pub size: (u8, u8),
    /// The player and crew can walk through it. Default true.
    #[serde(default = "yes")]
    pub walkable: bool,
    /// A shot that reaches one of its tiles stops there. Default false.
    #[serde(default)]
    pub stops_shots: bool,
    /// `(item id, count)` it takes to build, refunded when it is
    /// deconstructed. Default nothing.
    #[serde(default)]
    pub cost: Vec<(u16, u16)>,
    /// It can be built. Default false.
    #[serde(default)]
    pub buildable: bool,
    /// Its picture: a path under `assets/sprites/` without the extension
    /// (`"entities/reactor"`; none is not drawn). Only viewports read it. Default: none.
    #[serde(default)]
    pub sprite: String,
    /// The fuel it burns to put out power, if any
    /// ([`crate::game::power::fuel`]). Default: none, it runs for ever.
    #[serde(default)]
    pub fuel: Option<FuelDef>,
    /// How it goes wrong while it runs, if it does
    /// ([`crate::game::power::fault`]). Default: it never does.
    #[serde(default)]
    pub fault: Option<FaultDef>,
}

/// What a life-support tile does to the air round it each tick it has
/// power: on the tiles its fans reach, `reach` steps through air from it
/// (never through a wall), nearest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LifeSupport {
    /// A scrubber: takes up to `per_tick` carbon dioxide out of the air.
    Scrub { per_tick: u32, reach: u8 },
    /// An oxygen generator: makes up to `per_tick` oxygen on tiles with
    /// less than `up_to_pa` of it, so it tops the air up and stops.
    Oxygen {
        per_tick: u32,
        up_to_pa: u32,
        reach: u8,
    },
}

/// What a decoration burns to put out power.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuelDef {
    /// The item kind it is loaded with.
    pub item: u16,
    /// Fuel one item of it holds.
    pub per_item: u32,
    /// The most fuel it holds (it starts full).
    pub capacity: u32,
    /// Fuel burnt each tick with all its network's supply drawn; with none
    /// left it puts out nothing.
    pub burn_per_tick: u32,
    /// The least it burns, in percent of that, however little is drawn.
    pub idle_pct: u8,
    /// Below this, crew are sent to refuel it, a few at a time.
    pub refuel_below: u32,
    /// Below this, all who can go to refuel it: at most `refuel_below`.
    pub urgent_below: u32,
    /// The player is warned once what is in all of a network's together lasts
    /// under this many ticks.
    pub warn_ticks: u32,
}

fn one_tile() -> (u8, u8) {
    (1, 1)
}

/// A stat one instance can override.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stat {
    /// A decoration's power output.
    PowerOutput,
    /// A tile's power draw.
    PowerDraw,
    /// This and all below are multipliers, in 1/1000 of what it is by its
    /// definition ([`StatOverrides::scaled`]). How fast it works.
    SpeedMult,
    PowerDrawMult,
    PowerOutputMult,
    /// The gas and heat it gives off.
    WasteOutputMult,
    FaultChanceMult,
    FuelBurnMult,
    BatteryCapacity,
    BatteryChargeRate,
    BatteryDischargeRate,
    /// How far it reaches.
    Range,
    Damage,
    /// How far off a shot may go: less is better.
    SpreadMult,
    Mass,
    /// The rounds or charge it holds.
    AmmoCap,
    /// What it stands, or turns aside.
    Integrity,
    /// How well an organ or limb does what it is for.
    Function,
    /// How well an eye sees in the dark.
    NightSight,
}

impl Stat {
    /// Whether an override of it multiplies the definition's number, rather
    /// than taking its place.
    pub fn is_multiplier(self) -> bool {
        !matches!(self, Self::PowerOutput | Self::PowerDraw)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::PowerOutput | Self::PowerOutputMult => "Power output",
            Self::PowerDraw | Self::PowerDrawMult => "Power draw",
            Self::SpeedMult => "Speed",
            Self::WasteOutputMult => "Waste gas and heat",
            Self::FaultChanceMult => "Risk of faults",
            Self::FuelBurnMult => "Fuel burnt",
            Self::BatteryCapacity => "Capacity",
            Self::BatteryChargeRate => "Charging",
            Self::BatteryDischargeRate => "Discharging",
            Self::Range => "Range",
            Self::Damage => "Damage",
            Self::SpreadMult => "Spread",
            Self::Mass => "Weight",
            Self::AmmoCap => "Shots held",
            Self::Integrity => "Protection",
            Self::Function => "Function",
            Self::NightSight => "Dark sight",
        }
    }
}

/// A multiplier that changes nothing.
pub const PLAIN: u32 = 1000;

/// `base` times `permille` thousandths, to the nearest; something never
/// becomes nothing.
pub fn scaled(base: u32, permille: u32) -> u32 {
    let much = (u64::from(base) * u64::from(permille) + 500) / 1000;
    let least = u64::from(base > 0 && permille > 0);
    u32::try_from(much.max(least)).unwrap_or(u32::MAX)
}

/// The stats one instance has that differ from its definition. Empty for
/// almost everything, and then costs nothing.
#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Default,
    Serialize,
    Deserialize,
    bevy_ecs::component::Component,
)]
pub struct StatOverrides(pub BTreeMap<Stat, i64>);

impl StatOverrides {
    /// The overridden value of `stat`, if any.
    pub fn get(&self, stat: Stat) -> Option<i64> {
        self.0.get(&stat).copied()
    }

    /// Override `stat` with `value`.
    pub fn set(&mut self, stat: Stat, value: i64) {
        self.0.insert(stat, value);
    }

    /// `stat` from the override if there is one, else `default`, as a `u32`
    /// (negative overrides read as 0).
    pub fn u32_or(overrides: Option<&StatOverrides>, stat: Stat, default: u32) -> u32 {
        match overrides.and_then(|o| o.get(stat)) {
            Some(v) => u32::try_from(v.max(0)).unwrap_or(u32::MAX),
            None => default,
        }
    }

    /// The multiplier `stat`, in 1/1000: [`PLAIN`] without an override.
    pub fn mult(overrides: Option<&StatOverrides>, stat: Stat) -> u32 {
        Self::u32_or(overrides, stat, PLAIN)
    }

    /// `base` with the multiplier `stat` applied.
    pub fn scaled(overrides: Option<&StatOverrides>, stat: Stat, base: u32) -> u32 {
        scaled(base, Self::mult(overrides, stat))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Every definition table. A resource in the ECS world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, bevy_ecs::system::Resource)]
pub struct Defs {
    /// Item kinds, by `id`.
    pub items: Vec<ItemDef>,
    /// Structures, one per `Structure`.
    pub structures: Vec<StructureDef>,
    /// Tile kinds, one per `TileKind`.
    pub tiles: Vec<TileDef>,
    /// Other makes of tile kinds, by `id`.
    pub materials: Vec<MaterialDef>,
    /// The colours and patterns floors are painted with.
    pub paint: PaintDefs,
    /// What signs and screens can say (`displays.ron`).
    pub displays: DisplaysDef,
    /// Decoration kinds, by `kind`.
    pub decorations: Vec<DecorationDef>,
    /// Wall fixtures, one per `FixtureKind`.
    pub fixtures: Vec<FixtureDef>,
    /// Crew routines; a crew member's `Routine::def_index` indexes this.
    pub routines: Vec<RoutineDef>,
    /// The player and crew (by role): how they are drawn.
    pub characters: Vec<CharacterDef>,
    /// Equipment slots, one per `EquipSlot`.
    pub slots: Vec<SlotDef>,
    /// How a character's sprite layers stack.
    pub layers: LayersDef,
    /// How carried mass slows a character, and the most it carries.
    pub encumbrance: EncumbranceDef,
    /// What repairing costs.
    pub repair: RepairDef,
    /// What the player and crew (by role) start wearing and carrying.
    pub outfits: Vec<OutfitDef>,
    /// The body: parts, organs and every number of hurting and healing.
    pub medical: MedicalDef,
    /// Reagents: what each does in a bloodstream, in `Reagent::ALL` order.
    pub reagents: Vec<ReagentDef>,
    /// Things laid on the subfloor (cables), one per `SubfloorKind`.
    pub subfloor: Vec<SubfloorDef>,
    /// Surgery: its tools, surfaces and odds.
    pub surgery: SurgeryDef,
    /// Size classes: the mass and volume bands of each.
    pub sizes: SizesDef,
    /// How guns handle, by size class.
    pub handling: HandlingTable,
    /// The shape of a person for shots.
    pub hitbox: HitboxDef,
    /// The rules of fire.
    pub fire: FireDef,
    /// What comes for the player, and how hard (`threats.ron`).
    pub threats: ThreatsDef,
    /// Traders (`trade.ron`).
    pub trade: TradeDef,
    /// Engines and what ships weigh (`flight.ron`).
    pub flight: FlightDef,
    /// Crew going outside in a suit (`spacewalk.ron`).
    pub spacewalk: SpacewalkDef,
    /// What each kind of stockpile takes, one per `StockpileFilter`.
    pub stockpiles: Vec<StockpileDef>,
    /// Starting skill levels and the rules of skilled work.
    pub skills: SkillsDef,
    /// The ship's day and the shifts people keep (`day.ron`).
    pub day: DayDef,
    /// How the player's people feel, and why (`mood.ron`).
    pub mood: MoodDef,
    /// What they do when an enemy turns up (`morale.ron`).
    pub morale: MoraleDef,
    /// Personality traits (`traits.ron`).
    pub traits: TraitsDef,
    /// The alerts, in the order they are shown in (`alerts.ron`).
    pub alerts: Vec<AlertDef>,
    /// What is done with the dead (`bodies.ron`).
    pub bodies: BodiesDef,
    /// How far sounds are heard (`sounds.ron`).
    pub sounds: Vec<SoundDef>,
    /// What a refinery makes of each ore.
    pub refining: RefiningDef,
    /// What a fabricator makes.
    pub fabricator: FabricatorDef,
    /// What materials are like, and how what is made of them comes out
    /// (`crafting.ron`).
    pub crafting: CraftingDef,
    /// The sectors and the rules of transit between them.
    pub sectors: SectorsDef,
    /// What each hull sensor picks up.
    pub sensors: SensorsDef,
    /// Pipes, tanks and pumps (`pipes.ron`,
    /// `signals.ron`).
    pub pipes: PipesDef,
    /// What grows in trays (`crops.ron`, [`crate::game::farming`]).
    pub crops: CropsDef,
    /// Signal wires (`signals.ron`).
    pub signals: SignalsDef,
    /// The build window's categories (`build_menu.ron`). Not saved: a loaded
    /// game shows today's.
    #[serde(skip, default = "build_menu::builtin")]
    pub build_menu: Vec<BuildCategory>,
    /// What the item window says of each kind (`item_text.ron`). Not saved
    /// either.
    #[serde(skip, default = "item_text::builtin")]
    pub item_text: Vec<ItemText>,
}

/// The files, as compiled in.
const BUILTIN: [(&str, &str); 46] = [
    ("items.ron", include_str!("../../../assets/defs/items.ron")),
    (
        "structures.ron",
        include_str!("../../../assets/defs/structures.ron"),
    ),
    ("tiles.ron", include_str!("../../../assets/defs/tiles.ron")),
    (
        "materials.ron",
        include_str!("../../../assets/defs/materials.ron"),
    ),
    ("paint.ron", include_str!("../../../assets/defs/paint.ron")),
    (
        "displays.ron",
        include_str!("../../../assets/defs/displays.ron"),
    ),
    (
        "decorations.ron",
        include_str!("../../../assets/defs/decorations.ron"),
    ),
    (
        "fixtures.ron",
        include_str!("../../../assets/defs/fixtures.ron"),
    ),
    (
        "routines.ron",
        include_str!("../../../assets/defs/routines.ron"),
    ),
    (
        "characters.ron",
        include_str!("../../../assets/defs/characters.ron"),
    ),
    ("slots.ron", include_str!("../../../assets/defs/slots.ron")),
    (
        "layers.ron",
        include_str!("../../../assets/defs/layers.ron"),
    ),
    (
        "encumbrance.ron",
        include_str!("../../../assets/defs/encumbrance.ron"),
    ),
    (
        "repair.ron",
        include_str!("../../../assets/defs/repair.ron"),
    ),
    (
        "outfits.ron",
        include_str!("../../../assets/defs/outfits.ron"),
    ),
    (
        "medical.ron",
        include_str!("../../../assets/defs/medical.ron"),
    ),
    (
        "reagents.ron",
        include_str!("../../../assets/defs/reagents.ron"),
    ),
    (
        "subfloor.ron",
        include_str!("../../../assets/defs/subfloor.ron"),
    ),
    (
        "surgery.ron",
        include_str!("../../../assets/defs/surgery.ron"),
    ),
    ("sizes.ron", include_str!("../../../assets/defs/sizes.ron")),
    (
        "handling.ron",
        include_str!("../../../assets/defs/handling.ron"),
    ),
    (
        "hitbox.ron",
        include_str!("../../../assets/defs/hitbox.ron"),
    ),
    ("fire.ron", include_str!("../../../assets/defs/fire.ron")),
    (
        "threats.ron",
        include_str!("../../../assets/defs/threats.ron"),
    ),
    ("trade.ron", include_str!("../../../assets/defs/trade.ron")),
    (
        "flight.ron",
        include_str!("../../../assets/defs/flight.ron"),
    ),
    (
        "spacewalk.ron",
        include_str!("../../../assets/defs/spacewalk.ron"),
    ),
    (
        "stockpiles.ron",
        include_str!("../../../assets/defs/stockpiles.ron"),
    ),
    (
        "skills.ron",
        include_str!("../../../assets/defs/skills.ron"),
    ),
    ("day.ron", include_str!("../../../assets/defs/day.ron")),
    ("mood.ron", include_str!("../../../assets/defs/mood.ron")),
    (
        "morale.ron",
        include_str!("../../../assets/defs/morale.ron"),
    ),
    (
        "traits.ron",
        include_str!("../../../assets/defs/traits.ron"),
    ),
    (
        "alerts.ron",
        include_str!("../../../assets/defs/alerts.ron"),
    ),
    (
        "bodies.ron",
        include_str!("../../../assets/defs/bodies.ron"),
    ),
    (
        "sounds.ron",
        include_str!("../../../assets/defs/sounds.ron"),
    ),
    (
        "refining.ron",
        include_str!("../../../assets/defs/refining.ron"),
    ),
    (
        "fabricator.ron",
        include_str!("../../../assets/defs/fabricator.ron"),
    ),
    (
        "crafting.ron",
        include_str!("../../../assets/defs/crafting.ron"),
    ),
    (
        "sectors.ron",
        include_str!("../../../assets/defs/sectors.ron"),
    ),
    ("pipes.ron", include_str!("../../../assets/defs/pipes.ron")),
    ("crops.ron", include_str!("../../../assets/defs/crops.ron")),
    (
        "signals.ron",
        include_str!("../../../assets/defs/signals.ron"),
    ),
    (
        "sensors.ron",
        include_str!("../../../assets/defs/sensors.ron"),
    ),
    (
        "build_menu.ron",
        include_str!("../../../assets/defs/build_menu.ron"),
    ),
    (
        "item_text.ron",
        include_str!("../../../assets/defs/item_text.ron"),
    ),
];

impl Defs {
    /// The definitions compiled into the game (the files as they were at
    /// build time). Parsed once.
    pub fn builtin() -> &'static Defs {
        static BUILTIN_DEFS: OnceLock<Defs> = OnceLock::new();
        BUILTIN_DEFS.get_or_init(|| {
            Defs::parse(|name| {
                BUILTIN
                    .iter()
                    .find(|(file, _)| *file == name)
                    .map(|(_, text)| text.to_string())
                    .ok_or_else(|| format!("{name}: not built in"))
            })
            .expect("the built-in definition files are valid")
        })
    }

    /// Read the files from `dir` (`items.ron`, `structures.ron`,
    /// `tiles.ron`, `materials.ron`, `paint.ron`, `displays.ron`, `decorations.ron`, `fixtures.ron`, `routines.ron`, `characters.ron`,
    /// `slots.ron`, `layers.ron`, `encumbrance.ron`, `repair.ron`, `outfits.ron`, `medical.ron`, `reagents.ron`,
    /// `subfloor.ron`, `surgery.ron`, `sizes.ron`, `handling.ron`,
    /// `hitbox.ron`, `fire.ron`, `threats.ron`, `trade.ron`, `flight.ron`, `spacewalk.ron`, `stockpiles.ron`, `skills.ron`,
    /// `refining.ron`, `fabricator.ron`, `crafting.ron`, `sectors.ron`, `sensors.ron`, `pipes.ron`, `crops.ron`).
    /// The error names the file and what is wrong.
    pub fn load_dir(dir: &Path) -> Result<Defs, String> {
        Defs::parse(|name| {
            std::fs::read_to_string(dir.join(name))
                .map_err(|e| format!("{}: {e}", dir.join(name).display()))
        })
    }

    /// Parse every file, reading each one's text by file name with `text`,
    /// and check the result.
    pub fn parse(text: impl Fn(&str) -> Result<String, String>) -> Result<Defs, String> {
        fn one<T: serde::de::DeserializeOwned>(
            name: &str,
            text: &impl Fn(&str) -> Result<String, String>,
        ) -> Result<T, String> {
            ron::from_str(&text(name)?).map_err(|e| format!("{name}: {e}"))
        }
        let defs = Defs {
            items: one("items.ron", &text)?,
            structures: one("structures.ron", &text)?,
            tiles: one("tiles.ron", &text)?,
            materials: one("materials.ron", &text)?,
            paint: one("paint.ron", &text)?,
            displays: one("displays.ron", &text)?,
            decorations: one("decorations.ron", &text)?,
            fixtures: one("fixtures.ron", &text)?,
            routines: one("routines.ron", &text)?,
            characters: one("characters.ron", &text)?,
            slots: one("slots.ron", &text)?,
            layers: one("layers.ron", &text)?,
            encumbrance: one("encumbrance.ron", &text)?,
            repair: one("repair.ron", &text)?,
            outfits: one("outfits.ron", &text)?,
            medical: one("medical.ron", &text)?,
            reagents: one("reagents.ron", &text)?,
            subfloor: one("subfloor.ron", &text)?,
            surgery: one("surgery.ron", &text)?,
            sizes: one("sizes.ron", &text)?,
            handling: one("handling.ron", &text)?,
            hitbox: one("hitbox.ron", &text)?,
            fire: one("fire.ron", &text)?,
            threats: one("threats.ron", &text)?,
            trade: one("trade.ron", &text)?,
            flight: one("flight.ron", &text)?,
            spacewalk: one("spacewalk.ron", &text)?,
            stockpiles: one("stockpiles.ron", &text)?,
            skills: one("skills.ron", &text)?,
            day: one("day.ron", &text)?,
            mood: one("mood.ron", &text)?,
            morale: one("morale.ron", &text)?,
            traits: one("traits.ron", &text)?,
            alerts: one("alerts.ron", &text)?,
            bodies: one("bodies.ron", &text)?,
            sounds: one("sounds.ron", &text)?,
            refining: one("refining.ron", &text)?,
            fabricator: one("fabricator.ron", &text)?,
            crafting: one("crafting.ron", &text)?,
            sectors: one("sectors.ron", &text)?,
            sensors: one("sensors.ron", &text)?,
            pipes: one("pipes.ron", &text)?,
            crops: one("crops.ron", &text)?,
            signals: one("signals.ron", &text)?,
            build_menu: one("build_menu.ron", &text)?,
            item_text: one("item_text.ron", &text)?,
        };
        defs.validate()?;
        Ok(defs)
    }

    /// Check the tables: ids are unique, every structure, tile kind and
    /// slot has exactly one entry, costs name known items, each structure
    /// builds on something and becomes a kind no other structure does, no
    /// light is over [`Light::MAX_LIGHT`], and the item, slot, layer,
    /// encumbrance and outfit rules hold (see each `validate_*`).
    pub fn validate(&self) -> Result<(), String> {
        self.validate_items()?;
        let ids: std::collections::BTreeSet<u16> = self.items.iter().map(|d| d.id).collect();
        for structure in Structure::ALL {
            let n = self
                .structures
                .iter()
                .filter(|d| d.structure == structure)
                .count();
            if n != 1 {
                return Err(format!(
                    "structures.ron: {structure:?} has {n} entries, needs exactly 1"
                ));
            }
        }
        for def in &self.structures {
            if def.builds_on.is_empty() {
                return Err(format!("structures.ron: {} builds on nothing", def.name));
            }
            let same = self.structures.iter().filter(|d| d.becomes == def.becomes);
            if same.count() != 1 {
                return Err(format!(
                    "structures.ron: more than one structure becomes {:?}",
                    def.becomes
                ));
            }
            if let Some((id, _)) = def.cost.iter().find(|(id, _)| !ids.contains(id)) {
                return Err(format!(
                    "structures.ron: {} costs item id {id}, which items.ron does not define",
                    def.name
                ));
            }
        }
        for kind in TileKind::ALL {
            let n = self.tiles.iter().filter(|d| d.kind == kind).count();
            if n != 1 {
                return Err(format!(
                    "tiles.ron: {kind:?} has {n} entries, needs exactly 1"
                ));
            }
        }
        if let Some(def) = self.tiles.iter().find(|d| d.light > Light::MAX_LIGHT) {
            return Err(format!(
                "tiles.ron: {} has light {}, over {}",
                def.name,
                def.light,
                Light::MAX_LIGHT
            ));
        }
        let mut kinds = std::collections::BTreeSet::new();
        for def in &self.decorations {
            if !kinds.insert(def.kind) {
                return Err(format!(
                    "decorations.ron: decoration kind {} is used twice",
                    def.kind
                ));
            }
            if def.light > Light::MAX_LIGHT {
                return Err(format!(
                    "decorations.ron: {} has light {}, over {}",
                    def.name,
                    def.light,
                    Light::MAX_LIGHT
                ));
            }
        }
        self.validate_power()?;
        self.validate_mining()?;
        self.validate_turret()?;
        self.validate_sectors()?;
        self.validate_sensors()?;
        self.validate_pipes()?;
        self.validate_crops()?;
        self.validate_signals()?;
        self.validate_refining()?;
        self.validate_fabricator()?;
        self.validate_crafting()?;
        self.validate_fixtures()?;
        self.validate_characters()?;
        self.validate_slots()?;
        self.validate_layers()?;
        self.validate_encumbrance()?;
        self.validate_repair()?;
        self.validate_sizes()?;
        self.validate_toughness()?;
        self.validate_wrecks()?;
        self.validate_materials()?;
        self.validate_paint()?;
        self.validate_displays()?;
        self.validate_armor()?;
        self.validate_guns()?;
        self.validate_handling()?;
        self.validate_hitbox()?;
        self.validate_fire()?;
        self.validate_threats()?;
        self.validate_trade()?;
        self.validate_flight()?;
        self.validate_spacewalk()?;
        self.validate_medical()?;
        self.validate_reagents()?;
        self.validate_medicine()?;
        self.validate_wound_care()?;
        self.validate_food()?;
        self.validate_blood_bags()?;
        self.validate_surgery()?;
        self.validate_starts_with()?;
        self.validate_subfloor()?;
        self.validate_stockpiles()?;
        self.validate_skills()?;
        self.validate_alerts()?;
        if let Some(fault) = self.bodies.fault() {
            return Err(format!("bodies.ron: {fault}"));
        }
        self.validate_day()?;
        self.validate_mood()?;
        self.validate_morale()?;
        self.validate_outfits()?;
        self.validate_build_menu()?;
        self.validate_item_text()
    }

    /// The definition of `structure`.
    pub fn structure(&self, structure: Structure) -> &StructureDef {
        self.structures
            .iter()
            .find(|d| d.structure == structure)
            .expect("validated definitions cover every structure")
    }

    /// What `structure` costs to build.
    pub fn structure_cost(&self, structure: Structure) -> &[(u16, u16)] {
        &self.structure(structure).cost
    }

    /// The name of `structure`.
    pub fn structure_name(&self, structure: Structure) -> &str {
        &self.structure(structure).name
    }

    /// The structure that builds tile kind `kind`, if any (Floor, Ground,
    /// Space and the like are not built).
    pub fn structure_becoming(&self, kind: TileKind) -> Option<Structure> {
        self.structures
            .iter()
            .find(|d| d.becomes == kind)
            .map(|d| d.structure)
    }

    /// The definition of tile kind `kind`.
    pub fn tile(&self, kind: TileKind) -> &TileDef {
        // They are listed in the kinds' order, so it is nearly always there.
        self.tiles
            .get(kind as usize)
            .filter(|d| d.kind == kind)
            .or_else(|| self.tiles.iter().find(|d| d.kind == kind))
            .expect("validated definitions cover every tile kind")
    }

    /// The name of tile kind `kind`.
    pub fn tile_name(&self, kind: TileKind) -> &str {
        &self.tile(kind).name
    }

    /// The decoration kind `kind`, if defined.
    pub fn decoration(&self, kind: u16) -> Option<&DecorationDef> {
        self.decorations.iter().find(|d| d.kind == kind)
    }

    /// The power decoration kind `kind` puts out (0 if undefined).
    pub fn power_output(&self, kind: u16) -> u32 {
        self.decoration(kind).map_or(0, |d| d.power_output)
    }

    /// The light decoration kind `kind` gives off (0 if undefined).
    pub fn decoration_light(&self, kind: u16) -> u8 {
        self.decoration(kind).map_or(0, |d| d.light)
    }

    /// The colour decoration kind `kind`'s light is drawn in (white if
    /// undefined).
    pub fn decoration_light_color(&self, kind: u16) -> LightColor {
        self.decoration(kind)
            .map_or(LightColor::WHITE, |d| d.light_color)
    }

    /// Whether decoration kind `kind` stops building on its tile (false if
    /// undefined).
    pub fn decoration_blocks_building(&self, kind: u16) -> bool {
        self.decoration(kind).is_some_and(|d| d.blocks_building)
    }

    /// Crew routine `index` (a `Routine::def_index`), if defined.
    pub fn routine(&self, index: u8) -> Option<&RoutineDef> {
        self.routines.get(usize::from(index))
    }

    /// Format a cost as `"2 Steel Sheet + 1 Machine Parts"`.
    pub fn cost_string(&self, cost: &[(u16, u16)]) -> String {
        cost.iter()
            .map(|(id, count)| format!("{count} {}", self.item_name(*id)))
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

#[cfg(test)]
mod gear_tests;
#[cfg(test)]
mod tests;
