//! Drawing the inventory screen as UI elements: the panel, the paperdoll's
//! boxes, the panes, the mass bar, the info lines, and the popup last (the
//! window's mouse code hit-tests the last element).

use super::layout::{Layout, Rect, LINE_H};
use super::mass_bar::{bar_elements, mass_line, slowdown_line};
use super::panes::{PaneLayout, HEADER_H};
use super::paperdoll::{self, DOLL};
use super::view::{InventoryView, Pane, SlotBox};
use super::{InventoryScreen, Popup, Spot};
use crate::render::ui::UiElement;

type Rgba = (u8, u8, u8, u8);

const PANEL: Rgba = (12, 14, 22, 235);
const TITLE_BAR: Rgba = (28, 32, 46, 245);
const BOX: Rgba = (40, 44, 60, 240);
const BOX_HOVER: Rgba = (58, 64, 86, 240);
const BOX_ACTIVE: Rgba = (54, 84, 150, 250);
const BOX_DIM: Rgba = (24, 24, 30, 240);
const CURSOR: Rgba = (240, 200, 80, 255);
const LABEL: Rgba = (150, 160, 180, 255);
const LABEL_DIM: Rgba = (85, 85, 95, 255);
const TEXT: Rgba = (255, 255, 255, 255);
const TEXT_DIM: Rgba = (120, 120, 130, 255);
const HEADER: Rgba = (200, 210, 240, 255);
const ROW_HOVER: Rgba = (50, 56, 76, 220);
const REFUSAL: Rgba = (255, 120, 100, 255);

/// An item's icon in a paperdoll box, in pixels (its pictures are 32).
const SLOT_ICON: u32 = 32;
/// An item's icon in a pane row.
const ROW_ICON: u32 = 16;

/// Small text (slot names), in hundredths of a pixel.
const SMALL: u32 = 1100;
/// Normal text.
const NORMAL: u32 = 1300;
/// The title.
const TITLE: u32 = 1600;

/// `text` cut to fit `w` pixels at `size` (an average glyph is a bit over
/// half the size wide), ending in `..` when cut.
pub fn fit(text: &str, w: u32, size: u32) -> String {
    let max = (u64::from(w) * 10_000 / (u64::from(size) * 56)) as usize;
    if text.chars().count() <= max {
        return text.to_string();
    }
    let kept: String = text.chars().take(max.saturating_sub(2)).collect();
    format!("{kept}..")
}

fn panel(r: Rect, fill: Rgba) -> UiElement {
    UiElement::Panel {
        x: r.x,
        y: r.y.max(0) as u32,
        w: r.w,
        h: r.h,
        fill,
    }
}

fn text(x: i32, y: i32, size: u32, color: Rgba, text: String) -> UiElement {
    UiElement::Text {
        x,
        y: y.max(0) as u32,
        size,
        color,
        text,
    }
}

/// A 2-pixel outline around `r`.
fn outline(r: Rect, color: Rgba) -> [UiElement; 4] {
    let t = 2;
    [
        panel(Rect { h: t, ..r }, color),
        panel(
            Rect {
                y: r.bottom() - t as i32,
                h: t,
                ..r
            },
            color,
        ),
        panel(Rect { w: t, ..r }, color),
        panel(
            Rect {
                x: r.right() - t as i32,
                w: t,
                ..r
            },
            color,
        ),
    ]
}

impl InventoryScreen {
    /// Everything to draw for `view` in a `win` sized window; an open
    /// popup is the last element.
    pub fn elements(&self, view: &InventoryView, win: (u32, u32)) -> Vec<UiElement> {
        let layout = self.layout(view, win);
        let mut out = vec![
            panel(layout.panel, PANEL),
            panel(layout.title_bar, TITLE_BAR),
        ];
        let title_w = (layout.collapse.x - layout.title.0).max(0) as u32;
        out.push(text(
            layout.title.0,
            layout.title.1,
            TITLE,
            TEXT,
            fit(
                "Inventory  (click: take/put, right click: menu, X: swap hands, drag here to move)",
                title_w,
                TITLE,
            ),
        ));
        out.push(panel(layout.collapse, BOX_HOVER));
        let c = layout.collapse;
        out.push(panel(
            Rect {
                x: c.x + 5,
                y: c.y + c.h as i32 / 2 - 1,
                w: c.w - 10,
                h: 2,
            },
            TEXT,
        ));
        for &(slot, _, _) in &DOLL {
            let r = paperdoll::slot_rect(layout.doll, slot);
            self.slot_box(&mut out, view.slot(slot), r, view);
        }
        for (pane, at) in view.panes.iter().zip(&layout.panes) {
            self.pane(&mut out, pane, at);
        }
        self.footer(&mut out, view, &layout);
        if let Some(r) = layout.rect_of(self.cursor) {
            out.extend(outline(r, CURSOR));
        }
        match &self.popup {
            Some(Popup::Menu(menu)) => out.push(menu.element()),
            Some(Popup::Prompt { prompt, .. }) => out.push(prompt.element(win.0, win.1)),
            None => {}
        }
        out
    }

    fn slot_box(&self, out: &mut Vec<UiElement>, b: &SlotBox, r: Rect, view: &InventoryView) {
        let fill = if b.needs.is_some() {
            BOX_DIM
        } else if b.slot == view.active.slot() {
            BOX_ACTIVE
        } else if self.hover == Some(Spot::Slot(b.slot)) {
            BOX_HOVER
        } else {
            BOX
        };
        out.push(panel(r, fill));
        let dim = b.needs.is_some();
        let name = if b.slot == view.active.slot() {
            format!("{} (active)", b.name)
        } else {
            b.name.clone()
        };
        let label = if dim { LABEL_DIM } else { LABEL };
        out.push(text(
            r.x + 4,
            r.y + 2,
            SMALL,
            label,
            fit(&name, r.w - 8, SMALL),
        ));
        if let Some(item) = &b.item {
            let color = if dim { TEXT_DIM } else { TEXT };
            // The icon at the box's right, the name beside it.
            let room = match item.sprite {
                Some(sprite) => {
                    out.push(UiElement::Sprite {
                        x: r.right() - SLOT_ICON as i32 - 4,
                        y: r.y + (r.h as i32 - SLOT_ICON as i32) / 2,
                        size: SLOT_ICON,
                        sprite,
                    });
                    r.w - 12 - SLOT_ICON
                }
                None => r.w - 8,
            };
            let shown = fit(&item.label(), room, NORMAL);
            out.push(text(r.x + 4, r.y + 19, NORMAL, color, shown));
        } else if view.wielded && view.free_hand() == Some(b.slot) {
            // The other hand has hold of the gun.
            let gun = view.held().map_or("", |i| i.name.as_str());
            let shown = fit(&format!("(on the {gun})"), r.w - 8, NORMAL);
            out.push(text(r.x + 4, r.y + 19, NORMAL, TEXT_DIM, shown));
        }
    }

    fn pane(&self, out: &mut Vec<UiElement>, pane: &Pane, at: &PaneLayout) {
        out.push(panel(at.rect, (30, 34, 48, 235)));
        let header = fit(&pane.header(), at.header.w - 8, NORMAL);
        out.push(text(
            at.header.x + 4,
            at.header.y + 3,
            NORMAL,
            HEADER,
            header,
        ));
        out.push(panel(
            Rect {
                y: at.header.y + HEADER_H as i32 - 2,
                h: 1,
                ..at.header
            },
            (100, 100, 120, 255),
        ));
        if pane.rows.is_empty() {
            let y = at.header.bottom() + 1;
            out.push(text(at.rect.x + 8, y, NORMAL, TEXT_DIM, "(empty)".into()));
        }
        for (i, (row, r)) in pane.rows.iter().zip(&at.rows).enumerate() {
            let spot = Spot::Pane {
                container: pane.container,
                row: Some(i),
            };
            if self.hover == Some(spot) {
                out.push(panel(*r, ROW_HOVER));
            }
            let mark = if row.storage.is_some() { "+ " } else { "" };
            // A small icon before the name (its place kept when it has none,
            // so names line up).
            if let Some(sprite) = row.sprite {
                out.push(UiElement::Sprite {
                    x: r.x + 6,
                    y: r.y + (r.h as i32 - ROW_ICON as i32) / 2,
                    size: ROW_ICON,
                    sprite,
                });
            }
            let indent = 10 + ROW_ICON as i32;
            let label = fit(
                &format!("{mark}{}", row.label()),
                r.w - 4 - indent as u32,
                NORMAL,
            );
            out.push(text(r.x + indent, r.y + 1, NORMAL, TEXT, label));
        }
    }

    fn footer(&self, out: &mut Vec<UiElement>, view: &InventoryView, layout: &Layout) {
        out.extend(bar_elements(layout.bar, &view.load));
        let (x, y) = layout.lines;
        out.push(text(x, y, NORMAL, TEXT, mass_line(&view.load)));
        out.push(text(x, y + LINE_H, NORMAL, TEXT, slowdown_line(&view.load)));
        out.push(text(
            x,
            y + 2 * LINE_H,
            NORMAL,
            HEADER,
            self.info_line(view),
        ));
        if let Some(refusal) = &self.refusal {
            out.push(text(x, y + 3 * LINE_H, NORMAL, REFUSAL, refusal.clone()));
        }
    }
}
