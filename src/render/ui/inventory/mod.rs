//! The inventory screen (key I): a paperdoll of every slot on the left, a
//! pane per open container on the right, and the carried-mass bar
//! (`docs/design/inventory-equipment.md`, decision 11). Mouse and keyboard
//! both drive it; the terminal shows it as text.
//!
//! - `view.rs`: what it shows, read from the engine ([`InventoryView`]).
//! - `layout.rs`, `paperdoll.rs`, `panes.rs`: where things are, and what a
//!   pixel lands on.
//! - `actions.rs`: what a click does; `item_menu.rs`: the right-click menu.
//! - `cursor.rs`: keyboard movement.
//! - `elements.rs`, `mass_bar.rs`: drawing; `text.rs`: the terminal's text.
//! - `refusal_text.rs`: a refused move in words.
//! - `tab.rs`: the window's always-there tab that opens and collapses it.
//!
//! The screen never changes the world: every action is a queued
//! `PlayerCommand` the caller enqueues (AGENTS.md Rule #3).

mod actions;
mod ammo;
mod cursor;
mod elements;
mod item_menu;
mod layout;
mod mass_bar;
mod medicine;
mod panes;
pub mod paperdoll;
mod refusal_text;
mod tab;
mod text;
mod view;

pub use actions::{item_at, left_click, move_all, place_for, Act, EngineRules, Rules};
pub use item_menu::{ItemChoice, ItemMenu, ItemRow};
pub use layout::{clamp_origin, Layout};
pub use mass_bar::{mass_line, slowdown_line};
pub use medicine::{summary, units, MedicineInfo};
pub use panes::PaneLayout;
pub use refusal_text::refusal_text;
pub use tab::{tab_elements, tab_rect};
pub(crate) use tab::{TAB_GAP_X, TAB_H, TAB_W};
pub use view::{kilo, InventoryView, ItemInfo, OpenPanes, Pane, SlotBox};

use crate::game::equipment::EquipSlot;
use crate::game::world::PlayerCommand;
use crate::render::input::{FreeKey, StarstrataInput};
use crate::render::ui::{PromptEffect, QuantityPrompt};

/// A place on the screen the cursor or the mouse can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// A paperdoll slot.
    Slot(EquipSlot),
    /// A pane: a row of it, or its header (`None`).
    Pane {
        /// The container's `PersistId`.
        container: u64,
        /// The row, or `None` for the header.
        row: Option<usize>,
    },
}

/// A small window over the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Popup {
    /// The item menu.
    Menu(ItemMenu),
    /// How many of `item` to drop.
    Prompt {
        /// The item's `PersistId`.
        item: u64,
        /// The prompt.
        prompt: QuantityPrompt,
    },
}

/// Where a click landed on the open popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupHit {
    /// Off it (closes it).
    Outside,
    /// On it but on no row.
    Panel,
    /// On row `n`.
    Row(usize),
}

/// One input to the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvInput {
    /// A key.
    Key(StarstrataInput),
    /// A click at framebuffer pixel `at` with no popup open.
    Click {
        /// Where.
        at: (i32, i32),
        /// Right button (the item menu), else left.
        right: bool,
    },
    /// A click on the open popup.
    Popup(PopupHit),
}

/// What the caller does after an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvEffect {
    /// Nothing.
    None,
    /// Close the screen.
    Close,
    /// Queue this command (the screen stays open).
    Enqueue(PlayerCommand),
    /// Show the player's own health analyzer readout.
    ScanSelf,
    /// Open the window about this item.
    Describe(u64),
}

/// What an input reads: the view, the rules and the window size.
pub struct InvCx<'a> {
    /// What the screen shows now (built with the screen's [`OpenPanes`]).
    pub view: &'a InventoryView,
    /// The rules, to predict refusals.
    pub rules: &'a dyn Rules,
    /// Framebuffer size.
    pub win: (u32, u32),
    /// The body part treatment is aimed at (the doll's target zone).
    pub target: crate::game::medical::BodyPart,
}

/// The inventory screen's state between frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryScreen {
    /// The keyboard cursor.
    pub cursor: Spot,
    /// Which containers have panes.
    pub open: OpenPanes,
    /// The open item menu or prompt.
    pub popup: Option<Popup>,
    /// What the mouse is over.
    pub hover: Option<Spot>,
    /// Why the last action was refused, until the next one.
    pub refusal: Option<String>,
    /// Where the window's panel was dragged to (its top-left corner);
    /// `None` keeps it at its default spot above the tab.
    pub origin: Option<(i32, i32)>,
}

impl Default for InventoryScreen {
    fn default() -> Self {
        Self::new()
    }
}

/// Arrows and number keys as the screen reads them (the terminal sends
/// turns for arrows and drops for digits).
fn normalize(input: StarstrataInput) -> StarstrataInput {
    use StarstrataInput as I;
    match input {
        I::FaceUp => I::Up,
        I::FaceDown => I::Down,
        I::FaceLeft => I::Left,
        I::FaceRight => I::Right,
        I::Drop(n) => I::SlotKey(n),
        other => other,
    }
}

/// The step an arrow makes.
fn direction(input: StarstrataInput) -> Option<(i8, i8)> {
    match input {
        StarstrataInput::Up => Some((0, -1)),
        StarstrataInput::Down => Some((0, 1)),
        StarstrataInput::Left => Some((-1, 0)),
        StarstrataInput::Right => Some((1, 0)),
        _ => None,
    }
}

impl InventoryScreen {
    /// A fresh screen, the cursor on the left hand.
    pub fn new() -> Self {
        Self {
            cursor: Spot::Slot(EquipSlot::LeftHand),
            open: OpenPanes::default(),
            popup: None,
            hover: None,
            refusal: None,
            origin: None,
        }
    }

    /// Where everything is for `view` in a `win` sized window, at the
    /// panel's dragged spot or its default one.
    pub fn layout(&self, view: &InventoryView, win: (u32, u32)) -> Layout {
        match self.origin {
            Some(origin) => Layout::at(view, win, origin),
            None => Layout::new(view, win),
        }
    }

    /// Act on `input`.
    pub fn handle(&mut self, input: InvInput, cx: &InvCx) -> InvEffect {
        self.cursor = cursor::keep(cx.view, self.cursor);
        match input {
            InvInput::Key(key) => self.key(normalize(key), cx),
            InvInput::Popup(hit) => self.popup_click(hit, cx),
            InvInput::Click { at, right } => self.click(at, right, cx),
        }
    }

    /// The mouse moved to framebuffer pixel `at`.
    pub fn point(&mut self, at: (i32, i32), cx: &InvCx) {
        self.hover = self.layout(cx.view, cx.win).spot_at(at.0, at.1);
    }

    fn click(&mut self, (x, y): (i32, i32), right: bool, cx: &InvCx) -> InvEffect {
        self.popup = None;
        let layout = self.layout(cx.view, cx.win);
        if layout.collapse.contains(x, y) {
            return InvEffect::Close;
        }
        let Some(spot) = layout.spot_at(x, y) else {
            // Off the screen's panel closes it, as other menus do.
            return if layout.panel.contains(x, y) {
                InvEffect::None
            } else {
                InvEffect::Close
            };
        };
        self.cursor = spot;
        if right {
            self.open_menu(spot, (x, y), cx);
            InvEffect::None
        } else {
            self.act(left_click(cx.view, spot, cx.rules), cx)
        }
    }

    fn key(&mut self, key: StarstrataInput, cx: &InvCx) -> InvEffect {
        use StarstrataInput as I;
        match (key, &mut self.popup) {
            (I::ToggleInventory, _) => InvEffect::Close,
            (I::SwapHands, _) => InvEffect::Enqueue(PlayerCommand::SwapHands),
            (I::Free(FreeKey::Another), None) => match cx.view.held() {
                Some(held) => InvEffect::Enqueue(PlayerCommand::Drop {
                    item: held.id,
                    count: u16::MAX,
                }),
                None => InvEffect::None,
            },
            (I::Wield, _) => InvEffect::Enqueue(PlayerCommand::Wield),
            (I::Reload, _) => InvEffect::Enqueue(PlayerCommand::Reload),
            (I::Back | I::ItemMenu, Some(Popup::Menu(_))) => {
                self.popup = None;
                InvEffect::None
            }
            (_, Some(Popup::Menu(menu))) => match key {
                I::Up | I::Down => {
                    menu.menu.handle(key);
                    InvEffect::None
                }
                I::Confirm => self.choose(cx),
                _ => InvEffect::None,
            },
            (_, Some(Popup::Prompt { .. })) => self.prompt_key(key),
            (I::Back, None) => InvEffect::Close,
            (I::Confirm, None) => self.act(left_click(cx.view, self.cursor, cx.rules), cx),
            (I::ItemMenu, None) => {
                let layout = self.layout(cx.view, cx.win);
                let at = layout
                    .rect_of(self.cursor)
                    .map_or((0, 0), |r| (r.x + 16, r.bottom()));
                self.open_menu(self.cursor, at, cx);
                InvEffect::None
            }
            (I::SlotKey(n), None) => {
                if let Some(spot) = cursor::row_n(cx.view, self.cursor, usize::from(n)) {
                    self.cursor = spot;
                }
                InvEffect::None
            }
            (_, None) => {
                if let Some(dir) = direction(key) {
                    self.cursor = cursor::step(cx.view, self.cursor, dir);
                }
                InvEffect::None
            }
        }
    }

    fn prompt_key(&mut self, key: StarstrataInput) -> InvEffect {
        let Some(Popup::Prompt { item, prompt }) = &mut self.popup else {
            return InvEffect::None;
        };
        let item = *item;
        match prompt.handle(key) {
            PromptEffect::None => InvEffect::None,
            PromptEffect::Cancel => {
                self.popup = None;
                InvEffect::None
            }
            PromptEffect::Confirm(count) => {
                self.popup = None;
                InvEffect::Enqueue(PlayerCommand::Drop { item, count })
            }
        }
    }

    fn popup_click(&mut self, hit: PopupHit, cx: &InvCx) -> InvEffect {
        match (hit, &mut self.popup) {
            (_, None) | (PopupHit::Panel, _) => InvEffect::None,
            (PopupHit::Outside, _) => {
                self.popup = None;
                InvEffect::None
            }
            (PopupHit::Row(row), Some(Popup::Menu(menu))) => {
                menu.menu.selected = row.min(menu.rows.len().saturating_sub(1));
                self.choose(cx)
            }
            (PopupHit::Row(row), Some(Popup::Prompt { prompt, .. })) => {
                prompt.selected = row;
                self.prompt_key(StarstrataInput::Confirm)
            }
        }
    }

    /// Open the item menu for what is on `spot`, at `at`.
    fn open_menu(&mut self, spot: Spot, at: (i32, i32), cx: &InvCx) {
        self.refusal = None;
        self.popup = item_at(cx.view, spot)
            .and_then(|item| ItemMenu::new(cx.view, item, at, cx.rules))
            .map(Popup::Menu);
    }

    /// Pick the item menu's selected row.
    fn choose(&mut self, cx: &InvCx) -> InvEffect {
        let Some(Popup::Menu(menu)) = self.popup.take() else {
            return InvEffect::None;
        };
        let Some(row) = menu.rows.get(menu.menu.selected) else {
            return InvEffect::None;
        };
        let item = menu.item;
        if let Some(refusal) = row.refused {
            return self.act(Act::Refused(refusal), cx);
        }
        match row.choice {
            ItemChoice::Move(to) => self.act(move_all(cx.rules, item, to), cx),
            ItemChoice::Drop => self.act(
                Act::Enqueue(PlayerCommand::Drop {
                    item,
                    count: u16::MAX,
                }),
                cx,
            ),
            ItemChoice::DropSome => {
                let info = cx.view.item(item);
                let (name, count) = info.map_or((String::new(), 1), |i| (i.name.clone(), i.count));
                let prompt = QuantityPrompt::new(format!("Drop how many {name}?"), count);
                self.popup = Some(Popup::Prompt { item, prompt });
                InvEffect::None
            }
            ItemChoice::Open => {
                self.set_open(cx.view, item, true);
                InvEffect::None
            }
            ItemChoice::Close => {
                self.set_open(cx.view, item, false);
                InvEffect::None
            }
            ItemChoice::SwapHands => self.act(Act::Enqueue(PlayerCommand::SwapHands), cx),
            ItemChoice::Treat => self.act(
                Act::Enqueue(PlayerCommand::Treat {
                    item,
                    part: cx.target,
                    patient: None,
                }),
                cx,
            ),
            ItemChoice::Load { ammo, into } => {
                self.act(Act::Enqueue(PlayerCommand::LoadAmmo { ammo, into }), cx)
            }
            ItemChoice::Wield => self.act(Act::Enqueue(PlayerCommand::Wield), cx),
            ItemChoice::Unload => self.act(Act::Enqueue(PlayerCommand::Unload { item }), cx),
            ItemChoice::ScanSelf => InvEffect::ScanSelf,
            ItemChoice::Describe => InvEffect::Describe(item),
            ItemChoice::Transfer { from, to } => self.act(
                Act::Enqueue(PlayerCommand::TransferReagents { from, to }),
                cx,
            ),
        }
    }

    /// Open or close `container`'s pane. Worn containers are open unless
    /// closed; others only once opened.
    fn set_open(&mut self, view: &InventoryView, container: u64, open: bool) {
        let worn = view
            .slots
            .iter()
            .any(|s| !s.slot.is_hand() && s.item.as_ref().is_some_and(|i| i.id == container));
        self.open.opened.retain(|&id| id != container);
        self.open.closed.retain(|&id| id != container);
        match (open, worn) {
            (true, false) => self.open.opened.push(container),
            (false, true) => self.open.closed.push(container),
            _ => {}
        }
    }

    /// Carry out `act`: a command to queue, or a refusal to show.
    fn act(&mut self, act: Act, cx: &InvCx) -> InvEffect {
        match act {
            Act::None => InvEffect::None,
            Act::Enqueue(command) => {
                self.refusal = None;
                InvEffect::Enqueue(command)
            }
            Act::Refused(refusal) => {
                let name = |slot: EquipSlot| cx.view.slot(slot).name.clone();
                self.refusal = Some(refusal_text(refusal, name));
                InvEffect::None
            }
        }
    }

    /// The info line: what the mouse is over (else the cursor).
    pub fn info_line(&self, view: &InventoryView) -> String {
        let spot = self.hover.unwrap_or(self.cursor);
        if let Some(info) = item_at(view, spot).and_then(|id| view.item(id)) {
            return info.info_line();
        }
        match spot {
            Spot::Slot(slot) => {
                let b = view.slot(slot);
                match b.needs {
                    Some(needs) => format!("{}: needs {}", b.name, view.slot(needs).name),
                    None => format!("{}: empty", b.name),
                }
            }
            Spot::Pane { container, .. } => {
                view.pane(container).map_or(String::new(), |p| p.header())
            }
        }
    }
}

#[cfg(test)]
mod tests;
