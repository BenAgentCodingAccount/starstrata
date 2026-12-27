//! The table to choose from what goes into something: a line for each
//! different thing, with how many there are, how far off and the numbers
//! that count, the best of each green and the worst red. For any window that
//! asks what to make a thing of.

use std::cmp::Reverse;

use super::sheet::{first_line, Sheet};
use super::theme::{self, Rgba};
use super::widgets::{text_width, Look};
use super::{Align, ItemIcons, Rect, UiElement};
use crate::game::crafting::Ware;
use crate::game::defs::{CraftStat, FormulaInput, Prop};
use crate::game::view::{Choice, Choices, Column};

const ROW: i32 = 26;
const HEAD: i32 = 24;
/// How wide the columns are that are always there.
const GRADE_W: i32 = 48;
const HAVE_W: i32 = 46;
const NEAR_W: i32 = 52;
/// The least that is left for the names.
const NAME_W: i32 = 220;
/// The most a number's column is wider than its heading needs.
const SPARE_W: i32 = 40;

/// What the lines are sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    Grade,
    Have,
    Near,
    /// A [`crate::game::view::Column`], by its place.
    Number(usize),
}

/// How a table stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TableState {
    /// What it is sorted by, and whether the other way round.
    pub sort: Option<(SortBy, bool)>,
    /// The first line that shows.
    pub first: usize,
}

impl TableState {
    /// Sort by `by`; again, the other way round.
    pub fn sort_by(&mut self, by: SortBy) {
        self.sort = match self.sort {
            Some((now, turned)) if now == by => Some((by, !turned)),
            _ => Some((by, false)),
        };
    }
}

/// What a click on it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableHit {
    Sort(SortBy),
    Take(Ware),
    /// Have one made: this one of [`Choices::orders`].
    Make(usize),
}

impl TableHit {
    /// What a click on `row` does.
    pub fn of(row: &Choice) -> Self {
        row.order.map_or(Self::Take(row.ware), Self::Make)
    }
}

/// Its lines in order: what doesn't fit always comes last.
pub fn sorted(all: &Choices, sort: Option<(SortBy, bool)>) -> Vec<&Choice> {
    let mut rows: Vec<&Choice> = all.rows.iter().collect();
    let Some((by, turned)) = sort else {
        return rows;
    };
    // The best first: the most, but the nearest and where less is better the
    // least.
    let key = |r: &Choice| -> Option<i64> {
        match by {
            SortBy::Grade => r.grade.map(|g| -i64::from(g)),
            SortBy::Have => Some(-i64::from(r.have)),
            SortBy::Near => r.near.map(i64::from),
            SortBy::Number(i) => {
                let n = r.numbers.get(i).copied().flatten().map(i64::from)?;
                let less = all.columns[i].more == Some(false);
                Some(if less { n } else { -n })
            }
        }
    };
    rows.sort_by_key(|r| {
        let k = key(r).map(|k| if turned { -k } else { k });
        (r.refused.is_some(), k.is_none(), k, Reverse(r.have))
    });
    rows
}

/// `n` of 1000 as it is shown, of 100.
fn whole(n: u16) -> u16 {
    (n + 5) / 10
}

/// The best and the worst number of column `i` among what fits, if they
/// differ and either is better.
fn extremes(all: &Choices, i: usize) -> Option<(u16, u16)> {
    let more = all.columns[i].more?;
    let fits = all.rows.iter().filter(|r| r.refused.is_none());
    let numbers = fits.filter_map(|r| r.numbers[i].map(whole));
    let (least, most) = numbers.fold((u16::MAX, 0), |(a, b), n| (a.min(n), b.max(n)));
    let ends = if more { (most, least) } else { (least, most) };
    (least < most).then_some(ends)
}

/// What a column of `of` is called, in one word.
fn head_of(of: FormulaInput) -> &'static str {
    match of {
        FormulaInput::Has(Prop::MeltingPoint) => "Melting",
        FormulaInput::Has(Prop::ThermalMass) => "Thermal",
        FormulaInput::Has(Prop::EnergyDensity) => "Energy",
        FormulaInput::Has(Prop::SpecificHeat) => "Heating",
        FormulaInput::Is(CraftStat::HeatTolerance) => "Heat",
        _ => of.name(),
    }
}

/// How many lines fit in `r`.
pub fn lines_in(r: Rect) -> usize {
    ((r.h as i32 - HEAD) / ROW).max(1) as usize
}

/// Draw `all` in `r` with `chosen` lit; `hit` makes a click one of the
/// window's.
pub fn choice_table<H: Copy>(
    sheet: &mut Sheet<H>,
    r: Rect,
    all: &Choices,
    (icons, chosen, state): (&ItemIcons, Option<TableHit>, TableState),
    hit: impl Fn(TableHit) -> H,
) {
    let graded = all.rows.iter().any(|row| row.grade.is_some());
    let mut heads = vec![
        ("Have", HAVE_W, SortBy::Have),
        ("Away", NEAR_W, SortBy::Near),
    ];
    if graded {
        heads.insert(0, ("Grade", GRADE_W, SortBy::Grade));
    }
    let needs = |c: &Column| text_width(head_of(c.of), theme::SMALL) + 12;
    let taken: i32 = heads.iter().map(|h| h.1).sum();
    let needed: i32 = all.columns.iter().map(needs).sum();
    let spare = (r.w as i32 - 10 - NAME_W - taken - needed) / all.columns.len().max(1) as i32;
    let spare = spare.clamp(0, SPARE_W);
    let of = all.columns.iter().enumerate();
    heads.extend(of.map(|(i, c)| (head_of(c.of), needs(c) + spare, SortBy::Number(i))));

    let wide: i32 = heads.iter().map(|h| h.1).sum();
    let from = r.right() - 10 - wide;
    let name_w = from - r.x;
    let mut x = from;
    for &(name, w, by) in &heads {
        let head = Rect::new(x, r.y, w, HEAD);
        let on = state.sort.filter(|s| s.0 == by);
        let color = match (on.is_some(), sheet.hovers(head)) {
            (true, _) => theme::ACCENT_EDGE,
            (false, true) => theme::TEXT,
            (false, false) => theme::TEXT_HEADING,
        };
        sheet.note(head.inset(3, 0), Align::Right, color, name);
        sheet.spot(head, hit(TableHit::Sort(by)));
        x += w;
    }
    let rows = sorted(all, state.sort);
    let shown = lines_in(r);
    let first = first_line(state.first, shown, rows.len());
    let ends: Vec<_> = (0..all.columns.len()).map(|i| extremes(all, i)).collect();
    for (line, choice) in rows.iter().skip(first).take(shown).enumerate() {
        let row = Rect::new(r.x, r.y + HEAD + line as i32 * ROW, r.w as i32 - 8, ROW - 2);
        let fits = choice.refused.is_none();
        let cell = |x, w| Rect::new(x, row.y, w, row.h as i32).inset(3, 0);
        if fits {
            let does = TableHit::of(choice);
            sheet.row(row, chosen == Some(does), hit(does));
        }
        if let Some(sprite) = icons.get(choice.ware.item) {
            let tint = (!fits).then_some((96, 104, 116));
            sheet.ui.push(UiElement::Sprite {
                x: row.x + 4,
                y: row.y + 2,
                size: 20,
                sprite,
                tint,
            });
        }
        let name = Rect::new(row.x + 30, row.y, name_w - 32, row.h as i32);
        if let Some(why) = &choice.refused {
            let off = theme::TEXT_OFF;
            sheet.note(name, Align::Left, off, choice.name.as_str());
            let rest = cell(from, wide);
            sheet.note(rest, Align::Right, off, why.as_str());
            continue;
        }
        let there = choice.have > 0;
        let plain = if there { theme::TEXT } else { theme::TEXT_DIM };
        sheet.note(name, Align::Left, plain, choice.name.as_str());
        let mut x = from;
        for &(_, w, by) in &heads {
            let (words, color): (String, Rgba) = match by {
                SortBy::Grade => (choice.grade.map_or("–".into(), |g| g.to_string()), plain),
                SortBy::Have if choice.order.is_some() => ("make".into(), theme::ACCENT_EDGE),
                SortBy::Have if there => (choice.have.to_string(), plain),
                SortBy::Have => ("none".to_string(), theme::WARN),
                SortBy::Near => (choice.near.map_or("–".into(), |n| format!("{n} m")), plain),
                SortBy::Number(i) => match choice.numbers[i] {
                    None => ("–".to_string(), theme::TEXT_DIM),
                    Some(n) => {
                        let color = match ends[i] {
                            Some((best, _)) if whole(n) == best => theme::GOOD,
                            Some((_, worst)) if whole(n) == worst => theme::BAD,
                            _ => plain,
                        };
                        (whole(n).to_string(), color)
                    }
                },
            };
            sheet.note(cell(x, w), Align::Right, color, words);
            x += w;
        }
    }
    let list = Rect::new(r.x, r.y + HEAD, r.w as i32, shown as i32 * ROW);
    sheet.scroll_bar(list, (first, shown, rows.len()));
}

/// A line to turn a kind on or off in a ranked list, with its place in it.
pub fn ranked_line<H: Copy>(
    sheet: &mut Sheet<H>,
    r: Rect,
    (name, have, place): (&str, u32, Option<usize>),
    (toggle, up): (H, Option<H>),
) {
    let side = r.h as i32 - 2;
    sheet.row(r, false, toggle);
    let tick = Rect::new(r.x + 4, r.y + 1, side, side);
    let look = if place.is_some() {
        Look::On
    } else {
        Look::Normal
    };
    let word = place.map_or(String::new(), |n| (n + 1).to_string());
    sheet.button(tick, &word, look, Some(toggle));
    let color = if place.is_some() {
        theme::TEXT
    } else {
        theme::TEXT_DIM
    };
    let words = Rect::new(tick.right() + 10, r.y, r.w as i32 - 180, r.h as i32);
    sheet.note(words, Align::Left, color, name);
    let count = Rect::new(r.right() - 140, r.y, 90, r.h as i32);
    let have = match have {
        0 => "none".to_string(),
        n => format!("{n} there"),
    };
    sheet.note(count, Align::Right, theme::TEXT_DIM, have);
    if let Some(up) = up {
        let arrow = Rect::new(r.right() - side - 12, r.y + 1, side, side);
        sheet.button(arrow, "▲", Look::Normal, Some(up));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(item: u16, have: u32, near: Option<u32>, n: u16, fits: bool) -> Choice {
        Choice {
            ware: item.into(),
            name: item.to_string(),
            grade: None,
            have,
            near,
            numbers: vec![Some(n)],
            refused: (!fits).then(|| "too soft".to_string()),
            order: None,
        }
    }

    fn table(more: Option<bool>) -> Choices {
        Choices {
            columns: vec![Column {
                of: FormulaInput::Has(Prop::Hardness),
                more,
            }],
            rows: vec![
                choice(1, 5, Some(9), 400, true),
                choice(2, 0, None, 900, true),
                choice(3, 2, Some(3), 600, true),
                choice(4, 99, Some(1), 990, false),
            ],
            orders: Vec::new(),
        }
    }

    fn order(all: &Choices, by: SortBy, turned: bool) -> Vec<u16> {
        let rows = sorted(all, Some((by, turned)));
        rows.iter().map(|r| r.ware.item).collect()
    }

    #[test]
    fn the_best_comes_first_and_what_does_not_fit_last() {
        let all = table(Some(true));
        assert_eq!(order(&all, SortBy::Number(0), false), [2, 3, 1, 4]);
        assert_eq!(order(&all, SortBy::Number(0), true), [1, 3, 2, 4]);
        assert_eq!(order(&all, SortBy::Near, false), [3, 1, 2, 4]);
        assert_eq!(order(&all, SortBy::Have, false), [1, 3, 2, 4]);
        let less = table(Some(false));
        assert_eq!(order(&less, SortBy::Number(0), false), [1, 3, 2, 4]);
    }

    #[test]
    fn best_and_worst_are_of_what_fits() {
        assert_eq!(extremes(&table(Some(true)), 0), Some((90, 40)));
        assert_eq!(extremes(&table(Some(false)), 0), Some((40, 90)));
        assert_eq!(extremes(&table(None), 0), None);
    }
}
