//! The trade window: what the player and the trader docked have, a tab for
//! each group of goods. Each row has one amount, bought above none and sold
//! below it, with the buttons that change it; the line at the bottom says
//! what the whole deal comes to.

use std::collections::BTreeMap;

use super::console::{frame, open_over};
use super::widgets::{self, button, label, Look, Rich, Rows};
use super::{theme, Align, ItemIcons, Rect, UiElement};
use crate::game::trade::{TradeRow, TradeView, Ware};
use crate::game::view::ResourceGroup;

/// How wide a line is.
const W: i32 = 872;
const ROW_H: i32 = 32;
/// The most rows in a column, and the fewest there is room for.
const PAGE: usize = 11;
const LEAST: usize = 6;
const STATUS_H: i32 = 60;
const TAB_H: i32 = 30;
const TABS_H: i32 = TAB_H + theme::GAP;
/// The names of the columns.
const HEADS_H: i32 = 24;
const FOOT_H: i32 = 44;
const STEP_W: i32 = 44;
const DEAL_W: i32 = 150;
const CLEAR_W: i32 = 90;
const PAGE_W: i32 = 90;

/// What is bought (above 0) or sold (below).
pub type Amounts = BTreeMap<Ware, i32>;

/// Which goods show: a group's, and which page of them.
pub type Shown = (ResourceGroup, usize);

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeHit {
    Outside,
    /// The window, on nothing that does anything.
    Panel,
    Close,
    Tab(ResourceGroup),
    /// The next page of the tab, round to the first again.
    NextPage,
    /// Make this the amount of a ware.
    Set(Ware, i32),
    /// Trade nothing after all.
    Clear,
    Deal,
}

/// The groups either side has something of.
pub fn trade_tabs(view: &TradeView) -> Vec<ResourceGroup> {
    let has = |g: &ResourceGroup| view.rows.iter().any(|r| r.group == *g);
    ResourceGroup::ALL.into_iter().filter(has).collect()
}

fn count(view: &TradeView, group: ResourceGroup) -> usize {
    view.rows.iter().filter(|r| r.group == group).count()
}

/// How many columns of lines there are: two when a group has more than one
/// holds and the window `w` wide has the room.
fn wide(view: &TradeView, w: u32) -> usize {
    let long = ResourceGroup::ALL.iter().any(|&g| count(view, g) > PAGE);
    let room = w as i32 - 2 * theme::SCREEN_MARGIN;
    match long && Rows::width(2, W) + 2 * theme::PAD <= room {
        true => 2,
        false => 1,
    }
}

/// How many pages `group` has in a window of `win`.
pub fn trade_pages(view: &TradeView, group: ResourceGroup, win: (u32, u32)) -> usize {
    let page = PAGE * wide(view, win.0);
    count(view, group).div_ceil(page).max(1)
}

fn rows_shown(view: &TradeView, (group, page): Shown, w: u32) -> impl Iterator<Item = &TradeRow> {
    let of = view.rows.iter().filter(move |r| r.group == group);
    let each = PAGE * wide(view, w);
    of.skip(page * each).take(each)
}

fn panel(view: &TradeView, (w, h): (u32, u32)) -> Rect {
    let columns = wide(view, w);
    let wide = Rows::width(columns, W) + 2 * theme::PAD;
    let most = ResourceGroup::ALL.iter().map(|&g| count(view, g)).max();
    let lines = match columns {
        1 => PAGE,
        _ => most.unwrap_or(0).div_ceil(columns).clamp(LEAST, PAGE),
    };
    let rows = lines as i32 * ROW_H;
    let high = theme::TITLE_H + STATUS_H + TABS_H + HEADS_H + rows + FOOT_H + theme::PAD;
    Rect::new((w as i32 - wide) / 2, (h as i32 - high) / 2, wide, high)
}

/// A short word for a tab.
fn tab_word(group: ResourceGroup) -> &'static str {
    match group {
        ResourceGroup::Fuel => "Fuel",
        ResourceGroup::Medical => "Medical",
        ResourceGroup::Weapons => "Weapons",
        ResourceGroup::Clothing => "Clothing",
        ResourceGroup::Other => "Other",
        group => group.name(),
    }
}

fn tabs(view: &TradeView, panel: Rect) -> Vec<(ResourceGroup, Rect)> {
    let each = (panel.w as i32 - 2 * theme::PAD + theme::GAP) / ResourceGroup::ALL.len() as i32;
    let y = panel.y + theme::TITLE_H + STATUS_H;
    let first = panel.x + theme::PAD;
    let place = |(i, group)| {
        let r = Rect::new(first + i * each, y, each - theme::GAP, TAB_H);
        (group, r)
    };
    (0..).zip(trade_tabs(view)).map(place).collect()
}

/// The lines of the goods `shown`, shared out over the columns; the names of
/// what is in them are above the first ones.
fn lines(view: &TradeView, shown: Shown, panel: Rect, w: u32) -> Rows {
    let top = panel.y + theme::TITLE_H + STATUS_H + TABS_H + HEADS_H;
    let count = rows_shown(view, shown, w).count();
    Rows {
        first: Rect::new(panel.x + theme::PAD, top, W, ROW_H - 4),
        step: ROW_H,
        lines: count.div_ceil(wide(view, w)),
    }
}

/// The columns of a line: name, yours, what they pay, the amount, what
/// they ask, theirs.
fn columns(r: Rect) -> [Rect; 6] {
    let col = |x: i32, w: i32| Rect::new(r.x + x, r.y, w, r.h as i32);
    [
        col(10, 240),
        col(255, 80),
        col(340, 80),
        col(430, 280),
        col(715, 70),
        col(790, 72),
    ]
}

/// The buttons of `row` at `r` with `now` its amount: where, their word,
/// the amount they make it and whether that is another.
fn steps(r: Rect, row: &TradeRow, now: i32) -> [(Rect, &'static str, i32, bool); 4] {
    let c = columns(r)[3];
    let most = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
    let step = |x: i32, word, by: i32| {
        let to = (now + by).clamp(-most(row.ours), most(row.theirs));
        (
            Rect::new(c.x + x, c.y, STEP_W, c.h as i32),
            word,
            to,
            to != now,
        )
    };
    let right = c.w as i32 - STEP_W;
    [
        step(0, "−10", -10),
        step(STEP_W + 4, "−1", -1),
        step(right - STEP_W - 4, "+1", 1),
        step(right, "+10", 10),
    ]
}

/// The buttons at the bottom: the next page, clear and deal.
fn foot(panel: Rect) -> [Rect; 3] {
    let y = panel.bottom() - theme::PAD - theme::BUTTON_H;
    let right = panel.right() - theme::PAD;
    let at = |x: i32, w: i32| Rect::new(x, y, w, theme::BUTTON_H);
    let deal = at(right - DEAL_W, DEAL_W);
    let clear = at(deal.x - theme::GAP - CLEAR_W, CLEAR_W);
    [at(panel.x + theme::PAD, PAGE_W), clear, deal]
}

/// What of the window is at pixel `(x, y)`.
pub fn trade_hit(
    view: &TradeView,
    amounts: &Amounts,
    shown: Shown,
    win: (u32, u32),
    (x, y): (i32, i32),
) -> TradeHit {
    let panel = panel(view, win);
    if !panel.contains(x, y) {
        return TradeHit::Outside;
    }
    if widgets::close_button(panel).contains(x, y) {
        return TradeHit::Close;
    }
    let tab = tabs(view, panel).into_iter().find(|t| t.1.contains(x, y));
    if let Some((group, _)) = tab {
        return TradeHit::Tab(group);
    }
    let [page, clear, deal] = foot(panel);
    if page.contains(x, y) && trade_pages(view, shown.0, win) > 1 {
        return TradeHit::NextPage;
    }
    if clear.contains(x, y) {
        return TradeHit::Clear;
    }
    if deal.contains(x, y) && view.refusal(amounts).is_none() {
        return TradeHit::Deal;
    }
    let mut all = rows_shown(view, shown, win.0).enumerate();
    let rows = lines(view, shown, panel, win.0);
    let found = all.find_map(|(i, of)| {
        let now = amounts.get(&of.ware).copied().unwrap_or(0);
        let mut on = steps(rows.at(i), of, now).into_iter();
        let (_, _, to, _) = on.find(|(r, _, _, live)| *live && r.contains(x, y))?;
        Some(TradeHit::Set(of.ware, to))
    });
    found.unwrap_or(TradeHit::Panel)
}

/// What the deal comes to, in words, and in which colour.
fn sum_words(view: &TradeView, amounts: &Amounts) -> (String, theme::Rgba) {
    if let Some(why) = view.refusal(amounts) {
        let none = amounts.values().all(|&n| n == 0);
        let color = if none { theme::TEXT_DIM } else { theme::BAD };
        return (why.to_string(), color);
    }
    match view.balance(amounts) {
        0 => ("An even swap".to_string(), theme::GOOD),
        n @ 1.. => (format!("You get {n} credits"), theme::GOOD),
        n => (format!("You pay {} credits", -n), theme::WARN),
    }
}

/// The window, what is under `cursor` brighter.
pub fn trade_elements(
    view: &TradeView,
    amounts: &Amounts,
    icons: &ItemIcons,
    win: (u32, u32),
    shown: Shown,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let panel = panel(view, win);
    let over = |r: Rect| cursor.is_some_and(|(x, y)| r.contains(x, y));
    let dim = theme::TEXT_DIM;
    let mut out = frame(panel, &format!("Trade: {}", view.name), "TRD-1", cursor);
    let secs = view.left / 10;
    let figures = [
        ("You have", view.ours.to_string(), "credits"),
        ("They have", view.theirs.to_string(), "credits"),
        ("Leaves in", format!("{}:{:02}", secs / 60, secs % 60), ""),
    ];
    let mut at = Rect::new(
        panel.x + theme::PAD,
        panel.y + theme::TITLE_H + 6,
        panel.w as i32 / 3,
        STATUS_H - 12,
    );
    for (name, value, unit) in figures {
        let (drawn, wide) = widgets::figure(at, name, &value, unit);
        out.extend(drawn);
        at.x += wide + 40;
    }
    for (group, r) in tabs(view, panel) {
        let of = view.rows.iter().filter(|r| r.group == group);
        let chosen = |r: &TradeRow| amounts.get(&r.ware).is_some_and(|&n| n != 0);
        let mark = if of.clone().any(chosen) { " •" } else { "" };
        let word = format!("{}{mark}", tab_word(group));
        out.extend(button(r, &word, Look::on(group == shown.0), over(r)));
    }
    let words = [
        "",
        "You have",
        "They pay",
        "Sell / Buy",
        "They ask",
        "They have",
    ];
    let aligns = [
        Align::Left,
        Align::Right,
        Align::Right,
        Align::Centre,
        Align::Right,
        Align::Right,
    ];
    let rows = lines(view, shown, panel, win.0);
    let count = rows_shown(view, shown, win.0).count();
    for top in (0..count).step_by(rows.lines.max(1)) {
        let first = rows.at(top);
        let heads = Rect::new(first.x, first.y - HEADS_H, W, HEADS_H);
        for ((c, word), align) in columns(heads).into_iter().zip(words).zip(aligns) {
            out.push(label(c, align, theme::SMALL, dim, word));
        }
    }
    for (i, of) in rows_shown(view, shown, win.0).enumerate() {
        let r = rows.at(i);
        let now = amounts.get(&of.ware).copied().unwrap_or(0);
        let whole = Rect::new(r.x, r.y - 2, r.w as i32, ROW_H);
        out.extend(widgets::table_row(whole, i, now != 0, over(whole)));
        let (amount, color) = match now {
            0 => ("—".to_string(), dim),
            1.. => (format!("Buy {now}"), theme::WARN),
            _ => (format!("Sell {}", -now), theme::GOOD),
        };
        let some = |n: u32| {
            if n == 0 {
                "—".to_string()
            } else {
                n.to_string()
            }
        };
        let texts: [(Rich, theme::Rgba); 6] = [
            (icons.named(of.ware.item, &of.name), theme::TEXT),
            (some(of.ours).into(), theme::TEXT),
            (of.pays.to_string().into(), dim),
            (amount.into(), color),
            (of.asks.to_string().into(), dim),
            (some(of.theirs).into(), theme::TEXT),
        ];
        for ((c, (text, color)), align) in columns(r).into_iter().zip(texts).zip(aligns) {
            out.push(label(c, align, theme::BODY, color, text));
        }
        for (at, word, _, live) in steps(r, of, now) {
            let look = if live { Look::Normal } else { Look::Off };
            out.extend(button(at, word, look, live && over(at)));
        }
    }
    let [page, clear, deal] = foot(panel);
    let pages = trade_pages(view, shown.0, win);
    if pages > 1 {
        let word = format!("Page {}/{pages}", shown.1 + 1);
        out.extend(button(page, &word, Look::Normal, over(page)));
    }
    let (words, color) = sum_words(view, amounts);
    let x = page.right() + theme::PAD;
    let sum = Rect::new(x, clear.y, clear.x - theme::PAD - x, theme::BUTTON_H);
    out.push(label(sum, Align::Right, theme::BODY, color, words));
    out.extend(button(clear, "Clear", Look::Normal, over(clear)));
    let look = match view.refusal(amounts) {
        None => Look::On,
        Some(_) => Look::Off,
    };
    out.extend(button(deal, "Make the deal", look, over(deal)));
    out.push(UiElement::Shape(open_over(panel)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: (u32, u32) = (1280, 720);
    const SHOWN: Shown = (ResourceGroup::Materials, 0);

    fn view() -> TradeView {
        let row = |item: u16, ours, theirs| TradeRow {
            ware: item.into(),
            name: format!("Thing {item}"),
            group: ResourceGroup::Materials,
            ours,
            theirs,
            pays: 7,
            asks: 13,
        };
        TradeView {
            name: "Fair Margin".into(),
            ours: 100,
            theirs: 50,
            left: 600,
            rows: (0..15).map(|i| row(i, 5, 40)).collect(),
        }
    }

    #[test]
    fn its_buttons_buy_and_sell_no_more_than_there_is() {
        let view = view();
        let hit = |amounts: &Amounts, i: usize| {
            let now = amounts.get(&0.into()).copied().unwrap_or(0);
            let at = steps(
                lines(&view, SHOWN, panel(&view, WIN), WIN.0).at(0),
                &view.rows[0],
                now,
            )[i]
                .0
                .centre();
            trade_hit(&view, amounts, SHOWN, WIN, at)
        };
        let none = Amounts::new();
        assert_eq!(hit(&none, 3), TradeHit::Set(0.into(), 10));
        assert_eq!(hit(&none, 0), TradeHit::Set(0.into(), -5), "all there are");
        // Nothing left to sell: the button is dead.
        assert_eq!(hit(&Amounts::from([(0.into(), -5)]), 1), TradeHit::Panel);
    }

    #[test]
    fn a_deal_is_made_only_when_both_can_pay() {
        let view = view();
        let at = foot(panel(&view, WIN))[2].centre();
        let deal = |amounts: &[(u16, i32)]| {
            let amounts = amounts.iter().map(|&(i, n)| (i.into(), n)).collect();
            trade_hit(&view, &amounts, SHOWN, WIN, at) == TradeHit::Deal
        };
        assert!(!deal(&[]));
        assert!(deal(&[(0, 7)]), "91 of 100 credits");
        assert!(!deal(&[(0, 8)]), "104 of 100 credits");
        assert!(deal(&[(0, 8), (1, -5)]), "goods make up for it");
        assert!(!deal(&[(0, -5), (1, -5)]), "70 of their 50 credits");
    }

    #[test]
    fn it_fits_and_pages_through_what_does_not() {
        let view = view();
        let all = ResourceGroup::Materials;
        let large = (2560, 1369);
        assert_eq!(trade_pages(&view, all, large), 1, "in two columns");
        let last = steps(
            lines(&view, SHOWN, panel(&view, large), large.0).at(14),
            &view.rows[14],
            0,
        )[2]
        .0;
        let hit = trade_hit(&view, &Amounts::new(), SHOWN, large, last.centre());
        assert_eq!(hit, TradeHit::Set(14.into(), 1));
        let panel = panel(&view, WIN);
        assert!(panel.y >= 0 && panel.bottom() <= WIN.1 as i32);
        assert_eq!(trade_pages(&view, all, WIN), 2);
        let page = foot(panel)[0].centre();
        let hit = trade_hit(&view, &Amounts::new(), SHOWN, WIN, page);
        assert_eq!(hit, TradeHit::NextPage);
        let rows = lines(&view, SHOWN, panel, WIN.0);
        assert!(rows.at(PAGE - 1).bottom() <= foot(panel)[0].y);
    }
}
