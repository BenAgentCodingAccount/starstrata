//! The escape menu's save and load pages: typing a name (and confirming an
//! overwrite), and picking a save to load (and confirming it). Reading and
//! writing the files is the caller's; these pages only return
//! [`EscapeEffect::Save`] and [`EscapeEffect::Load`].

use super::*;
use crate::launcher::named_saves::{save_name_char, valid_save_name, MAX_SAVE_NAME};

/// Save-page rows: the name field, Save, Cancel.
pub(super) const SAVE_ROW_SAVE: usize = 1;
const SAVE_ROW_CANCEL: usize = 2;

impl EscapeMenu {
    /// Open the save page (from Save, or from "Save and quit" when
    /// `then_quit`), on the Save row.
    pub(super) fn open_save(&mut self, then_quit: bool) -> EscapeEffect {
        self.then_quit = then_quit;
        self.go(EscapePage::SaveName, SAVE_ROW_SAVE);
        EscapeEffect::None
    }

    /// Whether the typed name can be saved under.
    pub(super) fn name_ok(&self) -> bool {
        valid_save_name(&self.name)
    }

    /// The save page's rows: the field with a cursor, Save, Cancel.
    pub(super) fn save_rows(&self) -> Vec<String> {
        vec![
            format!("Name: {}_", self.name),
            "Save".to_string(),
            "Cancel".to_string(),
        ]
    }

    /// Typing on the save page: a character the name may hold is added
    /// (up to the longest name), Backspace takes the last one off. Other
    /// input goes to the rows.
    pub(super) fn type_input(&mut self, input: StarstrataInput) -> Option<EscapeEffect> {
        match input {
            StarstrataInput::TextChar(c) => {
                let room = self.name.chars().count() < MAX_SAVE_NAME;
                // No leading space: it would make the name invalid.
                let leading_space = c == ' ' && self.name.is_empty();
                if save_name_char(c) && room && !leading_space {
                    self.name.push(c);
                }
                Some(EscapeEffect::None)
            }
            StarstrataInput::TextBackspace => {
                self.name.pop();
                Some(EscapeEffect::None)
            }
            _ => None,
        }
    }

    /// Pick a save-page row: the field or Save saves (asking first if the
    /// name is taken), Cancel goes back.
    pub(super) fn activate_save(&mut self, row: usize) -> EscapeEffect {
        if row == SAVE_ROW_CANCEL {
            return self.back();
        }
        // The field row is never dimmed; a trailing space is trimmed off.
        self.name = self.name.trim_end().to_string();
        if !self.name_ok() {
            return EscapeEffect::None;
        }
        if self.saves.contains(&self.name) {
            self.go(EscapePage::ConfirmOverwrite, 1);
            return EscapeEffect::None;
        }
        self.save_effect()
    }

    /// Save under the typed name.
    pub(super) fn save_effect(&self) -> EscapeEffect {
        EscapeEffect::Save {
            name: self.name.clone(),
            then_quit: self.then_quit,
        }
    }

    /// The load page's rows: every save, newest first, then Back.
    pub(super) fn load_rows(&self) -> Vec<String> {
        let mut rows = if self.saves.is_empty() {
            vec!["No saves yet".to_string()]
        } else {
            self.saves.clone()
        };
        rows.push("Back".to_string());
        rows
    }

    /// Pick a load-page row: a save asks before loading it; Back goes back.
    pub(super) fn activate_load(&mut self, row: usize) -> EscapeEffect {
        match self.saves.get(row) {
            Some(name) => {
                self.picked = name.clone();
                self.go(EscapePage::ConfirmLoad, 1);
                EscapeEffect::None
            }
            None => self.back(),
        }
    }
}
