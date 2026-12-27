//! The build window: the categories down its left under a search box, a card
//! for each thing of the category shown, in groups, and at its right all
//! there is to know of the one pointed at. Laid out, drawn and hit-tested
//! here from a [`PaletteView`]; what the things are and what a click does is
//! the window game's (`src/app/graphics/build_palette`).

use super::activity::wrap;
use super::widgets::{self, boxed, button, heading, label, titled_window, Ink, Look, Rich};
use super::{theme, Align, Rect, UiElement};
use crate::render::snapshot::SpriteId;

/// The window's size, less in a small one.
const SIZE: (i32, i32) = (1240, 696);
const PAD: i32 = 16;
const GAP: i32 = 6;
/// The categories' width and the details', less beside a person.
const SIDE_W: (i32, i32) = (200, 172);
const DETAIL_W: (i32, i32) = (330, 262);
const SEARCH_H: i32 = 36;
const TAB_H: i32 = 38;
const HEADING_H: i32 = 24;
/// A card's height, less where they would not fit.
const CARD_H: (i32, i32) = (36, 54);
/// The narrowest a card is.
const CARD_W: i32 = 176;
/// Under this height a card has only its name.
const TWO_LINES: i32 = 46;
const SWATCH_H: i32 = 34;
const LINE_H: i32 = 20;
const PART_H: i32 = 26;
/// The picture at the top of the details.
const PICTURE: i32 = 64;

/// What the build window shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PaletteView {
    /// The categories' names, and whether anything in them can be picked.
    pub tabs: Vec<(String, bool)>,
    /// The one shown; none while searching.
    pub tab: Option<usize>,
    pub search: String,
    /// Keys go to the search box.
    pub typing: bool,
    /// The headings over the cards, and how many cards are under each.
    pub groups: Vec<(String, usize)>,
    pub cards: Vec<Card>,
    /// What to say with no cards.
    pub nothing: String,
    /// The colours to choose from, over the cards, and which is chosen: the
    /// pictures are drawn in it. None for most categories.
    pub swatches: Vec<(String, (u8, u8, u8))>,
    pub swatch: usize,
    /// The card pointed at, which the details are of.
    pub selected: usize,
    pub detail: Option<Detail>,
    /// It is about the tile before someone, who stays in view at the right.
    pub beside: bool,
}

/// One thing that can be picked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    /// What it takes or how it is used, in a few words.
    pub line: Rich,
    pub icon: Option<SpriteId>,
}

/// All there is to know of a thing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detail {
    pub name: String,
    pub icon: Option<SpriteId>,
    pub about: String,
    /// What it takes: the item, how many there are and how many it needs.
    pub needs: Vec<(String, u32, u32)>,
    /// The kinds of components that can be built in.
    pub parts: Vec<PartRow>,
    /// The rules, each a name and what it says.
    pub facts: Vec<(String, String)>,
    /// What the keys and the mouse do with it.
    pub hint: String,
}

/// Room for a component in what is built, and which is to go in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartRow {
    /// The kind.
    pub item: u16,
    pub name: String,
    /// "none", or which one and how many there are.
    pub choice: String,
    /// One is asked for, and whether there is any.
    pub asked: bool,
    pub short: bool,
}

/// What of the window is under a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteHit {
    Outside,
    /// On the window, on nothing in it.
    Panel,
    Close,
    Search,
    /// The button that empties the search box.
    Clear,
    Tab(usize),
    Card(usize),
    Swatch(usize),
    /// The component in this row of the details.
    Part(usize),
}

/// Where everything is.
struct Layout {
    window: Rect,
    search: Rect,
    clear: Rect,
    tabs: Vec<Rect>,
    /// The middle, where the cards go.
    middle: Rect,
    headings: Vec<Rect>,
    cards: Vec<Rect>,
    swatches: Vec<Rect>,
    /// The chosen colour's name.
    swatch_name: Rect,
    detail: Rect,
}

fn layout(view: &PaletteView, (win_w, win_h): (u32, u32)) -> Layout {
    let (win_w, win_h) = (win_w as i32, win_h as i32);
    let room_w = win_w - 2 * theme::SCREEN_MARGIN;
    // Someone stands four fifths across, and looks at the tile beside them.
    let room_w = if view.beside {
        room_w.min(win_w * 7 / 10)
    } else {
        room_w
    };
    let w = SIZE.0.min(room_w).max(1);
    let h = SIZE.1.min(win_h - 2 * theme::SCREEN_MARGIN).max(1);
    let x = match view.beside {
        true => theme::SCREEN_MARGIN,
        false => (win_w - w) / 2,
    };
    let window = Rect::new(x, ((win_h - h) / 2).max(0), w, h);
    let narrow = w < 1000;
    let of = |(wide, less): (i32, i32)| if narrow { less } else { wide };
    let (side_w, detail_w) = (of(SIDE_W), of(DETAIL_W));

    let top = window.y + theme::TITLE_H + PAD;
    let tall = window.bottom() - PAD - top;
    let search = Rect::new(window.x + PAD, top, side_w, SEARCH_H);
    let clear = Rect::new(search.right() - SEARCH_H, top, SEARCH_H, SEARCH_H);
    let tab_y = |i: usize| search.bottom() + PAD + i as i32 * (TAB_H + GAP);
    let tabs = (0..view.tabs.len()).map(|i| Rect::new(search.x, tab_y(i), side_w, TAB_H));
    let detail = Rect::new(window.right() - PAD - detail_w, top, detail_w, tall);
    let left = search.right() + PAD;
    let middle = Rect::new(left, top, detail.x - PAD - left, tall);

    let named = Rect::new(middle.x, middle.y, middle.w as i32, LINE_H);
    let swatches = swatch_rects(view.swatches.len(), middle, named.bottom() + 4);
    let from = swatches.last().map_or(middle.y, |r| r.bottom() + GAP);
    let columns = ((middle.w as i32 + GAP) / (CARD_W + GAP)).max(1);
    let lines = |count: usize| (count as i32 + columns - 1) / columns;
    // As tall as there is room for.
    let all_lines: i32 = view.groups.iter().map(|g| lines(g.1)).sum();
    let headings_h = view.groups.len() as i32 * (HEADING_H + GAP);
    let each = (middle.bottom() - from - headings_h) / all_lines.max(1) - GAP;
    let card_h = each.clamp(CARD_H.0, CARD_H.1);
    let card_w = (middle.w as i32 + GAP) / columns - GAP;
    let (mut y, mut headings, mut cards) = (from, Vec::new(), Vec::new());
    for (_, count) in &view.groups {
        headings.push(Rect::new(middle.x, y, middle.w as i32, HEADING_H));
        y += HEADING_H + GAP;
        cards.extend((0..*count as i32).map(|i| {
            let (column, line) = (i % columns, i / columns);
            let x = middle.x + column * (card_w + GAP);
            Rect::new(x, y + line * (card_h + GAP), card_w, card_h)
        }));
        y += lines(*count) * (card_h + GAP);
    }
    Layout {
        search,
        clear,
        tabs: tabs.collect(),
        middle,
        headings,
        cards,
        swatches,
        swatch_name: named,
        detail,
        window,
    }
}

/// `count` squares in rows across `middle` from `y` down.
fn swatch_rects(count: usize, middle: Rect, y: i32) -> Vec<Rect> {
    let step = SWATCH_H + GAP;
    let across = ((middle.w as i32 + GAP) / step).max(1);
    let at = |i: i32| {
        let (column, line) = (i % across, i / across);
        Rect::new(
            middle.x + column * step,
            y + line * step,
            SWATCH_H,
            SWATCH_H,
        )
    };
    (0..count as i32).map(at).collect()
}

/// The card one step `(dx, dy)` from the one pointed at: the next one
/// sideways, the nearest in the next line up or down. `None` past the ends.
pub fn palette_step(view: &PaletteView, win: (u32, u32), (dx, dy): (i32, i32)) -> Option<usize> {
    if dy == 0 {
        let to = usize::try_from(view.selected as i32 + dx).ok()?;
        return (to < view.cards.len()).then_some(to);
    }
    let cards = layout(view, win).cards;
    let from = *cards.get(view.selected)?;
    let beyond = |r: &Rect| (r.y - from.y) * dy;
    let ahead = (0..cards.len()).filter(|&i| beyond(&cards[i]) > 0);
    ahead.min_by_key(|&i| (beyond(&cards[i]), (cards[i].x - from.x).abs()))
}

/// What of the window is at pixel `(x, y)` of a window of `win`.
pub fn palette_hit(view: &PaletteView, win: (u32, u32), (x, y): (i32, i32)) -> PaletteHit {
    let at = layout(view, win);
    let on = |r: &Rect| r.contains(x, y);
    if !on(&at.window) {
        return PaletteHit::Outside;
    }
    if on(&widgets::close_button(at.window)) {
        return PaletteHit::Close;
    }
    if on(&at.clear) && !view.search.is_empty() {
        return PaletteHit::Clear;
    }
    if on(&at.search) {
        return PaletteHit::Search;
    }
    if let Some(i) = at.tabs.iter().position(on) {
        return PaletteHit::Tab(i);
    }
    if let Some(i) = at.swatches.iter().position(on) {
        return PaletteHit::Swatch(i);
    }
    let parts = view.detail.as_ref().map(|d| part_rows(at.detail, d));
    if let Some(i) = parts.and_then(|rows| rows.iter().position(on)) {
        return PaletteHit::Part(i);
    }
    let card = at.cards.iter().position(on);
    card.map_or(PaletteHit::Panel, PaletteHit::Card)
}

/// The window drawn, what is under `cursor` brighter.
pub fn palette_elements(
    view: &PaletteView,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let at = layout(view, win);
    let under = cursor.map(|c| palette_hit(view, win, c));
    let mut out = titled_window(at.window, "Build", cursor);
    out.extend(widgets::search_box(
        at.search,
        &view.search,
        view.typing,
        under == Some(PaletteHit::Search),
    ));
    if !view.search.is_empty() {
        let look = theme::TEXT_DIM;
        out.push(label(at.clear, Align::Centre, theme::TITLE, look, "×"));
    }
    for (i, (r, (name, any))) in at.tabs.iter().zip(&view.tabs).enumerate() {
        let look = match (Some(i) == view.tab, any) {
            (true, _) => Look::On,
            (false, true) => Look::Normal,
            (false, false) => Look::Off,
        };
        let hovered = under == Some(PaletteHit::Tab(i));
        out.extend(button(*r, name, look, hovered));
    }
    out.extend(swatch_elements(view, &at, under));
    for (r, (name, _)) in at.headings.iter().zip(&view.groups) {
        out.extend(heading(*r, name));
    }
    if view.cards.is_empty() {
        let line = Rect::new(at.middle.x, at.middle.y, at.middle.w as i32, SEARCH_H);
        let (size, dim) = (theme::BODY, theme::TEXT_DIM);
        out.push(label(line, Align::Left, size, dim, view.nothing.as_str()));
    }
    let tint = view.swatches.get(view.swatch).map(|s| s.1);
    for (i, (r, card)) in at.cards.iter().zip(&view.cards).enumerate() {
        let hovered = under == Some(PaletteHit::Card(i));
        out.extend(card_elements(*r, card, i == view.selected, hovered, tint));
    }
    if let Some(detail) = &view.detail {
        let part = match under {
            Some(PaletteHit::Part(i)) => Some(i),
            _ => None,
        };
        out.extend(detail_elements(at.detail, detail, tint, part));
    }
    out
}

fn card_elements(
    r: Rect,
    card: &Card,
    on: bool,
    hovered: bool,
    tint: Option<(u8, u8, u8)>,
) -> Vec<UiElement> {
    let look = Look::on(on);
    let (fill, edge, color) = look.colors(hovered);
    let mut out = vec![boxed(r, fill, edge)];
    let mut x = r.x + 10;
    if let Some(sprite) = card.icon {
        let size = r.h.saturating_sub(10).min(40);
        let y = r.y + (r.h - size) as i32 / 2;
        out.push(picture(r.x + 6, y, size, sprite, tint));
        x = r.x + 6 + size as i32 + 8;
    }
    let words = Rect::new(x, r.y, r.right() - 6 - x, r.h as i32);
    let fits = widgets::text_width(&card.name, theme::BODY) <= words.w as i32;
    let size = if fits { theme::BODY } else { theme::SMALL };
    if (r.h as i32) < TWO_LINES || card.line.is_empty() {
        out.push(label(words, Align::Left, size, color, card.name.as_str()));
        return out;
    }
    let half = (r.h as i32 - 8) / 2;
    let upper = Rect::new(x, r.y + 4, words.w as i32, half);
    let lower = Rect::new(x, r.y + 4 + half, words.w as i32, half);
    // On the bright back of what is picked only plain text is clear.
    let (dim, line) = match on {
        true => (color, card.line.unmarked()),
        false => (theme::TEXT_DIM, card.line.clone()),
    };
    out.push(label(upper, Align::Left, size, color, card.name.as_str()));
    out.push(label(lower, Align::Left, theme::SMALL, dim, line));
    out
}

fn picture(x: i32, y: i32, size: u32, sprite: SpriteId, tint: Option<(u8, u8, u8)>) -> UiElement {
    UiElement::Sprite {
        x,
        y,
        size,
        sprite,
        tint,
    }
}

/// How high the name and picture of `detail` are.
fn head_h(detail: &Detail) -> i32 {
    if detail.icon.is_some() {
        PICTURE
    } else {
        28
    }
}

/// The rows of the components of `detail`, whose box is `r`: under what it
/// is and what it needs.
fn part_rows(r: Rect, detail: &Detail) -> Vec<Rect> {
    let r = r.inset(14, 12);
    let about = wrap(&detail.about, theme::SMALL, r.w as i32 - 4).len() as i32;
    let needs = match detail.needs.len() as i32 {
        0 => 0,
        n => HEADING_H + 2 + n * (LINE_H + 2) + 10,
    };
    let top = r.y + head_h(detail) + 10 + about * LINE_H + 10 + needs + HEADING_H + 2;
    let row = |i: usize| Rect::new(r.x, top + i as i32 * (PART_H + 4), r.w as i32, PART_H);
    (0..detail.parts.len()).map(row).collect()
}

/// All about a thing, down `r`; the mouse is on component `part`.
fn detail_elements(
    r: Rect,
    detail: &Detail,
    tint: Option<(u8, u8, u8)>,
    part: Option<usize>,
) -> Vec<UiElement> {
    let rows = part_rows(r, detail);
    let mut out = vec![boxed(r, theme::WELL, theme::EDGE)];
    let r = r.inset(14, 12);
    let (x, w) = (r.x, r.w as i32);
    let mut y = r.y;
    let mut name_x = x;
    if let Some(sprite) = detail.icon {
        out.push(picture(x, y, PICTURE as u32, sprite, tint));
        name_x += PICTURE + 12;
    }
    let names = wrap(&detail.name, theme::TITLE, r.right() - name_x);
    let head = head_h(detail);
    let mut name_y = y + (head - names.len() as i32 * 24) / 2;
    for line in names {
        let at = Rect::new(name_x, name_y, r.right() - name_x, 24);
        out.push(label(at, Align::Left, theme::TITLE, theme::TEXT, line));
        name_y += 24;
    }
    y += head + 10;
    let small = |y: i32, text: String, color| {
        let at = Rect::new(x, y, w, LINE_H);
        label(at, Align::Left, theme::SMALL, color, text)
    };
    for line in wrap(&detail.about, theme::SMALL, w - 4) {
        out.push(small(y, line, theme::TEXT));
        y += LINE_H;
    }
    y += 10;
    if !detail.needs.is_empty() {
        out.extend(heading(Rect::new(x, y, w, HEADING_H), "Needs"));
        y += HEADING_H + 2;
        for (item, have, need) in &detail.needs {
            let line = Rect::new(x, y, w, LINE_H + 2);
            let short = have < need;
            let color = if short { theme::WARN } else { theme::TEXT };
            let name = format!("{need} {item}");
            out.push(label(line, Align::Left, theme::SMALL, color, name));
            let have = format!("have {have}");
            let color = if short { theme::WARN } else { theme::GOOD };
            out.push(label(line, Align::Right, theme::SMALL, color, have));
            y += LINE_H + 2;
        }
        y += 10;
    }
    if let Some(last) = rows.last() {
        out.extend(heading(Rect::new(x, y, w, HEADING_H), "Better parts"));
        y = last.bottom() + 10;
    }
    for (i, (r, row)) in rows.iter().zip(&detail.parts).enumerate() {
        let (fill, edge, _) = Look::Normal.colors(part == Some(i));
        out.push(boxed(*r, fill, edge));
        let words = Rect::new(r.x + 8, r.y, r.w as i32 - 16, r.h as i32);
        let small = theme::SMALL;
        out.push(label(words, Align::Left, small, theme::TEXT, &*row.name));
        let color = match (row.asked, row.short) {
            (false, _) => theme::TEXT_DIM,
            (true, false) => theme::GOOD,
            (true, true) => theme::WARN,
        };
        out.push(label(words, Align::Right, small, color, &*row.choice));
    }
    if !detail.facts.is_empty() {
        out.extend(heading(Rect::new(x, y, w, HEADING_H), "Rules"));
        y += HEADING_H + 2;
        const NAME_W: i32 = 78;
        for (name, says) in &detail.facts {
            out.push(small(y, name.clone(), theme::TEXT_DIM));
            for line in wrap(says, theme::SMALL, w - NAME_W - 4) {
                let at = Rect::new(x + NAME_W, y, w - NAME_W, LINE_H);
                out.push(label(at, Align::Left, theme::SMALL, theme::TEXT, line));
                y += LINE_H;
            }
            y += 4;
        }
    }
    let hint = wrap(&detail.hint, theme::SMALL, w - 4);
    // Under all else, or at the bottom.
    debug_assert!(
        y <= r.bottom() - hint.len() as i32 * LINE_H,
        "{} has more to say than fits",
        detail.name
    );
    let mut y = r.bottom() - hint.len() as i32 * LINE_H;
    for line in hint {
        out.push(small(y, line, theme::TEXT_HEADING));
        y += LINE_H;
    }
    out
}

/// The colours, the chosen one ringed, and the name of the one the mouse
/// is on, else of the chosen one.
fn swatch_elements(view: &PaletteView, at: &Layout, under: Option<PaletteHit>) -> Vec<UiElement> {
    let mut out = Vec::new();
    for (i, (r, (_, (red, green, blue)))) in at.swatches.iter().zip(&view.swatches).enumerate() {
        let hovered = under == Some(PaletteHit::Swatch(i));
        let (_, edge, _) = Look::on(i == view.swatch).colors(hovered);
        if i == view.swatch {
            out.push(boxed(r.inset(-3, -3), theme::TEXT, theme::TEXT));
        }
        out.push(boxed(*r, (*red, *green, *blue, 255), edge));
    }
    let named = match under {
        Some(PaletteHit::Swatch(i)) => i,
        _ => view.swatch,
    };
    if let Some((name, _)) = view.swatches.get(named) {
        let words = Rich::from("Colour: ").ink(Ink::Item, name);
        let (size, color) = (theme::BODY, theme::TEXT);
        out.push(label(at.swatch_name, Align::Left, size, color, words));
    }
    out
}

#[cfg(test)]
mod tests;
