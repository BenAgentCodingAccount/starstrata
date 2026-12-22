//! The activity log's panel (L): a slim bar with the newest line while
//! closed; open, a scrolling list with a tab for each topic and a search
//! box. Laid out, drawn and hit-tested here from an [`ActivityView`]; what
//! a click does is the window game's (`src/app/graphics/activity_panel/`).

mod text;

#[cfg(test)]
mod tests;

pub use text::{shorten, wrap};

use super::widgets::{self, boxed, label, text_width, Look, Rich};
use super::{filled, theme, Align, Lexicon, Rect, UiElement};
use crate::game::activity::{Tone, Topic};

/// How wide the panel is, open and closed: less in a narrow window.
const OPEN_W: i32 = 680;
const CLOSED_W: i32 = 460;
/// How tall it is at most, and closed.
const OPEN_H: i32 = 560;
const CLOSED_H: i32 = 38;
/// The least it is worth opening to.
const LEAST_H: i32 = 220;
const PAD: i32 = 10;
/// The row of tabs under the title bar.
const TABS_H: i32 = 42;
const TAB_H: i32 = 30;
const SEARCH_W: i32 = 230;
const LINE_H: i32 = 19;
/// Space between two entries.
const BETWEEN: i32 = 8;
/// Where an entry's text starts: after its topic's mark and its time.
const TEXT_X: i32 = 66;
const BAR_W: i32 = 5;
const SIZE: u32 = theme::SMALL;

/// The tabs, in order: `None` shows every topic.
pub const TABS: [(Option<Topic>, &str); 5] = [
    (None, "All"),
    (Some(Topic::Construction), "Construction"),
    (Some(Topic::Combat), "Combat"),
    (Some(Topic::Skills), "Skill Ups"),
    (Some(Topic::Other), "Other"),
];

/// Where the panel may be: its right and bottom edge, how high and how far
/// left it may reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub left: i32,
    pub right: i32,
    pub bottom: i32,
    pub top: i32,
}

/// One entry, as shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    /// Its number, counted from the game's first entry.
    pub number: u64,
    pub tick: u64,
    pub topic: Topic,
    pub tone: Tone,
    pub text: String,
}

/// What the panel shows.
#[derive(Debug, Clone, Copy)]
pub struct ActivityView<'a> {
    pub open: bool,
    pub tab: Option<Topic>,
    pub search: &'a str,
    /// Keys go to the search box.
    pub typing: bool,
    /// The entries that match, oldest first.
    pub lines: &'a [LogLine],
    /// One past the last entry shown; all of them to follow the newest.
    pub end: usize,
    /// The newest entry of all.
    pub newest: Option<&'a LogLine>,
}

/// Something on the panel a click lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogHit {
    /// Opens or closes it.
    Toggle,
    Tab(Option<Topic>),
    Search,
    /// Empties the search box.
    Clear,
    /// Back to the newest entry.
    Newest,
    /// An entry, by its number.
    Entry(u64),
    /// Anything else on it.
    Panel,
}

/// The panel's box.
pub fn activity_rect(open: bool, room: Room) -> Rect {
    let tall = OPEN_H.min(room.bottom - room.top).max(LEAST_H);
    let (w, h) = if open {
        (OPEN_W, tall)
    } else {
        (CLOSED_W, CLOSED_H)
    };
    let w = w.min(room.right - room.left);
    Rect::new(room.right - w, room.bottom - h, w, h)
}

fn close_rect(r: Rect) -> Rect {
    widgets::close_button(r)
}

fn search_rect(r: Rect) -> Rect {
    let close = close_rect(r);
    Rect::new(close.x - 8 - SEARCH_W, close.y, SEARCH_W, close.h as i32)
}

/// The search box's button that empties it.
fn clear_rect(r: Rect) -> Rect {
    let s = search_rect(r);
    let side = s.h as i32;
    Rect::new(s.right() - side, s.y, side, side)
}

fn tab_rects(r: Rect) -> Vec<(Option<Topic>, &'static str, Rect)> {
    let mut x = r.x + PAD;
    let y = r.y + theme::TITLE_H + (TABS_H - TAB_H) / 2 + 2;
    TABS.into_iter()
        .map(|(tab, text)| {
            let w = widgets::button_width(text);
            let rect = Rect::new(x, y, w, TAB_H);
            x += w + theme::GAP;
            (tab, text, rect)
        })
        .collect()
}

/// The well the entries are in.
fn list_rect(r: Rect) -> Rect {
    let top = r.y + theme::TITLE_H + TABS_H + 4;
    Rect::new(r.x + PAD, top, r.w as i32 - 2 * PAD, r.bottom() - PAD - top)
}

fn newest_rect(r: Rect) -> Rect {
    let list = list_rect(r);
    let w = widgets::button_width("▼ Newest");
    Rect::new(list.right() - w - 16, list.bottom() - 38, w, 30)
}

/// How wide an entry's text may be in panel `r`.
fn text_room(r: Rect) -> i32 {
    list_rect(r).w as i32 - TEXT_X - BAR_W - 14
}

/// The entries that fit, newest lowest, each with its place in
/// [`ActivityView::lines`], its box and its text in lines.
fn shown(view: &ActivityView, r: Rect) -> Vec<(usize, Rect, Vec<String>)> {
    let list = list_rect(r);
    let room = text_room(r);
    let mut out = Vec::new();
    let mut bottom = list.bottom() - 5;
    for i in (0..view.end.min(view.lines.len())).rev() {
        let text = wrap(&view.lines[i].text, SIZE, room);
        let h = text.len() as i32 * LINE_H + BETWEEN;
        if bottom - h < list.y + 4 {
            break;
        }
        let row = Rect::new(list.x + 4, bottom - h, list.w as i32 - 12 - BAR_W, h);
        out.push((i, row, text));
        bottom -= h;
    }
    // Too few to fill it: they start at the top.
    let spare = bottom - list.y - 5;
    if out.last().is_some_and(|(i, ..)| *i == 0) {
        for (_, row, _) in &mut out {
            row.y -= spare;
        }
    }
    out
}

/// The least [`ActivityView::end`] worth scrolling to: with the first
/// entry at the top.
pub fn first_end(view: &ActivityView, room: Room) -> usize {
    let r = activity_rect(true, room);
    let (mut left, wide) = (list_rect(r).h as i32 - 9, text_room(r));
    for (i, line) in view.lines.iter().enumerate() {
        left -= wrap(&line.text, SIZE, wide).len() as i32 * LINE_H + BETWEEN;
        if left < 0 {
            return i;
        }
    }
    view.lines.len()
}

/// What of the panel is at pixel `(x, y)`.
pub fn activity_hit(view: &ActivityView, room: Room, (x, y): (i32, i32)) -> Option<LogHit> {
    let r = activity_rect(view.open, room);
    if !r.contains(x, y) {
        return None;
    }
    if !view.open || close_rect(r).contains(x, y) {
        return Some(LogHit::Toggle);
    }
    if !view.search.is_empty() && clear_rect(r).contains(x, y) {
        return Some(LogHit::Clear);
    }
    if search_rect(r).contains(x, y) {
        return Some(LogHit::Search);
    }
    if let Some((tab, ..)) = tab_rects(r).into_iter().find(|t| t.2.contains(x, y)) {
        return Some(LogHit::Tab(tab));
    }
    if view.end < view.lines.len() && newest_rect(r).contains(x, y) {
        return Some(LogHit::Newest);
    }
    let mut rows = shown(view, r).into_iter();
    let entry = rows.find(|(_, row, _)| row.contains(x, y));
    Some(entry.map_or(LogHit::Panel, |(i, ..)| LogHit::Entry(view.lines[i].number)))
}

/// The panel drawn, what is under `cursor` brighter; `words` finds what
/// matters in an entry.
pub fn activity_elements(
    view: &ActivityView,
    words: &Lexicon,
    room: Room,
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let under = cursor.and_then(|at| activity_hit(view, room, at));
    let r = activity_rect(view.open, room);
    if !view.open {
        return closed(view, words, r, under.is_some());
    }
    let mut out = widgets::plain_titled_window(r, "Activity log");
    out.extend(search_box(view, r, under));
    let look = if under == Some(LogHit::Toggle) {
        theme::SURFACE_HOVER
    } else {
        theme::SURFACE
    };
    let close = close_rect(r);
    out.push(boxed(close, look, theme::EDGE));
    out.push(label(close, Align::Centre, SIZE, theme::TEXT, "▼"));
    for (tab, text, rect) in tab_rects(r) {
        let hovered = under == Some(LogHit::Tab(tab));
        out.extend(widgets::button(
            rect,
            text,
            Look::on(view.tab == tab),
            hovered,
        ));
        // The strip its entries have.
        if let Some(topic) = tab {
            let along = rect.inset(theme::RADIUS as i32, 0);
            out.push(mark(
                topic,
                Rect::new(along.x, rect.bottom() - 3, along.w as i32, 2),
            ));
        }
    }
    let count = match view.lines.len() {
        1 => "1 entry".to_string(),
        n => format!("{n} entries"),
    };
    let tabs = tab_rects(r)[0].2;
    let right = Rect::new(r.right() - PAD - 124, tabs.y, 120, TAB_H);
    out.push(label(right, Align::Right, SIZE, theme::TEXT_DIM, count));
    out.extend(list(view, words, r, under));
    out
}

/// The bar while it is closed: the newest line.
fn closed(view: &ActivityView, lexicon: &Lexicon, r: Rect, hovered: bool) -> Vec<UiElement> {
    let mut out = vec![widgets::window(r)];
    if hovered {
        out.push(boxed(r.inset(1, 1), theme::SURFACE_HOVER, theme::EDGE));
    }
    let inner = r.inset(PAD + 2, 0);
    let key = Rect::new(inner.right() - 26, r.y, 26, r.h as i32);
    out.push(label(key, Align::Right, SIZE, theme::TEXT_DIM, "L ▲"));
    let words = Rect::new(inner.x + 12, r.y, key.x - inner.x - 20, r.h as i32);
    let (text, tone) = match view.newest {
        Some(line) => {
            out.push(mark(
                line.topic,
                Rect::new(inner.x, r.y + 10, 3, r.h as i32 - 20),
            ));
            (lexicon.tag(&line.text), theme::TEXT)
        }
        None => ("Activity log: nothing yet".into(), theme::TEXT_DIM),
    };
    let text = shortened(&text, words.w as i32);
    out.push(label(words, Align::Left, SIZE, tone, text));
    out
}

fn search_box(view: &ActivityView, r: Rect, under: Option<LogHit>) -> Vec<UiElement> {
    let s = search_rect(r);
    let edge = match (view.typing, under) {
        (true, _) => theme::ACCENT_EDGE,
        (false, Some(LogHit::Search)) => theme::WINDOW_EDGE,
        _ => theme::EDGE,
    };
    let mut out = vec![boxed(s, theme::WELL, edge)];
    let words = Rect::new(s.x + 10, s.y, s.w as i32 - 20 - s.h as i32, s.h as i32);
    let (text, color) = match (view.search, view.typing) {
        ("", false) => ("Search".to_string(), theme::TEXT_OFF),
        (search, typing) => {
            let caret = if typing { "|" } else { "" };
            (format!("{search}{caret}"), theme::TEXT)
        }
    };
    // The end of a long search shows: that is where it is typed.
    let mut from = text.as_str();
    while text_width(from, SIZE) > words.w as i32 {
        let mut rest = from.chars();
        rest.next();
        from = rest.as_str();
    }
    out.push(label(words, Align::Left, SIZE, color, from));
    if !view.search.is_empty() {
        let color = match under {
            Some(LogHit::Clear) => theme::TEXT,
            _ => theme::TEXT_DIM,
        };
        out.push(label(
            clear_rect(r),
            Align::Centre,
            theme::TITLE,
            color,
            "×",
        ));
    }
    out
}

/// `text`, cut short with "…" if it is wider than `room` pixels.
fn shortened(text: &Rich, room: i32) -> Rich {
    let short = shorten(text, SIZE, room);
    match short.strip_suffix('…').filter(|_| text != &short) {
        Some(kept) => text.slice(0..kept.len()).plain("…"),
        None => text.clone(),
    }
}

/// What a tab with no entries says.
fn nothing(view: &ActivityView) -> String {
    let what = match view.tab {
        _ if !view.search.is_empty() => return format!("Nothing matches \"{}\"", view.search),
        None => "Nothing has happened yet",
        Some(Topic::Construction) => "Nothing built, repaired or taken apart yet",
        Some(Topic::Combat) => "No fighting and nobody hurt yet",
        Some(Topic::Skills) => "Nobody has gained a level yet",
        Some(Topic::Other) => "Nothing else has happened yet",
    };
    what.to_string()
}

/// The entries in their well, with a bar for how far it is scrolled.
fn list(view: &ActivityView, lexicon: &Lexicon, r: Rect, under: Option<LogHit>) -> Vec<UiElement> {
    let well = list_rect(r);
    let mut out = vec![boxed(well, theme::WELL, theme::EDGE)];
    if view.lines.is_empty() {
        out.push(label(
            well.inset(10, 0),
            Align::Centre,
            theme::BODY,
            theme::TEXT_DIM,
            nothing(view),
        ));
        return out;
    }
    let rows = shown(view, r);
    let first = rows.last().map_or(0, |(i, ..)| *i);
    for (i, row, text) in rows {
        let line = &view.lines[i];
        if under == Some(LogHit::Entry(line.number)) {
            out.extend(widgets::row_back(row, false, true));
        }
        let tall = row.h as i32 - BETWEEN;
        let y = row.y + BETWEEN / 2;
        out.push(mark(line.topic, Rect::new(row.x + 4, y + 2, 3, tall - 4)));
        let time = Rect::new(row.x + 12, y, TEXT_X - 20, LINE_H);
        out.push(label(
            time,
            Align::Left,
            1200,
            tone_color(line.tone),
            clock(line.tick),
        ));
        let text = lexicon.tag(&line.text).broken(&text);
        for (n, words) in text.into_iter().enumerate() {
            let y = y + n as i32 * LINE_H;
            let across = Rect::new(
                row.x + TEXT_X - 4,
                y,
                row.right() - row.x - TEXT_X + 4,
                LINE_H,
            );
            out.push(label(across, Align::Left, SIZE, theme::TEXT, words));
        }
    }
    let all = view.lines.len();
    let end = view.end.min(all);
    if first > 0 || end < all {
        let track = Rect::new(
            well.right() - BAR_W - 3,
            well.y + 4,
            BAR_W,
            well.h as i32 - 8,
        );
        let on = |i: usize| (track.h as usize * i / all) as i32;
        let long = (on(end) - on(first)).max(18);
        let y = (track.y + on(first)).min(track.bottom() - long);
        out.push(filled(track, theme::TRACK));
        out.push(filled(
            Rect::new(track.x, y, BAR_W, long),
            theme::WINDOW_EDGE,
        ));
    }
    if end < all {
        let hovered = under == Some(LogHit::Newest);
        out.extend(widgets::button(
            newest_rect(r),
            "▼ Newest",
            Look::On,
            hovered,
        ));
    }
    out
}

/// The strip of a topic's colour in front of its entries and under its tab.
fn mark(topic: Topic, r: Rect) -> UiElement {
    let color = match topic {
        Topic::Construction => theme::MATERIAL,
        Topic::Combat => theme::DAMAGE,
        Topic::Other => theme::ACCENT_EDGE,
        Topic::Skills => theme::GOOD,
    };
    filled(r, color)
}

/// An entry's time, by how good or bad the news is.
fn tone_color(tone: Tone) -> theme::Rgba {
    match tone {
        Tone::Plain => theme::TEXT_OFF,
        Tone::Good => theme::GOOD,
        Tone::Warning => theme::WARN,
        Tone::Bad => theme::BAD,
    }
}

/// When tick `tick` was since the game began: "12:05", "1:02:05".
fn clock(tick: u64) -> String {
    let s = tick / 10;
    match s / 3600 {
        0 => format!("{:02}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}
