//! The ship window: how a ship being built stands, what it still needs, and
//! the buttons that let air in and launch it.

use super::console::{frame, open_over};
use super::widgets::{self, button, label, table_row, Look};
use super::{filled, theme, Align, Rect, UiElement};
use crate::game::shipyard::launch::{Check, ShipView};

const W: i32 = 520;
const LINE_H: i32 = 34;
const ROW_H: i32 = 40;
const FOOT_H: i32 = 44;

/// What a click on the window does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipHit {
    Outside,
    /// The window, on nothing that does anything.
    Panel,
    Close,
    /// Open the airlocks, or seal them again.
    Airlocks,
    Launch,
}

fn panel(view: &ShipView, (w, h): (u32, u32)) -> Rect {
    let rows = view.checks.len() as i32 * ROW_H;
    let high = theme::TITLE_H + LINE_H + rows + theme::GAP + FOOT_H + theme::PAD;
    Rect::new((w as i32 - W) / 2, (h as i32 - high) / 2, W, high)
}

/// The buttons at the bottom: the airlocks, and launch.
fn foot(panel: Rect) -> [Rect; 2] {
    let y = panel.bottom() - theme::PAD - theme::BUTTON_H;
    let (left, right) = (panel.x + theme::PAD, panel.right() - theme::PAD);
    [
        Rect::new(left, y, 200, theme::BUTTON_H),
        Rect::new(right - 150, y, 150, theme::BUTTON_H),
    ]
}

/// What of the window is at pixel `(x, y)`.
pub fn ship_hit(view: &ShipView, win: (u32, u32), (x, y): (i32, i32)) -> ShipHit {
    let panel = panel(view, win);
    if !panel.contains(x, y) {
        return ShipHit::Outside;
    }
    if widgets::close_button(panel).contains(x, y) {
        return ShipHit::Close;
    }
    let [air, launch] = foot(panel);
    if air.contains(x, y) && view.open.is_some() {
        return ShipHit::Airlocks;
    }
    if launch.contains(x, y) && view.is_ready() {
        return ShipHit::Launch;
    }
    ShipHit::Panel
}

/// The mark, its colour and the edge of a row.
fn marks(check: &Check) -> (&'static str, theme::Rgba, theme::Rgba) {
    match (check.done, check.needed) {
        (true, _) => ("OK", theme::GOOD, theme::EDGE),
        (false, true) => ("Needed", theme::BAD, theme::BAD),
        (false, false) => ("Advised", theme::WARN, theme::EDGE),
    }
}

/// The window, what is under `cursor` brighter.
pub fn ship_elements(
    view: &ShipView,
    win: (u32, u32),
    cursor: Option<(i32, i32)>,
) -> Vec<UiElement> {
    let panel = panel(view, win);
    let over = |r: Rect| cursor.is_some_and(|(x, y)| r.contains(x, y));
    let mut out = frame(panel, &format!("Ship: {}", view.name), "YRD-1", cursor);
    let x = panel.x + theme::PAD;
    let wide = W - 2 * theme::PAD;
    let top = Rect::new(x, panel.y + theme::TITLE_H, wide, LINE_H);
    let words = match view.is_ready() {
        true => "Ready to launch: after that, it flies from its helm.",
        false => "Being built. It can't leave the dock before it is launched.",
    };
    out.push(label(top, Align::Left, theme::BODY, theme::TEXT_DIM, words));
    for (i, check) in (0..).zip(&view.checks) {
        let r = Rect::new(x, top.bottom() + i * ROW_H, wide, ROW_H);
        let (mark, color, edge) = marks(check);
        out.extend(table_row(r, i as usize, false, false));
        out.push(filled(Rect::new(r.x, r.y, 3, r.h as i32 - 1), edge));
        let col = |x: i32, w: i32| Rect::new(r.x + x, r.y, w, r.h as i32);
        let what = col(12, 110);
        out.push(label(
            what,
            Align::Left,
            theme::BODY,
            theme::TEXT,
            check.what,
        ));
        let how = col(130, 240);
        let dim = theme::TEXT_DIM;
        out.push(label(
            how,
            Align::Left,
            theme::BODY,
            dim,
            check.how.as_str(),
        ));
        let end = col(wide - 112, 100);
        out.push(label(end, Align::Right, theme::BODY, color, mark));
    }
    let [air, launch] = foot(panel);
    let word = match view.open {
        Some(true) => "Seal the airlocks",
        _ => "Open the airlocks",
    };
    let look = match view.open {
        Some(open) => Look::on(open),
        None => Look::Off,
    };
    out.extend(button(air, word, look, over(air)));
    let look = match view.is_ready() {
        true => Look::On,
        false => Look::Off,
    };
    out.extend(button(launch, "Launch", look, over(launch)));
    out.push(UiElement::Shape(open_over(panel)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GridId;

    const WIN: (u32, u32) = (1280, 720);

    fn view(done: bool, open: Option<bool>) -> ShipView {
        let check = |what, needed| Check {
            what,
            how: "None".to_string(),
            done,
            needed,
        };
        ShipView {
            id: GridId(4),
            name: "Heron".to_string(),
            checks: vec![check("Helm", true), check("Hull", false)],
            open,
        }
    }

    #[test]
    fn launch_and_the_airlocks_work_only_when_they_can() {
        for (done, open) in [(false, None), (true, Some(false))] {
            let view = view(done, open);
            let [air, launch] = foot(panel(&view, WIN));
            let hit = |r: Rect| ship_hit(&view, WIN, r.centre());
            let want = match done {
                true => [ShipHit::Airlocks, ShipHit::Launch],
                false => [ShipHit::Panel; 2],
            };
            assert_eq!([hit(air), hit(launch)], want);
        }
        let shut = view(true, None);
        assert_eq!(ship_hit(&shut, WIN, (2, 2)), ShipHit::Outside);
    }
}
