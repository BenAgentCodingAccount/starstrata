//! Item definitions (`items.ron`): what each kind of item is, weighs and
//! holds, and where it can be worn (`docs/design/inventory-equipment.md`).

use serde::{Deserialize, Serialize};

use super::{Defs, Use};
use crate::game::equipment::EquipSlot;
use crate::game::world::Item;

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
    /// Mass of one, in grams. Required and above 0.
    pub mass_g: u32,
    /// Volume of one, in millilitres. Required and above 0.
    pub volume_ml: u32,
    /// What one is worth, in credits.
    pub value: u32,
    /// What left-clicking it does.
    #[serde(default = "pick_up")]
    pub default_use: Use,
    /// The worn slots it can go in (hands are implied; pockets and suit
    /// storage go by volume and tags, `slots.ron`). Default: none.
    #[serde(default)]
    pub slots: Vec<EquipSlot>,
    /// What it holds, if it is a container. Default: nothing.
    #[serde(default)]
    pub storage: Option<StorageDef>,
    /// Kinds it belongs to (`tool`, `card`, `restraint`), matched by
    /// storage `allows` lists and slot rules. Default: none.
    #[serde(default)]
    pub tags: Vec<String>,
    /// For outer suits: the tags an item needs one of to go in suit
    /// storage while this is worn. Default: none.
    #[serde(default)]
    pub suit_storage_allows: Vec<String>,
    /// Its picture: a path under `assets/sprites/` without the extension
    /// (`"entities/items/wrench"`; none draws the generic item). Only viewports read it. Default: none.
    #[serde(default)]
    pub sprite: String,
    /// Its picture on a body, without the `_s/_n/_e` heading suffix.
    /// Only viewports read it. Default: none.
    #[serde(default)]
    pub worn_sprite: String,
    /// Its picture in a hand. Only viewports read it. Default: none.
    #[serde(default)]
    pub held_sprite: String,
    /// Its size class, when it is not the one its mass and volume give
    /// (`sizes.ron`). Default: by mass and volume.
    #[serde(default)]
    pub size: Option<super::SizeClass>,
    /// What it does for its wearer's body. Default: nothing.
    #[serde(default)]
    pub protection: super::Protection,
    /// What it does against attacks while worn. Default: nothing.
    #[serde(default)]
    pub armor: Option<super::ArmorDef>,
    /// For guns: what feeds it. Default: not a gun.
    #[serde(default)]
    pub gun: Option<super::GunDef>,
    /// For magazines and power cells: what it holds. Default: neither.
    #[serde(default)]
    pub clip: Option<super::ClipDef>,
    /// The light it gives off worn on the head. Default 0: none.
    #[serde(default)]
    pub lamp: u8,
    /// For gas tanks: the gas it holds when full, in the atmosphere's
    /// units. Default 0: not a tank.
    #[serde(default)]
    pub gas_capacity: u32,
    /// For medicine (pills, bottles, syringes, medipens): its kind and
    /// reagents. Default: not medicine.
    #[serde(default)]
    pub medicine: Option<super::MedicineDef>,
    /// For wound care (bruise packs, gauze): what it does. Default: not
    /// wound care.
    #[serde(default)]
    pub wound_care: Option<super::WoundCareDef>,
    /// For food: what eating one does.
    #[serde(default)]
    pub food: Option<super::FoodDef>,
    /// For an organ or limb, grown or made: which, and how good (surgery
    /// puts it in).
    #[serde(default)]
    pub organ: Option<crate::game::medical::sockets::OrganItemDef>,
    /// For blood bags: the donor's type and how much a full one holds.
    #[serde(default)]
    pub blood_bag: Option<super::BloodBagDef>,
    /// Whether it is a health analyzer: held, it reads a body's numbers.
    /// Default false.
    #[serde(default)]
    pub scans: bool,
    /// For containers (medkits): what is inside one when it is made.
    /// Default: nothing.
    #[serde(default)]
    pub starts_with: Vec<StartItem>,
    /// For something sharp, how it cuts a bare hand that takes it and a
    /// bare foot that steps on it. Default: not sharp.
    #[serde(default)]
    pub sharp: Option<super::SharpDef>,
    /// Hitting someone with it (`crate::game::melee`). Default: none.
    #[serde(default)]
    pub melee: Option<super::MeleeDef>,
    /// Throwing it at someone. Nothing reads it yet. Default: none.
    #[serde(default)]
    pub thrown: Option<super::ThrownDef>,
    /// How it catches fire and burns (`crate::game::fire`). Default: it
    /// doesn't burn.
    #[serde(default)]
    pub burns: Option<super::BurnDef>,
    /// How it blows up when it has burnt through. Only what burns.
    /// Default: it doesn't.
    #[serde(default)]
    pub explodes: Option<super::ExplosionDef>,
    /// Stuck on a wall it blows a hole in it (`crate::game::breach`).
    /// Default: it doesn't.
    #[serde(default)]
    pub charge: Option<super::ChargeDef>,
}

/// One stack a container starts with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartItem {
    /// Its kind (`items.ron` id).
    pub item: u16,
    /// How many.
    #[serde(default = "one")]
    pub count: u16,
    /// For a bottle or syringe: what it is filled with, in hundredths of a
    /// unit. Default: what its kind is made with.
    #[serde(default)]
    pub fill: Vec<(crate::game::medical::Reagent, u32)>,
}

fn one() -> u16 {
    1
}

/// What a container item holds. An item fits when its volume is at most
/// `max_item_ml`, the contents' total stays at most `capacity_ml`, and,
/// when `allows` is not empty, it has one of those tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageDef {
    /// Total volume of the contents, in millilitres.
    pub capacity_ml: u32,
    /// Volume of the largest single item it takes, in millilitres.
    pub max_item_ml: u32,
    /// Tags an item needs one of to go in; empty takes anything.
    #[serde(default)]
    pub allows: Vec<String>,
    /// Whether things only wait in it: free crew carry them on to a
    /// stockpile, as they do what lies loose.
    #[serde(default)]
    pub passes_on: bool,
}

impl ItemDef {
    /// Whether it has `tag`.
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }

    /// Whether it has any of `tags` (true when `tags` is empty).
    pub fn has_any_tag(&self, tags: &[String]) -> bool {
        tags.is_empty() || tags.iter().any(|t| self.has_tag(t))
    }
}

impl StorageDef {
    /// Whether one `item` may go in, by size and tags (not by what is
    /// already inside).
    pub fn admits(&self, item: &ItemDef) -> bool {
        item.volume_ml <= self.max_item_ml && item.has_any_tag(&self.allows)
    }
}

/// Name of an unknown thing.
pub(super) const UNKNOWN: &str = "Unknown";

impl Defs {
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

    /// Check `items.ron`: ids are unique, stacks hold at least one item,
    /// every item has a mass and a volume, and storage holds something.
    pub(super) fn validate_items(&self) -> Result<(), String> {
        let mut ids = std::collections::BTreeSet::new();
        for item in &self.items {
            if !ids.insert(item.id) {
                return Err(format!("items.ron: item id {} is used twice", item.id));
            }
            if item.max_stack == 0 {
                return Err(format!("items.ron: {} has max_stack 0", item.name));
            }
            if item.mass_g == 0 || item.volume_ml == 0 {
                return Err(format!(
                    "items.ron: {} needs a mass_g and a volume_ml above 0",
                    item.name
                ));
            }
            if item.melee.is_some_and(|m| m.damage == 0 || m.ticks == 0) {
                return Err(format!(
                    "items.ron: {}: melee: damage and ticks above 0",
                    item.name
                ));
            }
            if let Some(c) = &item.charge {
                if c.fuse_ticks == 0 || c.breach.0 == 0 || c.breach.1 == 0 {
                    return Err(format!(
                        "items.ron: {}: charge: fuse_ticks and breach above 0",
                        item.name
                    ));
                }
            }
            if let Some(s) = &item.storage {
                if s.capacity_ml == 0 || s.max_item_ml == 0 || s.max_item_ml > s.capacity_ml {
                    return Err(format!(
                        "items.ron: {} has storage that holds nothing or a max_item_ml over its capacity_ml",
                        item.name
                    ));
                }
            }
        }
        Ok(())
    }
}
