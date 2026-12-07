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
//!   ([`crate::game::Grid::tile_overrides`]). Reading a stat takes the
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
use crate::game::world::{Item, TileKind};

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
}

fn pick_up() -> Use {
    Use::PickUp
}

/// One item kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDef {
    /// Number used in saves and costs (`Item::item_type_id`).
    pub id: u16,
    /// Shown in menus and tooltips.
    pub name: String,
    /// Most of this item one inventory slot holds.
    pub max_stack: u16,
    /// What left-clicking it does.
    #[serde(default = "pick_up")]
    pub default_use: Use,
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
    /// What its floor lets pass down to the level below. Default: nothing.
    #[serde(default)]
    pub vertical: Vertical,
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
}

/// A stat one instance can override.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Stat {
    /// A decoration's power output.
    PowerOutput,
    /// A tile's power draw.
    PowerDraw,
}

/// The stats one instance has that differ from its definition. Empty for
/// almost everything, and then costs nothing.
#[derive(
    Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, bevy_ecs::component::Component,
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
    /// Decoration kinds, by `kind`.
    pub decorations: Vec<DecorationDef>,
}

/// The four files, as compiled in.
const BUILTIN: [(&str, &str); 4] = [
    ("items.ron", include_str!("../../assets/defs/items.ron")),
    (
        "structures.ron",
        include_str!("../../assets/defs/structures.ron"),
    ),
    ("tiles.ron", include_str!("../../assets/defs/tiles.ron")),
    (
        "decorations.ron",
        include_str!("../../assets/defs/decorations.ron"),
    ),
];

/// Name of an unknown thing.
const UNKNOWN: &str = "Unknown";

impl Defs {
    /// The definitions compiled into the game (the files as they were at
    /// build time). Parsed once.
    pub fn builtin() -> &'static Defs {
        static BUILTIN_DEFS: OnceLock<Defs> = OnceLock::new();
        BUILTIN_DEFS.get_or_init(|| {
            let [items, structures, tiles, decorations] = BUILTIN.map(|(_, text)| text);
            Defs::parse(items, structures, tiles, decorations)
                .expect("the built-in definition files are valid")
        })
    }

    /// Read the four files from `dir` (`items.ron`, `structures.ron`,
    /// `tiles.ron`, `decorations.ron`). The error names the file and what is
    /// wrong.
    pub fn load_dir(dir: &Path) -> Result<Defs, String> {
        let read = |name: &str| {
            std::fs::read_to_string(dir.join(name))
                .map_err(|e| format!("{}: {e}", dir.join(name).display()))
        };
        Defs::parse(
            &read("items.ron")?,
            &read("structures.ron")?,
            &read("tiles.ron")?,
            &read("decorations.ron")?,
        )
    }

    /// Parse the four files' text and check the result.
    pub fn parse(
        items: &str,
        structures: &str,
        tiles: &str,
        decorations: &str,
    ) -> Result<Defs, String> {
        fn one<T: serde::de::DeserializeOwned>(name: &str, text: &str) -> Result<T, String> {
            ron::from_str(text).map_err(|e| format!("{name}: {e}"))
        }
        let defs = Defs {
            items: one("items.ron", items)?,
            structures: one("structures.ron", structures)?,
            tiles: one("tiles.ron", tiles)?,
            decorations: one("decorations.ron", decorations)?,
        };
        defs.validate()?;
        Ok(defs)
    }

    /// Check the tables: ids are unique, every structure and tile kind has
    /// exactly one entry, costs name known items, and stacks hold at least
    /// one item.
    pub fn validate(&self) -> Result<(), String> {
        let mut ids = std::collections::BTreeSet::new();
        for item in &self.items {
            if !ids.insert(item.id) {
                return Err(format!("items.ron: item id {} is used twice", item.id));
            }
            if item.max_stack == 0 {
                return Err(format!("items.ron: {} has max_stack 0", item.name));
            }
        }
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
        let mut kinds = std::collections::BTreeSet::new();
        for def in &self.decorations {
            if !kinds.insert(def.kind) {
                return Err(format!(
                    "decorations.ron: decoration kind {} is used twice",
                    def.kind
                ));
            }
        }
        Ok(())
    }

    /// The item kind `id`, if defined.
    pub fn item(&self, id: u16) -> Option<&ItemDef> {
        self.items.iter().find(|d| d.id == id)
    }

    /// The name of item kind `id` ("Unknown" if undefined).
    pub fn item_name(&self, id: u16) -> &str {
        self.item(id).map_or(UNKNOWN, |d| d.name.as_str())
    }

    /// `count` items of kind `id`, with the kind's `max_stack` (1 if the
    /// kind is undefined).
    pub fn new_item(&self, id: u16, count: u16) -> Item {
        let max_stack = self.item(id).map_or(1, |d| d.max_stack);
        Item::new(id, count, max_stack)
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

    /// The definition of tile kind `kind`.
    pub fn tile(&self, kind: TileKind) -> &TileDef {
        self.tiles
            .iter()
            .find(|d| d.kind == kind)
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

    /// Format a cost as `"2 Steel Sheet + 1 Machine Parts"`.
    pub fn cost_string(&self, cost: &[(u16, u16)]) -> String {
        cost.iter()
            .map(|(id, count)| format!("{count} {}", self.item_name(*id)))
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_files_parse_and_hold_todays_numbers() {
        let defs = Defs::builtin();
        assert_eq!(defs.item_name(4), "Steel Sheet");
        assert_eq!(defs.item(2).map(|d| d.max_stack), Some(10));
        assert_eq!(defs.item(1).map(|d| d.default_use), Some(Use::PickUp));
        assert_eq!(defs.structure_cost(Structure::Airlock), &[(4, 2), (6, 1)]);
        assert_eq!(defs.structure_name(Structure::Helm), "Helm");
        assert_eq!(defs.tile(TileKind::Machine).power_draw, 8);
        assert_eq!(defs.tile(TileKind::Lamp).power_draw, 2);
        assert_eq!(defs.tile(TileKind::Door).default_use, Use::Toggle);
        assert_eq!(defs.tile(TileKind::Helm).default_use, Use::Pilot);
        assert_eq!(defs.tile(TileKind::Wall).default_use, Use::Nothing);
        assert_eq!(defs.power_output(1), 20);
        assert_eq!(defs.power_output(99), 0);
        assert_eq!(defs.item_name(99), "Unknown");
    }

    #[test]
    fn the_files_on_disk_match_the_builtin_copy() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/defs");
        assert_eq!(&Defs::load_dir(&dir).expect("files load"), Defs::builtin());
    }

    fn parse_with(items: &str, tiles: &str) -> Result<Defs, String> {
        let [_, structures, builtin_tiles, decorations] = BUILTIN.map(|(_, t)| t);
        let tiles = if tiles.is_empty() {
            builtin_tiles
        } else {
            tiles
        };
        Defs::parse(items, structures, tiles, decorations)
    }

    #[test]
    fn bad_files_say_what_is_wrong() {
        let items = BUILTIN[0].1;
        let twice = items.replace("(id: 2,", "(id: 1,");
        assert!(parse_with(&twice, "")
            .unwrap_err()
            .contains("item id 1 is used twice"));
        let no_sheets = items.replace("(id: 4, name: \"Steel Sheet\", max_stack: 20),", "");
        assert!(parse_with(&no_sheets, "")
            .unwrap_err()
            .contains("costs item id 4"));
        let no_helm = BUILTIN[2]
            .1
            .replace(
                "(kind: Helm, name: \"Helm\", default_use: Pilot, heading: (sprite_per_heading: true)),",
                "",
            );
        assert!(parse_with(items, &no_helm)
            .unwrap_err()
            .contains("Helm has 0 entries"));
        assert!(parse_with("[(id: 1,", "")
            .unwrap_err()
            .starts_with("items.ron:"));
    }

    #[test]
    fn overrides_win_over_definitions() {
        let mut o = StatOverrides::default();
        assert_eq!(StatOverrides::u32_or(Some(&o), Stat::PowerOutput, 20), 20);
        assert_eq!(StatOverrides::u32_or(None, Stat::PowerOutput, 20), 20);
        o.set(Stat::PowerOutput, 50);
        assert_eq!(StatOverrides::u32_or(Some(&o), Stat::PowerOutput, 20), 50);
        assert_eq!(StatOverrides::u32_or(Some(&o), Stat::PowerDraw, 8), 8);
        o.set(Stat::PowerOutput, -3);
        assert_eq!(StatOverrides::u32_or(Some(&o), Stat::PowerOutput, 20), 0);
    }
}
