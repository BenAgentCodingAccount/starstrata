//! The mouse on open menus: which menu is on top and what the pointer is
//! on, a click as the key it stands for, and the selection following the
//! pointer (hover).

use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::snapshot::inventory_rows;
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::{fit_on_screen, menu_hit, window_to_fb};
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

/// The topmost open menu as drawn, if any: the escape menu (it opens
/// alone), else the right-click menu, else the
/// look window, else the keyboard screen's last element (an open quantity
/// prompt draws over its screen).
pub(super) fn top_menu(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    ui: &UiState,
) -> Option<UiElement> {
    let (w, h) = (backend.width(), backend.height());
    let screens = &ui.screens;
    let element = if let Some(menu) = &screens.escape {
        menu.element(w, h)
    } else if let Some(menu) = &screens.context {
        menu.element()
    } else if let Some(screen) = &screens.look {
        screen.element(w, h)
    } else if let Some(screen) = &screens.pickup {
        screen.elements(&engine.ground_items(), w, h).pop()?
    } else if let Some(screen) = &screens.inventory {
        screen.elements(&inventory_rows(engine), w, h).pop()?
    } else if let Some(screen) = &screens.build {
        screen.elements(w, h).pop()?
    } else if let Some(screen) = &screens.helm {
        screen.elements(w, h).pop()?
    } else {
        return None;
    };
    Some(fit_on_screen(backend, element))
}

/// The selected row of the topmost open menu (the same menu as
/// [`top_menu`]); `None` for the look window, which has no selection.
pub(super) fn top_selection(ui: &mut UiState) -> Option<&mut usize> {
    let screens = &mut ui.screens;
    if let Some(menu) = &mut screens.escape {
        return Some(&mut menu.menu.selected);
    }
    if let Some(menu) = &mut screens.context {
        return Some(&mut menu.menu.selected);
    }
    if screens.look.is_some() {
        return None;
    }
    if let Some(screen) = &mut screens.pickup {
        return Some(match &mut screen.prompt {
            Some((_, prompt)) => &mut prompt.selected,
            None => &mut screen.menu.selected,
        });
    }
    if let Some(screen) = &mut screens.inventory {
        return Some(match &mut screen.prompt {
            Some((_, prompt)) => &mut prompt.selected,
            None => &mut screen.menu.selected,
        });
    }
    if let Some(screen) = &mut screens.build {
        return Some(&mut screen.menu.selected);
    }
    screens
        .helm
        .as_mut()
        .map(|screen| &mut screen.menu.selected)
}

/// Where framebuffer pixel `(fx, fy)` lands on the topmost open menu.
pub(super) fn hit_top_menu(
    fx: f32,
    fy: f32,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    ui: &UiState,
) -> MenuHit {
    match top_menu(engine, backend, ui) {
        Some(element) => menu_hit(backend, &element, fx, fy),
        None => MenuHit::Outside,
    }
}

/// A click on a keyboard menu, as the key it stands for: on a row it
/// selects the row and confirms (Enter); on the close button or outside
/// the menu it closes it, or cancels an open prompt (Esc). `None` when the
/// click does nothing (on the title).
pub(super) fn click_as_key(
    fx: f32,
    fy: f32,
    engine: &GameEngine,
    backend: &mut RenderBackend,
    ui: &mut UiState,
) -> Option<StarstrataInput> {
    match hit_top_menu(fx, fy, engine, backend, ui) {
        MenuHit::Outside | MenuHit::Close => Some(StarstrataInput::Back),
        MenuHit::Panel => None,
        MenuHit::Row(row) => {
            if let Some(selected) = top_selection(ui) {
                *selected = row;
            }
            Some(StarstrataInput::Confirm)
        }
    }
}

/// While a menu is open, select the row under the pointer when it moved.
pub(super) fn hover(
    engine: &GameEngine,
    backend: &mut RenderBackend,
    handler: &mut WinitInputHandler,
    ui: &mut UiState,
) {
    if !std::mem::take(&mut handler.cursor_moved) || !ui.screens.any_open() {
        return;
    }
    let Some((x, y)) = handler.cursor else {
        return;
    };
    let (fx, fy) = window_to_fb(handler, backend, x as i32, y as i32);
    if let MenuHit::Row(row) = hit_top_menu(fx, fy, engine, backend, ui) {
        if let Some(selected) = top_selection(ui) {
            *selected = row;
        }
    }
}
