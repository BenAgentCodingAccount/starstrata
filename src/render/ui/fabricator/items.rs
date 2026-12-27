//! The list of what it can make: a heading for each kind of thing, those
//! searched for alone.

use super::{FabField, FabHit, FabWindow, HEAD_H};
use crate::game::defs::FabTab;
use crate::game::view::{FabRecipe, FabricatorView};
use crate::render::ui::sheet::{first_line, Sheet};
use crate::render::ui::widgets::{self, Look};
use crate::render::ui::{theme, Align, ItemIcons, Rect, UiElement};

const ROW: i32 = 27;
const SEARCH_H: i32 = 30;

/// A line of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line<'a> {
    Heading(FabTab),
    Recipe(&'a FabRecipe),
}

/// The recipes that `search` finds (all, with none), in the list's order.
pub fn listed<'a>(view: &'a FabricatorView, search: &str) -> Vec<&'a FabRecipe> {
    let search = search.to_lowercase();
    let found = |r: &&FabRecipe| r.name.to_lowercase().contains(&search);
    let of = |tab| view.recipes.iter().filter(move |r| r.tab == tab);
    FabTab::of(view.kind).flat_map(of).filter(found).collect()
}

fn lines(of: &FabWindow) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    let mut tab = None;
    for recipe in listed(&of.view, &of.search) {
        if tab != Some(recipe.tab) {
            tab = Some(recipe.tab);
            out.push(Line::Heading(recipe.tab));
        }
        out.push(Line::Recipe(recipe));
    }
    out
}

/// Which line of the list `recipe` is on.
pub fn line_of(view: &FabricatorView, search: &str, recipe: u16) -> usize {
    let all = listed(view, search);
    let at = all.iter().position(|r| r.id == recipe).unwrap_or(0);
    let tabs = all.iter().take(at + 1).map(|r| r.tab);
    let mut seen: Vec<FabTab> = tabs.collect();
    seen.dedup();
    at + seen.len()
}

pub(super) fn draw(sheet: &mut Sheet<FabHit>, r: Rect, of: &FabWindow, icons: &ItemIcons) {
    let search = Rect {
        h: SEARCH_H as u32,
        ..r
    };
    let typing = of.typed(FabField::Search).is_some();
    let hovered = sheet.hovers(search);
    let boxed = widgets::search_box(search, &of.search, typing, hovered);
    sheet.ui.extend(boxed);
    sheet.spot(search, FabHit::Type(FabField::Search));
    if !of.search.is_empty() {
        let clear = Rect::new(search.right() - 27, search.y + 3, 24, 24);
        sheet.button(clear, "×", Look::Normal, Some(FabHit::ClearSearch));
    }
    let top = search.bottom() + theme::GAP;
    let list = Rect::new(r.x, top, r.w as i32, r.bottom() - top);
    let shown = (list.h as i32 / ROW) as usize;
    let lines = lines(of);
    if lines.is_empty() {
        let row = Rect {
            h: HEAD_H as u32,
            ..list
        };
        sheet.note(row, Align::Left, theme::TEXT_DIM, "Nothing by that name");
    }
    let first = first_line(of.first_item, shown, lines.len());
    for (i, line) in lines.iter().skip(first).take(shown).enumerate() {
        let row = Rect::new(list.x, list.y + i as i32 * ROW, list.w as i32 - 8, ROW - 1);
        match line {
            Line::Heading(tab) => {
                let words = format!("{tab:?}");
                sheet.ui.extend(widgets::heading(row, &words));
            }
            Line::Recipe(recipe) => {
                let on = of.shown().is_some_and(|s| s.id == recipe.id);
                sheet.row(row, on, FabHit::Recipe(recipe.id));
                if let Some(sprite) = icons.get(recipe.item) {
                    sheet.ui.push(UiElement::Sprite {
                        x: row.x + 4,
                        y: row.y + 3,
                        size: 20,
                        sprite,
                        tint: None,
                    });
                }
                let name = Rect::new(row.x + 30, row.y, row.w as i32 - 78, row.h as i32);
                sheet.note(name, Align::Left, theme::TEXT, recipe.name.as_str());
                let (have, color) = match (&recipe.kept, recipe.have) {
                    (Some(k), n) if n < u32::from(k.count) => {
                        (format!("{n}/{}", k.count), theme::WARN)
                    }
                    (Some(k), n) => (format!("{n}/{}", k.count), theme::GOOD),
                    (None, 0) => (String::new(), theme::TEXT_DIM),
                    (None, n) => (n.to_string(), theme::TEXT_DIM),
                };
                sheet.note(row.inset(6, 0), Align::Right, color, have);
            }
        }
    }
    sheet.scroll_bar(list, (first, shown, lines.len()));
}
