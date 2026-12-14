//! The inventory screen as plain text, for the terminal: every slot in
//! paperdoll order, the open panes, the load, and an open popup. The
//! cursor's line starts with `>`.

use super::mass_bar::{mass_line, slowdown_line};
use super::paperdoll::DOLL;
use super::view::InventoryView;
use super::{InventoryScreen, Popup, Spot};
use crate::render::ui::PromptButton;

impl InventoryScreen {
    /// The screen's lines.
    pub fn text_lines(&self, view: &InventoryView) -> Vec<String> {
        let mark = |spot: Spot| if self.cursor == spot { "> " } else { "  " };
        let mut lines = vec![
            "Inventory: arrows move, Enter take/put, M menu, X swap hands, I close".to_string(),
        ];
        for &(slot, _, _) in &DOLL {
            let b = view.slot(slot);
            let active = if slot == view.active.slot() { "*" } else { "" };
            let item = b.item.as_ref().map_or("-".to_string(), |i| i.label());
            let needs = b
                .needs
                .map_or(String::new(), |n| format!(" (needs {})", view.slot(n).name));
            lines.push(format!(
                "{}{}{}: {}{}",
                mark(Spot::Slot(slot)),
                b.name,
                active,
                item,
                needs
            ));
        }
        for pane in &view.panes {
            let header = Spot::Pane {
                container: pane.container,
                row: None,
            };
            lines.push(format!("{}[{}]", mark(header), pane.header()));
            for (i, row) in pane.rows.iter().enumerate() {
                let spot = Spot::Pane {
                    container: pane.container,
                    row: Some(i),
                };
                lines.push(format!("{}  {}. {}", mark(spot), i + 1, row.label()));
            }
        }
        lines.push(format!(
            "{}; {}",
            mass_line(&view.load),
            slowdown_line(&view.load)
        ));
        lines.push(self.info_line(view));
        if let Some(refusal) = &self.refusal {
            lines.push(format!("! {refusal}"));
        }
        lines.extend(self.popup_lines());
        lines
    }

    fn popup_lines(&self) -> Vec<String> {
        match &self.popup {
            None => Vec::new(),
            Some(Popup::Menu(menu)) => {
                let mut lines = vec![format!("-- {} (Enter pick, Esc close) --", menu.title)];
                for (i, row) in menu.rows.iter().enumerate() {
                    let at = if i == menu.menu.selected { "> " } else { "  " };
                    let dim = if row.refused.is_some() {
                        " (can't)"
                    } else {
                        ""
                    };
                    lines.push(format!("{at}{}{dim}", row.label));
                }
                lines
            }
            Some(Popup::Prompt { prompt, .. }) => {
                let button = PromptButton::ALL[prompt.selected.min(PromptButton::ALL.len() - 1)];
                vec![format!(
                    "-- {} {} / {} (Left/Right, digits, Enter; on {:?}) --",
                    prompt.label, prompt.value, prompt.max, button
                )]
            }
        }
    }
}
