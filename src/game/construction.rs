//! Construction simulation: blueprint table, site options, and site actions.
//! Pure simulation, no rendering (AGENTS.md Rule #1).

use bevy_ecs::component::Component;
use serde::{Deserialize, Serialize};

use std::borrow::Cow;

use crate::game::building::{paid, Wares};
use crate::game::defs::{Defs, Host, MaterialId};
use crate::game::repair::Repair;
use crate::game::world::{
    FixtureKind, Heading, SubfloorKind, TileKind, TileMap, TileShape, Underlay,
};

pub mod shaped;
pub use shaped::Shapeable;

/// A buildable structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Structure {
    Subfloor,
    Floor,
    Wall,
    Door,
    Airlock,
    Machine,
    Storage,
    Lamp,
    Helm,
    Stairs,
    Ladder,
    CableRiser,
    Window,
    Table,
    Bunk,
    Locker,
    Hydroponics,
    OperatingTable,
    MedicalBed,
    IvStand,
    Sleeper,
    BodyScanner,
    Recharger,
    Scrubber,
    OxygenGenerator,
    Battery,
    MiningModule,
    LaserTurret,
    Refinery,
    Fabricator,
    Telescope,
    PassiveRadar,
    ActiveRadar,
    SensorConsole,
    GasPump,
    PipeValve,
    GasTank,
    AirVent,
    AirIntake,
    GasFilter,
    AirSupply,
    SignalButton,
    SignalSwitch,
    SignalSensor,
    LogicBox,
    WaterMelter,
    WaterTank,
    Stove,
    Engine,
    ShipFrame,
    CardTable,
    Arcade,
    MorgueDrawers,
    MorgueSlab,
    Incinerator,
    EjectionChute,
    OreBin,
}

impl Structure {
    /// Every structure, in declaration order.
    pub const ALL: [Structure; 57] = [
        Structure::Subfloor,
        Structure::Floor,
        Structure::Wall,
        Structure::Door,
        Structure::Airlock,
        Structure::Machine,
        Structure::Storage,
        Structure::Lamp,
        Structure::Helm,
        Structure::Stairs,
        Structure::Ladder,
        Structure::CableRiser,
        Structure::Window,
        Structure::Table,
        Structure::Bunk,
        Structure::Locker,
        Structure::Hydroponics,
        Structure::OperatingTable,
        Structure::MedicalBed,
        Structure::IvStand,
        Structure::Sleeper,
        Structure::BodyScanner,
        Structure::Recharger,
        Structure::Scrubber,
        Structure::OxygenGenerator,
        Structure::Battery,
        Structure::MiningModule,
        Structure::LaserTurret,
        Structure::Refinery,
        Structure::Fabricator,
        Structure::Telescope,
        Structure::PassiveRadar,
        Structure::ActiveRadar,
        Structure::SensorConsole,
        Structure::GasPump,
        Structure::PipeValve,
        Structure::GasTank,
        Structure::AirVent,
        Structure::AirIntake,
        Structure::GasFilter,
        Structure::AirSupply,
        Structure::SignalButton,
        Structure::SignalSwitch,
        Structure::SignalSensor,
        Structure::LogicBox,
        Structure::WaterMelter,
        Structure::WaterTank,
        Structure::Stove,
        Structure::Engine,
        Structure::ShipFrame,
        Structure::CardTable,
        Structure::Arcade,
        Structure::MorgueDrawers,
        Structure::MorgueSlab,
        Structure::Incinerator,
        Structure::EjectionChute,
        Structure::OreBin,
    ];
}

/// What a construction site does to its tile when it finishes. Saves store
/// it by name, so a renamed variant is a new save format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteAction {
    Build(Structure),
    /// Build the kind this material is a make of, of that material
    /// (`materials.ron`).
    BuildMaterial(MaterialId),
    /// Build a wall or a window that fills only part of its tile
    /// ([`shaped`]).
    Shaped(Shapeable, TileShape),
    /// Build the object of this decoration kind, anchored on the site's
    /// tile and over its whole footprint ([`crate::game::objects::build`]).
    BuildObject(u16),
    Deconstruct,
    /// Hang a fixture of `kind` on side `side` of the wall the site is on
    /// (the side its builder stands on), over the tile there
    /// (`crate::game::fixtures`).
    Mount {
        kind: FixtureKind,
        side: Heading,
    },
    /// Take down the fixture on side `side` of the wall the site is on.
    Unmount {
        side: Heading,
    },
    /// Lay a thing of `kind` on the bare subfloor of the site's tile
    /// (`crate::game::subfloor`).
    Lay(SubfloorKind),
    /// Take up the thing of `kind` laid on the bare subfloor of the site's
    /// tile, refunding its cost.
    TakeUp(SubfloorKind),
    /// Mend the damaged or broken thing on the tile
    /// ([`crate::game::repair`]).
    Repair(Repair),
    /// Repair the faulty object (reactor) of this decoration kind covering
    /// the tile ([`crate::game::power::fault`]).
    RepairObject(u16),
    /// Change components of the machine there, which is this one
    /// ([`crate::game::crafting::parts`]). What comes out is put down.
    Refit(Host),
}

impl SiteAction {
    /// Whether it builds a tile, plain or of a material, or an object.
    pub fn is_build(self) -> bool {
        matches!(
            self.plain(),
            SiteAction::Build(_) | SiteAction::BuildMaterial(_) | SiteAction::BuildObject(_)
        )
    }

    /// What placing a site for this action costs: a build's or a mount's
    /// cost, a repair's share of one; taking something down costs nothing.
    pub fn cost(self, defs: &Defs) -> Cow<'_, [(u16, u16)]> {
        let cost: &[(u16, u16)] = match self {
            SiteAction::Repair(repair) => return Cow::Owned(repair.cost(defs)),
            SiteAction::RepairObject(kind) => defs
                .decoration(kind)
                .and_then(|d| d.fault.as_ref())
                .map_or(&[], |f| &f.repair),
            SiteAction::Build(structure) => defs.structure_cost(structure),
            SiteAction::BuildMaterial(id) => defs.material(id).map_or(&[], |m| &m.cost),
            SiteAction::Shaped(..) => return self.plain().cost(defs),
            SiteAction::BuildObject(kind) => defs.decoration(kind).map_or(&[], |d| &d.cost),
            SiteAction::Mount { kind, .. } => &defs.fixture(kind).cost,
            SiteAction::Lay(kind) => &defs.subfloor(kind).cost,
            SiteAction::Deconstruct
            | SiteAction::Unmount { .. }
            | SiteAction::TakeUp(_)
            | SiteAction::Refit(_) => &[],
        };
        Cow::Borrowed(cost)
    }

    /// The name shown for this action: the structure, fixture or subfloor
    /// thing built, "Deconstruct", "Remove fixture" or "Remove <thing>".
    pub fn label(self, defs: &Defs) -> String {
        match self {
            SiteAction::Build(structure) => defs.structure_name(structure).to_string(),
            SiteAction::BuildMaterial(id) => defs
                .material(id)
                .map_or("Unknown", |m| m.name.as_str())
                .to_string(),
            SiteAction::Shaped(_, shape) => {
                format!("{} {}", shape.form().adjective(), self.plain().label(defs))
            }
            SiteAction::BuildObject(kind) => defs
                .decoration(kind)
                .map_or("Unknown", |d| d.name.as_str())
                .to_string(),
            SiteAction::Deconstruct => "Deconstruct".to_string(),
            SiteAction::Repair(_) | SiteAction::RepairObject(_) => "Repair".to_string(),
            SiteAction::Refit(_) => "Change parts".to_string(),
            SiteAction::Mount { kind, .. } => defs.fixture(kind).name.clone(),
            SiteAction::Unmount { .. } => "Remove fixture".to_string(),
            SiteAction::Lay(kind) => defs.subfloor(kind).name.clone(),
            SiteAction::TakeUp(kind) => {
                format!("Remove {}", defs.subfloor(kind).name.to_lowercase())
            }
        }
    }
}

/// A construction site placed on a tile by [`crate::game::world::PlayerCommand::PlaceSite`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component, Serialize, Deserialize)]
pub struct ConstructionSite {
    /// The action the site will carry out when it finishes.
    pub action: SiteAction,
    /// Work done, out of [`SITE_WORK`].
    pub progress: u16,
}

/// Whether a newly built `kind` tile blocks movement: in the state it
/// starts in (a door closed, an airlock sealed).
pub fn build_blocks(kind: TileKind) -> bool {
    crate::game::world::blocks_movement(kind, crate::game::world::initial_state(kind))
}

/// Apply a finished build to the tile: set the kind it `becomes` (and its
/// state); a subfloor also sets the tile's subfloor flag.
pub fn apply_build(
    defs: &Defs,
    tile_map: &mut TileMap,
    x: u16,
    y: u16,
    structure: Structure,
) -> Result<(), &'static str> {
    let kind = defs.structure(structure).becomes;
    if kind == TileKind::Subfloor {
        tile_map.set_subfloor(x, y, true)?;
    }
    tile_map.set_tile(x, y, kind)?;
    Ok(())
}

/// Apply a finished build of material `id`: the kind it is a make of, made
/// of it. A material the definitions no longer name changes nothing.
pub fn apply_material(
    defs: &Defs,
    tile_map: &mut TileMap,
    x: u16,
    y: u16,
    id: MaterialId,
) -> Result<(), &'static str> {
    let material = defs.material(id).ok_or("unknown material")?;
    tile_map.set_tile(x, y, material.of)?;
    tile_map.set_material(x, y, Some(id))
}

/// Turn a just-built tile at `(x, y)` the way its plan was `turned`
/// ([`crate::game::facing`]), or without one its front toward its builder,
/// when its kind has a heading
/// ([`crate::game::heading::HeadingDef::has_heading`]). Other kinds stay at
/// the default and store nothing. A mining module faces away from the hull it
/// is on, whoever builds it ([`crate::game::mining::mount`]), and so does a
/// turret outside ([`crate::game::turrets::mount`]).
pub fn face_built_tile(
    defs: &crate::game::defs::Defs,
    tile_map: &mut TileMap,
    x: u16,
    y: u16,
    builder: crate::game::heading::Heading,
    turned: Option<crate::game::heading::Heading>,
) -> Result<(), &'static str> {
    let Some(kind) = tile_map.tile(x, y) else {
        return Err("face_built_tile out of bounds");
    };
    // The hull it was planned on may be gone since.
    let stands = |&facing: &crate::game::heading::Heading| match kind {
        kind if kind.hangs_on_hull() => crate::game::mining::hangs(defs, tile_map, (x, y), facing),
        TileKind::LaserTurret if hangs_outside(tile_map, x, y) => {
            crate::game::turrets::hangs(defs, tile_map, (x, y), facing)
        }
        _ => defs.tile(kind).heading.has_heading(),
    };
    if let Some(facing) = turned.filter(stands) {
        return tile_map.set_heading(x, y, facing);
    }
    let hung = match kind {
        kind if kind.hangs_on_hull() => {
            crate::game::mining::mount(defs, tile_map, x, y).map(|m| m.facing)
        }
        TileKind::LaserTurret if hangs_outside(tile_map, x, y) => {
            crate::game::turrets::mount(defs, tile_map, x, y)
        }
        _ => None,
    };
    if let Some(facing) = hung {
        return tile_map.set_heading(x, y, facing);
    }
    if defs.tile(kind).heading.has_heading() {
        tile_map.set_heading(x, y, crate::game::heading::Heading::placed_by(builder))?;
    }
    Ok(())
}

/// Work a construction site needs to finish, whatever it is for: 40 ticks
/// of a plain worker ([`WORK_PER_TICK`]).
pub const SITE_WORK: u16 = 40 * WORK_PER_TICK;

/// Work a plain worker does on a site each tick: 100%, so a skill's rate
/// in percent is the work a tick ([`crate::game::skills::rate`]).
pub const WORK_PER_TICK: u16 = 100;

/// The tile kind a deconstruct produces, and whether it blocks movement.
#[derive(Debug, Clone)]
pub struct DeconstructResult {
    /// Refund: the full cost of the structure removed (Floor and Subfloor
    /// are structures too), from the definitions.
    pub refund: Wares,
    /// The tile kind the tile becomes.
    pub kind: TileKind,
}

/// Whether what is built on `(x, y)` hangs on the outside of a hull, with no
/// floor under it: a mining module or a hull sensor always does, a turret
/// may.
pub fn hangs_outside(tile_map: &TileMap, x: u16, y: u16) -> bool {
    match tile_map.tile(x, y) {
        Some(kind) if kind.hangs_on_hull() => true,
        Some(TileKind::LaserTurret) => {
            !tile_map.has_subfloor(x, y) && tile_map.underlay() != Underlay::Ground
        }
        _ => false,
    }
}

/// The tile kind deconstructing `top` leaves, given whether the tile has a
/// subfloor and the bare tile under it ([`bare_tile`]). Bare tiles (Ground,
/// Space, Open) stay as they are.
///
/// A tile is a stack: whatever is built sits on a floor, a floor on a
/// subfloor (if the tile has one) or the bare tile, a subfloor on the bare
/// tile. Taking the top off leaves the layer below.
pub fn deconstruct_result_kind(
    defs: &Defs,
    top: TileKind,
    has_subfloor: bool,
    bare: TileKind,
) -> TileKind {
    match top {
        _ if defs.structure_becoming(top).is_none() && !defs.is_wreck(top) => top,
        TileKind::Floor if has_subfloor => TileKind::Subfloor,
        TileKind::Floor | TileKind::Subfloor => bare,
        // A mining module or a hull sensor hangs in space, with no floor
        // under it.
        kind if kind.hangs_on_hull() => bare,
        // So does a turret built outside; one indoors stands on its floor.
        TileKind::LaserTurret if !has_subfloor && bare != TileKind::Ground => bare,
        _ => TileKind::Floor,
    }
}

/// The bare tile left where a tile's floor and subfloor are both gone,
/// given the level's underlay and `below`, the same tile on the level
/// beneath (`None` when there is no level beneath).
///
/// With a level beneath, the hole is always Open, whatever lies below:
/// air, light and sight pass down through it and it does not block
/// walking, the same everywhere. (Things on it fall only where the tile
/// below holds them; over Space they stay put.) Over Space it is *drawn*
/// as Space ([`crate::game::sight::shown_as`]), which is display only.
/// With no level beneath, the level's own underlay decides, and an Open
/// underlay with nothing under it is Space.
pub fn bare_tile(underlay: Underlay, below: Option<TileKind>) -> TileKind {
    match below {
        Some(_) => TileKind::Open,
        None => match underlay_tile(underlay) {
            TileKind::Open => TileKind::Space,
            kind => kind,
        },
    }
}

/// Apply a deconstruct to the tile, mutating it, and return the refund plus
/// resulting kind. A wreck gives back only its salvage. `below` is the same tile on the level beneath, if there
/// is one ([`bare_tile`]). Bare tiles (Ground, Space, Open) cannot be
/// deconstructed (refund empty, kind unchanged). Taking a floor up leaves
/// what is laid under it on the bared subfloor; anything left laid where
/// no subfloor remains is taken up too and refunded
/// ([`crate::game::subfloor::clear_if_bare`]).
pub fn deconstruct(
    defs: &Defs,
    tile_map: &mut TileMap,
    x: u16,
    y: u16,
    below: Option<TileKind>,
) -> DeconstructResult {
    let top = match tile_map.tile(x, y) {
        Some(t) => t,
        None => {
            return DeconstructResult {
                refund: Vec::new(),
                kind: TileKind::Floor,
            }
        }
    };
    let made = tile_map.made_top(x, y);
    let cost = defs.tile_cost_of(top, tile_map.material(x, y));
    let mut refund = paid(made, cost);
    refund.extend(paid(made, defs.salvage_at(tile_map, x, y)));
    let (kind, bared) = take_down(defs, tile_map, x, y, below);
    refund.extend(bared);
    DeconstructResult { refund, kind }
}

/// Break the tile at `(x, y)`, its integrity gone
/// ([`crate::game::structure_damage`]): it becomes its kind's `wreck`, or
/// without one what deconstructing it leaves, and nothing of its cost comes
/// back. Returns the items left on
/// the tile: its kind's `debris`, and what lay on a subfloor that went.
pub fn break_tile(
    defs: &Defs,
    tile_map: &mut TileMap,
    x: u16,
    y: u16,
    below: Option<TileKind>,
) -> Wares {
    let Some(top) = tile_map.tile(x, y) else {
        return Vec::new();
    };
    let made = tile_map.made_top(x, y);
    let mut left = defs
        .toughness_of(top, tile_map.material(x, y))
        .map_or(Vec::new(), |t| paid(made, &t.debris));
    match defs.tile(top).wreck {
        Some(wreck) => {
            let _ = tile_map.wreck_tile(x, y, wreck);
        }
        None => left.extend(take_down(defs, tile_map, x, y, below).1),
    }
    left
}

/// Take the top off the tile at `(x, y)` (a tile in bounds): set the kind
/// deconstructing it leaves and clear a subfloor that went. Returns that
/// kind and what lay on the bared subfloor.
fn take_down(
    defs: &Defs,
    tile_map: &mut TileMap,
    x: u16,
    y: u16,
    below: Option<TileKind>,
) -> (TileKind, Wares) {
    let top = tile_map.tile(x, y).unwrap_or(TileKind::Floor);
    let bare = bare_tile(tile_map.underlay(), below);
    let kind = deconstruct_result_kind(defs, top, tile_map.has_subfloor(x, y), bare);
    if top == TileKind::Subfloor {
        let _ = tile_map.set_subfloor(x, y, false);
    }
    let _ = tile_map.set_tile(x, y, kind);
    // What lay on a subfloor that is gone goes with it.
    (
        kind,
        crate::game::subfloor::clear_if_bare(defs, tile_map, x, y),
    )
}

/// Whether a tile of `kind` is something built, or the wreck of it.
pub fn is_built(defs: &Defs, kind: TileKind) -> bool {
    defs.structure_becoming(kind).is_some() || defs.is_wreck(kind)
}

/// The bare tile a level's underlay leaves when its floor is taken up.
pub fn underlay_tile(underlay: Underlay) -> TileKind {
    match underlay {
        Underlay::Ground => TileKind::Ground,
        Underlay::Space => TileKind::Space,
        Underlay::Open => TileKind::Open,
    }
}

/// List every action valid for the tile at `(x, y)`'s top kind, ignoring
/// materials and occupants: the builds allowed on it in table order (each
/// followed by the materials it can be made of), then
/// laying or taking up subfloor things ([`crate::game::subfloor::options`]),
/// then `Repair` of something damaged or broken, then `Deconstruct` if
/// allowed. Out of bounds returns an empty list.
///
/// A build is allowed on the kinds its `builds_on` lists (a mining module or
/// a hull sensor, or a turret on Space, only where it can hang on a hull); anything a
/// structure built (floors and subfloors too) and any wreck can be
/// deconstructed ([`is_built`]).
pub fn site_options(defs: &Defs, tile_map: &TileMap, x: u16, y: u16) -> Vec<SiteAction> {
    let Some(top) = tile_map.tile(x, y) else {
        return Vec::new();
    };

    let mut options: Vec<SiteAction> = Structure::ALL
        .into_iter()
        .filter(|&s| defs.structure(s).builds_on.contains(&top))
        .filter(|&s| match defs.structure(s).becomes {
            kind if kind.hangs_on_hull() => {
                crate::game::mining::mount(defs, tile_map, x, y).is_some()
            }
            TileKind::LaserTurret if top == TileKind::Space => {
                crate::game::turrets::mount(defs, tile_map, x, y).is_some()
            }
            _ => true,
        })
        .flat_map(|s| {
            let of = defs.structure(s).becomes;
            let materials = defs.materials_for(of);
            std::iter::once(SiteAction::Build(s))
                .chain(materials.map(|m| SiteAction::BuildMaterial(m.id)))
        })
        .collect();
    options.extend(crate::game::subfloor::options(defs, tile_map, x, y));
    options.extend(Repair::needed_at(defs, tile_map, x, y).map(SiteAction::Repair));
    if is_built(defs, top) {
        options.push(SiteAction::Deconstruct);
    }
    options
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::building::plain;

    /// The built-in cost of `structure`.
    fn structure_cost(structure: Structure) -> &'static [(u16, u16)] {
        crate::game::defs::Defs::builtin().structure_cost(structure)
    }
    use crate::game::world::TileMap;

    #[test]
    fn open_takes_a_subfloor_and_is_not_deconstructed() {
        let mut map = TileMap::filled(3, 3, TileKind::Open);
        map.set_underlay(Underlay::Open);
        assert_eq!(
            site_options(crate::game::defs::Defs::builtin(), &map, 1, 1),
            vec![SiteAction::Build(Structure::Subfloor)]
        );
        let result = deconstruct(crate::game::defs::Defs::builtin(), &mut map, 1, 1, None);
        assert_eq!(result.kind, TileKind::Open);
        assert!(result.refund.is_empty());
    }

    #[test]
    fn taking_up_a_floor_over_open_leaves_open() {
        let defs = crate::game::defs::Defs::builtin();
        let mut map = TileMap::filled(3, 3, TileKind::Floor);
        map.set_underlay(Underlay::Open);
        map.set_subfloor(1, 1, true).unwrap();
        let below = Some(TileKind::Floor);
        assert_eq!(
            deconstruct(defs, &mut map, 1, 1, below).kind,
            TileKind::Subfloor
        );
        assert_eq!(
            deconstruct(defs, &mut map, 1, 1, below).kind,
            TileKind::Open
        );
        assert_eq!(
            deconstruct_result_kind(defs, TileKind::Floor, false, TileKind::Open),
            TileKind::Open
        );
    }

    #[test]
    fn a_hole_is_open_over_any_level_and_the_underlay_over_nothing() {
        for underlay in [Underlay::Ground, Underlay::Space, Underlay::Open] {
            // Any level below: Open, whatever the underlay or the tile
            // below (over Space it is only drawn as Space).
            for below in [
                TileKind::Floor,
                TileKind::Wall,
                TileKind::Open,
                TileKind::Space,
            ] {
                assert_eq!(bare_tile(underlay, Some(below)), TileKind::Open);
            }
        }
        // No level below: the underlay, and never Open over nothing.
        assert_eq!(bare_tile(Underlay::Ground, None), TileKind::Ground);
        assert_eq!(bare_tile(Underlay::Space, None), TileKind::Space);
        assert_eq!(bare_tile(Underlay::Open, None), TileKind::Space);
    }

    #[test]
    fn site_options_floor() {
        let map = TileMap::new(4, 4);
        let opts = site_options(crate::game::defs::Defs::builtin(), &map, 1, 1);
        assert_eq!(
            opts,
            vec![
                SiteAction::Build(Structure::Wall),
                SiteAction::Build(Structure::Door),
                SiteAction::Build(Structure::Airlock),
                SiteAction::Build(Structure::Machine),
                SiteAction::Build(Structure::Storage),
                SiteAction::Build(Structure::Lamp),
                SiteAction::Build(Structure::Helm),
                SiteAction::Build(Structure::Stairs),
                SiteAction::Build(Structure::Ladder),
                SiteAction::Build(Structure::CableRiser),
                SiteAction::Build(Structure::Window),
                SiteAction::BuildMaterial(MaterialId(1)),
                SiteAction::Build(Structure::Table),
                SiteAction::Build(Structure::Bunk),
                SiteAction::Build(Structure::Locker),
                SiteAction::Build(Structure::Hydroponics),
                SiteAction::Build(Structure::OperatingTable),
                SiteAction::Build(Structure::MedicalBed),
                SiteAction::Build(Structure::IvStand),
                SiteAction::Build(Structure::Sleeper),
                SiteAction::Build(Structure::BodyScanner),
                SiteAction::Build(Structure::Recharger),
                SiteAction::Build(Structure::Scrubber),
                SiteAction::Build(Structure::OxygenGenerator),
                SiteAction::Build(Structure::Battery),
                SiteAction::Build(Structure::LaserTurret),
                SiteAction::Build(Structure::Refinery),
                SiteAction::Build(Structure::Fabricator),
                SiteAction::Build(Structure::SensorConsole),
                SiteAction::Build(Structure::GasPump),
                SiteAction::Build(Structure::PipeValve),
                SiteAction::Build(Structure::GasTank),
                SiteAction::Build(Structure::AirVent),
                SiteAction::Build(Structure::AirIntake),
                SiteAction::Build(Structure::GasFilter),
                SiteAction::Build(Structure::AirSupply),
                SiteAction::Build(Structure::SignalButton),
                SiteAction::Build(Structure::SignalSwitch),
                SiteAction::Build(Structure::SignalSensor),
                SiteAction::Build(Structure::LogicBox),
                SiteAction::Build(Structure::WaterMelter),
                SiteAction::Build(Structure::WaterTank),
                SiteAction::Build(Structure::Stove),
                SiteAction::Build(Structure::CardTable),
                SiteAction::Build(Structure::Arcade),
                SiteAction::Build(Structure::MorgueDrawers),
                SiteAction::Build(Structure::MorgueSlab),
                SiteAction::Build(Structure::Incinerator),
                SiteAction::Build(Structure::EjectionChute),
                SiteAction::Build(Structure::OreBin),
                SiteAction::Deconstruct,
            ]
        );
    }

    #[test]
    fn site_options_bare_space() {
        let mut map = TileMap::new(4, 4);
        let _ = map.set_tile(1, 1, TileKind::Space);
        let opts = site_options(crate::game::defs::Defs::builtin(), &map, 1, 1);
        let options = [Structure::Subfloor, Structure::ShipFrame];
        assert_eq!(opts, options.map(SiteAction::Build));
    }

    #[test]
    fn site_options_ground() {
        let mut map = TileMap::new(4, 4);
        let _ = map.set_tile(1, 1, TileKind::Ground);
        let opts = site_options(crate::game::defs::Defs::builtin(), &map, 1, 1);
        assert_eq!(
            opts,
            vec![
                SiteAction::Build(Structure::Subfloor),
                SiteAction::Build(Structure::Floor),
            ]
        );
    }

    #[test]
    fn site_options_subfloor() {
        let mut map = TileMap::new(4, 4);
        let _ = map.set_tile(1, 1, TileKind::Subfloor);
        let _ = map.set_subfloor(1, 1, true);
        let opts = site_options(crate::game::defs::Defs::builtin(), &map, 1, 1);
        assert_eq!(
            opts,
            vec![
                SiteAction::Build(Structure::Floor),
                SiteAction::Lay(SubfloorKind::Pipe1),
                SiteAction::Lay(SubfloorKind::Pipe2),
                SiteAction::Lay(SubfloorKind::Pipe3),
                SiteAction::Lay(SubfloorKind::Pipe4),
                SiteAction::Lay(SubfloorKind::Pipe5),
                SiteAction::Lay(SubfloorKind::Cable),
                SiteAction::Lay(SubfloorKind::Cable2),
                SiteAction::Lay(SubfloorKind::Cable3),
                SiteAction::Lay(SubfloorKind::Wire1),
                SiteAction::Lay(SubfloorKind::Wire2),
                SiteAction::Lay(SubfloorKind::Wire3),
                SiteAction::Deconstruct
            ]
        );
    }

    /// A cable on a bare subfloor can be taken up alone, or with it.
    #[test]
    fn site_options_subfloor_with_cable() {
        let mut map = TileMap::new(4, 4);
        let _ = map.set_tile(1, 1, TileKind::Subfloor);
        let _ = map.set_subfloor(1, 1, true);
        let _ = map.lay(1, 1, SubfloorKind::Cable);
        let opts = site_options(crate::game::defs::Defs::builtin(), &map, 1, 1);
        assert_eq!(
            opts,
            vec![
                SiteAction::Build(Structure::Floor),
                SiteAction::Lay(SubfloorKind::Pipe1),
                SiteAction::Lay(SubfloorKind::Pipe2),
                SiteAction::Lay(SubfloorKind::Pipe3),
                SiteAction::Lay(SubfloorKind::Pipe4),
                SiteAction::Lay(SubfloorKind::Pipe5),
                SiteAction::TakeUp(SubfloorKind::Cable),
                SiteAction::Lay(SubfloorKind::Cable2),
                SiteAction::Lay(SubfloorKind::Cable3),
                SiteAction::Lay(SubfloorKind::Wire1),
                SiteAction::Lay(SubfloorKind::Wire2),
                SiteAction::Lay(SubfloorKind::Wire3),
                SiteAction::Deconstruct,
            ]
        );
    }

    /// Whatever stands on a floor over a cable, taking the tile down layer
    /// by layer gives back everything it was built from.
    #[test]
    fn every_structure_gives_its_whole_tile_back() {
        let defs = crate::game::defs::Defs::builtin();
        let on_floor = Structure::ALL
            .into_iter()
            .filter(|&s| defs.structure(s).builds_on.contains(&TileKind::Floor));
        for structure in on_floor {
            let mut map = TileMap::new(3, 3);
            map.set_underlay(Underlay::Space);
            map.set_subfloor(1, 1, true).unwrap();
            map.lay(1, 1, SubfloorKind::Cable).unwrap();
            apply_build(defs, &mut map, 1, 1, structure).unwrap();
            let mut back = Vec::new();
            while site_options(defs, &map, 1, 1).contains(&SiteAction::Deconstruct) {
                back.extend(deconstruct(defs, &mut map, 1, 1, None).refund);
            }
            let mut spent = structure_cost(structure).to_vec();
            spent.extend_from_slice(structure_cost(Structure::Floor));
            spent.extend_from_slice(structure_cost(Structure::Subfloor));
            spent.extend_from_slice(&defs.subfloor(SubfloorKind::Cable).cost);
            back.sort_unstable();
            spent.sort_unstable();
            assert_eq!(back, plain(&spent), "{structure:?}");
            assert_eq!(map.tile(1, 1), Some(TileKind::Space), "{structure:?}");
        }
    }

    /// Taking a floor up bares the cable under it; the cable stays.
    #[test]
    fn deconstructing_a_floor_bares_its_cable() {
        let defs = crate::game::defs::Defs::builtin();
        let mut map = TileMap::new(4, 4);
        let _ = map.set_subfloor(1, 1, true);
        let _ = map.lay(1, 1, SubfloorKind::Cable);
        let result = deconstruct(defs, &mut map, 1, 1, None);
        assert_eq!(result.kind, TileKind::Subfloor);
        assert_eq!(result.refund, plain(&[(4, 1)]), "the plate only");
        assert!(map.laid(1, 1).contains(SubfloorKind::Cable));
    }

    /// A subfloor that goes anyway takes what lay on it, refunded.
    #[test]
    fn a_subfloor_that_goes_takes_its_cable() {
        let defs = crate::game::defs::Defs::builtin();
        let mut map = TileMap::new(4, 4);
        let _ = map.set_tile(1, 1, TileKind::Subfloor);
        let _ = map.set_subfloor(1, 1, true);
        let _ = map.lay(1, 1, SubfloorKind::Cable);
        let result = deconstruct(defs, &mut map, 1, 1, None);
        assert_eq!(result.kind, TileKind::Ground);
        assert_eq!(result.refund, plain(&[(4, 1), (5, 1)]));
        assert!(map.laid(1, 1).is_empty());
    }

    #[test]
    fn site_options_wall() {
        let mut map = TileMap::new(4, 4);
        let _ = map.set_tile(1, 1, TileKind::Wall);
        let opts = site_options(crate::game::defs::Defs::builtin(), &map, 1, 1);
        assert_eq!(opts, vec![SiteAction::Deconstruct]);
    }

    #[test]
    fn site_options_out_of_bounds_empty() {
        let map = TileMap::new(4, 4);
        assert!(site_options(crate::game::defs::Defs::builtin(), &map, 4, 4).is_empty());
    }

    #[test]
    fn structure_costs() {
        assert_eq!(structure_cost(Structure::Subfloor), &[(4, 1)]);
        assert_eq!(structure_cost(Structure::Floor), &[(4, 1)]);
        assert_eq!(structure_cost(Structure::Wall), &[(4, 1)]);
        assert_eq!(structure_cost(Structure::Door), &[(4, 2)]);
        assert_eq!(structure_cost(Structure::Airlock), &[(4, 2), (6, 1)]);
        assert_eq!(structure_cost(Structure::Machine), &[(6, 1)]);
        assert_eq!(structure_cost(Structure::Storage), &[(4, 2)]);
    }

    /// A reinforced window is a window of its material, and taking it down
    /// gives back what that material cost.
    #[test]
    fn a_material_builds_its_kind_and_refunds_its_own_cost() {
        let defs = Defs::builtin();
        let mut map = TileMap::new(4, 4);
        let id = defs.materials_for(TileKind::Window).next().unwrap().id;
        let action = SiteAction::BuildMaterial(id);
        assert_eq!(action.label(defs), "Reinforced window");
        apply_material(defs, &mut map, 1, 1, id).unwrap();
        assert_eq!(map.tile(1, 1), Some(TileKind::Window));
        assert_eq!(map.material(1, 1), Some(id));
        let result = deconstruct(defs, &mut map, 1, 1, None);
        assert_eq!(result.refund, plain(&action.cost(defs)));
        assert_eq!(result.kind, TileKind::Floor);
        assert_eq!(map.material(1, 1), None);
    }

    #[test]
    fn helm_structure_cost() {
        assert_eq!(structure_cost(Structure::Helm), &[(4, 1), (6, 1)]);
    }

    #[test]
    fn lamp_structure_cost() {
        assert_eq!(structure_cost(Structure::Lamp), &[(4, 1), (5, 1)]);
    }

    #[test]
    fn lamp_site_option_on_floor() {
        let map = TileMap::new(4, 4);
        let opts = site_options(crate::game::defs::Defs::builtin(), &map, 1, 1);
        assert!(opts.contains(&SiteAction::Build(Structure::Lamp)));
    }

    #[test]
    fn lamp_build_and_deconstruct() {
        let mut map = TileMap::new(4, 4);
        // Build a Lamp on Floor at (1, 1).
        apply_build(
            crate::game::defs::Defs::builtin(),
            &mut map,
            1,
            1,
            Structure::Lamp,
        )
        .unwrap();
        assert_eq!(map.tile(1, 1), Some(TileKind::Lamp));
        // Deconstructing it yields Floor and refunds Steel Sheet + Cable Coil.
        let result = deconstruct(crate::game::defs::Defs::builtin(), &mut map, 1, 1, None);
        assert_eq!(result.kind, TileKind::Floor);
        assert_eq!(result.refund, plain(&[(4, 1), (5, 1)]));
        assert_eq!(map.tile(1, 1), Some(TileKind::Floor));
    }

    #[test]
    fn everything_built_can_be_taken_down() {
        for structure in Structure::ALL {
            let mut map = TileMap::new(3, 3);
            let floor = crate::game::defs::Defs::builtin()
                .structure(structure)
                .builds_on[0];
            map.set_tile(1, 1, floor).unwrap();
            apply_build(
                crate::game::defs::Defs::builtin(),
                &mut map,
                1,
                1,
                structure,
            )
            .unwrap();
            assert!(
                site_options(crate::game::defs::Defs::builtin(), &map, 1, 1)
                    .contains(&SiteAction::Deconstruct),
                "{structure:?}"
            );
        }
    }
}
