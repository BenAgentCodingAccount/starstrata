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
use crate::game::defs::Defs;
use crate::game::view::ItemView;
use crate::render::snapshot::SpriteId;

pub use facts::Block;

const W: i32 = 900;
/// The box round the picture, and the picture: three times its own size.
const PICTURE_BOX: i32 = 212;
const PICTURE: i32 = 192;
const LINE_H: i32 = 22;
const ROW_H: i32 = 24;
const HEAD_H: i32 = 26;
/// Between columns, and between blocks.
const SPACE: i32 = 22;
const BLOCK_GAP: i32 = 12;
const COLUMN_W: i32 = (W - 2 * theme::PAD - SPACE) / 2;

/// All the window says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSheet {
    pub name: String,
    pub class: String,
    pub about: String,
    pub picture: Option<SpriteId>,
    /// What it weighs and the like, in a line or two.
    pub basics: Vec<Rich>,
    /// What it is compared with.
    pub beside: Option<String>,
    pub blocks: Vec<Block>,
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
            picture: icons.get(kind),
            basics: basics(defs, kind, view),
            beside: beside.map(|b| format!("Compared with the {} {}", b.has.row.name, b.how)),
            blocks,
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
    let size = defs.size_class(kind).map_or("", |s| s.name());
    let mut out = vec![
        Rich::from(format!("{mass}   ·   {volume}   ·   {size} size")),
        Rich::from("Worth ").ink(Ink::Good, &format!("{} credits", def.value)),
    ];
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

/// Where everything goes.
struct Layout {
    panel: Rect,
    picture: Rect,
    about: Vec<String>,
    /// Each block's top left corner, and its lines.
    blocks: Vec<((i32, i32), Vec<Line>)>,
    beside: Rect,
    buttons: Vec<Rect>,
}

impl Layout {
    fn new(sheet: &ItemSheet, buttons: &[ItemButton], (w, h): (u32, u32)) -> Self {
        let text_w = W - 2 * theme::PAD - PICTURE_BOX - SPACE;
        let about = wrap(&sheet.about, theme::BODY, text_w);
        let top = theme::TITLE_H + theme::PAD + PICTURE_BOX + theme::PAD;
        let beside_h = if sheet.beside.is_some() {
            LINE_H + 4
        } else {
            0
        };
        // Each block goes under the shorter column.
        let mut columns = [top + beside_h; 2];
        let mut blocks = Vec::new();
        for block in &sheet.blocks {
            let lines = lines(block);
            let column = usize::from(columns[1] < columns[0]);
            let x = theme::PAD + column as i32 * (COLUMN_W + SPACE);
            let high: i32 = lines.iter().map(line_height).sum();
            blocks.push(((x, columns[column]), lines));
            columns[column] += high + BLOCK_GAP;
        }
        let low = columns[0].max(columns[1]);
        let foot = match buttons.is_empty() {
            true => 0,
            false => theme::BUTTON_H + theme::PAD,
        };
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
            picture: Rect::new(
                x + theme::PAD,
                y + theme::TITLE_H + theme::PAD,
                PICTURE_BOX,
                PICTURE_BOX,
            ),
            about,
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
    let mut out = titled_window(layout.panel, &sheet.name, cursor);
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
    let inset = (PICTURE_BOX - PICTURE) / 2;
    out.extend(sheet.picture.map(|sprite| UiElement::Sprite {
        x: picture.x + inset,
        y: picture.y + inset,
        size: PICTURE as u32,
        sprite,
        tint: None,
    }));
    let x = picture.right() + SPACE;
    let line = |y: i32| Rect::new(x, y, layout.panel.right() - theme::PAD - x, LINE_H);
    let mut y = picture.y;
    let (small, body) = (theme::SMALL, theme::BODY);
    let class = widgets::title_words(&sheet.class);
    out.push(label(
        line(y),
        Align::Left,
        small,
        theme::TEXT_HEADING,
        class,
    ));
    y += LINE_H + 4;
    for words in &layout.about {
        out.push(label(line(y), Align::Left, body, theme::TEXT, &**words));
        y += LINE_H;
    }
    y = picture.bottom() - sheet.basics.len() as i32 * LINE_H;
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
