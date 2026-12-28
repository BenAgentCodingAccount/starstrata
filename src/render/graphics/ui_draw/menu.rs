//! A [`UiElement::Menu`]: where its parts are ([`MenuLayout`]), what of it
//! the mouse is on ([`menu_hit`]) and drawing it. All three use the one
//! layout, so a click lands on the row the player sees.

use super::draw_ui;
use super::frame::draw_label;
use crate::render::graphics::camera::Camera;
use crate::render::graphics::canvas::Canvas;
use crate::render::graphics::font_renderer::FontRenderer;
use crate::render::graphics::framebuffer::Color;
use crate::render::graphics_errors::GraphicsError;
use crate::render::ui::widgets::{self, row_back, Look, Rich};
use crate::render::ui::{theme, Align, Face, MenuLook, Rect, UiElement};

/// Where a menu's parts are, as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuLayout {
    /// The whole window.
    pub panel: Rect,
    /// The close button, when the menu has one.
    pub close: Option<Rect>,
    /// The rows shown now, by their number.
    pub rows: Vec<(usize, Rect)>,
    /// The hint's line.
    pub hint: Option<Rect>,
    /// With more rows than fit.
    pub pager: Option<Pager>,
}

/// The buttons that turn a long menu's page, and where each leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pager {
    pub back: Rect,
    pub on: Rect,
    /// The page shown, from 0, and how many there are.
    pub page: usize,
    pub pages: usize,
    /// Rows on a full page.
    pub per_page: usize,
}

/// Where a pointer at a framebuffer pixel lands on a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHit {
    /// Off the menu's panel.
    Outside,
    /// On the panel but on no row (the title, padding or below the rows).
    Panel,
    /// On the close button.
    Close,
    /// On row `n`.
    Row(usize),
    /// On a button that shows the page row `n` starts.
    Page(usize),
}

/// A menu's fields.
struct Parts<'a> {
    title: &'a str,
    rows: &'a [Rich],
    dimmed: &'a [bool],
    selected: Option<usize>,
    size: u32,
    closable: bool,
    look: MenuLook,
    hint: &'a str,
}

fn parts(element: &UiElement) -> Option<Parts<'_>> {
    let UiElement::Menu {
        title,
        rows,
        dimmed,
        selected,
        size,
        closable,
        look,
        hint,
        ..
    } = element
    else {
        return None;
    };
    Some(Parts {
        title,
        rows,
        dimmed,
        selected: *selected,
        size: *size,
        closable: *closable,
        look: *look,
        hint,
    })
}

/// A row's text and what goes at its right end.
fn split(row: &str) -> (&str, &str) {
    row.split_once('\t').unwrap_or((row, ""))
}

/// Space between a row's text and what is at its right end.
const BETWEEN: i32 = 36;
/// Space between two columns.
const COLUMN_GAP: i32 = 28;
const HINT_H: i32 = 26;
const PAGER_H: i32 = 34;

/// Lay `element`, a menu, out in a window of `win`: `None` for any other
/// element.
pub fn element_menu_layout(
    font: &FontRenderer,
    element: &UiElement,
    win: (u32, u32),
) -> Option<MenuLayout> {
    let UiElement::Menu { anchor, x, y, .. } = element else {
        return None;
    };
    let m = parts(element)?;
    let size = m.size as f32 / 100.0;
    let width = |text: &str| font.measure_in(Face::of(text), text, size).0 as i32;
    let line_h = font.line_height(size) as i32;
    // A row's height, the space under it and beside its text.
    let (row_h, gap, side) = match m.look {
        MenuLook::List => (line_h + 12, 2, 10),
        MenuLook::Buttons | MenuLook::Across => (line_h + 18, theme::GAP + 2, 16),
        MenuLook::Reference => (line_h + 3, 0, 0),
        MenuLook::Text => (line_h + 6, 0, 0),
    };
    let row_w = |row: &Rich| {
        let (left, right) = split(row);
        let right = match right {
            "" => 0,
            text => BETWEEN + width(text),
        };
        width(left) + right + 2 * side
    };
    let widest = m.rows.iter().map(row_w).max().unwrap_or(0);

    let title_h = if m.title.is_empty() {
        0
    } else {
        theme::TITLE_H + 1
    };
    let hint_h = if m.hint.is_empty() { 0 } else { HINT_H };
    let pad = theme::PAD;
    let most_h = win.1 as i32 - 2 * theme::SCREEN_MARGIN - title_h - hint_h - 2 * pad;
    let step = row_h + gap;
    let count = m.rows.len();

    // How many rows are shown, and in how many columns.
    let body = match m.look {
        // The button at the end is under the columns.
        MenuLook::Reference => count.saturating_sub(1),
        _ => count,
    };
    let button_h = line_h + 18;
    let mut columns = 1;
    if m.look == MenuLook::Reference {
        let room = ((most_h - button_h - pad) / step).max(1) as usize;
        columns = body.div_ceil(room).clamp(1, 4);
    }
    let fits = ((most_h + gap) / step).max(1) as usize;
    let paged = matches!(m.look, MenuLook::List | MenuLook::Buttons) && count > fits;
    let per_page = if paged {
        (((most_h - PAGER_H + gap) / step).max(1) as usize).min(count)
    } else {
        count.max(1)
    };
    let page = m.selected.unwrap_or(0).min(count.saturating_sub(1)) / per_page;

    let least_w = match m.look {
        MenuLook::Buttons | MenuLook::Across => 340,
        _ if m.closable => 320,
        _ => 200,
    };
    let title = widgets::title_words(m.title);
    let title_w = font.measure_text(&title, theme::TITLE as f32 / 100.0).0 as i32
        + if m.closable { theme::TITLE_H } else { 0 };
    let hint_w = font.measure_text(m.hint, theme::SMALL as f32 / 100.0).0 as i32;
    let rows_w = match m.look {
        MenuLook::Across => (widest + gap) * count as i32 - gap,
        _ => widest * columns as i32 + COLUMN_GAP * (columns as i32 - 1),
    };
    let most_w = win.0 as i32 - 2 * theme::SCREEN_MARGIN - 2 * pad;
    let inner_w = rows_w
        .max(title_w)
        .max(hint_w)
        .max(least_w)
        .min(most_w.max(1));
    let shown_lines = match m.look {
        MenuLook::Across => 1,
        MenuLook::Reference => body.div_ceil(columns),
        _ => per_page.min(count),
    } as i32;
    let mut rows_h = (shown_lines * step - gap).max(0);
    if m.look == MenuLook::Reference {
        rows_h += pad + button_h;
    }
    let pager_h = if paged { PAGER_H } else { 0 };
    let h = title_h + 2 * pad + rows_h + pager_h + hint_h;
    let w = inner_w + 2 * pad;
    let (px, py) = super::place(*anchor, *x, *y, w as u32, h as u32);
    // Always whole on screen.
    let keep = |at: i32, size: i32, all: u32| at.min(all as i32 - size - 6).max(0);
    let panel = Rect::new(keep(px, w, win.0), keep(py, h, win.1), w, h);

    let (left, top) = (panel.x + pad, panel.y + title_h + pad);
    let mut rows = Vec::with_capacity(count);
    match m.look {
        MenuLook::Across => {
            let each = (inner_w + gap) / (count.max(1) as i32) - gap;
            for i in 0..count {
                let x = left + i as i32 * (each + gap);
                rows.push((i, Rect::new(x, top, each, row_h)));
            }
        }
        MenuLook::Reference => {
            let each = (inner_w - COLUMN_GAP * (columns as i32 - 1)) / columns as i32;
            for i in 0..body {
                let (column, line) = (i as i32 / shown_lines, i as i32 % shown_lines);
                let x = left + column * (each + COLUMN_GAP);
                rows.push((i, Rect::new(x, top + line * step, each, row_h)));
            }
            if count > 0 {
                let under = top + shown_lines * step + pad;
                rows.push((body, Rect::new(left, under, inner_w, button_h)));
            }
        }
        _ => {
            let first = page * per_page;
            for (line, i) in (first..count.min(first + per_page)).enumerate() {
                let y = top + line as i32 * step;
                rows.push((i, Rect::new(left, y, inner_w, row_h)));
            }
        }
    }
    let under = top + rows_h;
    let pager = paged.then(|| Pager {
        back: Rect::new(left, under + 4, 44, PAGER_H - 4),
        on: Rect::new(left + inner_w - 44, under + 4, 44, PAGER_H - 4),
        page,
        pages: count.div_ceil(per_page),
        per_page,
    });
    let hint = (hint_h > 0).then(|| Rect::new(left, panel.bottom() - HINT_H - 4, inner_w, HINT_H));
    Some(MenuLayout {
        panel,
        close: m.closable.then(|| widgets::close_button(panel)),
        rows,
        hint,
        pager,
    })
}

/// Where a pointer at framebuffer pixel `(px, py)` of a window of `win`
/// lands on a menu element ([`MenuHit::Outside`] for any other element).
pub fn menu_hit(
    font: &FontRenderer,
    element: &UiElement,
    win: (u32, u32),
    (px, py): (i32, i32),
) -> MenuHit {
    let Some(layout) = element_menu_layout(font, element, win) else {
        return MenuHit::Outside;
    };
    if !layout.panel.contains(px, py) {
        return MenuHit::Outside;
    }
    if layout.close.is_some_and(|c| c.contains(px, py)) {
        return MenuHit::Close;
    }
    if let Some(p) = layout.pager {
        if p.back.contains(px, py) {
            return MenuHit::Page((p.page + p.pages - 1) % p.pages * p.per_page);
        }
        if p.on.contains(px, py) {
            return MenuHit::Page((p.page + 1) % p.pages * p.per_page);
        }
    }
    let row = layout.rows.iter().find(|(_, r)| r.contains(px, py));
    row.map_or(MenuHit::Panel, |&(i, _)| MenuHit::Row(i))
}

/// Draw `element`, a menu.
pub(super) fn draw_menu<C: Canvas + ?Sized>(
    element: &UiElement,
    font: &mut FontRenderer,
    fb: &mut C,
) -> Result<(), GraphicsError> {
    let win = (fb.canvas_width(), fb.canvas_height());
    let (Some(layout), Some(m)) = (element_menu_layout(font, element, win), parts(element)) else {
        return Ok(());
    };
    if m.rows.is_empty() && m.title.is_empty() {
        return Ok(());
    }
    let mut under = if m.title.is_empty() {
        vec![widgets::window(layout.panel)]
    } else if layout.close.is_some() {
        widgets::titled_window(layout.panel, crate::render::ui::Dept::None, m.title, None)
    } else {
        widgets::plain_titled_window(layout.panel, crate::render::ui::Dept::None, m.title)
    };
    if let Some(hint) = layout.hint {
        let (size, color) = (theme::SMALL, theme::TEXT_DIM);
        under.push(widgets::label(hint, Align::Centre, size, color, m.hint));
    }
    if let Some(p) = layout.pager {
        under.extend(widgets::button(p.back, "←", Look::Normal, false));
        under.extend(widgets::button(p.on, "→", Look::Normal, false));
        let between = Rect::new(
            p.back.right(),
            p.back.y,
            p.on.x - p.back.right(),
            PAGER_H - 4,
        );
        let text = format!("Page {} of {}", p.page + 1, p.pages);
        let (size, color) = (theme::SMALL, theme::TEXT_DIM);
        under.push(widgets::label(between, Align::Centre, size, color, text));
    }
    // Menus hold nothing of the world's: any camera does.
    let camera = Camera::new(win.0.max(1), win.1.max(1));
    draw_ui(&under, &camera, font, fb, None)?;
    for &(i, r) in &layout.rows {
        let off = m.dimmed.get(i).copied().unwrap_or(false);
        let chosen = m.selected == Some(i);
        let last = i + 1 == m.rows.len();
        let button = matches!(m.look, MenuLook::Buttons | MenuLook::Across)
            || (m.look == MenuLook::Reference && last);
        let back = if button {
            let look = match (off, chosen) {
                (true, _) => Look::Off,
                (false, on) => Look::on(on),
            };
            widgets::button_back(r, look, false)
        } else if m.look == MenuLook::List {
            row_back(r, chosen && !off, chosen && off)
        } else {
            Vec::new()
        };
        draw_ui(&back, &camera, font, fb, None)?;
        draw_row(&m, i, r, (button, off), font, fb)?;
    }
    Ok(())
}

/// Row `i`'s words in `r`.
fn draw_row<C: Canvas + ?Sized>(
    m: &Parts<'_>,
    i: usize,
    r: Rect,
    (button, off): (bool, bool),
    font: &mut FontRenderer,
    fb: &mut C,
) -> Result<(), GraphicsError> {
    let row = &m.rows[i];
    // What can't be picked is grey all over; what is chosen is on a bright
    // back, where only plain text is clear.
    let plain = off || button || m.selected == Some(i);
    let (left, right) = if plain { row.unmarked() } else { row.clone() }.split_tab();
    let size = m.size as f32 / 100.0;
    // In lines to read, one that starts at the edge and ends in a colon
    // heads those after it.
    let heads = !button && m.look != MenuLook::List && left.ends_with(':') && right.is_empty();
    let color = match (off, heads) {
        (true, _) => theme::TEXT_OFF,
        (_, true) => theme::TEXT_HEADING,
        _ => theme::TEXT,
    };
    let side = match m.look {
        _ if button => 16,
        MenuLook::List => 10,
        _ => 0,
    };
    let inner = r.inset(side, 0);
    let align = if button && right.is_empty() {
        Align::Centre
    } else {
        Align::Left
    };
    // What is at the right end is never cut; the text before it may be.
    let right_w = font.measure_in(Face::of(&right), &right, size).0;
    let room = if right.is_empty() { 0 } else { right_w + 12 };
    let text = Rect {
        w: inner.w.saturating_sub(room),
        ..inner
    };
    let face = (Face::of(&left), size);
    draw_label(fb, font, text, align, face, Color::from(color), &left)?;
    if right.is_empty() {
        return Ok(());
    }
    let color = match (off, m.selected == Some(i)) {
        (true, _) => theme::TEXT_OFF,
        (_, true) => theme::TEXT,
        _ => theme::TEXT_DIM,
    };
    let end = Rect {
        x: inner.right() - right_w as i32 - 1,
        w: right_w + 1,
        ..inner
    };
    draw_label(
        fb,
        font,
        end,
        Align::Right,
        (Face::of(&right), size),
        Color::from(color),
        &right,
    )?;
    Ok(())
}
