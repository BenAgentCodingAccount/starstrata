//! What the helm shows of mining, in mining mode: a pane with what each drill
//! works on, how far through it is, and what came in this trip; and the
//! button of auto-mine.

use super::{Deck, Key};
use crate::game::view::MiningView;
use crate::render::ui::{theme, Align, Rect};

/// The most drills told of one by one, and kinds of ore.
const DRILLS: usize = 2;
const KINDS: usize = 5;

/// How high each line is, and where the trip's begin.
const EACH_DRILL: i32 = 31;
const TRIP: i32 = DRILLS as i32 * EACH_DRILL + 6;
const EACH_KIND: i32 = 17;

/// The button of auto-mine.
pub(super) fn auto_key(deck: &mut Deck, view: &MiningView, r: Rect) {
    let (note, look) = match view.auto {
        true => ("Veins, then other rock", Key::On),
        false => ("Marked rock only", Key::Ready),
    };
    deck.key(r, ("AUTO-MINE", note, "Z"), look);
}

/// The pane.
pub(super) fn mining_pane(deck: &mut Deck, view: &MiningView, r: Rect) {
    let r = deck.pane(r, "MINING", "IND-4");
    let row =
        |deck: &Deck, y: i32, h: i32| Rect::new(r.x, r.y + deck.px(y), r.w as i32, deck.px(h));
    for (i, drill) in view.drills.iter().take(DRILLS).enumerate() {
        let y = EACH_DRILL * i as i32;
        let at = row(deck, y, 18);
        let color = match drill.done {
            Some(_) => theme::HOLO_BRIGHT,
            None => theme::HOLO_DIM,
        };
        deck.text(at, Align::Left, 13, color, drill.says.as_str());
        if let Some(done) = drill.done {
            let says = format!("{done}%");
            deck.text(at, Align::Right, 12, theme::HEAT_BRIGHT, says);
            let bar = row(deck, y + 20, 6);
            deck.meter(bar, (done * 10) as u16, theme::HEAT);
        }
    }
    trip(deck, view, |deck, i| row(deck, TRIP + EACH_KIND * i, 17));
}

/// What came in since the ship undocked: the kinds mined last, then the
/// rest together.
fn trip(deck: &mut Deck, view: &MiningView, row: impl Fn(&Deck, i32) -> Rect) {
    let total: u32 = view.trip.iter().map(|&(_, n)| n).sum();
    let at = row(deck, 0);
    let says = match total {
        0 => "Nothing yet".to_string(),
        n => n.to_string(),
    };
    deck.reading(at, "THIS TRIP", &says, theme::HOLO_BRIGHT);
    let kinds = view.trip.iter().take(KINDS).cloned();
    let rest: u32 = view.trip.iter().skip(KINDS).map(|&(_, n)| n).sum();
    let rest = (rest > 0).then(|| ("Other ore".to_string(), rest));
    for (i, (name, n)) in kinds.chain(rest).enumerate() {
        let at = row(deck, 1 + i as i32);
        deck.text(at, Align::Left, 12, theme::HOLO, name);
        deck.text(at, Align::Right, 12, theme::HOLO_BRIGHT, n.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_kinds_are_listed_and_the_rest_in_one_line() {
        let trip = (0..8).map(|n| (format!("Ore {n}"), 10)).collect();
        let view = MiningView {
            on: true,
            trip,
            ..Default::default()
        };
        let mut deck = Deck::new((1280, 720), None);
        // As it is in the smallest window.
        let r = Rect::new(12, 458, 236, 250);
        mining_pane(&mut deck, &view, r);
        let drawn = deck.done();
        let says = |words: &str| drawn.iter().any(|e| e.text() == Some(words));
        assert!(says("Ore 4") && !says("Ore 5"));
        assert!(says("Other ore") && says("30") && says("80"));
        let last = drawn.iter().rev().find(|e| e.text() == Some("30"));
        assert!(
            matches!(last, Some(crate::render::ui::UiElement::Label { rect, .. })
            if rect.bottom() <= r.bottom() - 4)
        );
    }
}
