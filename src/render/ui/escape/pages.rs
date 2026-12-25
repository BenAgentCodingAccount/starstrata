//! Each escape-menu page's title, rows and dimmed rows, what picking a row
//! does, and going back up a page.

use super::*;

/// Rows of the main page, in order.
pub(super) const MAIN_ROWS: [&str; 6] = ["Resume", "Save", "Load", "Help", "Settings", "Exit"];
pub(super) const ROW_RESUME: usize = 0;
pub(super) const ROW_SAVE: usize = 1;
pub(super) const ROW_LOAD: usize = 2;
pub(super) const ROW_HELP: usize = 3;
pub(super) const ROW_SETTINGS: usize = 4;
pub(super) const ROW_EXIT: usize = 5;

/// Rows of the exit question, in order.
pub(super) const CONFIRM_ROWS: [&str; 3] = ["Save and quit", "Quit", "Cancel"];
pub(super) const ROW_SAVE_AND_QUIT: usize = 0;
pub(super) const ROW_QUIT: usize = 1;
pub(super) const ROW_CANCEL: usize = 2;

/// Settings rows: the zoom, closer (fewer tiles), wider; the menus' size,
/// larger, smaller; back.
pub(super) const SETTINGS_CLOSER: usize = 1;
pub(super) const SETTINGS_WIDER: usize = 2;
pub(super) const SETTINGS_MENUS: usize = 3;
pub(super) const SETTINGS_LARGER: usize = 4;
pub(super) const SETTINGS_SMALLER: usize = 5;
pub(super) const SETTINGS_BACK: usize = 6;

impl EscapeMenu {
    /// The current page's title.
    pub(super) fn title(&self) -> String {
        match self.page {
            EscapePage::Main => "Paused".into(),
            EscapePage::Help => "Controls".into(),
            EscapePage::Settings => "Settings".into(),
            EscapePage::ConfirmExit => "Quit without saving?".into(),
            EscapePage::SaveName => "Save as".into(),
            EscapePage::ConfirmOverwrite => format!("Overwrite \"{}\"?", self.name),
            EscapePage::LoadList => "Load".into(),
            EscapePage::ConfirmLoad => {
                format!("Load \"{}\"? Unsaved progress will be lost", self.picked)
            }
        }
    }

    /// The keys, under the current page's rows.
    pub(super) fn hint(&self) -> &'static str {
        match self.page {
            EscapePage::Main => "Esc: resume",
            EscapePage::Settings => "Left/Right: change    Esc: back",
            EscapePage::SaveName => "Type a name    Enter: save    Esc: back",
            EscapePage::Help | EscapePage::LoadList => "Esc: back",
            EscapePage::ConfirmExit | EscapePage::ConfirmOverwrite | EscapePage::ConfirmLoad => "",
        }
    }

    /// The current page's rows.
    pub(super) fn rows(&self) -> Vec<String> {
        let owned = |rows: &[&str]| rows.iter().map(|s| s.to_string()).collect();
        match self.page {
            EscapePage::Main => owned(&MAIN_ROWS),
            EscapePage::Help => {
                let mut rows = self.help.clone();
                rows.push("Back".to_string());
                rows
            }
            EscapePage::Settings => vec![
                format!("Start zoom\t{}%", self.view.start_zoom),
                "Closer".to_string(),
                "Wider".to_string(),
                format!("Menu size\t{}%", self.view.menu_size),
                "Larger menus".to_string(),
                "Smaller menus".to_string(),
                "Back".to_string(),
            ],
            EscapePage::ConfirmExit => owned(&CONFIRM_ROWS),
            EscapePage::SaveName => self.save_rows(),
            EscapePage::ConfirmOverwrite => owned(&["Overwrite", "Cancel"]),
            EscapePage::LoadList => self.load_rows(),
            EscapePage::ConfirmLoad => owned(&["Load", "Cancel"]),
        }
    }

    /// Which of the current page's rows do nothing when picked.
    pub(super) fn dimmed(&self) -> Vec<bool> {
        let mut dimmed = vec![false; self.rows().len()];
        match self.page {
            EscapePage::SaveName => dimmed[saves::SAVE_ROW_SAVE] = !self.name_ok(),
            EscapePage::LoadList if self.saves.is_empty() => dimmed[0] = true,
            _ => {}
        }
        dimmed
    }

    /// Up a page: to the page that opened this one, on the row that opened
    /// it, or from the main page back to the game.
    pub(super) fn back(&mut self) -> EscapeEffect {
        let (page, row) = match self.page {
            EscapePage::Main => return EscapeEffect::Resume,
            EscapePage::Help => (EscapePage::Main, ROW_HELP),
            EscapePage::Settings => (EscapePage::Main, ROW_SETTINGS),
            EscapePage::ConfirmExit => (EscapePage::Main, ROW_EXIT),
            EscapePage::SaveName if self.then_quit => (EscapePage::ConfirmExit, ROW_SAVE_AND_QUIT),
            EscapePage::SaveName => (EscapePage::Main, ROW_SAVE),
            EscapePage::ConfirmOverwrite => (EscapePage::SaveName, 0),
            EscapePage::LoadList => (EscapePage::Main, ROW_LOAD),
            EscapePage::ConfirmLoad => {
                let row = self.saves.iter().position(|s| *s == self.picked);
                (EscapePage::LoadList, row.unwrap_or(0))
            }
        };
        self.go(page, row);
        EscapeEffect::None
    }

    /// Input a page takes before its rows: the settings' Left/Right, the
    /// save page's typing. `None` passes it on to the rows.
    pub(super) fn page_input(&mut self, input: StarstrataInput) -> Option<EscapeEffect> {
        match (self.page, input) {
            (EscapePage::Settings, StarstrataInput::Left) => Some(self.nudge(self.of_menus(), -1)),
            (EscapePage::Settings, StarstrataInput::Right) => Some(self.nudge(self.of_menus(), 1)),
            (EscapePage::SaveName, _) => self.type_input(input),
            _ => None,
        }
    }

    /// Whether the settings row selected is one of the menus' size.
    fn of_menus(&self) -> bool {
        (SETTINGS_MENUS..SETTINGS_BACK).contains(&self.menu.selected)
    }

    /// Change the menus' size (else the start zoom) by one step up or down.
    fn nudge(&mut self, menus: bool, step: i32) -> EscapeEffect {
        let (value, steps): (_, &[u32]) = match menus {
            true => (&mut self.view.menu_size, &MENU_SIZES),
            false => (&mut self.view.start_zoom, &START_ZOOMS),
        };
        let mut steps = steps.iter().copied();
        let next = match step {
            0.. => steps.find(|v| *v > *value),
            _ => steps.rfind(|v| *v < *value),
        };
        let Some(percent) = next else {
            return EscapeEffect::None;
        };
        *value = percent;
        EscapeEffect::View(self.view)
    }

    /// Pick row `row` of the current page (not a dimmed one).
    pub(super) fn activate(&mut self, row: usize) -> EscapeEffect {
        match self.page {
            EscapePage::Main => self.activate_main(row),
            // Only the last row, Back, does anything on the controls page.
            EscapePage::Help if row == self.help.len() => self.back(),
            EscapePage::Help => EscapeEffect::None,
            EscapePage::Settings => match row {
                SETTINGS_CLOSER => self.nudge(false, 1),
                SETTINGS_WIDER => self.nudge(false, -1),
                SETTINGS_LARGER => self.nudge(true, 1),
                SETTINGS_SMALLER => self.nudge(true, -1),
                SETTINGS_BACK => self.back(),
                _ => EscapeEffect::None,
            },
            EscapePage::ConfirmExit => match row {
                ROW_SAVE_AND_QUIT => self.open_save(true),
                ROW_QUIT => EscapeEffect::Quit,
                _ => self.back(),
            },
            EscapePage::SaveName => self.activate_save(row),
            EscapePage::ConfirmOverwrite => match row {
                0 => self.save_effect(),
                _ => self.back(),
            },
            EscapePage::LoadList => self.activate_load(row),
            EscapePage::ConfirmLoad => match row {
                0 => EscapeEffect::Load(self.picked.clone()),
                _ => self.back(),
            },
        }
    }

    fn activate_main(&mut self, row: usize) -> EscapeEffect {
        match row {
            ROW_RESUME => EscapeEffect::Resume,
            ROW_SAVE => self.open_save(false),
            ROW_LOAD => {
                self.go(EscapePage::LoadList, 0);
                EscapeEffect::None
            }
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
        }
    }
}
