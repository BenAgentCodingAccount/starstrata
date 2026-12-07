//! Immediate-mode UI framework for the 2D renderer.
//!
//! This module contains the UI data structures and logic that are independent
//! of any graphics backend. It lives outside the `graphics` feature so it can
//! be tested in the default build.
//!
//! The UI is described as plain data each frame (immediate mode). No widget
//! tree is kept between frames.

use crate::render::input::StarstrataInput;

/// Anchor point for positioning UI elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    /// Top-left corner of the element is at (x, y).
    #[default]
    TopLeft,
    /// Center of the element is at (x, y).
    Center,
    /// Bottom-right corner of the element is at (x, y).
    BottomRight,
}

/// A single UI element to be drawn.
///
/// Elements are drawn in the order they appear in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiElement {
    /// A filled rectangle panel with RGBA color.
    Panel {
        x: i32,
        y: u32,
        w: u32,
        h: u32,
        fill: (u8, u8, u8, u8),
    },
    /// A single line of text.
    Text {
        x: i32,
        y: u32,
        size: u32, // Stored as integer pixels * 100 for exact comparison
        color: (u8, u8, u8, u8),
        text: String,
    },
    /// A block of text with a background panel, laid out at draw time.
    ///
    /// The background panel is sized to the content plus 8px padding on all sides.
    TextBlock {
        anchor: Anchor,
        x: i32,
        y: u32,
        lines: Vec<String>,
        size: u32, // Stored as integer pixels * 100 for exact comparison
    },
    /// A selectable menu with a title and rows.
    ///
    /// The menu is laid out at draw time: a background panel sized to the content
    /// plus 8px padding, a title line with a 1px divider, then the rows.
    /// The selected row gets a highlight bar behind it.
    /// Rows whose `dimmed` entry is true are drawn in a dimmed color (e.g. an
    /// unaffordable build row).
    Menu {
        anchor: Anchor,
        x: i32,
        y: u32,
        title: String,
        rows: Vec<String>,
        /// Whether each row is dimmed, parallel to `rows`.
        dimmed: Vec<bool>,
        selected: Option<usize>,
        size: u32, // Stored as integer pixels * 100 for exact comparison
    },
    /// World-space dots for the F4 path debug view.
    ///
    /// Drawn as squares at tile centers, transformed by the camera.
    WorldDots {
        tiles: Vec<(u32, u32)>,
        color: (u8, u8, u8, u8),
    },
    /// An outline around one tile of the view grid (the mouse hover),
    /// transformed by the camera.
    TileOutline {
        x: u32,
        y: u32,
        color: (u8, u8, u8, u8),
    },
}

/// State for a menu being navigated with keyboard input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuState {
    /// Currently selected row index.
    pub selected: usize,
    /// Total number of rows.
    pub len: usize,
}

impl MenuState {
    /// Create a new menu state with the given number of rows.
    pub fn new(len: usize) -> Self {
        Self { selected: 0, len }
    }

    /// Handle a single input, returning the resulting action.
    ///
    /// - Up/Down move the selection and wrap around.
    /// - With `len == 0`, the selection stays at 0 and `Confirm` returns `None`
    ///   (there is no row to activate).
    /// - With `len > 0`, `Confirm` returns `Activate(selected)`.
    /// - `Quit` (Esc/Q) returns `Close`.
    /// - Every other input returns `None` and is **consumed**.
    pub fn handle(&mut self, input: StarstrataInput) -> MenuAction {
        if self.len == 0 {
            match input {
                StarstrataInput::Confirm => MenuAction::None,
                StarstrataInput::Quit => MenuAction::Close,
                _ => MenuAction::None,
            }
        } else {
            match input {
                StarstrataInput::Up => {
                    if self.selected == 0 {
                        self.selected = self.len - 1;
                    } else {
                        self.selected -= 1;
                    }
                    MenuAction::None
                }
                StarstrataInput::Down => {
                    self.selected = (self.selected + 1) % self.len;
                    MenuAction::None
                }
                StarstrataInput::Confirm => MenuAction::Activate(self.selected),
                StarstrataInput::Quit => MenuAction::Close,
                _ => MenuAction::None,
            }
        }
    }
}

/// Action returned by `MenuState::handle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    /// No action taken.
    None,
    /// A row was activated (e.g., Enter pressed).
    Activate(usize),
    /// Menu should close (e.g., Esc pressed).
    Close,
}

/// Effect of handling one input in the inventory screen.
///
/// Returned by [`InventoryScreen::handle`] and applied by the graphics loop in
/// `src/main.rs`: `Close` closes the screen, `Enqueue` queues a player command
/// (the screen stays open after a drop unless the prompt closes it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenEffect {
    /// No action taken.
    None,
    /// Screen should close.
    Close,
    /// Enqueue the given player command (e.g. `PlayerCommand::Drop { slot, count }`).
    Enqueue(crate::game::world::PlayerCommand),
}

/// Result of handling one input in the quantity prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptEffect {
    /// No action taken.
    None,
    /// The user confirmed a quantity.
    Confirm(u16),
    /// The user cancelled the prompt.
    Cancel,
}

/// A quantity prompt for splitting a stack.
///
/// `value` starts at `max`. `Left`/`Right` adjust it (clearing `typed`).
/// Digits replace (first) or append (later) and are clamped to `1..=max`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantityPrompt {
    /// Prompt title shown above the value row.
    pub label: String,
    /// Maximum allowed value (the full stack size).
    pub max: u16,
    /// Currently selected quantity.
    pub value: u16,
    /// Whether at least one digit has been typed.
    typed: bool,
}

impl QuantityPrompt {
    /// Create a new prompt whose value starts at `max`.
    pub fn new(label: impl Into<String>, max: u16) -> Self {
        Self {
            label: label.into(),
            max,
            value: max,
            typed: false,
        }
    }

    /// Handle one input, returning the resulting prompt effect.
    pub fn handle(&mut self, input: StarstrataInput) -> PromptEffect {
        match input {
            StarstrataInput::Left => {
                self.value = self.value.saturating_sub(1).max(1);
                self.typed = false;
                PromptEffect::None
            }
            StarstrataInput::Right => {
                self.value = self.value.saturating_add(1).min(self.max);
                self.typed = false;
                PromptEffect::None
            }
            StarstrataInput::SlotKey(n) => {
                let d = (n + 1) % 10;
                if !self.typed {
                    self.value = d as u16;
                    self.typed = true;
                } else {
                    self.value = self.value.saturating_mul(10).saturating_add(d as u16);
                }
                self.value = self.value.clamp(1, self.max);
                PromptEffect::None
            }
            StarstrataInput::Confirm => PromptEffect::Confirm(self.value),
            StarstrataInput::Quit => PromptEffect::Cancel,
            _ => PromptEffect::None,
        }
    }
}

/// The inventory screen: a menu plus an optional stack-splitting prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryScreen {
    /// The inventory menu and its selection.
    pub menu: MenuState,
    /// An open quantity prompt, if any, together with the slot being split.
    pub prompt: Option<(u8, QuantityPrompt)>,
}

impl InventoryScreen {
    /// Open the inventory screen on `rows`, optionally selecting the row whose
    /// slot is `select_slot` (row 0 otherwise).
    pub fn open(rows: &[crate::render::snapshot::InventoryRow], select_slot: Option<u8>) -> Self {
        let mut menu = MenuState::new(rows.len());
        if let Some(slot) = select_slot {
            if let Some(idx) = rows.iter().position(|row| row.slot == slot) {
                menu.selected = idx;
            }
        }
        Self { menu, prompt: None }
    }

    /// Handle one input, returning the effect to apply.
    ///
    /// While a prompt is open, input goes to the prompt. Otherwise input
    /// navigates the menu or opens/closes the screen and the prompt.
    pub fn handle(
        &mut self,
        input: StarstrataInput,
        rows: &[crate::render::snapshot::InventoryRow],
    ) -> ScreenEffect {
        // Keep the menu length in sync with the current inventory and clamp the
        // selection so it always indexes a real row.
        self.menu.len = rows.len();
        if self.menu.len == 0 {
            self.menu.selected = 0;
        } else if self.menu.selected >= self.menu.len {
            self.menu.selected = self.menu.len - 1;
        }

        // Prompt open: input goes to the prompt.
        if let Some((slot, mut prompt)) = self.prompt.take() {
            match prompt.handle(input) {
                PromptEffect::Confirm(value) => {
                    return ScreenEffect::Enqueue(crate::game::world::PlayerCommand::Drop {
                        slot,
                        count: value,
                    });
                }
                PromptEffect::Cancel => return ScreenEffect::None,
                PromptEffect::None => {
                    self.prompt = Some((slot, prompt));
                    return ScreenEffect::None;
                }
            }
        }

        // Prompt closed.
        match input {
            StarstrataInput::ToggleInventory | StarstrataInput::Quit => ScreenEffect::Close,
            StarstrataInput::Confirm => {
                if rows.is_empty() {
                    ScreenEffect::None
                } else {
                    let row = &rows[self.menu.selected];
                    if row.count == 1 {
                        ScreenEffect::Enqueue(crate::game::world::PlayerCommand::Drop {
                            slot: row.slot,
                            count: 1,
                        })
                    } else {
                        let label = format!("Drop how many {}?", row.name);
                        self.prompt = Some((row.slot, QuantityPrompt::new(label, row.count)));
                        ScreenEffect::None
                    }
                }
            }
            StarstrataInput::Up | StarstrataInput::Down => {
                self.menu.handle(input);
                ScreenEffect::None
            }
            StarstrataInput::SlotKey(s) => {
                if let Some(idx) = rows.iter().position(|row| row.slot == s) {
                    self.menu.selected = idx;
                }
                ScreenEffect::None
            }
            _ => ScreenEffect::None,
        }
    }

    /// Build the UI elements for this screen: the inventory menu, followed by
    /// the prompt menu (if a prompt is open) so it draws on top.
    pub fn elements(
        &self,
        rows: &[crate::render::snapshot::InventoryRow],
        win_w: u32,
        win_h: u32,
    ) -> Vec<UiElement> {
        let mut elements = vec![inventory_menu_element(
            rows,
            self.menu.selected,
            win_w,
            win_h,
        )];
        if let Some((_, prompt)) = &self.prompt {
            elements.push(UiElement::Menu {
                anchor: Anchor::Center,
                x: (win_w / 2) as i32,
                y: win_h / 2,
                title: format!("{} (Left/Right, 0-9, Enter, Esc)", prompt.label),
                rows: vec![format!("< {} / {} >", prompt.value, prompt.max)],
                dimmed: vec![false],
                selected: Some(0),
                size: 1800,
            });
        }
        elements
    }
}

/// Result of handling one input in the pick-up screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickUpEffect {
    /// No action taken.
    None,
    /// Screen should close.
    Close,
    /// Enqueue the given player command.
    Enqueue(crate::game::world::PlayerCommand),
    /// Show a transient message to the player.
    Message(String),
}

/// How the pick-up list should start when G is pressed with no screen open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickUpStart {
    /// No items on the tile: do nothing.
    Nothing,
    /// Enqueue a pick-up command directly.
    Enqueue(crate::game::world::PlayerCommand),
    /// Show a message (e.g. "Inventory full").
    Message(String),
    /// Open the pick-up screen.
    Open(PickUpScreen),
}

/// Decides what happens when G is pressed with no screen open.
pub fn pick_up_pressed(rows: &[crate::render::snapshot::GroundItemRow]) -> PickUpStart {
    if rows.is_empty() {
        return PickUpStart::Nothing;
    }
    if rows.len() == 1 && rows[0].count == 1 {
        if rows[0].fits == 0 {
            return PickUpStart::Message("Inventory full".to_string());
        }
        return PickUpStart::Enqueue(crate::game::world::PlayerCommand::PickUp {
            item: rows[0].id,
            count: 1,
        });
    }
    PickUpStart::Open(PickUpScreen::open(rows))
}

/// Whether the pick-up screen is still needed.
///
/// Returns `false` when there are no ground items under the player (the menu
/// should close), and `true` otherwise. A failed pick-up (for example a full
/// inventory) leaves the items on the ground, so the screen stays open.
pub fn pick_up_screen_still_needed(rows: &[crate::render::snapshot::GroundItemRow]) -> bool {
    !rows.is_empty()
}

/// The pick-up screen: a menu of ground items plus an optional quantity prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickUpScreen {
    /// The ground-item menu and its selection.
    pub menu: MenuState,
    /// An open quantity prompt, if any, together with the item id being taken.
    pub prompt: Option<(u64, QuantityPrompt)>,
}

impl PickUpScreen {
    /// Open the pick-up screen on `rows`, selecting row 0.
    pub fn open(rows: &[crate::render::snapshot::GroundItemRow]) -> Self {
        Self {
            menu: MenuState::new(rows.len()),
            prompt: None,
        }
    }

    /// Handle one input, returning the effect to apply.
    ///
    /// While a prompt is open, input goes to the prompt. Otherwise input
    /// navigates the menu or opens/closes the screen and the prompt.
    pub fn handle(
        &mut self,
        input: StarstrataInput,
        rows: &[crate::render::snapshot::GroundItemRow],
    ) -> PickUpEffect {
        // Keep the menu length in sync with the current ground items and clamp
        // the selection so it always indexes a real row. When the rows become
        // empty, close the screen.
        self.menu.len = rows.len();
        if self.menu.len == 0 {
            self.menu.selected = 0;
            return PickUpEffect::Close;
        } else if self.menu.selected >= self.menu.len {
            self.menu.selected = self.menu.len - 1;
        }

        // Prompt open: input goes to the prompt.
        if let Some((item, mut prompt)) = self.prompt.take() {
            match prompt.handle(input) {
                PromptEffect::Confirm(value) => {
                    return PickUpEffect::Enqueue(crate::game::world::PlayerCommand::PickUp {
                        item,
                        count: value,
                    });
                }
                PromptEffect::Cancel => return PickUpEffect::None,
                PromptEffect::None => {
                    self.prompt = Some((item, prompt));
                    return PickUpEffect::None;
                }
            }
        }

        // Prompt closed.
        match input {
            StarstrataInput::PickUp | StarstrataInput::Quit => PickUpEffect::Close,
            StarstrataInput::Confirm => {
                let row = &rows[self.menu.selected];
                if row.fits == 0 {
                    PickUpEffect::Message("Inventory full".to_string())
                } else if row.count == 1 {
                    PickUpEffect::Enqueue(crate::game::world::PlayerCommand::PickUp {
                        item: row.id,
                        count: 1,
                    })
                } else {
                    let label = format!("Pick up how many {}? ({} here)", row.name, row.count);
                    self.prompt = Some((row.id, QuantityPrompt::new(label, row.fits)));
                    PickUpEffect::None
                }
            }
            StarstrataInput::Up | StarstrataInput::Down => {
                self.menu.handle(input);
                PickUpEffect::None
            }
            StarstrataInput::SlotKey(n) => {
                let n = n as usize;
                if n < rows.len() {
                    self.menu.selected = n;
                }
                PickUpEffect::None
            }
            _ => PickUpEffect::None,
        }
    }

    /// Build the UI elements for this screen: the ground-item menu, followed by
    /// the prompt menu (if a prompt is open) so it draws on top.
    pub fn elements(
        &self,
        rows: &[crate::render::snapshot::GroundItemRow],
        win_w: u32,
        win_h: u32,
    ) -> Vec<UiElement> {
        let formatted_rows: Vec<String> = rows
            .iter()
            .map(|row| format!("{} x{}", row.name, row.count))
            .collect();
        let selected = if rows.is_empty() {
            None
        } else {
            Some(self.menu.selected)
        };
        let row_count = formatted_rows.len();
        let mut elements = vec![UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: "Pick up (Enter: take, G/Esc: close)".to_string(),
            rows: formatted_rows,
            dimmed: vec![false; row_count],
            selected,
            size: 1800,
        }];
        if let Some((_, prompt)) = &self.prompt {
            elements.push(UiElement::Menu {
                anchor: Anchor::Center,
                x: (win_w / 2) as i32,
                y: win_h / 2,
                title: format!("{} (Left/Right, 0-9, Enter, Esc)", prompt.label),
                rows: vec![format!("< {} / {} >", prompt.value, prompt.max)],
                dimmed: vec![false],
                selected: Some(0),
                size: 1800,
            });
        }
        elements
    }
}

/// Effect of handling one input in the build screen.
///
/// Returned by [`BuildScreen::handle`] and applied by the graphics loop in
/// `src/main.rs`: `Close` closes the screen, `Enqueue` queues a player
/// command and closes the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildEffect {
    /// No action taken.
    None,
    /// Screen should close.
    Close,
    /// Enqueue the given player command and close the screen.
    Enqueue(crate::game::world::PlayerCommand),
    /// Show a transient message to the player.
    Message(String),
}

/// The build menu: a menu over [`crate::render::snapshot::SiteMenuRow`] for
/// the tile the player faces.
///
/// Built like [`PickUpScreen`]: arrows and digits move the selection, Enter
/// confirms, Escape closes. Confirming an affordable row enqueues its command
/// and closes; confirming an unaffordable row does nothing and leaves the
/// screen open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildScreen {
    /// The build menu and its selection.
    pub menu: MenuState,
    /// The rows the menu is built over (kept so affordability can be
    /// re-rendered while the screen is open).
    pub rows: Vec<crate::render::snapshot::SiteMenuRow>,
}

impl BuildScreen {
    /// Open the build screen on `rows`, selecting row 0.
    pub fn open(rows: &[crate::render::snapshot::SiteMenuRow]) -> Self {
        Self {
            menu: MenuState::new(rows.len()),
            rows: rows.to_vec(),
        }
    }

    /// Handle one input, returning the effect to apply.
    pub fn handle(&mut self, input: StarstrataInput) -> BuildEffect {
        // Keep the menu length in sync with the rows and clamp the selection.
        self.menu.len = self.rows.len();
        if self.menu.len == 0 {
            self.menu.selected = 0;
            return BuildEffect::Close;
        } else if self.menu.selected >= self.menu.len {
            self.menu.selected = self.menu.len - 1;
        }

        match input {
            StarstrataInput::Confirm => {
                let row = &self.rows[self.menu.selected];
                if row.affordable {
                    BuildEffect::Enqueue(row.command)
                } else {
                    // Unaffordable: do nothing, screen stays open.
                    BuildEffect::None
                }
            }
            StarstrataInput::Quit => BuildEffect::Close,
            StarstrataInput::Up | StarstrataInput::Down => {
                self.menu.handle(input);
                BuildEffect::None
            }
            StarstrataInput::SlotKey(n) => {
                let n = n as usize;
                if n < self.rows.len() {
                    self.menu.selected = n;
                }
                BuildEffect::None
            }
            _ => BuildEffect::None,
        }
    }

    /// Build the UI elements for this screen: the build menu.
    pub fn elements(&self, win_w: u32, win_h: u32) -> Vec<crate::render::ui::UiElement> {
        let formatted_rows: Vec<String> = self
            .rows
            .iter()
            .map(|row| format!("{} — {}", row.label, row.cost))
            .collect();
        let dimmed: Vec<bool> = self.rows.iter().map(|row| !row.affordable).collect();
        let selected = if self.rows.is_empty() {
            None
        } else {
            Some(self.menu.selected)
        };
        vec![UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: "Build (Enter: place, Esc: close)".to_string(),
            rows: formatted_rows,
            dimmed,
            selected,
            size: 1800,
        }]
    }
}

/// One row of the helm menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelmRow {
    /// What the row says.
    pub label: String,
    /// The command Enter sends, or why it can't: shown as a message.
    pub command: Result<crate::game::world::PlayerCommand, &'static str>,
}

/// The helm menu, opened with E while at a helm: Undock when the ship is
/// docked, otherwise Dock (dimmed with the reason when no port is in
/// range), and Leave helm.
///
/// Built like [`BuildScreen`] and answered with [`BuildEffect`]: Enter on a
/// row enqueues its command and closes; Enter on a dimmed row shows why it
/// is dimmed; Escape closes. The dock check is made once, when the menu
/// opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelmScreen {
    /// The menu and its selection.
    pub menu: MenuState,
    /// The rows, top to bottom.
    pub rows: Vec<HelmRow>,
}

impl HelmScreen {
    /// Open the helm menu for a ship that is `docked` or not; `dock_check`
    /// says whether it could dock now.
    pub fn open(docked: bool, dock_check: Result<(), &'static str>) -> Self {
        use crate::game::world::PlayerCommand;
        let dock = if docked {
            HelmRow {
                label: "Undock".to_string(),
                command: Ok(PlayerCommand::Undock),
            }
        } else {
            match dock_check {
                Ok(()) => HelmRow {
                    label: "Dock".to_string(),
                    command: Ok(PlayerCommand::Dock),
                },
                Err(why) => HelmRow {
                    label: format!("Dock — {why}"),
                    command: Err(why),
                },
            }
        };
        let rows = vec![
            dock,
            HelmRow {
                label: "Leave helm".to_string(),
                command: Ok(PlayerCommand::LeaveHelm),
            },
        ];
        Self {
            menu: MenuState::new(rows.len()),
            rows,
        }
    }

    /// Handle one input, returning the effect to apply.
    pub fn handle(&mut self, input: StarstrataInput) -> BuildEffect {
        match input {
            StarstrataInput::Confirm => match self.rows[self.menu.selected].command {
                Ok(command) => BuildEffect::Enqueue(command),
                Err(why) => BuildEffect::Message(why.to_string()),
            },
            StarstrataInput::Quit | StarstrataInput::Interact => BuildEffect::Close,
            StarstrataInput::Up | StarstrataInput::Down => {
                self.menu.handle(input);
                BuildEffect::None
            }
            StarstrataInput::SlotKey(n) => {
                if usize::from(n) < self.rows.len() {
                    self.menu.selected = usize::from(n);
                }
                BuildEffect::None
            }
            _ => BuildEffect::None,
        }
    }

    /// Build the UI elements for this screen.
    pub fn elements(&self, win_w: u32, win_h: u32) -> Vec<UiElement> {
        vec![UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: "Helm (Enter: choose, Esc: close)".to_string(),
            rows: self.rows.iter().map(|r| r.label.clone()).collect(),
            dimmed: self.rows.iter().map(|r| r.command.is_err()).collect(),
            selected: Some(self.menu.selected),
            size: 1800,
        }]
    }
}

/// The helm controls `(forward, strafe, turn)` for the keys held: W/S
/// thrust forward and back, A/D strafe left and right, and the left and
/// right arrows turn. Opposite keys cancel. With Shift held the keys pan
/// the camera instead, so the controls are all zero.
pub fn helm_controls(held: &HelmKeys, shift: bool) -> (i8, i8, i8) {
    if shift {
        return (0, 0, 0);
    }
    let axis = |plus: bool, minus: bool| i8::from(plus) - i8::from(minus);
    (
        axis(held.forward, held.back),
        axis(held.right, held.left),
        axis(held.turn_right, held.turn_left),
    )
}

/// Which helm keys are held, for [`helm_controls`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HelmKeys {
    /// W.
    pub forward: bool,
    /// S.
    pub back: bool,
    /// A.
    pub left: bool,
    /// D.
    pub right: bool,
    /// Left arrow.
    pub turn_left: bool,
    /// Right arrow.
    pub turn_right: bool,
}

/// Returns the on-screen hint text for a `PlaceSite` command, or `None` for
/// any other command. This is a pure function for testability.
pub fn build_hint(command: &crate::game::world::PlayerCommand) -> Option<String> {
    match command {
        crate::game::world::PlayerCommand::PlaceSite { action } => match action {
            crate::game::construction::SiteAction::Build(_) => {
                Some("Building… stand still (moving pauses, E resumes)".to_string())
            }
            crate::game::construction::SiteAction::Deconstruct => {
                Some("Deconstructing… stand still (moving pauses, E resumes)".to_string())
            }
        },
        _ => None,
    }
}

/// Where an input should be routed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Input goes to the game simulation.
    Game,
    /// Input goes to the menu.
    Menu,
}

/// Route an input based on whether a menu is open.
///
/// This is a pure function for testability.
pub fn route_input(menu_open: bool, _input: StarstrataInput) -> Route {
    if menu_open {
        Route::Menu
    } else {
        Route::Game
    }
}

/// Format inventory rows for display in a menu.
///
/// Takes a slice of `InventoryRow` and returns a vector of formatted strings
/// like `"[1] Ration x5"`. Slot numbers are 1-based in the output.
/// Returns `["(empty)"]` if the input is empty.
pub fn inventory_menu_rows(rows: &[crate::render::snapshot::InventoryRow]) -> Vec<String> {
    if rows.is_empty() {
        vec!["(empty)".to_string()]
    } else {
        rows.iter()
            .map(|row| format!("[{}] {} x{}", row.slot + 1, row.name, row.count))
            .collect()
    }
}

/// Create a centered inventory menu `UiElement` for the given window size.
///
/// The menu uses the same formatting as `inventory_menu_rows` for its rows.
/// - `anchor` is always `Center`.
/// - `x` and `y` are set to `win_w / 2` and `win_h / 2` so the menu centers
///   on the window and stays centered after resize.
/// - `selected` is `None` when `rows` is empty (the menu shows only "(empty)").
/// - Font size is 18.0 (stored as 1800).
pub fn inventory_menu_element(
    rows: &[crate::render::snapshot::InventoryRow],
    selected: usize,
    win_w: u32,
    win_h: u32,
) -> UiElement {
    let formatted_rows = inventory_menu_rows(rows);
    let selected = if rows.is_empty() {
        None
    } else {
        Some(selected)
    };
    let row_count = formatted_rows.len();
    UiElement::Menu {
        anchor: Anchor::Center,
        x: (win_w / 2) as i32,
        y: win_h / 2,
        title: "Inventory (Enter: drop, I/Esc: close)".to_string(),
        rows: formatted_rows,
        dimmed: vec![false; row_count],
        selected,
        size: 1800, // 18.0 * 100
    }
}

/// Width of the HUD action bar's track, in pixels (narrower on a small
/// window).
pub const ACTION_BAR_WIDTH: u32 = 320;
/// Height of the HUD action bar's track, in pixels.
pub const ACTION_BAR_HEIGHT: u32 = 16;
/// Gap between the bottom of the window and the bottom of the action bar.
pub const ACTION_BAR_MARGIN: u32 = 24;
/// Inset of the coloured fill inside the bar's track.
const ACTION_BAR_INSET: u32 = 2;

/// The bar's top edge, in pixels from the top of a `win_h`-tall window.
pub fn action_bar_top(win_h: u32) -> u32 {
    win_h.saturating_sub(ACTION_BAR_MARGIN + ACTION_BAR_HEIGHT)
}

/// HUD elements for the player's timed action: a wide progress bar centred
/// near the bottom of the window, with its label above it, e.g. "Building
/// Wall: 65%".
///
/// - The bar is a dark track with a coloured fill, `progress / total` of
///   the track's inner width: green `#2ECC71` for builds and orange `#E67E22`
///   for deconstructs, matching the bar on the site's tile.
/// - It is drawn as UI, so lighting never darkens it.
/// - It works for any timed action: the label and progress come from the
///   simulation's [`PlayerAction`](crate::game::PlayerAction).
pub fn action_bar_elements(
    action: &crate::render::snapshot::PlayerActionView,
    win_w: u32,
    win_h: u32,
) -> Vec<UiElement> {
    let track_w = ACTION_BAR_WIDTH.min(win_w.saturating_sub(40)).max(40);
    let track_x = (win_w / 2) as i32 - (track_w / 2) as i32;
    let track_y = action_bar_top(win_h);
    let inner_w = track_w - 2 * ACTION_BAR_INSET;
    let total = u32::from(action.total.max(1));
    let fill_w = inner_w * u32::from(action.progress.min(action.total)) / total;
    let fill = if action.deconstruct {
        (230, 126, 34, 255)
    } else {
        (46, 204, 113, 255)
    };
    let mut elements = vec![UiElement::Panel {
        x: track_x,
        y: track_y,
        w: track_w,
        h: ACTION_BAR_HEIGHT,
        fill: (20, 20, 28, 220),
    }];
    if fill_w > 0 {
        elements.push(UiElement::Panel {
            x: track_x + ACTION_BAR_INSET as i32,
            y: track_y + ACTION_BAR_INSET,
            w: fill_w,
            h: ACTION_BAR_HEIGHT - 2 * ACTION_BAR_INSET,
            fill,
        });
    }
    // Label centred just above the bar. A centred TextBlock's middle is at
    // (x, y); with one line at size 16 it is about 34 px tall.
    elements.push(UiElement::TextBlock {
        anchor: Anchor::Center,
        x: (win_w / 2) as i32,
        y: track_y.saturating_sub(24),
        lines: vec![format!("{}: {}%", action.label, action.percent)],
        size: 1600,
    });
    elements
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(progress: u16, deconstruct: bool) -> crate::render::snapshot::PlayerActionView {
        crate::render::snapshot::PlayerActionView {
            label: if deconstruct {
                "Deconstructing Floor"
            } else {
                "Building Wall"
            }
            .to_string(),
            progress,
            total: 20,
            percent: progress * 5,
            deconstruct,
        }
    }

    /// A panel's `(x, y, w, h, fill)`.
    type PanelRect = (i32, u32, u32, u32, (u8, u8, u8, u8));

    fn panels(elements: &[UiElement]) -> Vec<PanelRect> {
        elements
            .iter()
            .filter_map(|e| match e {
                UiElement::Panel { x, y, w, h, fill } => Some((*x, *y, *w, *h, *fill)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn action_bar_is_centred_near_the_bottom_with_a_label() {
        let elements = action_bar_elements(&view(13, false), 800, 600);
        let p = panels(&elements);
        // Track: 320 wide, centred, bottom 24 px above the window's bottom.
        assert_eq!(p[0].0, 400 - 160);
        assert_eq!(p[0].1, 600 - 24 - 16);
        assert_eq!((p[0].2, p[0].3), (320, 16));
        // Fill: 13/20 of the 316 px inner width, green, inset 2 px.
        assert_eq!(p[1], (242, 562, 316 * 13 / 20, 12, (46, 204, 113, 255)));
        let label = elements.iter().find_map(|e| match e {
            UiElement::TextBlock {
                lines, anchor, x, ..
            } => Some((lines.clone(), *anchor, *x)),
            _ => None,
        });
        assert_eq!(
            label,
            Some((vec!["Building Wall: 65%".to_string()], Anchor::Center, 400))
        );
    }

    #[test]
    fn action_bar_deconstruct_is_orange_and_empty_bar_has_no_fill() {
        let p = panels(&action_bar_elements(&view(10, true), 800, 600));
        assert_eq!(p[1].4, (230, 126, 34, 255));
        let p = panels(&action_bar_elements(&view(0, false), 800, 600));
        assert_eq!(p.len(), 1, "no fill at 0%");
        let p = panels(&action_bar_elements(&view(20, false), 800, 600));
        assert_eq!(p[1].2, 316, "full at 100%");
    }

    #[test]
    fn action_bar_fits_a_narrow_window() {
        let p = panels(&action_bar_elements(&view(5, false), 200, 150));
        assert_eq!(p[0].2, 160);
        assert!(p[0].0 >= 0 && p[0].0 as u32 + p[0].2 <= 200);
    }
    use crate::render::snapshot::{GroundItemRow, InventoryRow};

    #[test]
    fn inventory_menu_rows_with_items() {
        let rows = vec![
            InventoryRow {
                slot: 0,
                name: "Wrench".to_string(),
                count: 1,
            },
            InventoryRow {
                slot: 3,
                name: "Ration".to_string(),
                count: 5,
            },
        ];
        let result = inventory_menu_rows(&rows);
        assert_eq!(result, vec!["[1] Wrench x1", "[4] Ration x5"]);
    }

    #[test]
    fn inventory_menu_rows_empty() {
        let rows: Vec<InventoryRow> = vec![];
        let result = inventory_menu_rows(&rows);
        assert_eq!(result, vec!["(empty)"]);
    }

    #[test]
    fn menu_state_down_wraps() {
        let mut state = MenuState::new(3);
        state.handle(StarstrataInput::Down);
        assert_eq!(state.selected, 1);
        state.handle(StarstrataInput::Down);
        assert_eq!(state.selected, 2);
        state.handle(StarstrataInput::Down);
        assert_eq!(state.selected, 0); // wraps to 0
    }

    #[test]
    fn menu_state_up_wraps() {
        let mut state = MenuState::new(3);
        state.handle(StarstrataInput::Up);
        assert_eq!(state.selected, 2); // wraps to last
        state.handle(StarstrataInput::Up);
        assert_eq!(state.selected, 1);
        state.handle(StarstrataInput::Up);
        assert_eq!(state.selected, 0);
    }

    #[test]
    fn menu_state_confirm_returns_activate() {
        let mut state = MenuState::new(3);
        state.selected = 1;
        let action = state.handle(StarstrataInput::Confirm);
        assert_eq!(action, MenuAction::Activate(1));
    }

    #[test]
    fn menu_state_quit_returns_close() {
        let mut state = MenuState::new(3);
        let action = state.handle(StarstrataInput::Quit);
        assert_eq!(action, MenuAction::Close);
    }

    #[test]
    fn menu_state_len_zero_does_not_panic() {
        let mut state = MenuState::new(0);
        // Should not panic: Confirm with no rows returns None.
        let action = state.handle(StarstrataInput::Confirm);
        assert_eq!(action, MenuAction::None);
        let action = state.handle(StarstrataInput::Quit);
        assert_eq!(action, MenuAction::Close);
        let action = state.handle(StarstrataInput::Up);
        assert_eq!(action, MenuAction::None);
        let action = state.handle(StarstrataInput::Down);
        assert_eq!(action, MenuAction::None);
    }

    #[test]
    fn route_input_menu_open_routes_to_menu() {
        assert_eq!(route_input(true, StarstrataInput::Up), Route::Menu);
        assert_eq!(route_input(true, StarstrataInput::Quit), Route::Menu);
        assert_eq!(route_input(true, StarstrataInput::Confirm), Route::Menu);
    }

    #[test]
    fn route_input_menu_closed_routes_to_game() {
        assert_eq!(route_input(false, StarstrataInput::Up), Route::Game);
        assert_eq!(route_input(false, StarstrataInput::Quit), Route::Game);
        assert_eq!(route_input(false, StarstrataInput::Confirm), Route::Game);
    }

    #[test]
    fn inventory_menu_element_centers_on_window() {
        let rows = vec![
            crate::render::snapshot::InventoryRow {
                slot: 0,
                name: "Wrench".to_string(),
                count: 1,
            },
            crate::render::snapshot::InventoryRow {
                slot: 3,
                name: "Ration".to_string(),
                count: 5,
            },
        ];
        let elem = inventory_menu_element(&rows, 0, 800, 600);
        match elem {
            UiElement::Menu {
                anchor,
                x,
                y,
                title,
                rows,
                selected,
                size,
                ..
            } => {
                assert_eq!(anchor, Anchor::Center);
                assert_eq!(x, 400);
                assert_eq!(y, 300);
                assert_eq!(title, "Inventory (Enter: drop, I/Esc: close)");
                assert_eq!(rows, vec!["[1] Wrench x1", "[4] Ration x5"]);
                assert_eq!(selected, Some(0));
                assert_eq!(size, 1800);
            }
            _ => panic!("Expected Menu element"),
        }
    }

    #[test]
    fn inventory_menu_element_empty_rows() {
        let rows: Vec<crate::render::snapshot::InventoryRow> = vec![];
        let elem = inventory_menu_element(&rows, 0, 800, 600);
        match elem {
            UiElement::Menu {
                anchor,
                x,
                y,
                title,
                rows,
                selected,
                size,
                ..
            } => {
                assert_eq!(anchor, Anchor::Center);
                assert_eq!(x, 400);
                assert_eq!(y, 300);
                assert_eq!(title, "Inventory (Enter: drop, I/Esc: close)");
                assert_eq!(rows, vec!["(empty)"]);
                assert_eq!(selected, None);
                assert_eq!(size, 1800);
            }
            _ => panic!("Expected Menu element"),
        }
    }

    fn ration_rows() -> Vec<crate::render::snapshot::InventoryRow> {
        vec![crate::render::snapshot::InventoryRow {
            slot: 0,
            name: "Ration".to_string(),
            count: 5,
        }]
    }

    // --- QuantityPrompt tests ---

    #[test]
    fn quantity_prompt_starts_at_max() {
        let prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        assert_eq!(prompt.value, 5);
        assert_eq!(prompt.max, 5);
    }

    #[test]
    fn quantity_prompt_right_at_max_stays() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        assert_eq!(prompt.handle(StarstrataInput::Right), PromptEffect::None);
        assert_eq!(prompt.value, 5);
    }

    #[test]
    fn quantity_prompt_left_ten_times_stops_at_one() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        prompt.value = 5;
        for _ in 0..10 {
            prompt.handle(StarstrataInput::Left);
        }
        assert_eq!(prompt.value, 1);
    }

    #[test]
    fn quantity_prompt_digits_then_clamp() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        prompt.handle(StarstrataInput::SlotKey(1)); // digit 2 -> 2
        prompt.handle(StarstrataInput::SlotKey(0)); // digit 1 -> 21 clamped to 5
        assert_eq!(prompt.value, 5);
    }

    #[test]
    fn quantity_prompt_single_digit() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        assert_eq!(
            prompt.handle(StarstrataInput::SlotKey(2)),
            PromptEffect::None
        ); // digit 3
        assert_eq!(prompt.value, 3);
    }

    #[test]
    fn quantity_prompt_confirm_returns_value() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        prompt.value = 4;
        assert_eq!(
            prompt.handle(StarstrataInput::Confirm),
            PromptEffect::Confirm(4)
        );
    }

    #[test]
    fn quantity_prompt_quit_returns_cancel() {
        let mut prompt = QuantityPrompt::new("Drop how many Ration?", 5);
        assert_eq!(prompt.handle(StarstrataInput::Quit), PromptEffect::Cancel);
    }

    // --- InventoryScreen tests ---

    #[test]
    fn inventory_screen_confirm_count_one_enqueues_drop_one() {
        let rows = vec![crate::render::snapshot::InventoryRow {
            slot: 0,
            name: "Wrench".to_string(),
            count: 1,
        }];
        let mut screen = InventoryScreen::open(&rows, None);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &rows),
            ScreenEffect::Enqueue(crate::game::world::PlayerCommand::Drop { slot: 0, count: 1 })
        );
        assert!(screen.prompt.is_none(), "no prompt should open for count 1");
        assert_eq!(
            screen.elements(&rows, 800, 600).len(),
            1,
            "still one menu only"
        );
    }

    #[test]
    fn inventory_screen_confirm_count_five_opens_prompt() {
        let rows = ration_rows(); // Ration x5
        let mut screen = InventoryScreen::open(&rows, None);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &rows),
            ScreenEffect::None,
            "opening prompt returns None"
        );
        assert!(screen.prompt.is_some(), "prompt should open for count > 1");
        let elements = screen.elements(&rows, 800, 600);
        assert_eq!(elements.len(), 2, "inventory menu + prompt menu");
        match &elements[1] {
            UiElement::Menu { title, .. } => {
                assert!(
                    title.contains("Drop how many"),
                    "prompt titled with Drop how many"
                );
            }
            _ => panic!("expected prompt menu"),
        }
    }

    #[test]
    fn inventory_screen_prompt_left_then_confirm() {
        let rows = ration_rows(); // Ration x5, prompt starts at 5
        let mut screen = InventoryScreen::open(&rows, None);
        screen.handle(StarstrataInput::Confirm, &rows); // open prompt at value 5
        screen.handle(StarstrataInput::Left, &rows); // value 4
        screen.handle(StarstrataInput::Left, &rows); // value 3
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &rows),
            ScreenEffect::Enqueue(crate::game::world::PlayerCommand::Drop { slot: 0, count: 3 })
        );
        assert_eq!(
            screen.elements(&rows, 800, 600).len(),
            1,
            "back to one menu"
        );
    }

    #[test]
    fn inventory_screen_quit_in_prompt_closes_only_prompt() {
        let rows = ration_rows();
        let mut screen = InventoryScreen::open(&rows, None);
        screen.handle(StarstrataInput::Confirm, &rows); // open prompt
        assert_eq!(
            screen.handle(StarstrataInput::Quit, &rows),
            ScreenEffect::None,
            "Quit closes prompt only"
        );
        assert!(screen.prompt.is_none());
        assert_eq!(
            screen.elements(&rows, 800, 600).len(),
            1,
            "inventory still open"
        );
    }

    #[test]
    fn inventory_screen_quit_in_inventory_closes() {
        let rows = ration_rows();
        let mut screen = InventoryScreen::open(&rows, None);
        assert_eq!(
            screen.handle(StarstrataInput::Quit, &rows),
            ScreenEffect::Close
        );
    }

    #[test]
    fn inventory_screen_open_selects_slot() {
        let rows = vec![
            crate::render::snapshot::InventoryRow {
                slot: 0,
                name: "Wrench".to_string(),
                count: 1,
            },
            crate::render::snapshot::InventoryRow {
                slot: 3,
                name: "Ration".to_string(),
                count: 5,
            },
        ];
        let screen = InventoryScreen::open(&rows, Some(3));
        assert_eq!(screen.menu.selected, 1, "row with slot 3 selected");
    }

    // --- PickUpStart / pick_up_pressed tests ---

    fn ration_ground_row(id: u64, count: u16, fits: u16) -> GroundItemRow {
        GroundItemRow {
            id,
            name: "Ration".to_string(),
            count,
            fits,
        }
    }

    #[test]
    fn pick_up_pressed_no_rows_nothing() {
        assert_eq!(
            pick_up_pressed(&[]),
            PickUpStart::Nothing,
            "no rows → Nothing"
        );
    }

    #[test]
    fn pick_up_pressed_one_wrench_with_room_enqueues() {
        let rows = vec![GroundItemRow {
            id: 7,
            name: "Wrench".to_string(),
            count: 1,
            fits: 1,
        }];
        match pick_up_pressed(&rows) {
            PickUpStart::Enqueue(cmd) => {
                assert_eq!(
                    cmd,
                    crate::game::world::PlayerCommand::PickUp { item: 7, count: 1 }
                );
            }
            other => panic!("expected Enqueue, got {:?}", other),
        }
    }

    #[test]
    fn pick_up_pressed_one_wrench_inventory_full_message() {
        let rows = vec![GroundItemRow {
            id: 7,
            name: "Wrench".to_string(),
            count: 1,
            fits: 0,
        }];
        match pick_up_pressed(&rows) {
            PickUpStart::Message(text) => assert_eq!(text, "Inventory full"),
            other => panic!("expected Message, got {:?}", other),
        }
    }

    #[test]
    fn pick_up_pressed_one_ration_opens() {
        let rows = vec![ration_ground_row(7, 5, 5)];
        match pick_up_pressed(&rows) {
            PickUpStart::Open(screen) => {
                assert_eq!(screen.menu.len, 1);
                assert_eq!(screen.menu.selected, 0);
                assert!(screen.prompt.is_none());
            }
            other => panic!("expected Open, got {:?}", other),
        }
    }

    #[test]
    fn pick_up_pressed_two_single_items_opens() {
        let rows = vec![
            GroundItemRow {
                id: 7,
                name: "Wrench".to_string(),
                count: 1,
                fits: 1,
            },
            GroundItemRow {
                id: 9,
                name: "Wrench".to_string(),
                count: 1,
                fits: 1,
            },
        ];
        match pick_up_pressed(&rows) {
            PickUpStart::Open(_) => {}
            other => panic!("expected Open, got {:?}", other),
        }
    }

    #[test]
    fn pick_up_screen_still_needed_empty_rows_false() {
        assert!(!pick_up_screen_still_needed(&[]));
    }

    #[test]
    fn pick_up_screen_still_needed_one_row_true() {
        let rows = vec![ration_ground_row(7, 5, 5)];
        assert!(pick_up_screen_still_needed(&rows));
    }

    // --- PickUpScreen tests ---

    #[test]
    fn pickup_screen_confirm_opens_prompt_max_fits() {
        // Confirm on Ration x5 with fits 3 opens a prompt with max 3 and
        // value 3; the label contains "(5 here)".
        let rows = vec![ration_ground_row(7, 5, 3)];
        let mut screen = PickUpScreen::open(&rows);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &rows),
            PickUpEffect::None,
            "opening prompt returns None"
        );
        assert!(screen.prompt.is_some(), "prompt should open");
        let (item, prompt) = screen.prompt.as_ref().unwrap();
        assert_eq!(*item, 7);
        assert_eq!(prompt.max, 3);
        assert_eq!(prompt.value, 3);
        assert!(prompt.label.contains("(5 here)"), "label: {}", prompt.label);

        let elements = screen.elements(&rows, 800, 600);
        assert_eq!(elements.len(), 2, "ground-item menu + prompt menu");
    }

    #[test]
    fn pickup_screen_confirm_then_enqueues() {
        let rows = vec![ration_ground_row(7, 5, 3)];
        let mut screen = PickUpScreen::open(&rows);
        screen.handle(StarstrataInput::Confirm, &rows); // open prompt (value 3)
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &rows),
            PickUpEffect::Enqueue(crate::game::world::PlayerCommand::PickUp { item: 7, count: 3 }),
            "confirming the prompt enqueues PickUp"
        );
    }

    #[test]
    fn pickup_screen_quit_in_prompt_closes_only_prompt() {
        let rows = vec![ration_ground_row(7, 5, 3)];
        let mut screen = PickUpScreen::open(&rows);
        screen.handle(StarstrataInput::Confirm, &rows); // open prompt
        assert_eq!(
            screen.handle(StarstrataInput::Quit, &rows),
            PickUpEffect::None,
            "Quit closes prompt only"
        );
        assert!(screen.prompt.is_none());
        // The inventory (ground-item) menu stays open.
        assert_eq!(screen.elements(&rows, 800, 600).len(), 1);
    }

    #[test]
    fn pickup_screen_quit_in_inventory_closes() {
        let rows = vec![ration_ground_row(7, 5, 3)];
        let mut screen = PickUpScreen::open(&rows);
        assert_eq!(
            screen.handle(StarstrataInput::Quit, &rows),
            PickUpEffect::Close,
            "Quit closes the screen"
        );
    }

    #[test]
    fn pickup_screen_handle_empty_rows_closes() {
        let mut screen = PickUpScreen::open(&[]);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm, &[]),
            PickUpEffect::Close,
            "empty rows → Close"
        );
    }

    // --- HelmScreen tests ---

    #[test]
    fn helm_menu_docked_offers_undock_and_leave() {
        use crate::game::world::PlayerCommand;
        let mut screen = HelmScreen::open(true, Err("Already docked"));
        let labels: Vec<_> = screen.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, vec!["Undock", "Leave helm"]);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            BuildEffect::Enqueue(PlayerCommand::Undock)
        );
        screen.handle(StarstrataInput::Down);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            BuildEffect::Enqueue(PlayerCommand::LeaveHelm)
        );
        assert_eq!(screen.handle(StarstrataInput::Quit), BuildEffect::Close);
    }

    #[test]
    fn helm_menu_dims_dock_out_of_range_with_the_reason() {
        let mut screen = HelmScreen::open(false, Err("No free port in range"));
        assert_eq!(screen.rows[0].label, "Dock — No free port in range");
        match &screen.elements(800, 600)[0] {
            UiElement::Menu { dimmed, .. } => assert_eq!(dimmed, &vec![true, false]),
            other => panic!("expected a menu, got {other:?}"),
        }
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            BuildEffect::Message("No free port in range".to_string())
        );
        let mut in_range = HelmScreen::open(false, Ok(()));
        assert_eq!(
            in_range.handle(StarstrataInput::Confirm),
            BuildEffect::Enqueue(crate::game::world::PlayerCommand::Dock)
        );
    }

    #[test]
    fn helm_controls_from_held_keys() {
        let mut keys = HelmKeys::default();
        assert_eq!(helm_controls(&keys, false), (0, 0, 0));
        keys.forward = true;
        keys.left = true;
        keys.turn_right = true;
        assert_eq!(helm_controls(&keys, false), (1, -1, 1));
        keys.back = true; // cancels forward
        assert_eq!(helm_controls(&keys, false), (0, -1, 1));
        assert_eq!(helm_controls(&keys, true), (0, 0, 0), "shift pans instead");
    }

    // --- BuildScreen tests ---

    fn wall_row() -> crate::render::snapshot::SiteMenuRow {
        crate::render::snapshot::SiteMenuRow {
            label: "Wall".to_string(),
            cost: "1 Steel Sheet".to_string(),
            affordable: true,
            command: crate::game::world::PlayerCommand::PlaceSite {
                action: crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Wall,
                ),
            },
        }
    }

    fn unaffordable_machine_row() -> crate::render::snapshot::SiteMenuRow {
        crate::render::snapshot::SiteMenuRow {
            label: "Machine".to_string(),
            cost: "1 Machine Parts".to_string(),
            affordable: false,
            command: crate::game::world::PlayerCommand::PlaceSite {
                action: crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Machine,
                ),
            },
        }
    }

    #[test]
    fn build_screen_enter_affordable_enqueues_and_closes() {
        let mut screen = BuildScreen::open(&[wall_row()]);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            BuildEffect::Enqueue(crate::game::world::PlayerCommand::PlaceSite {
                action: crate::game::construction::SiteAction::Build(
                    crate::game::construction::Structure::Wall,
                ),
            })
        );
    }

    #[test]
    fn build_screen_enter_unaffordable_does_nothing() {
        let mut screen = BuildScreen::open(&[unaffordable_machine_row()]);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            BuildEffect::None,
            "unaffordable row does nothing"
        );
        // Screen stays open: selection unchanged.
        assert_eq!(screen.menu.selected, 0);
    }

    #[test]
    fn build_screen_escape_closes() {
        let mut screen = BuildScreen::open(&[wall_row()]);
        assert_eq!(screen.handle(StarstrataInput::Quit), BuildEffect::Close);
    }

    #[test]
    fn build_screen_digits_select_rows() {
        let rows = vec![
            wall_row(),
            crate::render::snapshot::SiteMenuRow {
                label: "Door".to_string(),
                cost: "2 Steel Sheet".to_string(),
                affordable: true,
                command: crate::game::world::PlayerCommand::PlaceSite {
                    action: crate::game::construction::SiteAction::Build(
                        crate::game::construction::Structure::Door,
                    ),
                },
            },
        ];
        let mut screen = BuildScreen::open(&rows);
        assert_eq!(screen.menu.selected, 0);
        screen.handle(StarstrataInput::SlotKey(1));
        assert_eq!(screen.menu.selected, 1);
        screen.handle(StarstrataInput::SlotKey(0));
        assert_eq!(screen.menu.selected, 0);
    }

    #[test]
    fn build_screen_empty_does_not_open() {
        let mut screen = BuildScreen::open(&[]);
        assert_eq!(
            screen.handle(StarstrataInput::Confirm),
            BuildEffect::Close,
            "empty menu → Close"
        );
    }

    #[test]
    fn build_hint_build_site() {
        let cmd = crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Build(
                crate::game::construction::Structure::Wall,
            ),
        };
        let hint = build_hint(&cmd);
        assert_eq!(
            hint,
            Some("Building… stand still (moving pauses, E resumes)".to_string())
        );
    }

    #[test]
    fn build_hint_deconstruct_site() {
        let cmd = crate::game::world::PlayerCommand::PlaceSite {
            action: crate::game::construction::SiteAction::Deconstruct,
        };
        let hint = build_hint(&cmd);
        assert_eq!(
            hint,
            Some("Deconstructing… stand still (moving pauses, E resumes)".to_string())
        );
    }

    #[test]
    fn build_hint_other_commands() {
        assert_eq!(
            build_hint(&crate::game::world::PlayerCommand::Interact),
            None
        );
        assert_eq!(
            build_hint(&crate::game::world::PlayerCommand::Move(
                crate::game::world::MoveIntent::new(0, 0)
            )),
            None
        );
        assert_eq!(
            build_hint(&crate::game::world::PlayerCommand::CancelSite),
            None
        );
    }
}
