//! The window about one item: a large picture, what it is and is for, and
//! under them its numbers in blocks ([`facts`]), beside those of what
//! someone has in its place ([`compare`]).

mod body;
mod combat;
mod compare;
mod craft;
mod facts;
mod uses;

use super::activity::wrap;
use super::widgets::{self, boxed, button, button_width, heading, label, titled_window};
use super::widgets::{Ink, Look, Rich};
use super::{theme, Align, ItemIcons, Rect, UiElement};
use crate::game::crafting::gear::as_made;
use crate::game::crafting::grade::NORMAL;
use crate::game::defs::Defs;
use crate::game::view::crafting::{told, Seen};
use crate::game::view::ItemView;
use crate::render::snapshot::SpriteId;

pub use facts::Block;

const W: i32 = 1000;
/// The box round the picture: three times its own size and some room round
/// it, or twice where the window would be too high.
const PICTURE_BOX: i32 = 212;
const SMALL_BOX: i32 = 148;
/// The room round the picture.
const ROUND: i32 = 10;
const LINE_H: i32 = 22;
const ROW_H: i32 = 24;
const HEAD_H: i32 = 26;
/// Between columns, and between blocks.
const SPACE: i32 = 22;
const BLOCK_GAP: i32 = 12;
const COLUMN_W: i32 = (W - 2 * theme::PAD - SPACE) / 2;
/// Aside it has one column.
const ASIDE_W: i32 = COLUMN_W + 2 * theme::PAD;
const ASIDE_BOX: i32 = 84;

/// All the window says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSheet {
    pub name: String,
    pub class: String,
    pub about: String,
    /// A remark under that.
    pub note: String,
    pub picture: Option<SpriteId>,
    /// What it weighs and the like, in a line or two.
    pub basics: Vec<Rich>,
    /// What it is compared with.
    pub beside: Option<String>,
    pub blocks: Vec<Block>,
    /// Stands at the right of the screen, clear of its middle: the item is to
    /// be seen where it lies.
    pub aside: bool,
}

/// Whose thing an item is compared with, and that thing.
pub struct Beside<'a> {
    /// "worn by Mara Voss".
    pub how: String,
    pub has: &'a ItemView,
}

impl ItemSheet {
    /// What there is to say of item kind `kind`: of `view`, when it is about
    /// one there is, and `beside` what someone has in its place.
    pub fn new(
        defs: &Defs,
        icons: &ItemIcons,
        kind: u16,
        view: Option<&ItemView>,
        beside: Option<Beside>,
    ) -> Self {
        let own = view.map(|v| v.row.id);
        let beside = beside.filter(|b| Some(b.has.row.id) != own);
        let mut blocks = facts::blocks(defs, kind, view);
        if let Some(b) = &beside {
            blocks = compare::compare(blocks, facts::blocks(defs, b.has.row.kind, Some(b.has)));
        }
        let text = defs.item_text(kind);
        let words = |of: fn(&crate::game::defs::ItemText) -> &String| {
            text.map_or(String::new(), |t| of(t).clone())
        };
        Self {
            name: view.map_or_else(|| defs.item_name(kind).into(), |v| v.row.name.clone()),
            class: words(|t| &t.class),
            about: words(|t| &t.about),
            note: words(|t| &t.note),
            picture: icons.get(kind),
            basics: basics(defs, kind, view),
            beside: beside.map(|b| format!("Compared with the {} {}", b.has.row.name, b.how)),
            blocks,
            aside: false,
        }
    }
}

/// Its size, weight, worth and where it is worn, and how many there are.
fn basics(defs: &Defs, kind: u16, view: Option<&ItemView>) -> Vec<Rich> {
    let Some(def) = defs.item(kind) else {
        return Vec::new();
    };
    let made = view.and_then(|v| v.made.as_ref());
    let made = made.map(|m| as_made(def, &m.sets));
    let def = made.as_ref().unwrap_or(def);
    let count = view.map_or(1, |v| u64::from(v.row.count));
    let mass = facts::thousands(def.mass_g.into(), "kg");
    let volume = facts::thousands(def.volume_ml.into(), "L");
    let grade = view.and_then(|v| v.made.as_ref()?.grade);
    let worth = defs.crafting.worth(def.value, grade.unwrap_or(NORMAL));
    let size = defs.size_class(kind).map_or("", |s| s.name());
    let mut out = vec![
        Rich::from(format!("{mass}   ·   {volume}   ·   {size} size")),
        Rich::from("Worth ").ink(Ink::Good, &format!("{worth} credits")),
    ];
    if let Some(like) = view.and_then(|v| told(v.made.as_ref()?, Seen::Glance)) {
        out.push(Rich::from("Looks ").ink(Ink::Material, &like));
    }
    if count > 1 {
        let all = facts::thousands(u64::from(def.mass_g) * count, "kg");
        out.push(format!("{count} here, {all} together").into());
    } else if def.max_stack > 1 {
        out.push(format!("Up to {} in a stack", def.max_stack).into());
    }
    let worn: Vec<String> = (def.slots.iter())
        .map(|&s| defs.slot(s).name.to_lowercase())
        .collect();
    if !worn.is_empty() {
        out.push(format!("Worn on: {}", facts::listed(&worn)).into());
    }
    out
}

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemHit {
    Outside,
    /// The window, on nothing that does anything.
    Panel,
    Close,
    /// Button `n` of those given.
    Button(usize),
}

/// A button under the window, and whether it does anything now.
pub type ItemButton<'a> = (&'a str, bool);

/// A line of a block, as it is drawn.
enum Line {
    Head(&'static str),
    Row(Rich, Rich),
    Words(Rich),
}

/// The lines of `block`, its words broken to fit.
fn lines(block: &Block) -> Vec<Line> {
    let mut out = vec![Line::Head(block.title)];
    for fact in &block.facts {
        if fact.label.is_empty() {
            let broken = wrap(&fact.value, theme::SMALL, COLUMN_W - 28);
            out.extend(fact.value.broken(&broken).into_iter().map(Line::Words));
        } else {
            out.push(Line::Row((&fact.label).into(), fact.value.clone()));
        }
    }
    out
}

fn line_height(line: &Line) -> i32 {
    match line {
        Line::Head(_) => HEAD_H,
        Line::Row(..) => ROW_H,
        Line::Words(_) => LINE_H,
    }
}

/// The column each block goes in, `highs` high: under the shorter one, unless
/// that needs more than `room`; then as even as they can be shared out.
fn places(highs: &[i32], room: i32) -> Vec<usize> {
    let needs = |places: &[usize]| {
        let mut columns = [0; 2];
        for (&high, &column) in highs.iter().zip(places) {
            columns[column] += high + BLOCK_GAP;
        }
        columns
    };
    let mut simple = Vec::new();
    for _ in highs {
        let columns = needs(&simple);
        simple.push(usize::from(columns[1] < columns[0]));
    }
    let high = |places: &Vec<usize>| needs(places).into_iter().max().unwrap_or(0);
    // More than a dozen blocks is more than there are kinds of.
    if high(&simple) <= room || highs.len() > 12 {
        return simple;
    }
    let ways = (0..1usize << highs.len())
        .map(|way| (0..highs.len()).map(|i| way >> i & 1).collect::<Vec<_>>());
    ways.min_by_key(high).unwrap_or(simple)
}

/// The buttons from `left` on, in rows a column wide from 0 down, and how high
/// they are with the room under them.
fn button_rows(buttons: &[ItemButton], left: i32) -> (Vec<Rect>, i32) {
    let (mut x, mut y) = (left, 0);
    let mut out: Vec<Rect> = Vec::new();
    for (text, _) in buttons {
        let r = Rect::new(x, y, button_width(text), theme::BUTTON_H);
        let r = match r.right() > left + COLUMN_W && x > left {
            true => Rect::new(left, r.bottom() + theme::GAP, r.w as i32, r.h as i32),
            false => r,
        };
        (x, y) = (r.right() + theme::GAP, r.y);
        out.push(r);
    }
    let foot = out.last().map_or(0, |r| r.bottom() + theme::PAD);
    (out, foot)
}

/// Where everything goes.
struct Layout {
    panel: Rect,
    picture: Rect,
    about: Vec<String>,
    /// The remark, under it.
    note: Vec<String>,
    /// The top left corner of what it says of it.
    about_at: (i32, i32),
    /// Each block's top left corner, and its lines.
    blocks: Vec<((i32, i32), Vec<Line>)>,
    beside: Rect,
    buttons: Vec<Rect>,
}

impl Layout {
    fn new(sheet: &ItemSheet, buttons: &[ItemButton], win: (u32, u32)) -> Self {
        if sheet.aside {
            return Self::aside(sheet, buttons, win);
        }
        let large = Self::with(sheet, buttons, win, PICTURE_BOX);
        match large.panel.y >= 0 {
            true => large,
            false => Self::with(sheet, buttons, win, SMALL_BOX),
        }
    }

    /// In one column at the right. Blocks there is no room for are left out,
    /// and it says so: a click on the item itself opens the whole window.
    fn aside(sheet: &ItemSheet, buttons: &[ItemButton], (w, h): (u32, u32)) -> Self {
        let left = w as i32 - ASIDE_W - theme::SCREEN_MARGIN;
        let x = left + theme::PAD;
        let mut y = theme::TITLE_H + theme::PAD;
        let picture = Rect::new(x, y, ASIDE_BOX, ASIDE_BOX);
        y += ASIDE_BOX + 8;
        let about = wrap(&sheet.about, theme::BODY, COLUMN_W);
        let note = wrap(&sheet.note, theme::SMALL, COLUMN_W);
        let about_y = y;
        y += (about.len() + note.len()) as i32 * LINE_H + 8;
        let beside = Rect::new(x, y, COLUMN_W, LINE_H);
        if sheet.beside.is_some() {
            y += LINE_H + 4;
        }
        let (mut places, foot) = button_rows(buttons, x);
        let room = h as i32 - 2 * theme::SCREEN_MARGIN - foot;
        let all: Vec<Vec<Line>> = sheet.blocks.iter().map(lines).collect();
        let mut blocks = Vec::new();
        let count = all.len();
        for (i, lines) in all.into_iter().enumerate() {
            let high: i32 = lines.iter().map(line_height).sum();
            // Unless it is the last, room for the line that says there is more.
            let more = if i + 1 < count { LINE_H } else { 0 };
            if y + high + BLOCK_GAP + more > room {
                let words = Line::Words("Click the item itself to see the rest".into());
                blocks.push(((x, y), vec![words]));
                y += LINE_H + BLOCK_GAP;
                break;
            }
            blocks.push(((x, y), lines));
            y += high + BLOCK_GAP;
        }
        let top = (h as i32 - y - foot) / 2;
        let down = |r: Rect| Rect { y: r.y + top, ..r };
        blocks.iter_mut().for_each(|(at, _)| at.1 += top);
        places.iter_mut().for_each(|r| r.y += top + y);
        Self {
            panel: Rect::new(left, top, ASIDE_W, y + foot),
            picture: down(picture),
            about,
            note,
            about_at: (x, top + about_y),
            blocks,
            beside: down(beside),
            buttons: places,
        }
    }

    /// With the picture in a box `side` wide and high.
    fn with(sheet: &ItemSheet, buttons: &[ItemButton], (w, h): (u32, u32), side: i32) -> Self {
        let text_w = W - 2 * theme::PAD - side - SPACE;
        let about = wrap(&sheet.about, theme::BODY, text_w);
        let note = wrap(&sheet.note, theme::SMALL, text_w);
        let top = theme::TITLE_H + theme::PAD + side + theme::PAD;
        let beside_h = if sheet.beside.is_some() {
            LINE_H + 4
        } else {
            0
        };
        let foot = match buttons.is_empty() {
            true => 0,
            false => theme::BUTTON_H + theme::PAD,
        };
        let all: Vec<Vec<Line>> = sheet.blocks.iter().map(lines).collect();
        let highs: Vec<i32> = all
            .iter()
            .map(|b| b.iter().map(line_height).sum())
            .collect();
        let first = top + beside_h;
        let places = places(&highs, h as i32 - first - foot);
        let mut columns = [first; 2];
        let mut blocks = Vec::new();
        for ((lines, high), column) in all.into_iter().zip(highs).zip(places) {
            let x = theme::PAD + column as i32 * (COLUMN_W + SPACE);
            blocks.push(((x, columns[column]), lines));
            columns[column] += high + BLOCK_GAP;
        }
        let low = columns[0].max(columns[1]);
        let high = low + foot;
        let panel = Rect::new((w as i32 - W) / 2, (h as i32 - high) / 2, W, high);
        let (x, y) = (panel.x, panel.y);
        for ((bx, by), _) in &mut blocks {
            (*bx, *by) = (*bx + x, *by + y);
        }
        let mut right = x + theme::PAD;
        let buttons = buttons.iter().map(|(text, _)| {
            let at = Rect::new(right, y + low, button_width(text), theme::BUTTON_H);
            right = at.right() + theme::GAP;
            at
        });
        Self {
            buttons: buttons.collect(),
            panel,
            picture: Rect::new(x + theme::PAD, y + theme::TITLE_H + theme::PAD, side, side),
            about,
            note,
            about_at: (
                x + theme::PAD + side + SPACE,
                y + theme::TITLE_H + theme::PAD + LINE_H + 4,
            ),
            blocks,
            beside: Rect::new(x + theme::PAD, y + top, W - 2 * theme::PAD, LINE_H),
        }
    }
}

/// What of the window is at pixel `(x, y)`.
pub fn item_hit(
    sheet: &ItemSheet,
    buttons: &[ItemButton],
    win: (u32, u32),
    (x, y): (i32, i32),
) -> ItemHit {
    let layout = Layout::new(sheet, buttons, win);
    if !layout.panel.contains(x, y) {
        return ItemHit::Outside;
    }
    if widgets::close_button(layout.panel).contains(x, y) {
        return ItemHit::Close;
    }
    let at = layout.buttons.iter().position(|b| b.contains(x, y));
    at.map_or(ItemHit::Panel, ItemHit::Button)
}

/// The window; what is under `cursor` brighter.
pub fn item_elements(
    sheet: &ItemSheet,
    buttons: &[ItemButton],
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let layout = Layout::new(sheet, buttons, win);
    let mut out = titled_window(
        layout.panel,
        crate::render::ui::Dept::Cargo,
        &sheet.name,
        cursor,
    );
    header(&mut out, sheet, &layout);
    if let Some(beside) = &sheet.beside {
        let (small, dim) = (theme::SMALL, theme::TEXT_DIM);
        out.push(label(layout.beside, Align::Left, small, dim, beside));
    }
    for ((x, y), lines) in &layout.blocks {
        let mut y = *y;
        for (i, line) in lines.iter().enumerate() {
            let r = Rect::new(*x, y, COLUMN_W, line_height(line));
            draw_line(&mut out, line, r, i % 2 == 0);
            y = r.bottom();
        }
    }
    for (&(text, does), &r) in buttons.iter().zip(&layout.buttons) {
        let hovered = cursor.is_some_and(|(x, y)| r.contains(x, y));
        let look = if does { Look::Normal } else { Look::Off };
        out.extend(button(r, text, look, hovered));
    }
    out
}

/// The picture, and beside it what the item is.
fn header(out: &mut Vec<UiElement>, sheet: &ItemSheet, layout: &Layout) {
    let picture = layout.picture;
    out.push(boxed(picture, theme::WELL, theme::EDGE));
    out.extend(sheet.picture.map(|sprite| UiElement::Sprite {
        x: picture.x + ROUND,
        y: picture.y + ROUND,
        size: picture.w - 2 * ROUND as u32,
        sprite,
        tint: None,
    }));
    let x = picture.right() + SPACE;
    let line = |y: i32| Rect::new(x, y, layout.panel.right() - theme::PAD - x, LINE_H);
    let y = picture.y;
    let (small, body) = (theme::SMALL, theme::BODY);
    let class = widgets::title_words(&sheet.class);
    out.push(label(
        line(y),
        Align::Left,
        small,
        theme::TEXT_HEADING,
        class,
    ));
    let (from, mut about) = layout.about_at;
    for words in &layout.about {
        let r = Rect::new(
            from,
            about,
            layout.panel.right() - theme::PAD - from,
            LINE_H,
        );
        out.push(label(r, Align::Left, body, theme::TEXT, &**words));
        about += LINE_H;
    }
    for words in &layout.note {
        let r = Rect::new(
            from,
            about,
            layout.panel.right() - theme::PAD - from,
            LINE_H,
        );
        out.push(widgets::note(r, theme::TEXT_DIM, words));
        about += LINE_H;
    }
    let mut y = picture.bottom() - sheet.basics.len() as i32 * LINE_H;
    for words in &sheet.basics {
        let dim = theme::TEXT_DIM;
        out.push(label(line(y), Align::Left, small, dim, words.clone()));
        y += LINE_H;
    }
}

/// One line in `r`; every other one on a faint band.
fn draw_line(out: &mut Vec<UiElement>, line: &Line, r: Rect, band: bool) {
    let inner = Rect::new(r.x + 8, r.y, r.w as i32 - 16, r.h as i32);
    let small = theme::SMALL;
    match line {
        Line::Head(title) => out.extend(heading(r, title)),
        Line::Words(words) => {
            out.push(label(inner, Align::Left, small, theme::TEXT, words.clone()));
        }
        Line::Row(what, value) => {
            if band {
                out.push(super::filled(r, theme::WELL));
            }
            let dim = theme::TEXT_DIM;
            out.push(label(inner, Align::Left, small, dim, what.clone()));
            out.push(label(
                inner,
                Align::Right,
                small,
                theme::TEXT,
                value.clone(),
            ));
        }
    }
}

#[cfg(test)]
mod tests;
