//! What a click on the inventory screen does, as tg does it: with the
//! active hand empty, a click on an item takes it into that hand; with
//! something in it, a click on a slot or a pane puts it there. Every
//! action is a queued `PlayerCommand` (AGENTS.md Rule #3); the rules'
//! read-only answer ([`Rules::can_move`]) predicts a refusal so the screen
//! can say why instead of sending a command that would do nothing.

use super::view::InventoryView;
use super::Spot;
use crate::game::equipment::{ItemPlace, Refusal};
use crate::game::world::PlayerCommand;

/// The equipment rules, read-only, for the player.
pub trait Rules {
    /// How many of carried item `item` could move to `to` now, or why not.
    fn can_move(&self, item: u64, to: ItemPlace) -> Result<u16, Refusal>;
}

impl<F: Fn(u64, ItemPlace) -> Result<u16, Refusal>> Rules for F {
    fn can_move(&self, item: u64, to: ItemPlace) -> Result<u16, Refusal> {
        self(item, to)
    }
}

/// The engine's rules for its player.
pub struct EngineRules<'a>(pub &'a crate::game::GameEngine);

impl Rules for EngineRules<'_> {
    fn can_move(&self, item: u64, to: ItemPlace) -> Result<u16, Refusal> {
        let who = self.0.player().ok_or(Refusal::NoEquipment)?;
        self.0.can_move_item(who, item, to)
    }
}

/// What an action on the screen comes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Nothing happens.
    None,
    /// Queue this command.
    Enqueue(PlayerCommand),
    /// The rules would refuse it: say why.
    Refused(Refusal),
}

/// Move all of `item` to `to`, or the predicted refusal.
pub fn move_all(rules: &dyn Rules, item: u64, to: ItemPlace) -> Act {
    match rules.can_move(item, to) {
        Ok(_) => Act::Enqueue(PlayerCommand::MoveItem {
            item,
            count: u16::MAX,
            to,
        }),
        Err(refusal) => Act::Refused(refusal),
    }
}

/// The item on `spot`.
pub fn item_at(view: &InventoryView, spot: Spot) -> Option<u64> {
    match spot {
        Spot::Slot(slot) => view.slot(slot).item.as_ref().map(|i| i.id),
        Spot::Pane {
            container,
            row: Some(row),
        } => view.pane(container)?.rows.get(row).map(|i| i.id),
        Spot::Pane { row: None, .. } => None,
    }
}

/// Where a held item goes when `spot` is clicked: a pane's container; a
/// slot, or the container worn in it (a click on the backpack stores in
/// it, as in tg).
pub fn place_for(view: &InventoryView, spot: Spot) -> ItemPlace {
    match spot {
        Spot::Pane { container, .. } => ItemPlace::Container(container),
        Spot::Slot(slot) => match &view.slot(slot).item {
            Some(item) if item.storage.is_some() => ItemPlace::Container(item.id),
            _ => ItemPlace::Slot(slot),
        },
    }
}

/// Take the gun in the active hand into both hands, or lower it to one.
fn wield(view: &InventoryView) -> Act {
    if view.wielded || view.free_hand().is_some() {
        Act::Enqueue(PlayerCommand::Wield)
    } else {
        Act::Refused(Refusal::SlotTaken)
    }
}

/// A left click (or Enter) on `spot`.
///
/// - Active hand empty: an item there comes into the active hand.
/// - Active hand full: what it holds goes to `spot` ([`place_for`]).
/// - The active hand itself: uses a gun in it (into both hands, or back
///   to one); nothing else (it is already selected).
pub fn left_click(view: &InventoryView, spot: Spot, rules: &dyn Rules) -> Act {
    let hand = view.active.slot();
    if spot == Spot::Slot(hand) {
        return view.held_gun().map_or(Act::None, |_| wield(view));
    }
    match view.held() {
        None => item_at(view, spot).map_or(Act::None, |item| {
            move_all(rules, item, ItemPlace::Hand(view.active))
        }),
        Some(held) => move_all(rules, held.id, place_for(view, spot)),
    }
}
