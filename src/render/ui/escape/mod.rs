//! The escape menu: Esc with no screen open pauses the game and opens it.
//! Its pages are the main list (Resume, Save, Load, Help, Settings, Exit),
//! the controls list, the settings, the exit question, and the save and
//! load pages (`saves.rs`). Each page's rows and what picking one does are
//! in `pages.rs`.

use super::*;

mod pages;
mod saves;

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
    /// Typing a name to save under.
    SaveName,
    /// The typed name is taken: overwrite it?
    ConfirmOverwrite,
    /// Every save, to pick one to load.
    LoadList,
    /// Load the picked save, losing unsaved progress?
    ConfirmLoad,
}

/// What the game does after an input to the escape menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EscapeEffect {
    None,
    /// Close the menu and carry on.
    Resume,
    /// Quit the game without saving.
    Quit,
    /// The start zoom changed to this many tiles each way: keep it.
    StartTiles(u32),
    /// Save the game under `name` (a valid save name), then quit if
    /// `then_quit`.
    Save {
        name: String,
        then_quit: bool,
    },
    /// Load the save named this.
    Load(String),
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
    /// The existing saves' names, newest first, read by the caller.
    saves: Vec<String>,
    /// The name being typed on the save page.
    pub name: String,
    /// Quit once saved ("Save and quit").
    then_quit: bool,
    /// The save picked on the load page.
    picked: String,
}

impl EscapeMenu {
    /// Open on the main page with Resume selected. `saves` lists the
    /// existing saves, newest first; `name` starts the save page's field
    /// (the name last saved or loaded, or empty).
    pub fn open(start_tiles: u32, help: Vec<String>, saves: Vec<String>, name: String) -> Self {
        let mut menu = Self {
            page: EscapePage::Main,
            menu: MenuState::new(0),
            start_tiles,
            help,
            saves,
            name,
            then_quit: false,
            picked: String::new(),
        };
        menu.go(EscapePage::Main, 0);
        menu
    }

    /// Open on the load page, its list of saves (the death screen's "Load
    /// save"). Esc goes up to the main page as usual.
    pub fn open_load(
        start_tiles: u32,
        help: Vec<String>,
        saves: Vec<String>,
        name: String,
    ) -> Self {
        let mut menu = Self::open(start_tiles, help, saves, name);
        menu.go(EscapePage::LoadList, 0);
        menu
    }

    /// Whether the open page takes typing (keys type rather than act).
    pub fn wants_text(&self) -> bool {
        self.page == EscapePage::SaveName
    }

    /// Show `page`, selecting `selected`.
    fn go(&mut self, page: EscapePage, selected: usize) {
        self.page = page;
        self.menu = MenuState::new(self.rows().len());
        self.menu.selected = selected.min(self.menu.len.saturating_sub(1));
    }

    /// Handle one input. `Back` (Esc) goes up a page, or resumes from the
    /// main page.
    pub fn handle(&mut self, input: StarstrataInput) -> EscapeEffect {
        if let Some(effect) = self.page_input(input) {
            return effect;
        }
        match self.menu.handle(input) {
            MenuAction::None => EscapeEffect::None,
            MenuAction::Close => self.back(),
            MenuAction::Activate(row) if self.dimmed()[row] => EscapeEffect::None,
            MenuAction::Activate(row) => self.activate(row),
        }
    }

    /// The menu element, centred in a `win_w` x `win_h` window.
    pub fn element(&self, win_w: u32, win_h: u32) -> UiElement {
        let rows = self.rows();
        let dimmed = self.dimmed();
        let size = match self.page {
            EscapePage::Help => help_size(rows.len(), win_h),
            _ => 1800,
        };
        UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: self.title(),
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
