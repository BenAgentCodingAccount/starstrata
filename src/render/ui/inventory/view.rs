//! What the inventory screen shows, read from the engine once per frame:
//! every slot with its item, the open containers' panes and the load. Plain
//! data, so layout, drawing and actions are tested without an engine.

use super::medicine::MedicineInfo;
use crate::game::defs::Defs;
use crate::game::equipment::{EquipSlot, Hand};
use crate::game::view::{CarriedRow, LoadView, StorageUse};
use crate::game::GameEngine;
use crate::render::ui::widgets::{Ink, Rich};

/// One carried item as the screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInfo {
    /// Its `PersistId` (what the commands take).
    pub id: u64,
    /// Its kind (`items.ron` id).
    pub kind: u16,
    /// Its kind's name.
    pub name: String,
    /// How many are in the stack.
    pub count: u16,
    /// Mass of the stack and what is inside it, in grams.
    pub mass_g: u64,
    /// Volume of the stack, in millilitres.
    pub volume_ml: u64,
    /// How full it is, when it is a container.
    pub storage: Option<StorageUse>,
    /// The worn slots its kind lists (`items.ron` `slots`).
    pub wear: Vec<EquipSlot>,
    /// What it is and holds, when it is medicine.
    pub medicine: Option<super::medicine::MedicineInfo>,
    /// What is loaded in it, when it is a gun, magazine or power cell.
    pub ammo: Option<crate::game::view::AmmoView>,
    /// Whether it is wound care (bandages and the like).
    pub wound_care: bool,
    /// Whether it can be eaten.
    pub food: bool,
    /// Whether it is a health analyzer.
    pub scans: bool,
    /// How big one is (`sizes.ron`).
    pub size: Option<crate::game::defs::SizeClass>,
    /// What it does against attacks while worn, in words ([`armor_words`]);
    /// empty when it is not armour.
    pub armor: String,
    /// Its kind's picture, when its kind names one (drawn as its icon).
    pub sprite: Option<crate::render::snapshot::SpriteId>,
    /// What it is: a weapon, medicine, ore.
    pub ink: Ink,
}

impl ItemInfo {
    /// `Name`, `Name x3`, or for a bottle, syringe, gun or magazine
    /// `Name (what it holds)`.
    pub fn label(&self) -> String {
        if let Some(m) = self.medicine.as_ref().filter(|m| m.refillable()) {
            format!("{} ({})", self.name, m.summary)
        } else if let Some(a) = &self.ammo {
            format!("{} ({})", self.name, super::ammo::summary(a))
        } else if self.count > 1 {
            format!("{} x{}", self.name, self.count)
        } else {
            self.name.clone()
        }
    }

    /// [`Self::label`] with the name marked as what it is.
    pub fn rich_label(&self) -> Rich {
        let label = self.label();
        let rest = label.strip_prefix(&self.name).unwrap_or("");
        Rich::inked(&*self.name, self.ink).plain(rest)
    }

    /// The hover line: name, size class, mass in kg and volume in L (and
    /// how full a container is).
    pub fn info_line(&self) -> String {
        let size = self
            .size
            .map_or(String::new(), |s| format!("{}, ", s.name()));
        let mut line = format!(
            "{} - {size}{} kg, {} L",
            self.label(),
            kilo(self.mass_g),
            kilo(self.volume_ml)
        );
        if let Some(s) = self.storage {
            line += &format!(
                ", holds {}/{} L",
                kilo(s.used_ml),
                kilo(u64::from(s.capacity_ml))
            );
        }
        if !self.armor.is_empty() {
            line += &format!(", {}", self.armor);
        }
        line
    }
}

/// What worn armour covers and takes off, in words: "armour (chest): brute
/// 50%, burn 30%". Empty for an item that is not armour.
pub(super) fn armor_words(defs: &Defs, kind: u16) -> String {
    let Some(armor) = defs.item(kind).and_then(|d| d.armor.as_ref()) else {
        return String::new();
    };
    let parts: Vec<&str> = (armor.covers.iter())
        .map(|&p| defs.medical.part(p).name.as_str())
        .collect();
    let against: Vec<String> = (armor.against.iter())
        .map(|r| format!("{:?} {}%", r.kind, r.pct).to_lowercase())
        .collect();
    format!("armour ({}): {}", parts.join(", "), against.join(", "))
}

/// Thousandths as a decimal with one place (`1250` is `1.2`, grams to kg
/// or millilitres to litres).
pub fn kilo(milli: u64) -> String {
    format!("{}.{}", milli / 1000, (milli % 1000) / 100)
}

/// One slot of the paperdoll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotBox {
    /// Which slot.
    pub slot: EquipSlot,
    /// Its name (`slots.ron`).
    pub name: String,
    /// What is in it.
    pub item: Option<ItemInfo>,
    /// The slot it needs worn first, when that one is empty (drawn dimmed).
    pub needs: Option<EquipSlot>,
}

/// One open container's pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pane {
    /// The container's `PersistId`.
    pub container: u64,
    /// The container's name.
    pub name: String,
    /// How full it is.
    pub storage: StorageUse,
    /// What is directly inside it, in stored order.
    pub rows: Vec<ItemInfo>,
    /// It is not carried but within reach (a box on the floor, a storage
    /// unit): what is in it can't be dropped.
    pub nearby: bool,
}

impl Pane {
    /// The header: name and litres used of capacity.
    pub fn header(&self) -> String {
        format!(
            "{} {}/{} L",
            self.name,
            kilo(self.storage.used_ml),
            kilo(u64::from(self.storage.capacity_ml))
        )
    }
}

/// Which containers have panes: worn ones are open unless closed, any
/// other carried one once opened, and one the player can reach without
/// carrying it (a box on the floor, a storage unit) once opened, while it
/// stays in reach.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenPanes {
    /// Opened by the player (not worn), in opening order: carried ones and
    /// ones in reach.
    pub opened: Vec<u64>,
    /// Worn containers the player closed.
    pub closed: Vec<u64>,
}

/// Everything the inventory screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryView {
    /// Every slot, in [`EquipSlot::ALL`] order.
    pub slots: Vec<SlotBox>,
    /// The active hand.
    pub active: Hand,
    /// Whether the gun in the active hand is held in both hands.
    pub wielded: bool,
    /// The open containers' panes: worn ones in slot order, then opened
    /// ones in opening order.
    pub panes: Vec<Pane>,
    /// The carried mass against the limits.
    pub load: LoadView,
}

impl InventoryView {
    /// The slot box of `slot`.
    pub fn slot(&self, slot: EquipSlot) -> &SlotBox {
        &self.slots[slot.index()]
    }

    /// What the active hand holds.
    pub fn held(&self) -> Option<&ItemInfo> {
        self.slot(self.active.slot()).item.as_ref()
    }

    /// The other hand, when it is empty.
    pub fn free_hand(&self) -> Option<EquipSlot> {
        let other = self.active.other().slot();
        self.slot(other).item.is_none().then_some(other)
    }

    /// The gun in the active hand, if there is one.
    pub fn held_gun(&self) -> Option<&ItemInfo> {
        self.held().filter(|i| i.ammo.is_some_and(|a| a.gun))
    }

    /// The pane of `container`, if it is open.
    pub fn pane(&self, container: u64) -> Option<&Pane> {
        self.panes.iter().find(|p| p.container == container)
    }

    /// The carried item with `PersistId` `id`, in a slot or an open pane.
    pub fn item(&self, id: u64) -> Option<&ItemInfo> {
        self.slots
            .iter()
            .filter_map(|s| s.item.as_ref())
            .chain(self.panes.iter().flat_map(|p| p.rows.iter()))
            .find(|i| i.id == id)
    }

    /// Whether the item with `PersistId` `id` is carried: in a slot, or in
    /// a pane that is not [`Pane::nearby`].
    pub fn carries(&self, id: u64) -> bool {
        self.slots
            .iter()
            .filter_map(|s| s.item.as_ref())
            .chain(
                self.panes
                    .iter()
                    .filter(|p| !p.nearby)
                    .flat_map(|p| p.rows.iter()),
            )
            .any(|i| i.id == id)
    }

    /// Whether `container` has a pane open.
    pub fn is_open(&self, container: u64) -> bool {
        self.pane(container).is_some()
    }

    /// The player's view, with the panes `open` names (empty with no
    /// player).
    pub fn of_player(engine: &GameEngine, open: &OpenPanes) -> Option<Self> {
        let player = engine.player()?;
        let carried = engine.carried_list(player);
        let defs = engine.defs();
        let sprites = crate::render::sprite_registry::SpriteRegistry::new(defs);
        let icon = |kind: u16| {
            defs.item(kind)
                .filter(|d| !d.sprite.is_empty())
                .and_then(|_| sprites.id(crate::game::view::ThingKind::Item(kind)))
        };
        let info = |row: &CarriedRow| ItemInfo {
            id: row.id,
            kind: row.kind,
            name: row.name.clone(),
            count: row.count,
            mass_g: row.mass_g,
            volume_ml: row.volume_ml,
            storage: row.storage,
            wear: defs.item(row.kind).map_or(Vec::new(), |d| d.slots.clone()),
            medicine: row.medicine.as_ref().map(|m| MedicineInfo::of(defs, m)),
            ammo: row.ammo,
            wound_care: row.wound_care,
            food: row.food,
            scans: row.scans,
            size: defs.size_class(row.kind),
            armor: armor_words(defs, row.kind),
            sprite: icon(row.kind),
            ink: Ink::of_item(defs, row.kind),
        };
        let in_slot = |slot: EquipSlot| carried.iter().find(|r| r.slot == Some(slot));
        let slots: Vec<SlotBox> = EquipSlot::ALL
            .into_iter()
            .map(|slot| SlotBox {
                slot,
                name: defs.slot(slot).name.clone(),
                item: in_slot(slot).map(info),
                needs: defs.slot(slot).requires.filter(|r| in_slot(*r).is_none()),
            })
            .collect();
        let worn = carried
            .iter()
            .filter(|r| r.slot.is_some_and(|s| !s.is_hand()) && r.storage.is_some())
            .map(|r| r.id)
            .filter(|id| !open.closed.contains(id));
        let opened = open.opened.iter().copied();
        let mut panes: Vec<Pane> = Vec::new();
        for id in worn.chain(opened) {
            if panes.iter().any(|p| p.container == id) {
                continue;
            }
            let pane = match carried.iter().find(|r| r.id == id) {
                Some(row) => row.storage.map(|storage| Pane {
                    container: id,
                    name: row.name.clone(),
                    storage,
                    rows: carried
                        .iter()
                        .filter(|r| r.inside == Some(id))
                        .map(info)
                        .collect(),
                    nearby: false,
                }),
                // Not carried: a container in reach, while it is.
                None => engine.reached_container(player, id).map(|c| Pane {
                    container: id,
                    name: format!("{} (nearby)", c.name),
                    storage: c.storage,
                    rows: c.rows.iter().map(info).collect(),
                    nearby: true,
                }),
            };
            panes.extend(pane);
        }
        Some(Self {
            slots,
            active: engine.active_hand(player).unwrap_or_default(),
            wielded: engine.stance_of(player).is_some_and(|s| s.wielded),
            panes,
            load: engine.load_of(player),
        })
    }
}
