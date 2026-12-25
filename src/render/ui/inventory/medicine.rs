//! Medicine in the inventory: what a bottle or syringe holds, in words,
//! and the item menu's rows for treating yourself (medicine and wound
//! care) and moving reagents between bottles and syringes.

use super::item_menu::{ItemChoice, ItemRow};
use super::view::{InventoryView, ItemInfo};
use crate::game::defs::{Defs, MedicineKind};
use crate::game::medical::Reagents;
use crate::game::view::MedicineView;

/// A medicine item, as the inventory shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MedicineInfo {
    pub kind: MedicineKind,
    /// What it holds, in words: "Bicaridine 15u", "empty".
    pub summary: String,
    /// What it holds altogether, in hundredths of a unit.
    pub amount: u32,
    /// Room left in it (bottles and syringes).
    pub room: u32,
}

impl MedicineInfo {
    /// The inventory's view of `medicine`, naming reagents from `defs`.
    pub fn of(defs: &Defs, medicine: &MedicineView) -> Self {
        Self {
            kind: medicine.kind,
            summary: summary(defs, &medicine.contents),
            amount: medicine.contents.total(),
            room: medicine.room(),
        }
    }

    /// Whether it is a bottle or syringe, which shows what it holds.
    pub fn refillable(&self) -> bool {
        matches!(self.kind, MedicineKind::Bottle | MedicineKind::Syringe)
    }
}

/// `mix` in words: each reagent and its units, or "empty".
pub fn summary(defs: &Defs, mix: &Reagents) -> String {
    let parts: Vec<String> = mix
        .present()
        .map(|(r, amount)| format!("{} {}u", defs.reagent(r).name, units(amount)))
        .collect();
    if parts.is_empty() {
        "empty".to_string()
    } else {
        parts.join(", ")
    }
}

/// Hundredths of a unit as units, with a decimal only when needed
/// (`1500` is `15`, `750` is `7.5`).
pub fn units(hundredths: u32) -> String {
    let (whole, part) = (hundredths / 100, hundredths % 100);
    match part {
        0 => whole.to_string(),
        p if p % 10 == 0 => format!("{whole}.{}", p / 10),
        p => format!("{whole}.{p:02}"),
    }
}

/// The item menu's medicine rows for `item`: take it, or draw into and
/// fill from it with the other bottles and syringes in `view`.
pub fn rows(view: &InventoryView, item: &ItemInfo) -> Vec<ItemRow> {
    if item.food && view.carries(item.id) {
        return vec![row("Eat".to_string(), ItemChoice::Treat)];
    }
    if item.wound_care && view.carries(item.id) {
        return vec![row("Apply".to_string(), ItemChoice::Treat)];
    }
    if item.scans && view.carries(item.id) {
        return vec![row("Scan yourself".to_string(), ItemChoice::ScanSelf)];
    }
    let Some(m) = &item.medicine else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let take = match m.kind {
        MedicineKind::Pill => Some("Swallow"),
        MedicineKind::Syringe | MedicineKind::Medipen => Some("Inject yourself"),
        MedicineKind::Bottle => None,
    };
    if let Some(label) = take.filter(|_| m.amount > 0 && view.carries(item.id)) {
        out.push(row(label.to_string(), ItemChoice::Treat));
    }
    if m.kind != MedicineKind::Syringe {
        return out;
    }
    for other in others(view, item.id) {
        let Some(o) = &other.medicine else { continue };
        if o.amount > 0 && m.room > 0 {
            let choice = ItemChoice::Transfer {
                from: other.id,
                to: item.id,
            };
            out.push(row(format!("Draw from {}", other.label()), choice));
        }
        if m.amount > 0 && o.room > 0 {
            let choice = ItemChoice::Transfer {
                from: item.id,
                to: other.id,
            };
            out.push(row(format!("Fill {}", other.label()), choice));
        }
    }
    out
}

/// The other bottles in `view` (carried or nearby), in view order.
fn others(view: &InventoryView, id: u64) -> impl Iterator<Item = &ItemInfo> {
    view.slots
        .iter()
        .filter_map(|s| s.item.as_ref())
        .chain(view.panes.iter().flat_map(|p| p.rows.iter()))
        .filter(move |i| {
            i.id != id
                && i.medicine
                    .as_ref()
                    .is_some_and(|m| m.kind == MedicineKind::Bottle)
        })
}

fn row(label: String, choice: ItemChoice) -> ItemRow {
    ItemRow {
        label,
        choice,
        refused: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_show_a_decimal_only_when_needed() {
        assert_eq!(units(1500), "15");
        assert_eq!(units(750), "7.5");
        assert_eq!(units(1), "0.01");
        assert_eq!(units(0), "0");
    }

    #[test]
    fn a_mix_is_named_from_the_defs() {
        let defs = Defs::builtin();
        use crate::game::medical::Reagent;
        let mix = Reagents::of(&[(Reagent::Kelotane, 500), (Reagent::Bicaridine, 1000)]);
        assert_eq!(summary(defs, &mix), "Bicaridine 10u, Kelotane 5u");
        assert_eq!(summary(defs, &Reagents::default()), "empty");
    }
}
