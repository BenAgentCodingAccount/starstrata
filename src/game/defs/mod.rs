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
use crate::game::world::{Item, TileKind};

mod characters;

pub use characters::{CharacterDef, Who};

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

fn yes() -> bool {
    true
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
    /// Its picture: a path under `assets/sprites/` without the extension
    /// (`"entities/items/wrench"`; none draws the generic item). Only viewports read it. Default: none.
    #[serde(default)]
    pub sprite: String,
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
    /// `(item id, count)` refunded when it is deconstructed. Default
    /// nothing.
    #[serde(default)]
    pub cost: Vec<(u16, u16)>,
    /// Its picture: a path under `assets/sprites/` without the extension
    /// (`"entities/reactor"`; none is not drawn). Only viewports read it. Default: none.
    #[serde(default)]
    pub sprite: String,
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
    /// Crew routines; a crew member's `Routine::def_index` indexes this.
    pub routines: Vec<RoutineDef>,
    /// The player and crew (by role): how they are drawn.
    pub characters: Vec<CharacterDef>,
}

/// The files, as compiled in.
const BUILTIN: [(&str, &str); 6] = [
    ("items.ron", include_str!("../../../assets/defs/items.ron")),
    (
        "structures.ron",
        include_str!("../../../assets/defs/structures.ron"),
    ),
    ("tiles.ron", include_str!("../../../assets/defs/tiles.ron")),
    (
        "decorations.ron",
        include_str!("../../../assets/defs/decorations.ron"),
    ),
    (
        "routines.ron",
        include_str!("../../../assets/defs/routines.ron"),
    ),
    (
        "characters.ron",
        include_str!("../../../assets/defs/characters.ron"),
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
    /// `tiles.ron`, `decorations.ron`, `routines.ron`, `characters.ron`).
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
            decorations: one("decorations.ron", &text)?,
            routines: one("routines.ron", &text)?,
            characters: one("characters.ron", &text)?,
        };
        defs.validate()?;
        Ok(defs)
    }

    /// Check the tables: ids are unique, every structure and tile kind has
    /// exactly one entry, costs name known items, stacks hold at least one
    /// item, each structure builds on something and becomes a kind no other
    /// structure does, and no light is over [`Light::MAX_LIGHT`].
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
        self.validate_characters()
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

    /// The light decoration kind `kind` gives off (0 if undefined).
    pub fn decoration_light(&self, kind: u16) -> u8 {
        self.decoration(kind).map_or(0, |d| d.light)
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
mod tests;
