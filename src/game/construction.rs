//! Construction simulation: blueprint table, site options, and site actions.
//! Pure simulation, no rendering (AGENTS.md Rule #1).

use bevy_ecs::component::Component;
use serde::{Deserialize, Serialize};

use crate::game::world::{TileKind, TileMap, Underlay};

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
    Cable,
    Lamp,
    Helm,
    Stairs,
    Ladder,
    CableRiser,
}

impl Structure {
    /// Every structure, in declaration order.
    pub const ALL: [Structure; 13] = [
        Structure::Subfloor,
        Structure::Floor,
        Structure::Wall,
        Structure::Door,
        Structure::Airlock,
        Structure::Machine,
        Structure::Storage,
        Structure::Cable,
        Structure::Lamp,
        Structure::Helm,
        Structure::Stairs,
        Structure::Ladder,
        Structure::CableRiser,
    ];
}

/// The tile kind a finished build becomes, plus whether it sets the subfloor
/// flag and whether it needs a dynamic `TileState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BuildResult {
    kind: TileKind,
    subfloor: bool,
    /// For doors/airlocks: whether the tile blocks movement right after build.
    /// Walls and Space always block; everything else never does.
    blocks: bool,
}

/// A construction action that can be placed as a site on a tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteAction {
    Build(Structure),
    Deconstruct,
}

impl SiteAction {
    /// Stable `u8` encoding for saves.
    ///
    /// `Build(Structure)` encodes as the structure's index (`Subfloor`..`Cable`
    /// are 0..7, `Lamp` is 9, `Helm` is 10, `Stairs` 11, `Ladder` 12, `CableRiser` 13).
    /// `Deconstruct` encodes as 8. Existing codes are never renumbered.
    pub fn as_u8(self) -> u8 {
        match self {
            SiteAction::Build(Structure::Subfloor) => 0,
            SiteAction::Build(Structure::Floor) => 1,
            SiteAction::Build(Structure::Wall) => 2,
            SiteAction::Build(Structure::Door) => 3,
            SiteAction::Build(Structure::Airlock) => 4,
            SiteAction::Build(Structure::Machine) => 5,
            SiteAction::Build(Structure::Storage) => 6,
            SiteAction::Build(Structure::Cable) => 7,
            SiteAction::Build(Structure::Lamp) => 9,
            SiteAction::Build(Structure::Helm) => 10,
            SiteAction::Build(Structure::Stairs) => 11,
            SiteAction::Build(Structure::Ladder) => 12,
            SiteAction::Build(Structure::CableRiser) => 13,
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
            7 => Some(SiteAction::Build(Structure::Cable)),
            8 => Some(SiteAction::Deconstruct),
            9 => Some(SiteAction::Build(Structure::Lamp)),
            10 => Some(SiteAction::Build(Structure::Helm)),
            11 => Some(SiteAction::Build(Structure::Stairs)),
            12 => Some(SiteAction::Build(Structure::Ladder)),
            13 => Some(SiteAction::Build(Structure::CableRiser)),
            _ => None,
        }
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

/// Tile kinds a build is allowed on top of.
fn build_allowed_on(structure: Structure) -> &'static [TileKind] {
    match structure {
        Structure::Subfloor => &[TileKind::Ground, TileKind::Space, TileKind::Open],
        Structure::Floor => &[TileKind::Subfloor, TileKind::Ground],
        Structure::Wall => &[TileKind::Floor],
        Structure::Door => &[TileKind::Floor],
        Structure::Airlock => &[TileKind::Floor],
        Structure::Machine => &[TileKind::Floor],
        Structure::Storage => &[TileKind::Floor],
        Structure::Cable => &[TileKind::Floor],
        Structure::Lamp => &[TileKind::Floor],
        Structure::Helm => &[TileKind::Floor],
        Structure::Stairs => &[TileKind::Floor],
        Structure::Ladder => &[TileKind::Floor],
        Structure::CableRiser => &[TileKind::Floor],
    }
}

/// What a finished build does to the tile.
fn build_result(structure: Structure) -> BuildResult {
    match structure {
        Structure::Subfloor => BuildResult {
            kind: TileKind::Subfloor,
            subfloor: true,
            blocks: false,
        },
        Structure::Floor => BuildResult {
            kind: TileKind::Floor,
            subfloor: false, // flag unchanged
            blocks: false,
        },
        Structure::Wall => BuildResult {
            kind: TileKind::Wall,
            subfloor: false,
            blocks: true,
        },
        Structure::Door => BuildResult {
            kind: TileKind::Door,
            subfloor: false,
            blocks: true, // closed
        },
        Structure::Airlock => BuildResult {
            kind: TileKind::Airlock,
            subfloor: false,
            blocks: true, // sealed
        },
        Structure::Machine => BuildResult {
            kind: TileKind::Machine,
            subfloor: false,
            blocks: false,
        },
        Structure::Storage => BuildResult {
            kind: TileKind::Storage,
            subfloor: false,
            blocks: false,
        },
        Structure::Cable => BuildResult {
            kind: TileKind::Cable,
            subfloor: false,
            blocks: false,
        },
        Structure::Lamp => BuildResult {
            kind: TileKind::Lamp,
            subfloor: false,
            blocks: false,
        },
        Structure::Helm => BuildResult {
            kind: TileKind::Helm,
            subfloor: false,
            blocks: false,
        },
        Structure::Stairs => BuildResult {
            kind: TileKind::Stairs,
            subfloor: false,
            blocks: false,
        },
        Structure::Ladder => BuildResult {
            kind: TileKind::Ladder,
            subfloor: false,
            blocks: false,
        },
        Structure::CableRiser => BuildResult {
            kind: TileKind::CableRiser,
            subfloor: false,
            blocks: false,
        },
    }
}

/// Whether `top` kind may have a deconstruct site placed on it.
fn deconstruct_allowed(top: TileKind) -> bool {
    // Anything built can be taken down, and so can a floor or subfloor:
    // derived from `top_to_structure`, so a new structure is never left out.
    top_to_structure(top).is_some() || matches!(top, TileKind::Floor | TileKind::Subfloor)
}

/// Whether the finished tile of `structure` blocks movement.
pub fn build_blocks(structure: Structure) -> bool {
    build_result(structure).blocks
}

/// Apply a finished build to the tile: set kind, subfloor flag, and state.
pub fn apply_build(
    tile_map: &mut TileMap,
    x: u16,
    y: u16,
    structure: Structure,
) -> Result<(), &'static str> {
    let result = build_result(structure);
    if result.subfloor {
        tile_map.set_subfloor(x, y, true)?;
    }
    tile_map.set_tile(x, y, result.kind)?;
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

/// Convert a tile kind to the structure that builds it (for deconstruct costs).
pub fn top_to_structure(top: TileKind) -> Option<Structure> {
    match top {
        TileKind::Wall => Some(Structure::Wall),
        TileKind::Door => Some(Structure::Door),
        TileKind::Airlock => Some(Structure::Airlock),
        TileKind::Machine => Some(Structure::Machine),
        TileKind::Storage => Some(Structure::Storage),
        TileKind::Cable => Some(Structure::Cable),
        TileKind::Floor
        | TileKind::Subfloor
        | TileKind::Ground
        | TileKind::Space
        | TileKind::Open => None,
        TileKind::Lamp => Some(Structure::Lamp),
        TileKind::Helm => Some(Structure::Helm),
        TileKind::Stairs => Some(Structure::Stairs),
        TileKind::Ladder => Some(Structure::Ladder),
        TileKind::CableRiser => Some(Structure::CableRiser),
    }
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
/// subfloor and the level's underlay. Bare tiles (Ground, Space, Open) stay
/// as they are.
pub fn deconstruct_result_kind(top: TileKind, has_subfloor: bool, underlay: Underlay) -> TileKind {
    match top {
        TileKind::Wall
        | TileKind::Door
        | TileKind::Airlock
        | TileKind::Machine
        | TileKind::Storage
        | TileKind::Cable
        | TileKind::Lamp
        | TileKind::Helm
        | TileKind::Stairs
        | TileKind::Ladder
        | TileKind::CableRiser => TileKind::Floor,
        TileKind::Floor if has_subfloor => TileKind::Subfloor,
        TileKind::Floor | TileKind::Subfloor => underlay_tile(underlay),
        TileKind::Ground | TileKind::Space | TileKind::Open => top,
    }
}

/// Apply a deconstruct to the tile, mutating it, and return the refund plus
/// resulting kind. Bare tiles (Ground, Space, Open) cannot be deconstructed
/// (refund empty, kind unchanged).
pub fn deconstruct(
    defs: &crate::game::defs::Defs,
    tile_map: &mut TileMap,
    x: u16,
    y: u16,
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
    match top {
        TileKind::Wall
        | TileKind::Door
        | TileKind::Airlock
        | TileKind::Machine
        | TileKind::Storage
        | TileKind::Cable
        | TileKind::Lamp
        | TileKind::Helm
        | TileKind::Stairs
        | TileKind::Ladder
        | TileKind::CableRiser => {
            let structure = top_to_structure(top).expect("mapped kind has structure");
            let refund = defs.structure_cost(structure).to_vec();
            let _ = tile_map.set_tile(x, y, TileKind::Floor);
            DeconstructResult {
                refund,
                kind: TileKind::Floor,
            }
        }
        TileKind::Floor => {
            let kind = if tile_map.has_subfloor(x, y) {
                TileKind::Subfloor
            } else {
                underlay_tile(tile_map.underlay())
            };
            let _ = tile_map.set_tile(x, y, kind);
            DeconstructResult {
                refund: defs.structure_cost(Structure::Floor).to_vec(),
                kind,
            }
        }
        TileKind::Subfloor => {
            let _ = tile_map.set_subfloor(x, y, false);
            let kind = underlay_tile(tile_map.underlay());
            let _ = tile_map.set_tile(x, y, kind);
            DeconstructResult {
                refund: defs.structure_cost(Structure::Subfloor).to_vec(),
                kind,
            }
        }
        TileKind::Ground | TileKind::Space | TileKind::Open => DeconstructResult {
            refund: Vec::new(),
            kind: top,
        },
    }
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
/// `Deconstruct` if allowed. Out of bounds returns an empty list.
pub fn site_options(tile_map: &TileMap, x: u16, y: u16) -> Vec<SiteAction> {
    let Some(top) = tile_map.tile(x, y) else {
        return Vec::new();
    };

    let mut options: Vec<SiteAction> = Vec::new();
    for structure in Structure::ALL {
        if build_allowed_on(structure).contains(&top) {
            options.push(SiteAction::Build(structure));
        }
    }
    if deconstruct_allowed(top) {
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
            site_options(&map, 1, 1),
            vec![SiteAction::Build(Structure::Subfloor)]
        );
        let result = deconstruct(crate::game::defs::Defs::builtin(), &mut map, 1, 1);
        assert_eq!(result.kind, TileKind::Open);
        assert!(result.refund.is_empty());
    }

    #[test]
    fn taking_up_a_floor_over_open_leaves_open() {
        let defs = crate::game::defs::Defs::builtin();
        let mut map = TileMap::filled(3, 3, TileKind::Floor);
        map.set_underlay(Underlay::Open);
        map.set_subfloor(1, 1, true).unwrap();
        assert_eq!(deconstruct(defs, &mut map, 1, 1).kind, TileKind::Subfloor);
        assert_eq!(deconstruct(defs, &mut map, 1, 1).kind, TileKind::Open);
        assert_eq!(
            deconstruct_result_kind(TileKind::Floor, false, Underlay::Open),
            TileKind::Open
        );
    }

    #[test]
    fn site_options_floor() {
        let map = TileMap::new(4, 4);
        let opts = site_options(&map, 1, 1);
        assert_eq!(
            opts,
            vec![
                SiteAction::Build(Structure::Wall),
                SiteAction::Build(Structure::Door),
                SiteAction::Build(Structure::Airlock),
                SiteAction::Build(Structure::Machine),
                SiteAction::Build(Structure::Storage),
                SiteAction::Build(Structure::Cable),
                SiteAction::Build(Structure::Lamp),
                SiteAction::Build(Structure::Helm),
                SiteAction::Build(Structure::Stairs),
                SiteAction::Build(Structure::Ladder),
                SiteAction::Build(Structure::CableRiser),
                SiteAction::Deconstruct,
            ]
        );
    }

    #[test]
    fn site_options_bare_space() {
        let mut map = TileMap::new(4, 4);
        let _ = map.set_tile(1, 1, TileKind::Space);
        let opts = site_options(&map, 1, 1);
        assert_eq!(opts, vec![SiteAction::Build(Structure::Subfloor)]);
    }

    #[test]
    fn site_options_ground() {
        let mut map = TileMap::new(4, 4);
        let _ = map.set_tile(1, 1, TileKind::Ground);
        let opts = site_options(&map, 1, 1);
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
        let opts = site_options(&map, 1, 1);
        assert_eq!(
            opts,
            vec![SiteAction::Build(Structure::Floor), SiteAction::Deconstruct]
        );
    }

    #[test]
    fn site_options_wall() {
        let mut map = TileMap::new(4, 4);
        let _ = map.set_tile(1, 1, TileKind::Wall);
        let opts = site_options(&map, 1, 1);
        assert_eq!(opts, vec![SiteAction::Deconstruct]);
    }

    #[test]
    fn site_options_out_of_bounds_empty() {
        let map = TileMap::new(4, 4);
        assert!(site_options(&map, 4, 4).is_empty());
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
        assert_eq!(structure_cost(Structure::Cable), &[(5, 1)]);
    }

    #[test]
    fn site_action_round_trip() {
        for byte in 0..=13u8 {
            assert_eq!(SiteAction::from_u8(byte).unwrap().as_u8(), byte);
        }
        assert!(SiteAction::from_u8(14).is_none());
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
        let opts = site_options(&map, 1, 1);
        assert!(opts.contains(&SiteAction::Build(Structure::Lamp)));
    }

    #[test]
    fn lamp_build_and_deconstruct() {
        let mut map = TileMap::new(4, 4);
        // Build a Lamp on Floor at (1, 1).
        apply_build(&mut map, 1, 1, Structure::Lamp).unwrap();
        assert_eq!(map.tile(1, 1), Some(TileKind::Lamp));
        // Deconstructing it yields Floor and refunds Steel Sheet + Cable Coil.
        let result = deconstruct(crate::game::defs::Defs::builtin(), &mut map, 1, 1);
        assert_eq!(result.kind, TileKind::Floor);
        assert_eq!(result.refund, &[(4, 1), (5, 1)]);
        assert_eq!(map.tile(1, 1), Some(TileKind::Floor));
    }

    #[test]
    fn everything_built_can_be_taken_down() {
        for structure in Structure::ALL {
            let mut map = TileMap::new(3, 3);
            let floor = build_allowed_on(structure)[0];
            map.set_tile(1, 1, floor).unwrap();
            apply_build(&mut map, 1, 1, structure).unwrap();
            assert!(
                site_options(&map, 1, 1).contains(&SiteAction::Deconstruct),
                "{structure:?}"
            );
        }
    }
}
