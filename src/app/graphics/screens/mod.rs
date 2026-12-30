//! The open screens as one stack, topmost last. Every screen (the keyboard
//! menus, the right-click menu, the look window, the escape menu) is a
//! [`Screen`]: what it draws, its selected row, its input, and how it
//! treats held keys and the game clock. Adding a screen means implementing
//! [`Screen`] for it and pushing it; nothing else lists the screens.
//!
//! The inventory is not on the stack: it is an always-there panel
//! (`inventory_panel/`) that borrows its screen's [`Screen`] impl.
//!
//! Input goes to the top screen only. Screens open from the game (nothing
//! open) or from another screen's choice (the right-click menu closing into
//! the look window or the build screen), so in practice one is open at a
//! time; the stack keeps any order that layering needs later.

mod fabricator;
mod inventory;
mod item;
mod keyboard;
mod machine;
mod materials;
mod mouse;
mod orders;
mod ship;
mod tile;
mod trade;
mod under_floor;
mod wall_screen;
mod words;

use starstrata::game::blueprint::designate::Plan;
use starstrata::game::GameEngine;
use starstrata::render::graphics::ui_draw::MenuHit;
use starstrata::render::ui::UiElement;
use starstrata::render::{RenderBackend, StarstrataInput};

use super::glue::menu_hit;
use super::state::UiState;
use crate::app::winit_input::WinitInputHandler;

pub(super) use fabricator::{FabricatorScreen, LastMade};
pub(super) use item::ItemScreen;
pub(super) use machine::MachineScreen;
pub(super) use materials::{LastBuilt, MaterialScreen, Purpose};
pub(super) use orders::{give_bodies, NO_WAY};
pub(super) use ship::ShipScreen;
pub(super) use tile::TileScreen;
pub(super) use trade::TradeScreen;
pub(super) use under_floor::UnderFloorScreen;
pub(super) use wall_screen::WallScreen;
pub(super) use words::WordsScreen;

/// What a screen's input did to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    /// It stays open.
    Stay,
    /// It closes.
    Close,
    /// The game quits (Exit in the escape menu).
    Quit,
}

/// What a screen's input can reach: the game, the window and everything
/// else the window keeps. The screen itself is off the stack meanwhile,
/// so it may open other screens or clear the stack (a load).
pub(super) struct Cx<'a> {
    pub engine: &'a mut GameEngine,
    pub backend: &'a mut RenderBackend,
    pub handler: &'a mut WinitInputHandler,
    pub ui: &'a mut UiState,
}

/// One open screen.
pub(super) trait Screen {
    /// What it draws, in order; the last element is its menu on top (an
    /// open quantity prompt over its list), the one the mouse acts on.
    fn elements(&self, engine: &GameEngine, backend: &mut RenderBackend) -> Vec<UiElement>;

    /// Drawn beneath the world's other UI (the right-click menu's outline
    /// of its tile).
    fn underlay(&self) -> Option<UiElement> {
        None
    }

    /// What it would build, shown in the world under it.
    fn plans(&self, _engine: &GameEngine) -> Vec<Plan> {
        Vec::new()
    }

    /// Whether its lines name things of the game, to be coloured as what
    /// they are.
    fn names_things(&self) -> bool {
        true
    }

    /// Whether it is about what the person stands before, so that they are
    /// to be seen beside it.
    fn beside_them(&self) -> bool {
        false
    }

    /// The selected row of its top menu; `None` with nothing to select.
    fn selected(&mut self) -> Option<&mut usize>;

    /// Act on `input`, a click at framebuffer `click` if it is one.
    fn handle(&mut self, input: StarstrataInput, click: Option<(f32, f32)>, cx: &mut Cx)
        -> Outcome;

    /// Where framebuffer pixel `at` lands on it: on its top menu, unless
    /// it lays itself out.
    fn hit(&self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) -> MenuHit {
        match self.elements(engine, backend).pop() {
            Some(element) => menu_hit(backend, &element, at.0, at.1),
            None => MenuHit::Outside,
        }
    }

    /// Whether held WASD (walk or pan) is swallowed while it is open.
    fn blocks_held_movement(&self) -> bool {
        true
    }

    /// Whether held `=`/`-` (zoom) is swallowed while it is open.
    fn blocks_held_zoom(&self) -> bool {
        false
    }

    /// Whether closing it lets go of held movement keys, so a key held
    /// through the menu doesn't walk the player once it closes.
    fn releases_held_on_close(&self) -> bool {
        false
    }

    /// Whether the game clock stops while it is open.
    fn pauses_game(&self) -> bool {
        false
    }

    /// The mouse moved to framebuffer pixel `at` (hover); the screens
    /// that track it (the inventory) override this. Menus' rows follow the
    /// mouse through [`Screen::selected`] instead.
    fn point(&mut self, _at: (f32, f32), _engine: &GameEngine, _backend: &mut RenderBackend) {}

    /// The mouse moved to framebuffer pixel `at` with its left or middle
    /// button down.
    fn drag(&mut self, at: (f32, f32), engine: &GameEngine, backend: &mut RenderBackend) {
        self.point(at, engine, backend);
    }

    /// Whether the wheel does something of its own here ([`Screen::wheel`])
    /// instead of moving the selection.
    fn takes_wheel(&self) -> bool {
        false
    }

    /// The wheel turned by `notches` (up is above 0) with the mouse at `at`.
    fn wheel(
        &mut self,
        _notches: i32,
        _at: (f32, f32),
        _engine: &GameEngine,
        _backend: &mut RenderBackend,
    ) {
    }

    /// Whether something on it is moving, so that it is drawn again.
    fn animating(&self) -> bool {
        false
    }

    /// Whether it takes typed text (key presses become characters).
    fn wants_text(&self) -> bool {
        false
    }

    /// Whether A and D do nothing while it is open, so that only the arrow
    /// keys go left and right.
    fn arrows_only(&self) -> bool {
        false
    }

    /// Whether it no longer applies to the game and should close on its own
    /// (no items left to pick up, no longer at the helm).
    fn stale(&self, _engine: &GameEngine) -> bool {
        false
    }

    /// Whether it is the death screen (the game is over beneath it).
    fn game_over(&self) -> bool {
        false
    }
}

/// The open screens, topmost last.
#[derive(Default)]
pub(super) struct Screens(Vec<Box<dyn Screen>>);

impl Screens {
    /// Open `screen` on top.
    pub fn push(&mut self, screen: impl Screen + 'static) {
        self.0.push(Box::new(screen));
    }

    /// Open `screen` on top, if there is one.
    pub fn open(&mut self, screen: Option<impl Screen + 'static>) {
        if let Some(screen) = screen {
            self.push(screen);
        }
    }

    /// Close every screen.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Whether any screen is open (keys then go to it, not the game).
    pub fn any_open(&self) -> bool {
        !self.0.is_empty()
    }

    /// Every open screen, bottom first: the drawing order.
    pub fn iter(&self) -> impl Iterator<Item = &dyn Screen> {
        self.0.iter().map(|s| s.as_ref())
    }

    /// The topmost screen.
    pub fn top(&self) -> Option<&dyn Screen> {
        self.0.last().map(|s| s.as_ref())
    }

    /// The topmost screen, to change.
    pub fn top_mut(&mut self) -> Option<&mut (dyn Screen + 'static)> {
        self.0.last_mut().map(|s| s.as_mut())
    }

    /// Whether any open screen swallows held WASD.
    pub fn blocks_held_movement(&self) -> bool {
        self.0.iter().any(|s| s.blocks_held_movement())
    }

    /// Whether any open screen swallows held zoom keys.
    pub fn blocks_held_zoom(&self) -> bool {
        self.0.iter().any(|s| s.blocks_held_zoom())
    }

    /// Whether the death screen is open.
    pub fn game_over_open(&self) -> bool {
        self.0.iter().any(|s| s.game_over())
    }

    /// Whether any open screen stops the game clock.
    pub fn pauses_game(&self) -> bool {
        self.0.iter().any(|s| s.pauses_game())
    }

    /// Whether the top screen takes typed text.
    pub fn wants_text(&self) -> bool {
        self.top().is_some_and(|s| s.wants_text())
    }

    /// Whether A and D do nothing in the top screen.
    pub fn arrows_only(&self) -> bool {
        self.top().is_some_and(|s| s.arrows_only())
    }

    /// Close every screen that no longer applies to the game.
    pub fn close_stale(&mut self, engine: &GameEngine, handler: &mut WinitInputHandler) {
        self.0.retain(|s| {
            let stale = s.stale(engine);
            if stale && s.releases_held_on_close() {
                handler.release_held_movement();
            }
            !stale
        });
    }
}

/// Send `input` (a click at framebuffer `click`, if one) to the top screen.
/// The screen is taken off the stack while it acts, and put back where it
/// was unless it closed. Returns `true` to quit.
pub(super) fn handle_top(input: StarstrataInput, click: Option<(f32, f32)>, cx: &mut Cx) -> bool {
    let Some(mut screen) = cx.ui.screens.0.pop() else {
        return false;
    };
    let depth = cx.ui.screens.0.len();
    match screen.handle(input, click, cx) {
        Outcome::Stay => {
            // Screens it opened stay above it; a stack it cleared stays
            // cleared beneath it.
            let at = depth.min(cx.ui.screens.0.len());
            cx.ui.screens.0.insert(at, screen);
            false
        }
        Outcome::Close => {
            if screen.releases_held_on_close() {
                cx.handler.release_held_movement();
            }
            false
        }
        Outcome::Quit => true,
    }
}

/// `input` as a keyboard menu takes it: a click becomes the key it stands
/// for. On a row it selects the row and confirms (Enter); on the close
/// button or outside the menu it closes it, or cancels an open prompt
/// (Esc). `None` when the click gives no key (on the title, or turning the
/// page of a long menu).
pub(super) fn as_key(
    screen: &mut dyn Screen,
    input: StarstrataInput,
    click: Option<(f32, f32)>,
    cx: &mut Cx,
) -> Option<StarstrataInput> {
    let Some(at) = click else {
        return Some(input);
    };
    match screen.hit(at, cx.engine, cx.backend) {
        MenuHit::Outside | MenuHit::Close => Some(StarstrataInput::Back),
        MenuHit::Panel => None,
        MenuHit::Page(row) => {
            if let Some(selected) = screen.selected() {
                *selected = row;
            }
            None
        }
        MenuHit::Row(row) => {
            if let Some(selected) = screen.selected() {
                *selected = row;
            }
            Some(StarstrataInput::Confirm)
        }
    }
}

#[cfg(test)]
mod tests;
