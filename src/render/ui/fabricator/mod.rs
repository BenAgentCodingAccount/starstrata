//! A fabricator's window: what it can make at the left, with a search box;
//! what the chosen thing is made of in the middle, with a table for the slot
//! picked; how it would come out, who makes it and how many at the right;
//! and what is queued along the bottom.

mod items;
mod queue;
mod result;
mod slots;

use super::choice_table::{TableHit, TableState};
use super::console::{frame, open_over};
use super::sheet::Sheet;
use super::{theme, widgets, ItemIcons, Rect, UiElement};
use crate::game::fabricator::{Maker, Pick};
use crate::game::view::{Choices, FabRecipe, FabricatorView, MakerRow, Preview};
use crate::game::world::TileKind;

pub use items::{line_of, listed};

/// The most it takes of the screen.
const W: i32 = 1400;
const H: i32 = 860;
const ITEMS_W: i32 = 236;
const RESULT_W: i32 = 300;
const HEAD_H: i32 = 26;
const QUEUE_ROW: i32 = 40;
const TRAY_HEAD: i32 = 32;
/// Free above the queue's first line and under its last.
const TRAY_GAP: i32 = 5;

/// How many lines of the queue show at once: more in a window that has the
/// room.
pub fn queue_lines((_, h): (u32, u32)) -> usize {
    if h >= H as u32 {
        6
    } else {
        4
    }
}

/// Where typing goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FabField {
    Search,
    Amount,
    Kept,
    /// The runs of a line of the queue.
    Runs(usize),
}

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FabHit {
    Outside,
    /// The window, on nothing that does anything.
    Panel,
    Close,
    /// Type here from now on.
    Type(FabField),
    ClearSearch,
    /// Show this recipe.
    Recipe(u16),
    /// All about an item kind.
    About(u16),
    /// Choose for this slot.
    Slot(usize),
    Table(TableHit),
    /// Put a material on the list of what is kept in stock, or take it off.
    Toggle(u16),
    /// One place up on that list.
    Raise(u16),
    /// The next who may make it, or the one before.
    Maker(bool),
    Amount(u16),
    Add,
    /// Keep this many in stock.
    Keep(u16),
    /// Choose what the kept ones are made of, or back.
    KeptOf,
    Runs(usize, u16),
    Up(usize),
    Down(usize),
    Remove(usize),
}

/// A part of the window a wheel turns by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FabArea {
    Items,
    Table,
    Queue,
    Elsewhere,
}

/// One material that may be on the list of what is kept in stock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankedKind {
    pub item: u16,
    pub name: String,
    pub have: u32,
    /// Its place on the list, if it is on it.
    pub place: Option<usize>,
}

/// All that the window shows.
#[derive(Debug, Clone)]
pub struct FabWindow {
    pub view: FabricatorView,
    pub search: String,
    /// Where typing goes, and what was typed of a number.
    pub typing: Option<(FabField, String)>,
    /// The recipe shown, by its place in the view.
    pub recipe: Option<usize>,
    /// What goes into each of its slots, and what that is called.
    pub picks: Vec<(Pick, String)>,
    pub slot: usize,
    /// What there is for that slot.
    pub choices: Option<Choices>,
    pub table: TableState,
    pub maker: Maker,
    pub makers: Vec<MakerRow>,
    pub preview: Preview,
    pub amount: u16,
    /// What the kept ones may be made of for that slot, while that is chosen.
    pub ranked: Option<Vec<RankedKind>>,
    /// The first line that shows of the items, and of the queue.
    pub first_item: usize,
    pub first_line: usize,
}

impl FabWindow {
    pub fn shown(&self) -> Option<&FabRecipe> {
        self.view.recipes.get(self.recipe?)
    }

    /// What is typed into `field`, if it is.
    fn typed(&self, field: FabField) -> Option<&str> {
        let (at, words) = self.typing.as_ref()?;
        (*at == field).then_some(words.as_str())
    }
}

/// The boxes of its parts.
struct Areas {
    panel: Rect,
    items: Rect,
    middle: Rect,
    result: Rect,
    queue: Rect,
}

fn areas((w, h): (u32, u32)) -> Areas {
    let (w, h) = (w as i32, h as i32);
    let wide = (w - 2 * theme::SCREEN_MARGIN).min(W);
    let high = (h - 2 * theme::SCREEN_MARGIN).min(H);
    let panel = Rect::new((w - wide) / 2, (h - high) / 2, wide, high);
    let left = panel.x + theme::PAD;
    let right = panel.right() - theme::PAD;
    // The queue is a tray of its own, as wide as the window.
    let queue_h = TRAY_HEAD + queue_lines((w as u32, h as u32)) as i32 * QUEUE_ROW + 2 * TRAY_GAP;
    let queue_y = panel.bottom() - 1 - queue_h;
    let top = panel.y + theme::TITLE_H + 6;
    let deep = queue_y - 8 - top;
    let middle_x = left + ITEMS_W + theme::PAD;
    let result_x = right - RESULT_W;
    Areas {
        panel,
        items: Rect::new(left, top, ITEMS_W, deep),
        middle: Rect::new(middle_x, top, result_x - theme::PAD - middle_x, deep),
        result: Rect::new(result_x, top, RESULT_W, deep),
        queue: Rect::new(panel.x + 1, queue_y, wide - 2, queue_h),
    }
}

/// Which part of the window `(x, y)` is over.
pub fn fabricator_area(win: (u32, u32), (x, y): (i32, i32)) -> FabArea {
    let all = areas(win);
    let parts = [
        (all.items, FabArea::Items),
        (all.middle, FabArea::Table),
        (all.queue, FabArea::Queue),
    ];
    let over = parts.into_iter().find(|(r, _)| r.contains(x, y));
    over.map_or(FabArea::Elsewhere, |a| a.1)
}

/// The window drawn, and what a click where does.
pub fn fabricator_sheet(
    of: &FabWindow,
    icons: &ItemIcons,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Sheet<FabHit> {
    let all = areas(win);
    let tag = match of.view.kind {
        TileKind::Stove => "GAL-1",
        _ => "IND-2",
    };
    let mut sheet = Sheet::new(cursor);
    sheet.ui = frame(all.panel, &of.view.name, tag, cursor);
    sheet.spot(all.panel, FabHit::Panel);
    sheet.spot(widgets::close_button(all.panel), FabHit::Close);
    items::draw(&mut sheet, all.items, of, icons);
    if let Some(recipe) = of.shown() {
        slots::draw(&mut sheet, all.middle, (of, recipe), icons);
        result::draw(&mut sheet, all.result, (of, recipe), icons);
    }
    queue::draw(&mut sheet, (all.queue, queue_lines(win)), of, icons);
    let over = UiElement::Shape(open_over(all.panel));
    sheet.ui.push(over);
    sheet
}
