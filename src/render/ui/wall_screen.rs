//! The large window of a wall screen: what it shows, its graph with a scale
//! and as much of it as wanted, and the list of what it can show.

use super::holo::{self, Shown};
use super::widgets::{self, Look};
use super::{theme, Align, Dept, Rect, UiElement};
use crate::game::view::Graph;

/// What the window is drawn from.
#[derive(Debug, Clone, Copy)]
pub struct WallScreenSheet<'a> {
    pub title: &'a str,
    /// What is on it; `None` without power.
    pub shown: Option<&'a Shown>,
    /// All it can show, by name, and whether it does.
    pub choices: &'a [(String, bool)],
    /// Why it can't be changed now, if it can't.
    pub fixed: Option<&'a str>,
    /// How much of its graph is seen.
    pub view: GraphView,
}

/// Which part of a graph is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GraphView {
    /// How many entries; `None` for all.
    pub many: Option<usize>,
    /// How many of the newest are past its right end.
    pub back: usize,
}

/// The fewest entries seen at once.
const FEWEST: usize = 10;

impl GraphView {
    /// The first entry seen of `len`, and the one after the last.
    pub fn span(self, len: usize) -> (usize, usize) {
        let many = self.many.unwrap_or(len).min(len);
        let last = len - self.back.min(len - many);
        (last - many, last)
    }

    /// Nearer by `notches` (farther if below 0), the entry `at` thousandths
    /// across staying where it is.
    pub fn zoomed(self, len: usize, notches: i32, at: usize) -> Self {
        let (first, last) = self.span(len);
        let was = last - first;
        let mut many = was;
        for _ in 0..notches.abs() {
            many = match notches > 0 {
                true => many * 4 / 5,
                false => many * 5 / 4 + 1,
            };
        }
        let many = many.clamp(FEWEST.min(len), len);
        if many == len {
            return Self::default();
        }
        let still = first + was * at / 1000;
        let from = still.saturating_sub(many * at / 1000).min(len - many);
        Self {
            many: Some(many),
            back: len - many - from,
        }
    }

    /// Moved `by` entries towards the newest (or the oldest, below 0).
    pub fn moved(self, len: usize, by: i32) -> Self {
        let (first, last) = self.span(len);
        let most = len - (last - first);
        let back = (len - last) as i32 - by;
        Self {
            back: back.clamp(0, most as i32) as usize,
            ..self
        }
    }
}

/// What of the window is at a pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallScreenHit {
    Outside,
    Close,
    Panel,
    /// Have it show choice number `n`.
    Choice(usize),
    /// On the graph, so many thousandths across.
    Graph(usize),
    Nearer,
    Farther,
    All,
}

const LIST: i32 = 210;
const ROW: i32 = 22;
const HEAD: i32 = 28;

/// Where its parts are.
struct Parts {
    panel: Rect,
    glass: Rect,
    /// The graph, inside its scales; and the buttons under it.
    graph: Option<(Rect, [Rect; 3])>,
    list: Rect,
}

fn graph_of<'a>(sheet: &WallScreenSheet<'a>) -> Option<&'a Graph> {
    sheet.shown?.face.graph.as_ref()
}

fn length(graph: &Graph) -> usize {
    let long = graph.series.iter().map(|s| s.values.len());
    long.max().unwrap_or(0)
}

impl Parts {
    fn of(sheet: &WallScreenSheet, (w, h): (u32, u32)) -> Self {
        let pad = theme::PAD;
        let rows = sheet.choices.len() as i32 * ROW;
        let high = theme::TITLE_H + 2 * pad + HEAD + rows.max(400);
        let wide = (w as i32 * 7 / 10).clamp(900, 1300);
        let panel = Rect::new((w as i32 - wide) / 2, (h as i32 - high) / 2, wide, high);
        let top = panel.y + theme::TITLE_H + pad;
        let list = Rect::new(
            panel.right() - pad - LIST,
            top,
            LIST,
            panel.bottom() - pad - top,
        );
        let glass = Rect::new(
            panel.x + pad,
            top,
            list.x - pad - panel.x - pad,
            list.h as i32,
        );
        let graph = graph_of(sheet).map(|_| {
            let bottom = glass.bottom() - theme::BUTTON_H - theme::GAP;
            let left = glass.x + 58;
            let plot = Rect::new(
                left,
                glass.y + 92,
                glass.right() - 24 - left,
                bottom - 34 - glass.y - 92,
            );
            let mut x = glass.x;
            let buttons = BUTTONS.map(|text| {
                let w = widgets::button_width(text);
                let at = Rect::new(x, glass.bottom() - theme::BUTTON_H, w, theme::BUTTON_H);
                x += w + theme::GAP;
                at
            });
            (plot, buttons)
        });
        Parts {
            panel,
            glass,
            graph,
            list,
        }
    }

    fn row(&self, i: usize) -> Rect {
        let y = self.list.y + HEAD + i as i32 * ROW;
        Rect::new(self.list.x, y, self.list.w as i32, ROW)
    }
}

const BUTTONS: [&str; 3] = ["Zoom in", "Zoom out", "Show all"];

/// What of the window is at pixel `(x, y)`.
pub fn wall_screen_hit(
    sheet: &WallScreenSheet,
    win: (u32, u32),
    (x, y): (i32, i32),
) -> WallScreenHit {
    let parts = Parts::of(sheet, win);
    if !parts.panel.contains(x, y) {
        return WallScreenHit::Outside;
    }
    if widgets::close_button(parts.panel).contains(x, y) {
        return WallScreenHit::Close;
    }
    if let Some((plot, buttons)) = parts.graph {
        if plot.contains(x, y) {
            return WallScreenHit::Graph(((x - plot.x) * 1000 / plot.w as i32) as usize);
        }
        let does = [
            WallScreenHit::Nearer,
            WallScreenHit::Farther,
            WallScreenHit::All,
        ];
        let on = buttons.iter().position(|b| b.contains(x, y));
        if let Some(i) = on {
            return does[i];
        }
    }
    let row = (0..sheet.choices.len()).find(|&i| parts.row(i).contains(x, y));
    match row {
        Some(i) if sheet.fixed.is_none() => WallScreenHit::Choice(i),
        _ => WallScreenHit::Panel,
    }
}

/// The window drawn.
pub fn wall_screen_elements(
    sheet: &WallScreenSheet,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let parts = Parts::of(sheet, win);
    let over = |r: Rect| cursor.is_some_and(|(x, y)| r.contains(x, y));
    let mut out = widgets::titled_window(parts.panel, Dept::Signals, sheet.title, cursor);
    match (sheet.shown, graph_of(sheet), parts.graph) {
        (Some(shown), Some(graph), Some((plot, buttons))) => {
            let bottom = buttons[0].y - theme::GAP;
            let glass = Rect {
                h: (bottom - parts.glass.y) as u32,
                ..parts.glass
            };
            out.extend(holo::glass(glass));
            out.extend(plotted(shown, graph, glass, plot, sheet.view));
            let all = sheet.view.span(length(graph)) == (0, length(graph));
            let looks = [Look::Normal, off_if(all), off_if(all)];
            for ((r, text), look) in buttons.into_iter().zip(BUTTONS).zip(looks) {
                out.extend(widgets::button(r, text, look, over(r)));
            }
        }
        (Some(shown), ..) => out.extend(holo::face(shown, parts.glass)),
        (None, ..) => {
            out.push(widgets::boxed(parts.glass, theme::WELL, theme::EDGE));
            let color = theme::TEXT_OFF;
            let text = "No power";
            out.push(widgets::label(
                parts.glass,
                Align::Centre,
                theme::TITLE,
                color,
                text,
            ));
        }
    }
    let head = Rect::new(parts.list.x, parts.list.y, LIST, HEAD - 6);
    let (says, color) = match sheet.fixed {
        Some(why) => (why, theme::TEXT_DIM),
        None => ("Shows", theme::TEXT_HEADING),
    };
    out.push(widgets::label(
        head,
        Align::Left,
        theme::HEADING,
        color,
        says,
    ));
    for (i, (name, on)) in sheet.choices.iter().enumerate() {
        let r = parts.row(i);
        let can = sheet.fixed.is_none();
        out.extend(widgets::row_back(r, *on, can && over(r)));
        let color = match can || *on {
            true => theme::TEXT,
            false => theme::TEXT_OFF,
        };
        out.push(widgets::label(
            r.inset(10, 0),
            Align::Left,
            theme::SMALL,
            color,
            name.as_str(),
        ));
    }
    out
}

fn off_if(off: bool) -> Look {
    if off {
        Look::Off
    } else {
        Look::Normal
    }
}

/// How far apart the times along a graph are, in entries, for at most six
/// of them; `hour` is an hour's.
fn time_step(many: usize, hour: usize) -> usize {
    let day = 24 * hour;
    let steps = [
        hour,
        2 * hour,
        3 * hour,
        6 * hour,
        12 * hour,
        day,
        2 * day,
        4 * day,
    ];
    let fits = steps.into_iter().find(|s| many / s <= 6);
    fits.unwrap_or(many.max(1))
}

/// So many hours ago, in words.
fn ago(hours: usize) -> String {
    match hours {
        0 => "now".into(),
        h if h % 24 == 0 => format!("{} d ago", h / 24),
        h => format!("{h} h ago"),
    }
}

/// `graph` in `plot` with its scales, and above it what each line is and
/// how it stands now.
fn plotted(
    shown: &Shown,
    graph: &Graph,
    glass: Rect,
    plot: Rect,
    view: GraphView,
) -> Vec<UiElement> {
    let mut out = Vec::new();
    let text = |r, align, size, color, says: &str| widgets::label(r, align, size, color, says);
    let title = Rect::new(glass.x + 20, glass.y + 12, glass.w as i32 - 40, 26);
    let (size, face) = (theme::TITLE, &shown.face);
    out.push(text(title, Align::Left, size, theme::HOLO, &face.title));
    let mut x = title.x;
    for line in &face.lines {
        let says = format!("{}: {}", line.label, line.value);
        let w = widgets::text_width(&says, theme::BODY) + 8;
        let series = graph.series.iter().find(|s| s.name == line.label);
        let color = series.map_or(theme::HOLO_DIM, |s| holo::tone_color(s.tone));
        let mark = Rect::new(x, title.bottom() + 16, 12, 4);
        out.push(widgets::boxed(mark, color, color));
        let at = Rect::new(x + 18, title.bottom() + 6, w, 24);
        out.push(text(
            at,
            Align::Left,
            theme::BODY,
            theme::HOLO_BRIGHT,
            &says,
        ));
        x = at.right() + 24;
    }
    let len = length(graph);
    let span = view.span(len);
    let faint = theme::faint(theme::HOLO);
    let rule = |x: i32, y: i32, w: i32, h: i32| {
        let r = Rect::new(x, y, w, h);
        UiElement::Panel {
            x: r.x,
            y: r.y.max(0) as u32,
            w: r.w,
            h: r.h,
            fill: faint,
        }
    };
    for (y, value) in holo::rules(plot, holo::graph_top(graph, span)) {
        out.push(rule(plot.x, y, plot.w as i32, 1));
        let at = Rect::new(glass.x + 6, y - 10, plot.x - glass.x - 14, 20);
        let (align, color) = (Align::Right, theme::HOLO_DIM);
        out.push(text(at, align, theme::SMALL, color, &value.to_string()));
    }
    let (first, last) = span;
    let hour = usize::from(graph.hour.max(1));
    let step = time_step(last - first, hour);
    // Counted back from the newest entry, so that they stand still.
    let oldest = (len - first) / step;
    for back in (len - last).div_ceil(step)..=oldest {
        let entry = len - back * step;
        let across = (entry - first) as i32 * plot.w as i32 / (last - first).max(1) as i32;
        let x = plot.x + across;
        out.push(rule(x, plot.y, 1, plot.h as i32));
        let says = ago(back * step / hour);
        let w = widgets::text_width(&says, theme::SMALL) + 8;
        let left = (x - w / 2).min(glass.right() - 4 - w);
        let at = Rect::new(left, plot.bottom() + 6, w, 20);
        out.push(text(
            at,
            Align::Centre,
            theme::SMALL,
            theme::HOLO_DIM,
            &says,
        ));
    }
    out.extend(holo::graph(graph, plot, span));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zooming_keeps_what_is_under_the_mouse_and_stays_in_the_log() {
        let all = GraphView::default();
        assert_eq!(all.span(1000), (0, 1000));
        let near = all.zoomed(1000, 3, 250);
        let (first, last) = near.span(1000);
        assert_eq!(last - first, 512);
        assert!((first + (last - first) / 4).abs_diff(250) <= 2);
        assert_eq!(near.zoomed(1000, -9, 700), all);
        let nearest = all.zoomed(1000, 99, 1000).span(1000);
        assert_eq!(nearest, (1000 - FEWEST, 1000));
        assert_eq!(all.zoomed(4, 5, 0).span(4), (0, 4));
    }

    #[test]
    fn it_moves_no_further_than_there_is() {
        let near = GraphView::default().zoomed(1000, 5, 1000);
        assert_eq!(near.back, 0);
        let oldest = near.moved(1000, -5000);
        assert_eq!(oldest.span(1000).0, 0);
        assert_eq!(oldest.moved(1000, 5000), near);
    }
}
