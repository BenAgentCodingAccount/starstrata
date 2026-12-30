//! The build window: the categories down its left under a search box, a card
//! for each thing of the category shown, in groups, and at its right all
//! there is to know of the one pointed at. Laid out, drawn and hit-tested
//! here from a [`PaletteView`]; what the things are and what a click does is
//! the window game's (`src/app/graphics/build_palette`).

use super::activity::wrap;
use super::widgets::{self, boxed, button, heading, label, titled_window, Ink, Look, Rich};
use super::{shape_row, shape_row_hit, SHAPE_ROW_W, SHAPE_SIDE};
use super::{theme, Align, Rect, UiElement};
use crate::game::world::TileShape;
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
const CARD_H: (i32, i32) = (34, 54);
/// The narrowest a card is.
const CARD_W: i32 = 176;
/// Under this height a card has only its name.
const TWO_LINES: i32 = 46;
/// A make's button on a card.
const MAKE_W: i32 = 26;
const MAKE_H: i32 = 16;
const SWATCH_H: i32 = 34;
const LINE_H: i32 = 20;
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
    /// The shape what is pointed at is built in, if it comes in shapes.
    pub shape: Option<Option<TileShape>>,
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
    /// Whether too little is there for it: drawn dim, though it can be
    /// planned.
    pub short: bool,
    /// The colours of its makes, a button for each, and which is chosen.
    /// None where there is only one.
    pub makes: Vec<(u8, u8, u8)>,
    pub make: usize,
}

/// All there is to know of a thing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detail {
    pub name: String,
    pub icon: Option<SpriteId>,
    pub about: String,
    /// What it takes: the item, how many there are and how many it needs.
    pub needs: Vec<(String, u32, u32)>,
    /// The rules, each a name and what it says.
    pub facts: Vec<(String, String)>,
    /// What the keys and the mouse do with it.
    pub hint: String,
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
    /// A make's button on a card.
    Make(usize, usize),
    Swatch(usize),
    /// A button of the row of shapes.
    Shape(usize),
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
    if let Some(i) = shape_place(view, &at).and_then(|p| shape_row_hit(p, (x, y))) {
        return PaletteHit::Shape(i);
    }
    let Some(card) = at.cards.iter().position(on) else {
        return PaletteHit::Panel;
    };
    let makes = make_rects(at.cards[card], &view.cards[card]);
    match makes.iter().position(on) {
        Some(make) => PaletteHit::Make(card, make),
        None => PaletteHit::Card(card),
    }
}

/// The left top of the row of shapes, at the bottom of the details.
fn shape_place(view: &PaletteView, at: &Layout) -> Option<(i32, i32)> {
    view.shape?;
    let (detail, r) = (view.detail.as_ref()?, at.detail.inset(14, 12));
    let hint = wrap(&detail.hint, theme::SMALL, r.w as i32 - 4).len() as i32;
    let y = r.bottom() - hint * LINE_H - 8 - SHAPE_SIDE;
    Some((r.x + (r.w as i32 - SHAPE_ROW_W) / 2, y))
}

/// The buttons of the makes of `card`, drawn in `r`: on its second line.
fn make_rects(r: Rect, card: &Card) -> Vec<Rect> {
    let room = r.right() - 6 - words_x(r, card);
    let count = card.makes.len() as i32;
    let step = (room / count.max(1)).min(MAKE_W + 4);
    let y = r.bottom() - 6 - MAKE_H;
    let at = |i| Rect::new(words_x(r, card) + i * step, y, step - 4, MAKE_H);
    (0..count).map(at).collect()
}

/// How high the picture of a card `r` is.
fn icon_side(r: Rect) -> i32 {
    r.h.saturating_sub(8).min(44) as i32
}

/// Where the words of a card in `r` begin.
fn words_x(r: Rect, card: &Card) -> i32 {
    match card.icon {
        Some(_) => r.x + 6 + icon_side(r) + 8,
        None => r.x + 10,
    }
}

/// The window drawn, what is under `cursor` brighter.
pub fn palette_elements(
    view: &PaletteView,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let at = layout(view, win);
    let under = cursor.map(|c| palette_hit(view, win, c));
    let mut out = titled_window(
        at.window,
        crate::render::ui::Dept::Engineering,
        "Build",
        cursor,
    );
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
        let make = match under {
            Some(PaletteHit::Make(of, make)) if of == i => Some(make),
            _ => None,
        };
        let hovered = under == Some(PaletteHit::Card(i)) || make.is_some();
        out.extend(card_elements(*r, card, i == view.selected, hovered, tint));
        out.extend(make_elements(*r, card, make));
    }
    if let Some(detail) = &view.detail {
        let shapes = shape_place(view, &at);
        out.extend(detail_elements(
            at.detail,
            detail,
            tint,
            shapes.map(|p| p.1),
        ));
        let row = shapes.zip(view.shape);
        out.extend(
            row.into_iter()
                .flat_map(|(p, now)| shape_row(p, now, cursor)),
        );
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
    let dimmed = card.short && !on;
    let (fill, color) = match dimmed && !hovered {
        true => (theme::SURFACE_OFF, theme::TEXT_OFF),
        false => (fill, color),
    };
    let mut out = vec![boxed(r, fill, edge)];
    out.extend(on.then(|| widgets::on_bar(r, 0)));
    let x = words_x(r, card);
    if let Some(sprite) = card.icon {
        let side = icon_side(r);
        let y = r.y + (r.h as i32 - side) / 2;
        let tint = if dimmed { dark(tint) } else { tint };
        let well = Rect::new(r.x + 6, y, side, side);
        out.extend(widgets::slot(well, Some(sprite), tint));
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
    // The makes' buttons take its place.
    if card.makes.is_empty() {
        out.push(label(lower, Align::Left, theme::SMALL, dim, line));
    }
    out
}

/// The buttons of the makes of `card` in `r`, the one under the mouse
/// brighter and the chosen one ringed.
fn make_elements(r: Rect, card: &Card, under: Option<usize>) -> Vec<UiElement> {
    let mut out = Vec::new();
    let rects = make_rects(r, card).into_iter().zip(&card.makes);
    for (i, (r, &(red, green, blue))) in rects.enumerate() {
        let on = i == card.make;
        let edge = match (on, under == Some(i)) {
            (true, _) => theme::TEXT,
            (false, true) => theme::ACCENT_LINE,
            (false, false) => theme::EDGE,
        };
        if on {
            out.push(boxed(r.inset(-2, -2), theme::TEXT, theme::TEXT));
        }
        out.push(boxed(r, (red, green, blue, 255), edge));
    }
    out
}

/// `tint` with about half its light.
fn dark(tint: Option<(u8, u8, u8)>) -> Option<(u8, u8, u8)> {
    let (r, g, b) = tint.unwrap_or((255, 255, 255));
    let half = |v: u8| (u32::from(v) * 140 / 255) as u8;
    Some((half(r), half(g), half(b)))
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

/// All about a thing, down `r`.
/// `shapes` is where the row of shapes begins, over the hint.
fn detail_elements(
    r: Rect,
    detail: &Detail,
    tint: Option<(u8, u8, u8)>,
    shapes: Option<i32>,
) -> Vec<UiElement> {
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
    let foot = r.bottom() - hint.len() as i32 * LINE_H;
    debug_assert!(
        y <= shapes.unwrap_or(foot),
        "{} has more to say than fits",
        detail.name
    );
    let mut y = foot;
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
