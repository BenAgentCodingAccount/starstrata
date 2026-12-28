//! The escape menu: Esc with no screen open pauses the game and opens it.
//! Its pages are the main list (Resume, Save, Load, Help, Settings, Exit),
//! the controls list, the settings, the exit question, and the save and
//! load pages (`saves.rs`). Each page's rows and what picking one does are
//! in `pages.rs`.

use super::*;

mod pages;
mod saves;

/// What the start zoom can be, in percent of the art's own size: at 100 it
/// is drawn dot for dot.
pub const START_ZOOMS: [u32; 7] = [50, 75, 100, 125, 150, 200, 300];
/// What the menu size can be, in percent of the size Windows shows things
/// at.
pub const MENU_SIZES: [u32; 8] = [75, 90, 100, 110, 125, 150, 175, 200];

/// How large things are shown, as set on the settings page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewSettings {
    /// The zoom a game starts at: one of [`START_ZOOMS`].
    pub start_zoom: u32,
    /// How large the menus are: one of [`MENU_SIZES`].
    pub menu_size: u32,
    /// Whether a serious alert drops the game to 1x (set in the alerts
    /// window).
    pub slow_on_alert: bool,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self {
            start_zoom: 100,
            menu_size: 100,
            slow_on_alert: true,
        }
    }
}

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
    /// The settings changed to these: keep them.
    View(ViewSettings),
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
    /// The settings page's.
    pub view: ViewSettings,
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
    pub fn open(view: ViewSettings, help: Vec<String>, saves: Vec<String>, name: String) -> Self {
        let mut menu = Self {
            page: EscapePage::Main,
            menu: MenuState::new(0),
            view,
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
        view: ViewSettings,
        help: Vec<String>,
        saves: Vec<String>,
        name: String,
    ) -> Self {
        let mut menu = Self::open(view, help, saves, name);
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
        let (look, size) = match self.page {
            EscapePage::Help => (MenuLook::Reference, theme::BODY),
            EscapePage::LoadList => (MenuLook::List, 1800),
            _ => (MenuLook::Buttons, 1800),
        };
        UiElement::Menu {
            anchor: Anchor::Center,
            x: (win_w / 2) as i32,
            y: win_h / 2,
            title: self.title(),
            rows: super::widgets::plain_lines(rows),
            dimmed,
            selected: Some(self.menu.selected),
            size,
            closable: true,
            look,
            hint: self.hint().to_string(),
        }
    }
}

#[cfg(test)]
mod tests;
