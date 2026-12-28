//! The things picked in the free camera with Shift, the orders for them and
//! for the one a window is about, and carrying them where the player points
//! ([`Picks::carrying`]).

use starstrata::game::engine::ItemOrder;
use starstrata::game::pawn_orders::ItemUse;
use starstrata::game::remains::Deed;
use starstrata::game::world::{PlayerCommand, Position};
use starstrata::game::GameEngine;
use starstrata::render::ui::{pick_bar_elements, pick_bar_hit, ItemButton, ItemHit, UiElement};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::window_to_fb;
use super::screens::give_bodies;
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// How high the log is while it is closed, with the gap under it.
const LOG_LINE: u32 = 48;

/// Things picked, and things about to be sent somewhere.
#[derive(Default)]
pub(super) struct Picks {
    ids: Vec<u64>,
    /// What the next click says where to carry; empty when it doesn't.
    carrying: Vec<u64>,
}

impl Picks {
    pub fn ids(&self) -> &[u64] {
        &self.ids
    }

    /// Pick `id`, or not any more.
    pub fn toggle(&mut self, id: u64) {
        match self.ids.iter().position(|&i| i == id) {
            Some(i) => {
                self.ids.remove(i);
            }
            None => self.ids.push(id),
        }
    }

    /// The next click says where these are carried.
    pub fn carry(&mut self, ids: Vec<u64>) {
        self.carrying = ids;
    }

    pub fn is_carrying(&self) -> bool {
        !self.carrying.is_empty()
    }

    /// Whether Esc and a right click have something here to put away.
    pub fn any(&self) -> bool {
        self.is_carrying() || !self.ids.is_empty()
    }

    /// Put away what is about to be carried, else what is picked.
    pub fn put_away(&mut self) {
        if !self.is_carrying() {
            self.ids.clear();
        }
        self.carrying.clear();
    }

    /// Forget what is gone, or in someone's hands.
    pub fn prune(&mut self, engine: &GameEngine) {
        if engine.player().is_some() {
            *self = Self::default();
        }
        self.ids.retain(|&id| engine.item_at(id).is_some());
        let lies = |id| engine.item_at(id).is_some() || engine.dead(id).is_some();
        self.carrying.retain(|&id| lies(id));
    }

    /// What the badge says while the next click is for carrying.
    pub fn badge(&self, engine: &GameEngine) -> Option<String> {
        let what = match &self.carrying[..] {
            [] => return None,
            &[id] => name(engine, id),
            all if all.iter().all(|&id| engine.dead(id).is_some()) => {
                format!("{} bodies", all.len())
            }
            all => format!("{} things", all.len()),
        };
        Some(format!(
            "Carry {what}: click where to  ·  right-click or Esc to stop"
        ))
    }
}

fn name(engine: &GameEngine, id: u64) -> String {
    match engine.item_view(id) {
        Some(item) => item.row.name,
        None => engine.dead(id).map_or(String::new(), |b| b.name),
    }
}

/// Something to do with things.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ItemAct {
    PickUp,
    Use,
    CarryTo,
    LeaveAlone(bool),
    Drop,
    /// Pick none of them any more.
    Clear,
}

/// Something to do, its button's words, and whether it can be done now.
pub(super) type ActButton = (ItemAct, &'static str, bool);

/// A button for each thing to do with `items`, and whether it can be done
/// now.
pub(super) fn acts(engine: &GameEngine, items: &[u64]) -> Vec<ActButton> {
    use ItemAct::*;
    let [id] = *items else {
        let left = items.iter().all(|&id| engine.is_left_alone(id));
        return vec![
            (PickUp, "Pick up all", true),
            (CarryTo, "Carry them to...", true),
            (LeaveAlone(!left), leave(left), true),
            (Clear, "Clear", true),
        ];
    };
    let has = engine.player_has(id);
    let at = engine.item_at(id);
    let near = match engine.player() {
        Some(_) => has || at.is_some_and(|at| engine.sees_inside_at(at)),
        None => true,
    };
    let mut out = Vec::new();
    if at.is_some() {
        out.push((PickUp, "Pick up", near));
    }
    if at.is_some() || has {
        let used = engine.item_use(id).map(|u| match u {
            ItemUse::Eat => "Eat",
            ItemUse::Wear => "Put on",
            ItemUse::Take => "Use",
        });
        out.extend(used.map(|text| (Use, text, near)));
    }
    if at.is_some() {
        if engine.player().is_none() {
            out.push((CarryTo, "Carry it to...", true));
        }
        let left = engine.is_left_alone(id);
        out.push((LeaveAlone(!left), leave(left), true));
    }
    if has {
        out.push((Drop, "Drop", true));
    }
    out
}

fn leave(left: bool) -> &'static str {
    match left {
        true => "Let crew use it",
        false => "Leave alone",
    }
}

/// The buttons as the windows take them.
pub(super) fn buttons(acts: &[ActButton]) -> Vec<ItemButton<'static>> {
    acts.iter().map(|&(_, text, does)| (text, does)).collect()
}

/// Do `act` with `items`. Returns whether that is all there is to do with
/// them, so a window about them closes.
pub(super) fn act(
    act: ItemAct,
    items: &[u64],
    append: bool,
    engine: &mut GameEngine,
    ui: &mut UiState,
) -> bool {
    match act {
        ItemAct::PickUp | ItemAct::Use if engine.player().is_some() => {
            let mut done = true;
            for &id in items {
                if let Err(why) = engine.take_here(id, act == ItemAct::Use) {
                    ui.say(why);
                    done = false;
                }
            }
            done
        }
        ItemAct::PickUp => order(items, ItemOrder::Fetch, append, engine, ui),
        ItemAct::Use => order(items, ItemOrder::Use, append, engine, ui),
        ItemAct::CarryTo => {
            ui.build.stop();
            ui.screens.clear();
            ui.picks.carrying = items.to_vec();
            true
        }
        ItemAct::LeaveAlone(on) => {
            for &id in items {
                engine.leave_alone(id, on);
            }
            ui.say(match on {
                true => "Crew will leave it alone",
                false => "Crew may use it again",
            });
            false
        }
        ItemAct::Drop => {
            for &item in items {
                let count = u16::MAX;
                engine.enqueue(PlayerCommand::Drop { item, count });
            }
            true
        }
        ItemAct::Clear => {
            ui.picks = Picks::default();
            false
        }
    }
}

/// Give the order, and say who took it or why nobody did.
fn order(
    items: &[u64],
    what: ItemOrder,
    append: bool,
    engine: &mut GameEngine,
    ui: &mut UiState,
) -> bool {
    let selected = ui.selection.people(engine);
    let went = engine.order_items(&selected, items, what, append);
    let mut who = match went {
        Ok(who) => who,
        Err(why) => {
            ui.say(why);
            return false;
        }
    };
    who.sort_unstable();
    who.dedup();
    let does = match what {
        ItemOrder::Fetch => "fetches",
        ItemOrder::Use => "goes to use",
        ItemOrder::CarryTo(_) => "carries",
    };
    let things = match *items {
        [id] => name(engine, id),
        _ => format!("{} things", items.len()),
    };
    ui.say(match who[..] {
        [one] => format!("{} {does} {things}", engine.person_name(one)),
        _ => format!("{} people see to {things}", who.len()),
    });
    ui.picks.ids.retain(|id| !items.contains(id));
    true
}

/// A click on tile `at` while something is to be carried: there it goes.
pub(super) fn carry_to(
    at: Option<Position>,
    append: bool,
    engine: &mut GameEngine,
    ui: &mut UiState,
) {
    let Some(at) = at.filter(|&at| engine.can_carry_to(at)) else {
        ui.say("Nothing can be put down there");
        return;
    };
    let items = std::mem::take(&mut ui.picks.carrying);
    let (dead, items): (Vec<u64>, Vec<u64>) =
        items.into_iter().partition(|&id| engine.dead(id).is_some());
    if !dead.is_empty() {
        let selected = ui.selection.people(engine);
        let deed = Deed::Move(at);
        ui.say(give_bodies(
            engine,
            &selected,
            &dead,
            deed,
            append,
            "Move the body",
        ));
    }
    if items.is_empty() {
        return;
    }
    if !order(&items, ItemOrder::CarryTo(at), append, engine, ui) {
        ui.picks.carrying = items;
    }
}

/// The bar's words and its buttons, while anything is picked.
fn bar(engine: &GameEngine, ui: &UiState) -> Option<(String, Vec<ActButton>)> {
    let ids = ui.picks.ids();
    let hidden = ui.picks.is_carrying() || ui.screens.any_open();
    if ids.is_empty() || hidden || engine.player().is_some() {
        return None;
    }
    let mut acts = acts(engine, ids);
    let title = match *ids {
        [id] => {
            acts.push((ItemAct::Clear, "Clear", true));
            name(engine, id)
        }
        _ => format!("{} things", ids.len()),
    };
    Some((title, acts))
}

/// The pixel row the bar stands on: over the log's one line.
fn bottom(engine: &GameEngine, backend: &RenderBackend, ui: &UiState) -> u32 {
    let low = super::rts_bar::top(engine, backend, ui).unwrap_or(backend.height());
    low.saturating_sub(LOG_LINE)
}

pub(super) fn elements(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    let Some((title, acts)) = bar(engine, ui) else {
        return Vec::new();
    };
    let cursor = handler.cursor.map(|(x, y)| {
        let (x, y) = window_to_fb(handler, backend, x as i32, y as i32);
        (x as i32, y as i32)
    });
    let low = bottom(engine, backend, ui);
    pick_bar_elements(&title, &buttons(&acts), backend.width(), low, cursor)
}

fn hit(
    (x, y): (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> Option<(ItemHit, Vec<ActButton>)> {
    let (title, acts) = bar(engine, ui)?;
    let low = bottom(engine, backend, ui);
    let at = (x as i32, y as i32);
    let hit = pick_bar_hit(&title, &buttons(&acts), backend.width(), low, at);
    (hit != ItemHit::Outside).then_some((hit, acts))
}

/// Whether framebuffer pixel `fb` is on the bar.
pub(super) fn covers(
    fb: (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> bool {
    hit(fb, engine, backend, ui).is_some()
}

/// Take `input` if it is a click on the bar.
pub(super) fn click(
    input: StarstrataInput,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    handler: &WinitInputHandler,
    ui: &mut UiState,
) -> bool {
    use StarstrataInput as I;
    let (I::MouseLeft { x, y } | I::MouseRight { x, y }) = input else {
        return false;
    };
    let fb = window_to_fb(handler, backend, x, y);
    let Some((hit, acts)) = hit(fb, engine, backend, ui) else {
        return false;
    };
    if let (ItemHit::Button(n), I::MouseLeft { .. }) = (hit, input) {
        let items = ui.picks.ids().to_vec();
        act(acts[n].0, &items, handler.modifiers.shift_key(), engine, ui);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_picks_and_unpicks_and_esc_puts_away_in_turn() {
        let mut p = Picks::default();
        p.toggle(3);
        p.toggle(5);
        p.toggle(3);
        assert_eq!(p.ids(), [5]);
        p.carrying = vec![5];
        p.put_away();
        assert!(!p.is_carrying() && p.any(), "still picked");
        p.put_away();
        assert!(!p.any());
    }

    #[test]
    fn what_was_picked_is_carried_where_the_next_click_is() {
        let mut engine = GameEngine::new_demo_scene();
        let me = engine.player_position().unwrap();
        engine.release_player();
        let mut ui = UiState::default();
        for _ in 0..2 {
            let item = engine.defs().new_item(1, 1);
            let item = engine.spawn_with_id((me, item));
            ui.picks.toggle(engine.persist_id(item).unwrap());
        }
        let items = ui.picks.ids().to_vec();
        assert!(act(ItemAct::CarryTo, &items, false, &mut engine, &mut ui));
        assert!(ui
            .picks
            .badge(&engine)
            .unwrap()
            .starts_with("Carry 2 things"));
        carry_to(None, false, &mut engine, &mut ui);
        assert!(ui.picks.is_carrying(), "no place for it");
        let there = me.with_xy(me.x + 1, me.y);
        assert!(engine.can_carry_to(there));
        carry_to(Some(there), false, &mut engine, &mut ui);
        assert!(!ui.picks.any());
    }
}
