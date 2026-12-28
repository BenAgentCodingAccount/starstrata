//! Drawing the inventory screen as UI elements: the panel, the paperdoll's
//! boxes, the panes, the mass bar, the info lines, and the popup last (the
//! window's mouse code hit-tests the last element).

use super::layout::{Layout, LINE_H};
use super::mass_bar::{bar_elements, mass_line, slowdown_line};
use super::panes::PaneLayout;
use super::paperdoll::{self, DOLL};
use super::view::{InventoryView, Pane, SlotBox};
use super::{InventoryScreen, Popup, Spot};
use crate::render::ui::theme::{self, Rgba, BODY, SMALL};
use crate::render::ui::widgets::{boxed, label, row_back, titled_window, Look, Rich};
use crate::render::ui::{Align, Rect, UiElement};

/// An item's icon in a paperdoll box, in pixels (its pictures are 32).
const SLOT_ICON: u32 = 32;
/// An item's icon in a pane row.
const ROW_ICON: u32 = 24;

/// A line of text in `r`, cut to fit.
fn text(r: Rect, size: u32, color: Rgba, words: impl Into<Rich>) -> UiElement {
    label(r, Align::Left, size, color, words)
}

/// A line around `r`, nothing in it.
fn outline(r: Rect, color: Rgba) -> UiElement {
    boxed(r, (0, 0, 0, 0), color)
}

impl InventoryScreen {
    /// Everything to draw for `view` in a `win` sized window; an open
    /// popup is the last element.
    pub fn elements(&self, view: &InventoryView, win: (u32, u32)) -> Vec<UiElement> {
        let layout = self.layout(view, win);
        let mut out = titled_window(
            layout.panel,
            crate::render::ui::Dept::Crew,
            "Inventory",
            None,
        );
        for &(slot, _, _) in &DOLL {
            let r = paperdoll::slot_rect(layout.doll, slot);
            self.slot_box(&mut out, view.slot(slot), r, view);
        }
        for (pane, at) in view.panes.iter().zip(&layout.panes) {
            self.pane(&mut out, pane, at);
        }
        self.footer(&mut out, view, &layout);
        if let Some(r) = layout.rect_of(self.cursor) {
            out.push(outline(r, theme::WARN));
            out.push(outline(r.inset(1, 1), theme::WARN));
        }
        match &self.popup {
            Some(Popup::Menu(menu)) => out.push(menu.element()),
            Some(Popup::Prompt { prompt, .. }) => out.push(prompt.element(win.0, win.1)),
            None => {}
        }
        out
    }

    fn slot_box(&self, out: &mut Vec<UiElement>, b: &SlotBox, r: Rect, view: &InventoryView) {
        let active = b.slot == view.active.slot();
        let look = if b.needs.is_some() {
            Look::Off
        } else {
            Look::on(active)
        };
        let hovered = self.hover == Some(Spot::Slot(b.slot));
        let (fill, edge, color) = look.colors(hovered);
        out.push(boxed(r, fill, edge));
        let inner = r.inset(8, 0);
        let name = if active {
            format!("{} (active)", b.name)
        } else {
            b.name.clone()
        };
        let dim = match look {
            Look::On => theme::TEXT,
            Look::Off => theme::TEXT_OFF,
            _ => theme::TEXT_DIM,
        };
        let line = |y: i32, h: i32, w: u32| Rect::new(inner.x, r.y + y, w as i32, h);
        out.push(text(line(4, 20, inner.w), SMALL, dim, name));
        if let Some(item) = &b.item {
            // The icon at the box's right, the name beside it.
            let room = match item.sprite {
                Some(sprite) => {
                    out.push(UiElement::Sprite {
                        x: r.right() - SLOT_ICON as i32 - 4,
                        y: r.bottom() - SLOT_ICON as i32 - 4,
                        size: SLOT_ICON,
                        sprite,
                        tint: None,
                    });
                    r.w - 16 - SLOT_ICON
                }
                None => inner.w,
            };
            let name = match look {
                Look::Normal => item.rich_label(),
                _ => item.label().into(),
            };
            out.push(text(line(26, 22, room), BODY, color, name));
        } else if view.wielded && view.free_hand() == Some(b.slot) {
            // The other hand has hold of the gun.
            let gun = view.held().map_or("", |i| i.name.as_str());
            let words = format!("(on the {gun})");
            out.push(text(line(26, 22, inner.w), BODY, dim, words));
        }
    }

    fn pane(&self, out: &mut Vec<UiElement>, pane: &Pane, at: &PaneLayout) {
        out.push(boxed(at.rect, theme::WELL, theme::EDGE));
        let header = at.header.inset(10, 0);
        out.push(text(header, BODY, theme::TEXT_HEADING, pane.header()));
        let rule = Rect {
            y: at.header.bottom() - 2,
            h: 1,
            ..at.header
        };
        out.push(crate::render::ui::filled(rule, theme::EDGE));
        if pane.rows.is_empty() {
            let line = Rect::new(header.x, at.header.bottom(), header.w as i32, 30);
            out.push(text(line, BODY, theme::TEXT_OFF, "Empty"));
        }
        for (i, (row, r)) in pane.rows.iter().zip(&at.rows).enumerate() {
            let spot = Spot::Pane {
                container: pane.container,
                row: Some(i),
            };
            out.extend(row_back(r.inset(3, 1), false, self.hover == Some(spot)));
            let mark = if row.storage.is_some() { "+ " } else { "" };
            // A small icon before the name (its place kept when it has none,
            // so names line up).
            if let Some(sprite) = row.sprite {
                out.push(UiElement::Sprite {
                    x: r.x + 8,
                    y: r.y + (r.h as i32 - ROW_ICON as i32) / 2,
                    size: ROW_ICON,
                    sprite,
                    tint: None,
                });
            }
            let indent = 16 + ROW_ICON as i32;
            let line = Rect::new(r.x + indent, r.y, r.w as i32 - indent - 8, r.h as i32);
            let words = Rich::from(mark).then(&row.rich_label());
            out.push(text(line, BODY, theme::TEXT, words));
        }
    }

    fn footer(&self, out: &mut Vec<UiElement>, view: &InventoryView, layout: &Layout) {
        out.extend(bar_elements(layout.bar, &view.load));
        let (x, y) = layout.lines;
        let line = |i: i32| Rect::new(x, y + i * LINE_H, layout.bar.w as i32, LINE_H);
        out.push(text(line(0), BODY, theme::TEXT, mass_line(&view.load)));
        out.push(text(
            line(1),
            BODY,
            theme::TEXT_DIM,
            slowdown_line(&view.load),
        ));
        out.push(text(
            line(2),
            BODY,
            theme::TEXT_HEADING,
            self.info_line(view),
        ));
        // Why the last move was refused, else how to move things.
        let (color, words) = match &self.refusal {
            Some(refusal) => (theme::BAD, refusal.as_str()),
            None => (
                theme::TEXT_OFF,
                "Click: take or put. Right-click: menu. X: swap hands. Drag the title to move.",
            ),
        };
        let size = if self.refusal.is_some() { BODY } else { SMALL };
        out.push(text(line(3), size, color, words));
    }
}
