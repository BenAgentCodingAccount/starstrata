//! Construction simulation: blueprint table, site options, and site actions.
//! Pure simulation, no rendering (AGENTS.md Rule #1).

use bevy_ecs::component::Component;
use serde::{Deserialize, Serialize};

use crate::game::items::item_kind;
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
    /// are 0..7, `Lamp` is 9, `Helm` is 10). `Deconstruct` encodes as 8. Existing codes are
    /// never renumbered.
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

/// Cost of building a structure: list of `(item_type_id, count)`.
pub fn structure_cost(structure: Structure) -> &'static [(u16, u16)] {
    match structure {
        Structure::Subfloor => &[(4, 1)],
        Structure::Floor => &[(4, 1)],
        Structure::Wall => &[(4, 1)],
        Structure::Door => &[(4, 2)],
        Structure::Airlock => &[(4, 2), (6, 1)],
        Structure::Machine => &[(6, 1)],
        Structure::Storage => &[(4, 2)],
        Structure::Cable => &[(5, 1)],
        Structure::Lamp => &[(4, 1), (5, 1)],
        Structure::Helm => &[(4, 1), (6, 1)],
    }
}

/// Human-readable name of a structure, for the build menu and site labels.
pub fn structure_name(structure: Structure) -> &'static str {
    match structure {
        Structure::Subfloor => "Subfloor",
        Structure::Floor => "Floor",
        Structure::Wall => "Wall",
        Structure::Door => "Door",
        Structure::Airlock => "Airlock",
        Structure::Machine => "Machine",
        Structure::Storage => "Storage",
        Structure::Cable => "Cable",
        Structure::Lamp => "Lamp",
        Structure::Helm => "Helm",
    }
}

/// Format a build cost as a display string, e.g. `"2 Steel Sheet + 1 Machine Parts"`.
pub fn cost_string(cost: &'static [(u16, u16)]) -> String {
    cost.iter()
        .map(|(item_type_id, count)| {
            let name = item_kind(*item_type_id)
                .map(|k| k.name)
                .unwrap_or("Unknown");
            format!("{} {}", count, name)
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

/// Tile kinds a build is allowed on top of.
fn build_allowed_on(structure: Structure) -> &'static [TileKind] {
    match structure {
        Structure::Subfloor => &[TileKind::Ground, TileKind::Space],
        Structure::Floor => &[TileKind::Subfloor, TileKind::Ground],
        Structure::Wall => &[TileKind::Floor],
        Structure::Door => &[TileKind::Floor],
        Structure::Airlock => &[TileKind::Floor],
        Structure::Machine => &[TileKind::Floor],
        Structure::Storage => &[TileKind::Floor],
        Structure::Cable => &[TileKind::Floor],
        Structure::Lamp => &[TileKind::Floor],
        Structure::Helm => &[TileKind::Floor],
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
    }
}

/// Whether `top` kind may have a deconstruct site placed on it.
fn deconstruct_allowed(top: TileKind) -> bool {
    matches!(
        top,
        TileKind::Wall
            | TileKind::Door
            | TileKind::Airlock
            | TileKind::Machine
            | TileKind::Storage
            | TileKind::Cable
            | TileKind::Helm
            | TileKind::Floor
            | TileKind::Subfloor
    )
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

/// Ticks of work a construction site needs to finish (build or deconstruct).
pub const SITE_WORK_TICKS: u16 = 20;

/// Display name of a tile's top layer, e.g. "Wall" or "Floor".
pub fn tile_name(kind: TileKind) -> &'static str {
    match top_to_structure(kind) {
        Some(structure) => structure_name(structure),
        None => match kind {
            TileKind::Floor => "Floor",
            TileKind::Subfloor => "Subfloor",
            TileKind::Ground => "Ground",
            TileKind::Space => "Space",
            _ => "Tile",
        },
    }
}

/// Convert a tile kind to the structure that builds it (for deconstruct costs).
pub fn top_to_structure(top: TileKind) -> Option<Structure> {
    match top {
        TileKind::Wall => Some(Structure::Wall),
        TileKind::Door => Some(Structure::Door),
        TileKind::Airlock => Some(Structure::Airlock),
        TileKind::Machine => Some(Structure::Machine),
        TileKind::Storage => Some(Structure::Storage),
        TileKind::Cable => Some(Structure::Cable),
        TileKind::Floor | TileKind::Subfloor | TileKind::Ground | TileKind::Space => None,
        TileKind::Lamp => Some(Structure::Lamp),
        TileKind::Helm => Some(Structure::Helm),
    }
}

/// The tile kind a deconstruct produces, and whether it blocks movement.
#[derive(Debug, Clone, Copy)]
pub struct DeconstructResult {
    /// Refund cost (full cost of the structure being removed, or 1 Steel
    /// Sheet for Floor/Subfloor).
    pub refund: &'static [(u16, u16)],
    /// The tile kind the tile becomes.
    pub kind: TileKind,
}

/// Apply a deconstruct to the tile, mutating it, and return the refund plus
/// resulting kind. Ground and Space cannot be deconstructed (refund empty,
/// kind unchanged).
pub fn deconstruct(tile_map: &mut TileMap, x: u16, y: u16) -> DeconstructResult {
    let top = match tile_map.tile(x, y) {
        Some(t) => t,
        None => {
            return DeconstructResult {
                refund: &[],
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
        | TileKind::Helm => {
            let refund = structure_cost(top_to_structure(top).expect("mapped kind has structure"));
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
                refund: &[(4, 1)],
                kind,
            }
        }
        TileKind::Subfloor => {
            let _ = tile_map.set_subfloor(x, y, false);
            let kind = underlay_tile(tile_map.underlay());
            let _ = tile_map.set_tile(x, y, kind);
            DeconstructResult {
                refund: &[(4, 1)],
                kind,
            }
        }
        TileKind::Ground | TileKind::Space => DeconstructResult {
            refund: &[],
            kind: top,
        },
    }
}

fn underlay_tile(underlay: Underlay) -> TileKind {
    match underlay {
        Underlay::Ground => TileKind::Ground,
        Underlay::Space => TileKind::Space,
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
    for structure in [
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
    ] {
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
    use crate::game::world::TileMap;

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
        for byte in 0..=10u8 {
            assert_eq!(SiteAction::from_u8(byte).unwrap().as_u8(), byte);
        }
        assert!(SiteAction::from_u8(11).is_none());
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
        let result = deconstruct(&mut map, 1, 1);
        assert_eq!(result.kind, TileKind::Floor);
        assert_eq!(result.refund, &[(4, 1), (5, 1)]);
        assert_eq!(map.tile(1, 1), Some(TileKind::Floor));
    }
}
