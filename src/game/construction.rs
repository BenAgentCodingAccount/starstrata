//! Construction simulation: blueprint table, site options, and site actions.
//! Pure simulation, no rendering (AGENTS.md Rule #1).

use bevy_ecs::component::Component;
use serde::{Deserialize, Serialize};

use crate::game::defs::Defs;
use crate::game::world::{FixtureKind, Heading, SubfloorKind, TileKind, TileMap, Underlay};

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
}

impl Structure {
    /// Every structure, in declaration order.
    pub const ALL: [Structure; 23] = [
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
    ];
}

/// The tile kind a finished build becomes, plus whether it sets the subfloor
/// flag and whether it needs a dynamic `TileState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteAction {
    Build(Structure),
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
}

impl SiteAction {
    /// Stable `u8` encoding for saves.
    ///
    /// `Build(Structure)` encodes as the structure's index (`Subfloor`..`Storage`
    /// are 0..6, `Lamp` is 9, `Helm` is 10, `Stairs` 11, `Ladder` 12, `CableRiser` 13).
    /// `Deconstruct` encodes as 8. `Mount` of a wall light is 14 + the
    /// side (S, N, E, W: 14..=17), `Unmount` 18 + the side (18..=21).
    /// `Window`, `Table`, `Bunk`, `Locker` and `Hydroponics` are 22..=26.
    /// `Lay(Cable)` is 7, the code of the old cable structure;
    /// `TakeUp(Cable)` is 27. The medbay's `OperatingTable`, `MedicalBed`,
    /// `IvStand`, `Sleeper` and `BodyScanner` are 28..=32, and
    /// `Recharger` is 33. Existing codes are never renumbered.
    pub fn as_u8(self) -> u8 {
        match self {
            SiteAction::Mount {
                kind: FixtureKind::WallLight,
                side,
            } => 14 + side_index(side),
            SiteAction::Unmount { side } => 18 + side_index(side),
            SiteAction::Build(Structure::Subfloor) => 0,
            SiteAction::Build(Structure::Floor) => 1,
            SiteAction::Build(Structure::Wall) => 2,
            SiteAction::Build(Structure::Door) => 3,
            SiteAction::Build(Structure::Airlock) => 4,
            SiteAction::Build(Structure::Machine) => 5,
            SiteAction::Build(Structure::Storage) => 6,
            SiteAction::Lay(SubfloorKind::Cable) => 7,
            SiteAction::TakeUp(SubfloorKind::Cable) => 27,
            SiteAction::Build(Structure::Lamp) => 9,
            SiteAction::Build(Structure::Helm) => 10,
            SiteAction::Build(Structure::Stairs) => 11,
            SiteAction::Build(Structure::Ladder) => 12,
            SiteAction::Build(Structure::CableRiser) => 13,
            SiteAction::Build(Structure::Window) => 22,
            SiteAction::Build(Structure::Table) => 23,
            SiteAction::Build(Structure::Bunk) => 24,
            SiteAction::Build(Structure::Locker) => 25,
            SiteAction::Build(Structure::Hydroponics) => 26,
            SiteAction::Build(Structure::OperatingTable) => 28,
            SiteAction::Build(Structure::MedicalBed) => 29,
            SiteAction::Build(Structure::IvStand) => 30,
            SiteAction::Build(Structure::Sleeper) => 31,
            SiteAction::Build(Structure::BodyScanner) => 32,
            SiteAction::Build(Structure::Recharger) => 33,
            SiteAction::Deconstruct => 8,
        }
    }

    pub fn from_u8(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(SiteAction::Build(Structure::Subfloor)),
            1 => Some(SiteAction::Build(Structure::Floor)),
            2 => Some(SiteAction::Build(Structure::Wall)),
            3 => Some(SiteAction::Build(Structure::Door)),
            4 => Some(SiteAction::Build(Structure::Airlock)),
            5 => Some(SiteAction::Build(Structure::Machine)),
            6 => Some(SiteAction::Build(Structure::Storage)),
            7 => Some(SiteAction::Lay(SubfloorKind::Cable)),
            8 => Some(SiteAction::Deconstruct),
            9 => Some(SiteAction::Build(Structure::Lamp)),
            10 => Some(SiteAction::Build(Structure::Helm)),
            11 => Some(SiteAction::Build(Structure::Stairs)),
            12 => Some(SiteAction::Build(Structure::Ladder)),
            13 => Some(SiteAction::Build(Structure::CableRiser)),
            14..=17 => Some(SiteAction::Mount {
                kind: FixtureKind::WallLight,
                side: Heading::ALL[usize::from(byte - 14)],
            }),
            18..=21 => Some(SiteAction::Unmount {
                side: Heading::ALL[usize::from(byte - 18)],
            }),
            22 => Some(SiteAction::Build(Structure::Window)),
            23 => Some(SiteAction::Build(Structure::Table)),
            24 => Some(SiteAction::Build(Structure::Bunk)),
            25 => Some(SiteAction::Build(Structure::Locker)),
            26 => Some(SiteAction::Build(Structure::Hydroponics)),
            27 => Some(SiteAction::TakeUp(SubfloorKind::Cable)),
            28 => Some(SiteAction::Build(Structure::OperatingTable)),
            29 => Some(SiteAction::Build(Structure::MedicalBed)),
            30 => Some(SiteAction::Build(Structure::IvStand)),
            31 => Some(SiteAction::Build(Structure::Sleeper)),
            32 => Some(SiteAction::Build(Structure::BodyScanner)),
            33 => Some(SiteAction::Build(Structure::Recharger)),
            _ => None,
        }
    }

    /// What placing a site for this action costs: a build's or a mount's
    /// cost; taking something down costs nothing.
    pub fn cost(self, defs: &Defs) -> &[(u16, u16)] {
        match self {
            SiteAction::Build(structure) => defs.structure_cost(structure),
            SiteAction::Mount { kind, .. } => &defs.fixture(kind).cost,
            SiteAction::Lay(kind) => &defs.subfloor(kind).cost,
            SiteAction::Deconstruct | SiteAction::Unmount { .. } | SiteAction::TakeUp(_) => &[],
        }
    }

    /// The name shown for this action: the structure, fixture or subfloor
    /// thing built, "Deconstruct", "Remove fixture" or "Remove <thing>".
    pub fn label(self, defs: &Defs) -> String {
        match self {
            SiteAction::Build(structure) => defs.structure_name(structure).to_string(),
            SiteAction::Deconstruct => "Deconstruct".to_string(),
            SiteAction::Mount { kind, .. } => defs.fixture(kind).name.clone(),
            SiteAction::Unmount { .. } => "Remove fixture".to_string(),
            SiteAction::Lay(kind) => defs.subfloor(kind).name.clone(),
            SiteAction::TakeUp(kind) => {
                format!("Remove {}", defs.subfloor(kind).name.to_lowercase())
            }
        }
    }
}

/// A side's place in [`Heading::ALL`] (S 0, N 1, E 2, W 3), for codes.
fn side_index(side: Heading) -> u8 {
    match side {
        Heading::S => 0,
        Heading::N => 1,
        Heading::E => 2,
        Heading::W => 3,
    }
}

/// A construction site placed on a tile by [`crate::game::world::PlayerCommand::PlaceSite`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Component, Serialize, Deserialize)]
pub struct ConstructionSite {
    /// The action the site will carry out when it finishes.
    pub action: SiteAction,
    /// Progress ticks toward the 20-tick completion threshold.
    pub progress: u16,
}

/// Whether the finished tile of `structure` blocks movement: its kind in
/// the state it starts in (a door closed, an airlock sealed).
pub fn build_blocks(defs: &Defs, structure: Structure) -> bool {
    let kind = defs.structure(structure).becomes;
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

/// Turn a just-built tile at `(x, y)` to face away from its builder (its
/// default, south side toward them), when its kind has a heading
/// ([`crate::game::heading::HeadingDef::has_heading`]). Other kinds stay at
/// the default and store nothing.
pub fn face_built_tile(
    defs: &crate::game::defs::Defs,
    tile_map: &mut TileMap,
    x: u16,
    y: u16,
    builder: crate::game::heading::Heading,
) -> Result<(), &'static str> {
    let Some(kind) = tile_map.tile(x, y) else {
        return Err("face_built_tile out of bounds");
    };
    if defs.tile(kind).heading.has_heading() {
        tile_map.set_heading(x, y, crate::game::heading::Heading::placed_by(builder))?;
    }
    Ok(())
}

/// Ticks of work a construction site needs to finish (build or deconstruct).
pub const SITE_WORK_TICKS: u16 = 20;

/// The refund for deconstructing a `top` tile: the full cost of the
/// structure that built it (`becomes` in `structures.ron`; floors and
/// subfloors too). Bare tiles (Ground, Space, Open) refund nothing.
pub fn deconstruct_refund(defs: &Defs, top: TileKind) -> &[(u16, u16)] {
    defs.structure_becoming(top)
        .map_or(&[], |s| defs.structure_cost(s))
}

/// The tile kind a deconstruct produces, and whether it blocks movement.
#[derive(Debug, Clone)]
pub struct DeconstructResult {
    /// Refund: the full cost of the structure removed (Floor and Subfloor
    /// are structures too), from the definitions.
    pub refund: Vec<(u16, u16)>,
    /// The tile kind the tile becomes.
    pub kind: TileKind,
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
        _ if defs.structure_becoming(top).is_none() => top,
        TileKind::Floor if has_subfloor => TileKind::Subfloor,
        TileKind::Floor | TileKind::Subfloor => bare,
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
/// resulting kind. `below` is the same tile on the level beneath, if there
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
    let mut refund = deconstruct_refund(defs, top).to_vec();
    let (kind, bared) = take_down(defs, tile_map, x, y, below);
    refund.extend(bared);
    DeconstructResult { refund, kind }
}

/// Break the tile at `(x, y)`, its integrity gone
/// ([`crate::game::structure_damage`]): it becomes what deconstructing it
/// leaves, and nothing of its cost comes back. Returns the items left on
/// the tile: its kind's `debris`, and what lay on a subfloor that went.
pub fn break_tile(
    defs: &Defs,
    tile_map: &mut TileMap,
    x: u16,
    y: u16,
    below: Option<TileKind>,
) -> Vec<(u16, u16)> {
    let Some(top) = tile_map.tile(x, y) else {
        return Vec::new();
    };
    let mut left = defs
        .tile(top)
        .toughness
        .as_ref()
        .map_or(Vec::new(), |t| t.debris.clone());
    left.extend(take_down(defs, tile_map, x, y, below).1);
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
) -> (TileKind, Vec<(u16, u16)>) {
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

/// The bare tile a level's underlay leaves when its floor is taken up.
pub fn underlay_tile(underlay: Underlay) -> TileKind {
    match underlay {
        Underlay::Ground => TileKind::Ground,
        Underlay::Space => TileKind::Space,
        Underlay::Open => TileKind::Open,
    }
}

/// List every action valid for the tile at `(x, y)`'s top kind, ignoring
/// materials and occupants: the builds allowed on it in table order, then
/// laying or taking up subfloor things ([`crate::game::subfloor::options`]),
/// then `Deconstruct` if allowed. Out of bounds returns an empty list.
///
/// A build is allowed on the kinds its `builds_on` lists; anything a
/// structure built (floors and subfloors too) can be deconstructed, except
/// a bare subfloor with something laid on it.
pub fn site_options(defs: &Defs, tile_map: &TileMap, x: u16, y: u16) -> Vec<SiteAction> {
    let Some(top) = tile_map.tile(x, y) else {
        return Vec::new();
    };

    let mut options: Vec<SiteAction> = Structure::ALL
        .into_iter()
        .filter(|&s| defs.structure(s).builds_on.contains(&top))
        .map(SiteAction::Build)
        .collect();
    options.extend(crate::game::subfloor::options(defs, tile_map, x, y));
    if defs.structure_becoming(top).is_some()
        && !crate::game::subfloor::holds_subfloor(tile_map, x, y)
    {
        options.push(SiteAction::Deconstruct);
    }
    options
}

#[cfg(test)]
mod tests {
    use super::*;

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
                SiteAction::Deconstruct,
            ]
        );
    }

    #[test]
    fn site_options_bare_space() {
        let mut map = TileMap::new(4, 4);
        let _ = map.set_tile(1, 1, TileKind::Space);
        let opts = site_options(crate::game::defs::Defs::builtin(), &map, 1, 1);
        assert_eq!(opts, vec![SiteAction::Build(Structure::Subfloor)]);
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
                SiteAction::Lay(SubfloorKind::Cable),
                SiteAction::Deconstruct
            ]
        );
    }

    /// A cable on a bare subfloor can be taken up, and holds the subfloor
    /// until it is.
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
                SiteAction::TakeUp(SubfloorKind::Cable),
            ]
        );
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
        assert_eq!(result.refund, vec![(4, 1)], "the plate only");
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
        assert_eq!(result.refund, vec![(4, 1), (5, 1)]);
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

    #[test]
    fn site_action_round_trip() {
        for byte in 0..=27u8 {
            assert_eq!(SiteAction::from_u8(byte).unwrap().as_u8(), byte);
        }
        assert_eq!(
            SiteAction::from_u8(15),
            Some(SiteAction::Mount {
                kind: FixtureKind::WallLight,
                side: Heading::N,
            })
        );
        assert_eq!(
            SiteAction::from_u8(21),
            Some(SiteAction::Unmount { side: Heading::W })
        );
        assert_eq!(
            SiteAction::from_u8(7),
            Some(SiteAction::Lay(SubfloorKind::Cable)),
            "the old cable structure's code lays a cable"
        );
        assert_eq!(
            SiteAction::from_u8(32),
            Some(SiteAction::Build(Structure::BodyScanner))
        );
        assert!(SiteAction::from_u8(34).is_none());
        assert!(SiteAction::from_u8(255).is_none());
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
        assert_eq!(result.refund, &[(4, 1), (5, 1)]);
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
