//! The resource readout and its menu in the window
//! ([`starstrata::render::ui::readout_elements`]): what is shown now, and
//! what clicks do. It shows in the free camera, and with someone possessed
//! if its menu says so; the F3 text takes its corner while that is on.
//!
//! - The header, R in the free camera, or the bar's Resources button opens
//!   and closes the menu; the header's button collapses the readout.
//! - A category switches between one line and a line a kind.
//! - A kind of item points the view at the nearest stack of it and opens
//!   the window about it.
//! - The mouse on a line shows its breakdown.
//! - Every choice is written to the options file at once, never to a save.

use starstrata::game::view::ResourceCategory;
use starstrata::game::GameEngine;
use starstrata::launcher::options::Options;
use starstrata::render::ui::{
    menu_elements, menu_hit, readout_elements, readout_hit, readout_tooltip, ItemIcons, ReadoutHit,
    ReadoutRow, ResourceMenu, ResourceMenuRow, ResourcePrefs, UiElement,
};
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::{camera, window_to_fb};
use super::pointer::{show, Target};
use super::screens::ItemScreen;
use super::selection::units;
use super::state::UiState;
use super::tick_cache::TickCache;
use crate::app::winit_input::WinitInputHandler;

/// How many ticks the tally is kept before it is counted again.
const COUNT_EVERY: u64 = 10;
/// Space kept free under the readout with someone possessed: their tabs.
const TABS_ROOM: u32 = 50;

/// The panel's state between frames.
#[derive(Debug, Default)]
pub(super) struct ResourcePanel {
    /// What shows; kept in the options file.
    pub prefs: ResourcePrefs,
    pub menu: ResourceMenu,
    pub tally: TickCache<Vec<ResourceCategory>>,
    /// The kinds' pictures, once first shown.
    pub icons: Option<ItemIcons>,
}

impl ResourcePanel {
    /// Open the menu, or close it when open.
    pub fn toggle_menu(&mut self) {
        self.menu.open = !self.menu.open;
    }
}

/// Whether the readout shows now.
fn shown(engine: &GameEngine, ui: &UiState) -> bool {
    let wanted = engine.player().is_none() || ui.resources.prefs.show_possessed;
    wanted && !ui.view.debug_overlay
}

/// Count again when the last count is old, while the readout shows.
pub(super) fn refresh(engine: &GameEngine, backend: &RenderBackend, ui: &mut UiState) {
    if shown(engine, ui) {
        let bottom = bottom(engine, backend, ui);
        ui.resources.menu.fit(bottom);
        let tally = &mut ui.resources.tally;
        tally.refresh(engine.tick_count(), COUNT_EVERY, || engine.resources());
        let icons = &mut ui.resources.icons;
        icons.get_or_insert_with(|| ItemIcons::of(engine.defs()));
    }
}

/// How low the readout may go: down to the free camera's bar, or the
/// possessed person's tabs.
fn bottom(engine: &GameEngine, backend: &RenderBackend, ui: &UiState) -> u32 {
    super::rts_bar::top(engine, backend, ui)
        .map(|top| top.saturating_sub(8))
        .unwrap_or(backend.height().saturating_sub(TABS_ROOM))
}

/// The readout, then its open menu.
pub(super) fn elements(
    engine: &GameEngine,
    backend: &RenderBackend,
    handler: &WinitInputHandler,
    ui: &UiState,
) -> Vec<UiElement> {
    if !shown(engine, ui) {
        return Vec::new();
    }
    let cursor = handler.cursor.filter(|_| !ui.screens.any_open());
    let cursor = cursor.map(|(x, y)| {
        let (fx, fy) = window_to_fb(handler, backend, x as i32, y as i32);
        (fx as i32, fy as i32)
    });
    let ResourcePanel {
        prefs,
        menu,
        tally,
        icons,
    } = &ui.resources;
    let (tally, bottom) = (tally.get(), bottom(engine, backend, ui));
    let none = ItemIcons::default();
    let icons = icons.as_ref().unwrap_or(&none);
    let mut out = readout_elements(tally, prefs, icons, bottom, cursor);
    if menu.open {
        out.extend(menu_elements(tally, prefs, menu, icons, cursor));
    } else {
        // Over the bar, not under it.
        let win = (backend.width(), bottom);
        out.extend(readout_tooltip(tally, prefs, icons, bottom, cursor, win));
    }
    out
}

/// What of the panel is under a pixel.
enum Under {
    Readout(ReadoutHit),
    Menu(ResourceMenuRow),
}

fn under(
    (fx, fy): (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> Option<Under> {
    if !shown(engine, ui) {
        return None;
    }
    let at = (fx as i32, fy as i32);
    let ResourcePanel {
        prefs, menu, tally, ..
    } = &ui.resources;
    let bottom = bottom(engine, backend, ui);
    menu_hit(tally.get(), menu, at)
        .map(Under::Menu)
        .or_else(|| readout_hit(tally.get(), prefs, bottom, at).map(Under::Readout))
}

/// Whether framebuffer pixel `fb` is on the readout or its open menu.
pub(super) fn covers(
    fb: (f32, f32),
    engine: &GameEngine,
    backend: &RenderBackend,
    ui: &UiState,
) -> bool {
    under(fb, engine, backend, ui).is_some()
}

/// Take `input` if it is a click on the readout or its menu (a right click
/// there does nothing). Returns whether it was taken.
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
    let Some(under) = under(fb, engine, backend, ui) else {
        return false;
    };
    if !matches!(input, I::MouseLeft { .. }) {
        return true;
    }
    let before = ui.resources.prefs.clone();
    match under {
        Under::Readout(ReadoutHit::Header) => ui.resources.toggle_menu(),
        Under::Readout(ReadoutHit::Collapse) => {
            let collapsed = &mut ui.resources.prefs.collapsed;
            *collapsed = !*collapsed;
        }
        Under::Readout(ReadoutHit::Row(ReadoutRow::Item(item))) => {
            jump_to(item, engine, backend, ui);
        }
        Under::Readout(ReadoutHit::Row(ReadoutRow::Category(group))) => {
            ui.resources.prefs.toggle_listed(group);
        }
        Under::Readout(ReadoutHit::Row(_)) => {}
        Under::Menu(row) => pick(row, &mut ui.resources),
    }
    if ui.resources.prefs != before {
        if let Err(e) = Options::save_resources(&ui.options_path, &ui.resources.prefs) {
            ui.say(format!("Could not save settings: {e}"));
        }
    }
    true
}

/// A left click on a row of the menu.
fn pick(row: ResourceMenuRow, panel: &mut ResourcePanel) {
    use ResourceMenuRow as R;
    let ResourcePanel { prefs, menu, .. } = panel;
    match row {
        R::Panel => {}
        R::Close => menu.open = false,
        R::Count => prefs.count_owned = !prefs.count_owned,
        R::Possessed => prefs.show_possessed = !prefs.show_possessed,
        R::Check(group) => prefs.toggle_category(group),
        R::Lines(group) => prefs.toggle_listed(group),
        R::Category(group) => {
            menu.expanded = (menu.expanded != Some(group)).then_some(group);
            menu.page = 0;
        }
        R::Item(item) => prefs.cycle_item(item),
        R::Page(pages) => menu.page = (menu.page + 1) % pages.max(1),
    }
}

/// Show the stack of `item` nearest the middle of the view, of those the
/// readout counts ([`show`]); with nobody possessed, say what it is too.
pub(super) fn jump_to(
    item: u16,
    engine: &mut GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) {
    let (x, y) = camera(backend).map_or((0.0, 0.0), |cam| cam.position());
    let owned = ui.resources.prefs.count_owned;
    match engine.nearest_resource(item, owned, (units(x), units(y))) {
        Some((_, id)) => {
            if !show(Target::Item(id), engine, backend, ui) || engine.player().is_some() {
                return;
            }
            let who = ui.selection.ids().first().copied();
            ui.screens
                .open(ItemScreen::open(engine, id, who).map(ItemScreen::aside));
        }
        None => ui.say("None left"),
    }
}

#[cfg(test)]
mod tests;
