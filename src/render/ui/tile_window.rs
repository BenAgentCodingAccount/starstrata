//! The window of what lies on a tile and in its containers: a card for each
//! stack, under a heading for where it is. A click on a card asks about it.

use super::widgets::{self, boxed, button, button_width, heading, label, titled_window, Look};
use super::{theme, Align, ItemIcons, Rect, UiElement};
use crate::game::view::{TileItem, TileThings};

const W: i32 = 900;
const COLUMNS: usize = 3;
const CARD_H: i32 = 52;
const ICON: i32 = 40;
const HEAD_H: i32 = 30;
const NOTE_H: i32 = 26;
/// How high a page's lines may be: with the title and the buttons they fit
/// the smallest window.
const PAGE_H: i32 = 560;

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileHit {
    Outside,
    /// The window, on nothing that does anything.
    Panel,
    Close,
    /// The stack with this id.
    Item(u64),
    /// The next page, round to the first again.
    NextPage,
}

/// A line of the window.
enum Line<'a> {
    Head(String),
    Note(&'static str),
    Cards(&'a [TileItem]),
}

impl Line<'_> {
    fn height(&self) -> i32 {
        match self {
            Line::Head(_) => HEAD_H,
            Line::Note(_) => NOTE_H,
            Line::Cards(_) => CARD_H + theme::GAP,
        }
    }
}

/// The window's pages of lines. A group that goes on over a page has its
/// heading there again.
fn pages(things: &TileThings) -> Vec<Vec<Line<'_>>> {
    let mut groups: Vec<(String, &[TileItem])> = Vec::new();
    if !things.lying.is_empty() {
        groups.push(("Lying here".to_string(), &things.lying));
    }
    for stored in things.stored.iter().flatten() {
        let used = &stored.used;
        let pct = used.used_ml * 100 / u64::from(used.capacity_ml).max(1);
        groups.push((
            format!("In the {}, {pct}% full", stored.name),
            &stored.items,
        ));
    }
    let mut out: Vec<Vec<Line>> = vec![Vec::new()];
    let mut left = PAGE_H;
    for (title, items) in groups {
        let rows: Vec<Line> = match items.is_empty() {
            true => vec![Line::Note("Empty")],
            false => items.chunks(COLUMNS).map(Line::Cards).collect(),
        };
        let mut head = true;
        for row in rows {
            let needs = row.height() + if head { HEAD_H } else { 0 };
            if needs > left {
                out.push(Vec::new());
                (left, head) = (PAGE_H, true);
            }
            let page = out.last_mut().expect("never empty");
            if head {
                left -= HEAD_H;
                page.push(Line::Head(title.clone()));
            }
            left -= row.height();
            page.push(row);
            head = false;
        }
    }
    if things.stored.is_none() {
        let page = out.last_mut().expect("never empty");
        page.push(Line::Note("Nobody is beside it to look inside"));
    }
    out
}

/// How many pages the window of `things` has.
pub fn tile_pages(things: &TileThings) -> usize {
    pages(things).len()
}

/// Page `page` of the window: its box, its lines with theirs, and the
/// button for the next page when there is one.
struct Layout<'a> {
    panel: Rect,
    lines: Vec<(Rect, Line<'a>)>,
    next: Option<(Rect, String)>,
}

fn layout(things: &TileThings, page: usize, (w, h): (u32, u32)) -> Layout<'_> {
    let mut pages = pages(things);
    let count = pages.len();
    let page = page % count;
    let lines = pages.swap_remove(page);
    let body: i32 = lines.iter().map(Line::height).sum();
    let foot = if count > 1 {
        theme::BUTTON_H + theme::PAD
    } else {
        0
    };
    let high = theme::TITLE_H + theme::PAD + body + theme::PAD + foot;
    let panel = Rect::new((w as i32 - W) / 2, (h as i32 - high) / 2, W, high);
    let (x, inner) = (panel.x + theme::PAD, W - 2 * theme::PAD);
    let mut y = panel.y + theme::TITLE_H + theme::PAD;
    let lines = lines.into_iter().map(|line| {
        let at = Rect::new(x, y, inner, line.height());
        y = at.bottom();
        (at, line)
    });
    let lines = lines.collect();
    let next = (count > 1).then(|| {
        let text = format!("Page {} of {count}: more", page + 1);
        let wide = button_width(&text);
        let y = panel.bottom() - theme::PAD - theme::BUTTON_H;
        let x = panel.right() - theme::PAD - wide;
        (Rect::new(x, y, wide, theme::BUTTON_H), text)
    });
    Layout { panel, lines, next }
}

/// Card `i` of a line in `r`.
fn card(r: Rect, i: usize) -> Rect {
    let gaps = theme::GAP * (COLUMNS as i32 - 1);
    let wide = (r.w as i32 - gaps) / COLUMNS as i32;
    Rect::new(r.x + i as i32 * (wide + theme::GAP), r.y, wide, CARD_H)
}

/// What of page `page` of the window is at pixel `(x, y)`.
pub fn tile_hit(things: &TileThings, page: usize, win: (u32, u32), (x, y): (i32, i32)) -> TileHit {
    let layout = layout(things, page, win);
    if !layout.panel.contains(x, y) {
        return TileHit::Outside;
    }
    if widgets::close_button(layout.panel).contains(x, y) {
        return TileHit::Close;
    }
    if layout.next.is_some_and(|(r, _)| r.contains(x, y)) {
        return TileHit::NextPage;
    }
    for (r, line) in &layout.lines {
        let Line::Cards(items) = line else { continue };
        let mut cards = items.iter().enumerate();
        if let Some((_, item)) = cards.find(|&(i, _)| card(*r, i).contains(x, y)) {
            return TileHit::Item(item.id);
        }
    }
    TileHit::Panel
}

/// Page `page` of the window; what is under `cursor` brighter.
pub fn tile_elements(
    things: &TileThings,
    page: usize,
    icons: &ItemIcons,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let layout = layout(things, page, win);
    let mut out = titled_window(layout.panel, &things.name, cursor);
    for (r, line) in &layout.lines {
        match line {
            Line::Head(title) => out.extend(heading(*r, title)),
            Line::Note(note) => {
                let (body, dim) = (theme::BODY, theme::TEXT_DIM);
                out.push(label(*r, Align::Left, body, dim, *note));
            }
            Line::Cards(items) => {
                for (i, item) in items.iter().enumerate() {
                    draw_card(&mut out, item, card(*r, i), icons, cursor);
                }
            }
        }
    }
    if let Some((r, text)) = &layout.next {
        let hovered = cursor.is_some_and(|(x, y)| r.contains(x, y));
        out.extend(button(*r, text, Look::Normal, hovered));
    }
    out
}

fn draw_card(
    out: &mut Vec<UiElement>,
    item: &TileItem,
    r: Rect,
    icons: &ItemIcons,
    cursor: Option<(i32, i32)>,
) {
    let hovered = cursor.is_some_and(|(x, y)| r.contains(x, y));
    let (fill, edge, text) = Look::Normal.colors(hovered);
    out.push(boxed(r, fill, edge));
    let inset = (CARD_H - ICON) / 2;
    out.extend(icons.get(item.kind).map(|sprite| UiElement::Sprite {
        x: r.x + inset,
        y: r.y + inset,
        size: ICON as u32,
        sprite,
        tint: None,
    }));
    let count = match item.count {
        1 => String::new(),
        n => format!("x{n}"),
    };
    let wide = widgets::text_width(&count, theme::BODY);
    let x = r.x + 2 * inset + ICON;
    let mut words = Rect::new(x, r.y, r.right() - 14 - wide - x, CARD_H);
    if let Some(within) = &item.within {
        let under = Rect::new(x, r.y + CARD_H / 2, words.w as i32, CARD_H / 2 - 4);
        words = Rect::new(x, r.y + 4, words.w as i32, CARD_H / 2);
        let (small, dim) = (theme::SMALL, theme::TEXT_DIM);
        out.push(label(
            under,
            Align::Left,
            small,
            dim,
            format!("in {within}"),
        ));
    }
    let name = icons.named(item.kind, &item.name);
    out.push(label(words, Align::Left, theme::BODY, text, name));
    if wide > 0 {
        let at = Rect::new(r.right() - 12 - wide, r.y, wide + 4, CARD_H);
        out.push(label(at, Align::Right, theme::BODY, theme::TEXT_DIM, count));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::view::{StorageUse, StoredItems};
    use crate::game::world::Position;

    const WIN: (u32, u32) = (1280, 720);

    fn items(n: u64) -> Vec<TileItem> {
        let item = |id| TileItem {
            id,
            kind: 1,
            name: "Wrench".into(),
            within: None,
            count: 1,
        };
        (0..n).map(item).collect()
    }

    fn things(lying: u64, inside: u64) -> TileThings {
        TileThings {
            at: Position::primary(1, 1),
            name: "Locker".into(),
            lying: items(lying),
            stored: Some(vec![StoredItems {
                name: "Locker".into(),
                items: items(inside),
                used: StorageUse {
                    used_ml: 1,
                    capacity_ml: 4,
                },
            }]),
        }
    }

    #[test]
    fn every_stack_is_on_a_page_that_fits() {
        let things = things(5, 100);
        let mut found = 0;
        for page in 0..tile_pages(&things) {
            let layout = layout(&things, page, WIN);
            assert!(layout.panel.y >= 0, "{:?}", layout.panel);
            for (r, line) in &layout.lines {
                let Line::Cards(items) = line else { continue };
                found += items.len();
                let at = card(*r, 0).centre();
                assert_eq!(tile_hit(&things, page, WIN, at), TileHit::Item(items[0].id));
            }
            let next = layout.next.unwrap().0.centre();
            assert_eq!(tile_hit(&things, page, WIN, next), TileHit::NextPage);
        }
        assert_eq!(found, 105);
    }

    #[test]
    fn an_empty_container_says_so() {
        let mut things = things(0, 0);
        let said = |things: &TileThings, what: &str| {
            let all = tile_elements(things, 0, &ItemIcons::default(), WIN, None);
            all.iter().any(|e| e.text() == Some(what))
        };
        assert!(said(&things, "Empty"));
        things.stored = None;
        assert!(said(&things, "Nobody is beside it to look inside"));
    }
}
