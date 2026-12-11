//! The escape menu: Esc with no screen open pauses the game and opens it.
//! Its pages are the main list (Resume, Save, Load, Help, Settings, Exit),
//! the controls list, the settings and the exit confirmation.
//!
//! Save and Load are shown dimmed until named saves arrive; a dimmed row
//! does nothing when picked.

use super::*;

/// Fewest and most tiles each way from the player the start zoom can show.
pub const START_TILES_MIN: u32 = 4;
/// See [`START_TILES_MIN`].
pub const START_TILES_MAX: u32 = 40;

/// A page of the escape menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapePage {
    Main,
    Help,
    Settings,
    ConfirmExit,
}

/// Rows of the main page, in order.
const MAIN_ROWS: [&str; 6] = ["Resume", "Save", "Load", "Help", "Settings", "Exit"];
/// Main-page rows that do nothing yet (Save, Load).
const MAIN_DIMMED: [bool; 6] = [false, true, true, false, false, false];
const ROW_RESUME: usize = 0;
const ROW_HELP: usize = 3;
const ROW_SETTINGS: usize = 4;
const ROW_EXIT: usize = 5;

/// Rows of the exit confirmation, in order; "Save and quit" is dimmed until
/// saving arrives.
const CONFIRM_ROWS: [&str; 3] = ["Save and quit", "Quit", "Cancel"];
const CONFIRM_DIMMED: [bool; 3] = [true, false, false];
const ROW_QUIT: usize = 1;
const ROW_CANCEL: usize = 2;

/// Settings rows after the value row: closer (fewer tiles), wider, back.
const SETTINGS_CLOSER: usize = 1;
const SETTINGS_WIDER: usize = 2;
const SETTINGS_BACK: usize = 3;

/// What the game does after an input to the escape menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapeEffect {
    None,
    /// Close the menu and carry on.
    Resume,
    /// Quit the game without saving.
    Quit,
    /// The start zoom changed to this many tiles each way: keep it.
    StartTiles(u32),
}

/// The open escape menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscapeMenu {
    pub page: EscapePage,
    pub menu: MenuState,
    /// Tiles each way from the player when a game starts (the setting).
    pub start_tiles: u32,
    /// The controls page's lines, built from the key bindings by the caller.
    help: Vec<String>,
}

impl EscapeMenu {
    /// Open on the main page with Resume selected.
    pub fn open(start_tiles: u32, help: Vec<String>) -> Self {
        Self {
            page: EscapePage::Main,
            menu: MenuState::new(MAIN_ROWS.len()),
            start_tiles,
            help,
        }
    }

    /// Show `page`, selecting `selected`.
    fn go(&mut self, page: EscapePage, selected: usize) {
        self.page = page;
        self.menu = MenuState::new(self.rows().len());
        self.menu.selected = selected.min(self.menu.len.saturating_sub(1));
    }

    /// Up a page: to the main page, on the row that opened this one, or
    /// from the main page back to the game.
    fn back(&mut self) -> EscapeEffect {
        let row = match self.page {
            EscapePage::Main => return EscapeEffect::Resume,
            EscapePage::Help => ROW_HELP,
            EscapePage::Settings => ROW_SETTINGS,
            EscapePage::ConfirmExit => ROW_EXIT,
        };
        self.go(EscapePage::Main, row);
        EscapeEffect::None
    }

    /// Change the start zoom by `step` tiles each way, within range.
    fn nudge(&mut self, step: i32) -> EscapeEffect {
        let tiles = (self.start_tiles as i32 + step)
            .clamp(START_TILES_MIN as i32, START_TILES_MAX as i32) as u32;
        if tiles == self.start_tiles {
            return EscapeEffect::None;
        }
        self.start_tiles = tiles;
        EscapeEffect::StartTiles(tiles)
    }

    /// Handle one input. `Back` (Esc) goes up a page, or resumes from the
    /// main page.
    pub fn handle(&mut self, input: StarstrataInput) -> EscapeEffect {
        if self.page == EscapePage::Settings {
            match input {
                StarstrataInput::Left => return self.nudge(-1),
                StarstrataInput::Right => return self.nudge(1),
                _ => {}
            }
        }
        match self.menu.handle(input) {
            MenuAction::None => EscapeEffect::None,
            MenuAction::Close => self.back(),
            MenuAction::Activate(row) => self.activate(row),
        }
    }

    /// Pick row `row` of the current page.
    fn activate(&mut self, row: usize) -> EscapeEffect {
        match self.page {
            EscapePage::Main if MAIN_DIMMED[row] => EscapeEffect::None,
            EscapePage::Main => match row {
                ROW_RESUME => EscapeEffect::Resume,
                ROW_HELP => {
                    let back_row = self.help.len();
                    self.go(EscapePage::Help, back_row);
                    EscapeEffect::None
                }
                ROW_SETTINGS => {
                    self.go(EscapePage::Settings, SETTINGS_BACK);
                    EscapeEffect::None
                }
                ROW_EXIT => {
                    self.go(EscapePage::ConfirmExit, ROW_CANCEL);
                    EscapeEffect::None
                }
                _ => EscapeEffect::None,
            },
            // Only the last row, Back, does anything on the controls page.
            EscapePage::Help if row == self.help.len() => self.back(),
            EscapePage::Help => EscapeEffect::None,
            EscapePage::Settings => match row {
                SETTINGS_WIDER => self.nudge(1),
                SETTINGS_CLOSER => self.nudge(-1),
                SETTINGS_BACK => self.back(),
                _ => EscapeEffect::None,
            },
            EscapePage::ConfirmExit if CONFIRM_DIMMED[row] => EscapeEffect::None,
            EscapePage::ConfirmExit => match row {
                ROW_QUIT => EscapeEffect::Quit,
                _ => self.back(),
            },
        }
    }

    /// The current page's rows.
    fn rows(&self) -> Vec<String> {
        match self.page {
            EscapePage::Main => MAIN_ROWS.iter().map(|s| s.to_string()).collect(),
            EscapePage::Help => {
                let mut rows = self.help.clone();
                rows.push("Back".to_string());
                rows
            }
            EscapePage::Settings => vec![
                format!("Start zoom: {} tiles each way", self.start_tiles),
                "Closer (Left)".to_string(),
                "Wider (Right)".to_string(),
                "Back".to_string(),
            ],
            EscapePage::ConfirmExit => CONFIRM_ROWS.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// The menu element, centred in a `win_w` x `win_h` window.
    pub fn element(&self, win_w: u32, win_h: u32) -> UiElement {
        let rows = self.rows();
        let dimmed = match self.page {
            EscapePage::Main => MAIN_DIMMED.to_vec(),
            EscapePage::ConfirmExit => CONFIRM_DIMMED.to_vec(),
            EscapePage::Help | EscapePage::Settings => vec![false; rows.len()],
        };
        let (title, size) = match self.page {
            EscapePage::Main => ("Paused (Esc: resume)", 1800),
            EscapePage::Help => ("Controls (Esc: back)", help_size(rows.len(), win_h)),
            EscapePage::Settings => ("Settings (Esc: back)", 1800),
            EscapePage::ConfirmExit => ("Quit without saving?", 1800),
        };
        UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: title.to_string(),
            rows,
            dimmed,
            selected: Some(self.menu.selected),
            size,
            closable: true,
        }
    }
}

/// Text size (pixels x 100) for the controls page: 15 px, smaller when
/// its rows and title would not fit in a `win_h` tall window (a row and its
/// spacing take about 1.35 times the text size), never under 9 px.
fn help_size(rows: usize, win_h: u32) -> u32 {
    let fit = win_h.saturating_sub(40) as f32 / ((rows + 1) as f32 * 1.35);
    (fit.clamp(9.0, 15.0) * 100.0) as u32
}

#[cfg(test)]
mod tests;
