//! What a wall screen shows ([`Face`]) laid out in a box, for the picture
//! hanging on the wall and for the large window alike. Sizes follow the
//! box: what there is no room for is left out, from the least important.

use super::widgets::text_width;
use super::{theme, Align, Face as Font, Rect, UiElement};
use crate::game::view::{Face, FaceLine, Graph, Tone};
use crate::game::Defs;
use crate::render::snapshot::{Cell, SpriteId};
use crate::render::sprite_registry::SpriteRegistry;

/// Letters smaller than this can't be read (hundredths of a pixel).
const LEAST: u32 = 600;

/// The larger of two neighbouring letter sizes is this many times the
/// smaller, in hundredths: few enough sizes to keep every glyph of them.
const STEP: u32 = 108;

/// A square cell of a picture is this part of its height.
const CROP: u8 = 32;

/// How wide pictures are for their height.
const PICTURE_ASPECT: f32 = 2.0;

/// A [`Face`] and the sprite of its emblem or picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub face: Face,
    pub sprite: Option<SpriteId>,
}

impl Shown {
    pub fn new(defs: &Defs, face: Face) -> Self {
        let sprites = SpriteRegistry::new(defs);
        let picture = face.picture.and_then(|id| sprites.screen_picture(id));
        let emblem = face.emblem.and_then(|(id, _)| sprites.emblem(id));
        Shown {
            sprite: picture.or(emblem),
            face,
        }
    }
}

/// The colour of what stands like this.
pub fn tone_color(tone: Tone) -> theme::Rgba {
    match tone {
        Tone::Plain => theme::HOLO_BRIGHT,
        Tone::Good => theme::GOOD,
        Tone::Warn => theme::WARN,
        Tone::Bad => theme::BAD,
    }
}

/// The largest of the sizes in use that is no larger than `size`; `None`
/// when it could not be read.
fn letter_size(size: u32) -> Option<u32> {
    if size < LEAST {
        return None;
    }
    let mut at = LEAST;
    while at * STEP / 100 <= size {
        at = at * STEP / 100;
    }
    Some(at)
}

/// `text` in `rect`, as large as fits and no larger than the box is high.
fn fitted(rect: Rect, align: Align, color: theme::Rgba, text: &str) -> Option<UiElement> {
    let high = rect.h * 80;
    let wide = text_width(text, 10_000).max(1) as u32;
    let size = letter_size(high.min(rect.w * 9_600 / wide))?;
    Some(line(rect, align, size, color, text))
}

fn line(rect: Rect, align: Align, size: u32, color: theme::Rgba, text: &str) -> UiElement {
    UiElement::Label {
        rect,
        align,
        face: Font::of(text),
        size,
        color,
        text: text.into(),
    }
}

/// The pieces of picture `cell`'s sprite that fill `rect`, its sides or its
/// top and bottom cut off alike.
fn cropped(rect: Rect, sprite: SpriteId) -> Vec<UiElement> {
    let aspect = rect.w as f32 / rect.h.max(1) as f32;
    let narrow = aspect < PICTURE_ASPECT;
    let kept = match narrow {
        true => aspect / PICTURE_ASPECT,
        false => PICTURE_ASPECT / aspect,
    };
    let n = ((kept * f32::from(CROP)).round() as u8).clamp(1, CROP);
    let first = (CROP - n) / 2;
    let edge = |i: u8, long: u32| (long * u32::from(i) / u32::from(n)) as i32;
    let piece = |i: u8| {
        let (rect, at, of) = if narrow {
            let (l, r) = (edge(i, rect.w), edge(i + 1, rect.w));
            let on = Rect::new(rect.x + l, rect.y, r - l, rect.h as i32);
            (on, (first + i, 0), (CROP, 1))
        } else {
            let (t, b) = (edge(i, rect.h), edge(i + 1, rect.h));
            let on = Rect::new(rect.x, rect.y + t, rect.w as i32, b - t);
            (on, (0, first + i), (1, CROP))
        };
        UiElement::Picture {
            rect,
            cell: Cell { sprite, at, of },
            tint: (255, 255, 255),
        }
    };
    (0..n).map(piece).collect()
}

/// The glass a screen is on: dark, seen through a bit, bright along its
/// upper and lower edge.
pub fn glass(rect: Rect) -> Vec<UiElement> {
    let edge = (rect.h / 40).max(1) as i32;
    let fill = |r: Rect, fill| UiElement::Panel {
        x: r.x,
        y: r.y.max(0) as u32,
        w: r.w,
        h: r.h,
        fill,
    };
    let (w, bottom) = (rect.w as i32, rect.bottom());
    vec![
        fill(rect, (9, 22, 44, 226)),
        fill(Rect::new(rect.x, rect.y, w, edge), theme::HOLO),
        fill(Rect::new(rect.x, bottom - edge, w, edge), theme::HOLO),
    ]
}

/// What is `shown`, laid out in `rect`.
pub fn face(shown: &Shown, rect: Rect) -> Vec<UiElement> {
    let Shown { face, sprite } = shown;
    let mut out = glass(rect);
    if let Some((_, sprite)) = face.picture.zip(*sprite) {
        let edge = (rect.h / 40).max(1) as i32;
        out.extend(cropped(rect.inset(0, edge), sprite));
        return out;
    }
    let pad = (rect.h.min(rect.w) / 14).max(1) as i32;
    let inner = rect.inset(pad, pad);
    if let Some(((_, tint), sprite)) = face.emblem.zip(*sprite) {
        out.extend(marked(face, inner, sprite, tint));
        return out;
    }
    let more = !face.lines.is_empty() || face.graph.is_some();
    if !more && face.title.is_empty() {
        out.extend(fitted(
            inner,
            Align::Centre,
            tone_color(face.tone),
            &face.big,
        ));
        return out;
    }
    // Side by side where there is the room, or else one under the other.
    if more && rect.w * 10 >= rect.h * 17 {
        let left = (inner.w as i32 - pad) * 2 / 5;
        out.extend(head(
            face,
            Rect {
                w: left as u32,
                ..inner
            },
        ));
        let x = inner.x + left + pad;
        let right = Rect::new(x, inner.y, inner.right() - x, inner.h as i32);
        out.extend(details(face, right));
    } else if more {
        let high = (inner.h as i32 * 55 / 100).min(inner.w as i32 * 3 / 5);
        out.extend(head(
            face,
            Rect {
                h: high as u32,
                ..inner
            },
        ));
        let y = inner.y + high + pad / 2;
        let below = Rect::new(inner.x, y, inner.w as i32, inner.bottom() - y);
        out.extend(details(face, below));
    } else {
        out.extend(head(face, inner));
    }
    out
}

/// An emblem with the name beside it, or under it.
fn marked(face: &Face, rect: Rect, sprite: SpriteId, tint: (u8, u8, u8)) -> Vec<UiElement> {
    let (w, h) = (rect.w as i32, rect.h as i32);
    let beside = w * 10 >= h * 17;
    let size = if beside { h } else { (h * 7 / 10).min(w) };
    let x = if beside {
        rect.x
    } else {
        rect.x + (w - size) / 2
    };
    let words = match beside {
        true => Rect::new(x + size + h / 10, rect.y, w - size - h / 10, h),
        false => Rect::new(rect.x, rect.y + size, w, h - size),
    };
    let align = if beside { Align::Left } else { Align::Centre };
    let picture = UiElement::Picture {
        rect: Rect::new(x, rect.y, size, size),
        cell: Cell::whole(sprite),
        tint,
    };
    let mut out = vec![picture];
    out.extend(fitted(words, align, tone_color(face.tone), &face.big));
    out
}

/// The title, what is to be read from afar and the bar.
fn head(face: &Face, rect: Rect) -> Vec<UiElement> {
    let (w, h) = (rect.w as i32, rect.h as i32);
    let title = h / 4;
    let bar = if face.bar.is_some() {
        (h / 9).max(2)
    } else {
        0
    };
    let mut out = Vec::new();
    let top = Rect::new(rect.x, rect.y, w, title);
    out.extend(fitted(top, Align::Left, theme::HOLO, &face.title));
    let big = Rect::new(rect.x, rect.y + title, w, h - title - bar * 3 / 2);
    out.extend(fitted(big, Align::Left, tone_color(face.tone), &face.big));
    if let Some(full) = face.bar {
        let y = rect.bottom() - bar;
        let panel = |w: i32, fill| UiElement::Panel {
            x: rect.x,
            y: y.max(0) as u32,
            w: w.max(0) as u32,
            h: bar as u32,
            fill,
        };
        out.push(panel(w, theme::faint(theme::HOLO)));
        let tone = match face.tone {
            Tone::Plain => theme::HOLO,
            tone => tone_color(tone),
        };
        out.push(panel(w * i32::from(full) / 1000, tone));
    }
    out
}

/// The graph, or else the lines.
fn details(face: &Face, rect: Rect) -> Vec<UiElement> {
    match &face.graph {
        Some(all) => {
            let last = all.series.iter().map(|s| s.values.len()).max();
            graph(all, rect, (0, last.unwrap_or(0)))
        }
        None => lines(&face.lines, rect),
    }
}

/// As many of `lines` as fit, each as high as the others.
fn lines(lines: &[FaceLine], rect: Rect) -> Vec<UiElement> {
    // Large letters for a few lines, and no smaller than can be read.
    let least = (LEAST * 13 / 1000) as i32;
    let h = rect.h as i32;
    let each = (h / lines.len().max(1) as i32).clamp(least, (h / 3).max(least));
    // The widest line has a gap between its two halves.
    let wide = |l: &FaceLine| text_width(&l.label, 10_000) + text_width(&l.value, 10_000);
    let widest = lines.iter().map(wide).max().unwrap_or(0).max(1) as u32;
    let across = rect.w * 9_000 / widest;
    let Some(size) = letter_size((each as u32 * 72).min(across)) else {
        return Vec::new();
    };
    let row = |(i, l): (i32, &FaceLine)| {
        let row = Rect::new(rect.x, rect.y + i * each, rect.w as i32, each);
        let value = (text_width(&l.value, size) + 2).min(row.w as i32 * 3 / 5);
        let (label, w) = (Rect { w: 0, ..row }, row.w as i32 - value - each / 4);
        let label = Rect::new(label.x, label.y, w, each);
        let at = Rect::new(row.right() - value, row.y, value, each);
        [
            line(label, Align::Left, size, theme::HOLO_DIM, &l.label),
            line(at, Align::Right, size, tone_color(l.tone), &l.value),
        ]
    };
    let fit = (h / each).max(0);
    (0..fit).zip(lines).flat_map(row).collect()
}

/// What stands at the top of `graph` seen from entry `first` to before
/// `last`: a little over the most of any of its lines there.
pub fn graph_top(graph: &Graph, (first, last): (usize, usize)) -> u16 {
    let seen = |values: &Vec<u16>| {
        let values = values.iter().take(last).skip(first);
        values.max().copied().unwrap_or(0)
    };
    let top = graph.series.iter().map(|s| seen(&s.values)).max();
    // A little room over it, for the line not to run along the edge.
    let top = top.unwrap_or(0);
    top.saturating_add(top / 8).max(1)
}

/// `graph`'s lines from entry `first` to before entry `last`, all across
/// `rect`. The first of them is filled below.
pub fn graph(graph: &Graph, rect: Rect, span: (usize, usize)) -> Vec<UiElement> {
    let (w, h) = (rect.w as i32, rect.h as i32);
    let panel = |x: i32, y: i32, w: i32, h: i32, fill| UiElement::Panel {
        x,
        y: y.max(0) as u32,
        w: w.max(0) as u32,
        h: h.max(0) as u32,
        fill,
    };
    let thick = thickness(rect);
    let mut out = vec![panel(
        rect.x,
        rect.bottom() - 1,
        w,
        1,
        theme::faint(theme::HOLO),
    )];
    let top = i32::from(graph_top(graph, span));
    let (first, last) = span;
    let many = last.saturating_sub(first);
    if many == 0 || w < 4 || h < 4 {
        return out;
    }
    // Wide enough steps that there are not too many pieces.
    let steps = (w / 2).clamp(1, 240).min(many as i32);
    let x = |i: i32| rect.x + w * i / steps;
    let y = |v: u16| height(rect, top, v);
    for (n, series) in graph.series.iter().enumerate() {
        let color = tone_color(series.tone);
        let mut before: Option<i32> = None;
        for i in 0..steps {
            // The most in the step: a short spike is not lost.
            let entry = |i: i32| first + many * i as usize / steps as usize;
            let values = series
                .values
                .get(entry(i)..entry(i + 1).min(series.values.len()));
            let Some(&value) = values.unwrap_or_default().iter().max() else {
                before = None;
                continue;
            };
            let (at, left, wide) = (y(value), x(i), x(i + 1) - x(i));
            if n == 0 {
                let under = rect.bottom() - 1 - at;
                out.push(panel(
                    left,
                    at,
                    wide,
                    under,
                    (color.0, color.1, color.2, 48),
                ));
            }
            out.push(panel(left, at - thick, wide, thick, color));
            if let Some(was) = before.filter(|&was| was != at) {
                let (up, down) = (was.min(at), was.max(at));
                out.push(panel(left, up - thick, thick, down - up + thick, color));
            }
            before = Some(at);
        }
    }
    out
}

/// A few round values up to `top`, and how far down in `rect` [`graph`]
/// draws each.
pub fn rules(rect: Rect, top: u16) -> Vec<(i32, u16)> {
    let step = [
        1, 2, 5, 10, 20, 25, 50, 100, 200, 500, 1000, 2000, 5000, 10_000,
    ]
    .into_iter()
    .find(|s| top / s <= 5)
    .unwrap_or(20_000);
    let values = (1..=top / step).map(|n| n * step);
    values
        .map(|v| (height(rect, i32::from(top), v), v))
        .collect()
}

/// How thick a line of a graph in `rect` is.
fn thickness(rect: Rect) -> i32 {
    (rect.h as i32 / 40).clamp(1, 3)
}

/// How far down a graph in `rect` with `top` at its top the value `v` is.
fn height(rect: Rect, top: i32, v: u16) -> i32 {
    rect.bottom() - 1 - (rect.h as i32 - 1 - thickness(rect)) * i32::from(v) / top
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::view::Series;
    use crate::game::world::Shows;
    use crate::game::GameEngine;

    fn bounds(e: &UiElement) -> Rect {
        match e {
            UiElement::Panel { x, y, w, h, .. } => Rect::new(*x, *y as i32, *w as i32, *h as i32),
            UiElement::Label { rect, .. } | UiElement::Picture { rect, .. } => *rect,
            other => panic!("not on a screen: {other:?}"),
        }
    }

    #[test]
    fn whatever_a_screen_shows_stays_on_it_at_any_size() {
        let engine = GameEngine::new_demo_scene();
        let grid = engine.view_grid().id;
        for shows in engine.defs().displays.all_shows() {
            let says = Shown::new(engine.defs(), engine.face(grid, shows));
            for (w, h) in [(8, 7), (28, 26), (26, 90), (130, 40), (900, 260), (60, 400)] {
                let on = Rect::new(0, 0, w, h);
                for e in face(&says, on) {
                    let r = bounds(&e);
                    let inside = r.x >= 0 && r.y >= 0 && r.right() <= w && r.bottom() <= h;
                    assert!(inside, "{shows:?} on {w} x {h}: {e:?}");
                }
            }
        }
    }

    #[test]
    fn a_large_screen_says_all_of_it_and_a_tiny_one_no_words() {
        let engine = GameEngine::new_demo_scene();
        let says = engine.face(engine.view_grid().id, Shows::Power);
        let says = Shown::new(engine.defs(), says);
        let words = |w, h| {
            let all = face(&says, Rect::new(0, 0, w, h));
            all.iter().filter(|e| e.text().is_some()).count()
        };
        assert_eq!(words(8, 7), 0);
        assert_eq!(words(600, 160), 2 + 2 * says.face.lines.len());
    }

    #[test]
    fn a_short_spike_shows_on_a_narrow_graph() {
        let mut values = vec![0; 1000];
        values[501] = 9;
        let all = Graph {
            series: vec![Series {
                name: String::new(),
                tone: Tone::Bad,
                values,
            }],
            hour: 10,
            ends: 0,
        };
        let on = Rect::new(0, 0, 60, 40);
        let highest = graph(&all, on, (0, 1000)).iter().map(|e| bounds(e).y).min();
        assert!(highest < Some(7), "{highest:?}");
        assert_eq!(graph_top(&all, (600, 1000)), 1);
    }
}
