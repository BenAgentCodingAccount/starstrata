//! The helm: a ship's flight display, round the edges of the screen so the
//! ship can be flown with it on. What it shows is [`HelmView`].

use super::mining::{auto_key, mining_pane};
use super::{see_through, Deck, Key};
use crate::game::thrust::Push;
use crate::game::view::{HelmContact, HelmView};
use crate::render::ui::shape::{Kind, Shape};
use crate::render::ui::theme::Rgba;
use crate::render::ui::widgets::text_width;
use crate::render::ui::{filled, theme, Align, Rect, UiElement};

/// What the display's buttons do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelmKey {
    /// Dock, or undock when docked.
    Dock,
    /// Go into mining mode, or out of it.
    Mining,
    /// Open the system map, to pick where the ship goes.
    Map,
    Leave,
    /// Mine whatever is in reach, or only what is marked.
    AutoMine,
}

impl HelmKey {
    /// Those along the bottom.
    const ALL: [HelmKey; 4] = [HelmKey::Dock, HelmKey::Mining, HelmKey::Map, HelmKey::Leave];
}

/// The parts of the display.
#[derive(Debug, Clone, Copy)]
struct Parts {
    top: Rect,
    left: Rect,
    right: Rect,
    keys: [Rect; 4],
    ring: Rect,
    /// In mining mode: the pane of what is mined, and auto-mine's button.
    mining: Option<(Rect, Rect)>,
}

impl Parts {
    /// The parts in a window `(w, h)`, with the ship in mining mode or not.
    fn of((w, h): (u32, u32), mining: bool) -> Self {
        let deck = Deck::new((w, h), None);
        let (w, h, m) = (w as i32, h as i32, theme::SCREEN_MARGIN);
        let side = deck.px(236);
        let y = deck.px(96);
        let (each, gap, high) = (deck.px(172), deck.px(10), deck.px(52));
        let row = 4 * each + 3 * gap;
        let from = (w - row) / 2;
        let left = Rect::new(m, y, side, deck.px(352));
        let keys: [Rect; 4] = std::array::from_fn(|i| {
            Rect::new(from + i as i32 * (each + gap), h - m - high, each, high)
        });
        let mining = mining.then(|| {
            let top = left.bottom() + gap;
            let pane = Rect::new(m, top, side, h - m - top);
            let [_, over, ..] = keys;
            let auto = Rect::new(over.x, over.y - gap - high, each, high);
            (pane, auto)
        });
        let across = (h * 62 / 100).min(w - 2 * (side + 3 * m));
        Self {
            top: Rect::new((w - deck.px(420)) / 2, m, deck.px(420), deck.px(50)),
            left,
            right: Rect::new(w - m - side, y, side, deck.px(352)),
            mining,
            keys,
            ring: Rect::new((w - across) / 2, (h - across) / 2, across, across),
        }
    }
}

/// The button at pixel `(x, y)`, in `mining` mode or not.
pub fn key_at(win: (u32, u32), mining: bool, (x, y): (i32, i32)) -> Option<HelmKey> {
    let parts = Parts::of(win, mining);
    if parts.mining.is_some_and(|(_, auto)| auto.contains(x, y)) {
        return Some(HelmKey::AutoMine);
    }
    let on = parts.keys.iter().position(|r| r.contains(x, y))?;
    Some(HelmKey::ALL[on])
}

/// Whether pixel `(x, y)` is on a part of the display that hides the world,
/// in `mining` mode or not.
pub fn covers(win: (u32, u32), mining: bool, (x, y): (i32, i32)) -> bool {
    let parts = Parts::of(win, mining);
    let panes = [parts.top, parts.left, parts.right];
    let mining = parts.mining.map(|(pane, auto)| [pane, auto]);
    let all = panes.iter().chain(&parts.keys);
    all.chain(mining.iter().flatten()).any(|r| r.contains(x, y))
}

/// The top edge of the buttons, in `mining` mode or not: messages go over it.
pub fn keys_top(win: (u32, u32), mining: bool) -> u32 {
    let parts = Parts::of(win, mining);
    parts.mining.map_or(parts.keys[0], |(_, auto)| auto).y as u32
}

/// The point `r` pixels from the middle of `of`, `degrees` clockwise from
/// up.
fn on_ring(of: Rect, r: i32, degrees: u16) -> (i32, i32) {
    let a = f32::from(degrees).to_radians();
    let (x, y) = of.centre();
    let r = r as f32;
    (
        x + (a.sin() * r).round() as i32,
        y - (a.cos() * r).round() as i32,
    )
}

/// The display, with what is under `cursor` brighter.
pub fn elements(view: &HelmView, win: (u32, u32), cursor: Option<(i32, i32)>) -> Vec<UiElement> {
    let mut deck = Deck::new(win, cursor);
    let parts = Parts::of(win, view.mining.as_ref().is_some_and(|m| m.on));
    ring(&mut deck, view, parts.ring);
    top(&mut deck, view, parts.top);
    flight(&mut deck, view, parts.left);
    systems(&mut deck, view, parts.right);
    if let Some((mining, (pane, auto))) = view.mining.as_ref().zip(parts.mining) {
        mining_pane(&mut deck, mining, pane);
        auto_key(&mut deck, mining, auto);
    }
    keys(&mut deck, view, parts.keys);
    let all = Rect::new(0, 0, win.0 as i32, win.1 as i32);
    let dark = Shape {
        second: see_through(theme::GLASS, 120),
        ..Shape::of(all, Kind::Boot, theme::HOLO_BRIGHT)
    };
    deck.shape(dark);
    deck.done()
}

/// `way`, one of the view's, as a heading in space.
fn in_space(view: &HelmView, way: u16) -> u16 {
    (way + 720 + view.heading - view.nose) % 360
}

/// The circle round the ship: the way it points and goes, and what is near.
fn ring(deck: &mut Deck, view: &HelmView, r: Rect) {
    let faint = see_through(theme::HOLO, 70);
    let half = r.w as i32 / 2;
    deck.shape(Shape::arc(r, (0, 360), 0, faint, faint).width(4));
    let ticks = r.inset(deck.px(8), deck.px(8));
    let dim = see_through(theme::HOLO, 110);
    deck.shape(
        Shape::arc(ticks, (0, 360), 0, dim, dim)
            .width(20)
            .pieces(72),
    );
    // Four headings, which turn as the ship does.
    for quarter in [0, 90, 180, 270] {
        let way = (quarter + 720 + view.nose - view.heading) % 360;
        let (x, y) = on_ring(r, half - deck.px(28), way);
        let (w, h) = (deck.px(40), deck.px(16));
        let at = Rect::new(x - w / 2, y - h / 2, w, h);
        deck.text(at, Align::Centre, 12, dim, format!("{quarter:03}"));
    }
    // Where the nose points: a bright piece of the ring, and its line.
    let nose = Shape::arc(
        r,
        (view.nose as i16 - 9, 18),
        1000,
        theme::HOLO_BRIGHT,
        faint,
    );
    deck.shape(nose.width(12).glow(deck.cut(9)));
    let from = on_ring(r, half * 40 / 100, view.nose);
    let to = on_ring(r, half - deck.px(18), view.nose);
    deck.shape(Shape::line(from, to, see_through(theme::HOLO, 90)));
    if let Some(course) = view.course {
        let gone = Shape::arc(r, (course as i16 - 3, 6), 1000, theme::HEAT, faint);
        deck.shape(gone.width(20).glow(deck.cut(12)));
    }
    for contact in &view.contacts {
        let color = contact_color(contact);
        let (x, y) = on_ring(r, half, contact.bearing);
        let aside = if contact.blocks_jump {
            hold(deck, r, contact.bearing);
            deck.px(28)
        } else {
            let s = deck.px(6);
            let mark = Rect::new(x - s, y - s, 2 * s + 1, 2 * s + 1);
            let cuts = [deck.cut(5); 4];
            deck.shape(Shape::plate(mark, cuts, color, theme::GLASS).glow(deck.cut(8)));
            deck.px(14)
        };
        let (w, h) = (deck.px(170), deck.px(16));
        let leftwards = x < r.centre().0;
        let (x, align) = if leftwards {
            (x + aside, Align::Left)
        } else {
            (x - aside - w, Align::Right)
        };
        let far = format!("{} tiles", contact.distance);
        // On a dark back, for the ring lies over walls and floors.
        let size = |v: i32| (deck.px(v) * 100).max(theme::SMALL as i32) as u32;
        let named = text_width(&contact.name, size(13));
        let wide = (named.max(text_width(&far, size(12))) + 10).min(w + 10);
        let left = if leftwards { x - 5 } else { x + w + 5 - wide };
        let back = Rect::new(left, y - h - 2, wide, 2 * h + 4);
        deck.out.push(filled(back, theme::READOUT));
        let name = Rect::new(x, y - h, w, h);
        deck.text(name, align, 13, color, contact.name.as_str());
        let dim = match contact.blocks_jump {
            true => theme::LOCK_BRIGHT,
            false => theme::HOLO_DIM,
        };
        deck.text(Rect::new(x, y, w, h), align, 12, dim, far);
    }
}

/// What a contact is drawn in: orange to dock to, red while it is too near
/// to jump, whatever else it is.
fn contact_color(contact: &HelmContact) -> Rgba {
    match contact {
        c if c.blocks_jump => theme::LOCK,
        c if c.in_reach => theme::HEAT,
        _ => theme::HOLO,
    }
}

/// The mark on the ring `r` of something at `bearing` that is too near to
/// jump: its piece of the ring alight, and the lock turning over it.
fn hold(deck: &mut Deck, r: Rect, bearing: u16) {
    let half = r.w as i32 / 2;
    let clear = see_through(theme::LOCK, 0);
    for (out, sweep, wide, alpha) in [(0, 26, 10, 255), (6, 16, 5, 150)] {
        let out = deck.px(out);
        let on = see_through(theme::LOCK, alpha);
        let piece = (bearing as i16 - sweep / 2, sweep);
        let piece = Shape::arc(r.inset(-out, -out), piece, 1000, on, clear);
        deck.shape(piece.width(wide).glow(deck.cut(10)));
    }
    let (x, y) = on_ring(r, half, bearing);
    let s = deck.px(30);
    let mark = Rect::new(x - s, y - s, 2 * s, 2 * s);
    deck.shape(Shape {
        second: theme::LOCK_GLASS,
        ..Shape::of(mark, Kind::Lock, theme::LOCK)
    });
}

fn top(deck: &mut Deck, view: &HelmView, r: Rect) {
    let cuts = [0, 0, deck.cut(20), deck.cut(20)];
    deck.shape(Shape::plate(r, cuts, theme::WINDOW_EDGE, theme::GLASS));
    let half = r.h as i32 / 2;
    let upper = Rect::new(r.x, r.y + deck.px(4), r.w as i32, half);
    let lower = Rect::new(r.x, r.y + half, r.w as i32, half - deck.px(3));
    deck.text(
        upper,
        Align::Centre,
        17,
        theme::HOLO_BRIGHT,
        view.ship.to_uppercase(),
    );
    let (how, color) = match &view.docked_to {
        Some(to) => (format!("DOCKED TO {}", to.to_uppercase()), theme::HOLO_DIM),
        None => ("FREE FLIGHT".to_string(), theme::HEAT),
    };
    let line = match view.under_way {
        true => view.place.to_uppercase(),
        false => format!("{how}  /  {}", view.place.to_uppercase()),
    };
    deck.text(lower, Align::Centre, 12, color, line);
}

/// The dial of the way it points, and how fast it goes.
fn flight(deck: &mut Deck, view: &HelmView, r: Rect) {
    let r = deck.pane(r, "FLIGHT", "NAV-1");
    let size = deck.px(172);
    let dial = Rect::new(r.centre().0 - size / 2, r.y + deck.px(4), size, size);
    let grid = see_through(theme::HOLO, 60);
    deck.shape(Shape::of(dial, Kind::Grid { step: deck.cut(18) }, grid));
    // How fast, round the outside: from the lower left to the lower right.
    let off = see_through(theme::HOLO, 45);
    let fast = Shape::arc(dial, (-130, 260), view.speed_permille, theme::HEAT, off);
    deck.shape(fast.width(28).pieces(40).glow(deck.cut(8)));
    let inner = dial.inset(deck.px(15), deck.px(15));
    let thin = see_through(theme::HOLO, 120);
    deck.shape(Shape::arc(inner, (0, 360), 0, thin, thin).width(4));
    let nose = Shape::arc(
        inner,
        (view.nose as i16 - 14, 28),
        1000,
        theme::HOLO_BRIGHT,
        off,
    );
    deck.shape(nose.width(16).glow(deck.cut(8)));
    let (x, y) = dial.centre();
    let across = |deck: &Deck, dy: i32, h: i32| {
        Rect::new(x - deck.px(50), y + deck.px(dy), deck.px(100), deck.px(h))
    };
    let at = across(deck, -44, 14);
    deck.text(at, Align::Centre, 11, theme::HOLO_DIM, "HEADING");
    let at = across(deck, -30, 38);
    let heading = format!("{:03}°", view.heading);
    deck.text(at, Align::Centre, 32, theme::HOLO_BRIGHT, heading);
    let at = across(deck, 12, 14);
    let turn = match view.turning {
        0 => "STEADY",
        t if t < 0 => "← TURNING",
        _ => "TURNING →",
    };
    deck.text(at, Align::Centre, 11, theme::HOLO, turn);
    let row = |deck: &Deck, i: i32| {
        let y = dial.bottom() + deck.px(8 + 24 * i);
        Rect::new(r.x, y, r.w as i32, deck.px(20))
    };
    let at = row(deck, 0);
    let fast = format!("{}%", view.speed_permille / 10);
    deck.reading(at, "SPEED", &fast, theme::HEAT_BRIGHT);
    let at = row(deck, 1);
    let course = view
        .course
        .map_or("—".to_string(), |c| format!("{:03}°", in_space(view, c)));
    deck.reading(at, "COURSE", &course, theme::HOLO_BRIGHT);
    let at = row(deck, 2);
    let near = view.contacts.first();
    let near = near.map_or("nothing near".to_string(), |c| format!("{} t", c.distance));
    deck.reading(at, "NEAREST", &near, theme::HOLO_BRIGHT);
    engines(deck, view.push, [row(deck, 3), row(deck, 4)]);
}

/// The engines, and the speed they can give the ship.
fn engines(deck: &mut Deck, push: Push, [work, most]: [Rect; 2]) {
    let (count, color) = match push {
        Push { fitted: 0, .. } => ("not fitted".to_string(), theme::HEAT_BRIGHT),
        Push {
            fitted, working, ..
        } if working < fitted => (format!("{working} of {fitted}"), theme::HEAT_BRIGHT),
        Push { fitted, .. } => (fitted.to_string(), theme::HOLO_BRIGHT),
    };
    deck.reading(work, "ENGINES", &count, color);
    let top = format!("{}%", push.permille() / 10);
    deck.reading(most, "TOP SPEED", &top, theme::HOLO_BRIGHT);
}

/// The reactor, the power and the mining modules.
fn systems(deck: &mut Deck, view: &HelmView, r: Rect) {
    let r = deck.pane(r, "SYSTEMS", "ENG-1");
    let row = |deck: &Deck, y: i32| Rect::new(r.x, r.y + deck.px(y), r.w as i32, deck.px(20));
    let bar =
        |deck: &Deck, y: i32| Rect::new(r.x, r.y + deck.px(y), r.w as i32 - deck.px(4), deck.px(9));
    let wide = |(a, b): (u32, u32)| (u64::from(a), u64::from(b));
    let at = row(deck, 0);
    deck.reading(
        at,
        "DRIVE FUEL",
        &format!("{} / {}", view.fuel.0, view.fuel.1),
        theme::HOLO_BRIGHT,
    );
    let part = |(a, b): (u64, u64)| (a * 1000).checked_div(b).unwrap_or(0).min(1000) as u16;
    let at = bar(deck, 22);
    deck.meter(at, part(view.fuel), theme::HOLO);
    let (used, made) = view.power;
    let at = row(deck, 42);
    let color = if used > made {
        theme::HEAT_BRIGHT
    } else {
        theme::HOLO_BRIGHT
    };
    deck.reading(at, "POWER LOAD", &format!("{used} / {made}"), color);
    let at = bar(deck, 64);
    deck.meter(at, part(wide(view.power)), theme::HOLO);
    let at = row(deck, 84);
    let stored = match view.stored.1 {
        0 => "none".to_string(),
        _ => format!("{}%", part(wide(view.stored)) / 10),
    };
    deck.reading(at, "BATTERIES", &stored, theme::HOLO_BRIGHT);
    let at = bar(deck, 106);
    deck.meter(at, part(wide(view.stored)), theme::HOLO);
    let at = row(deck, 134);
    let (mining, color) = match &view.mining {
        None => ("not fitted", theme::HOLO_OFF),
        Some(m) if m.on => ("ON", theme::HEAT_BRIGHT),
        Some(_) => ("off", theme::HOLO_DIM),
    };
    deck.reading(at, "MINING MODE", mining, color);
    let at = row(deck, 166);
    deck.reading(
        at,
        "CONTACTS",
        &view.contacts.len().to_string(),
        theme::HOLO_BRIGHT,
    );
    for (i, c) in view.contacts.iter().take(5).enumerate() {
        let at = row(deck, 188 + 20 * i as i32);
        let mut name = at;
        if c.blocks_jump {
            let s = deck.px(28);
            let mark = Rect::new(at.x - deck.px(6), at.centre().1 - s / 2, s, s);
            deck.shape(Shape {
                second: theme::LOCK_GLASS,
                ..Shape::of(mark, Kind::Lock, theme::LOCK)
            });
            let aside = deck.px(23);
            name = Rect::new(at.x + aside, at.y, at.w as i32 - aside, at.h as i32);
        }
        deck.text(name, Align::Left, 13, contact_color(c), c.name.as_str());
        deck.text(
            at,
            Align::Right,
            12,
            theme::HOLO_DIM,
            format!("{} t", c.distance),
        );
    }
}

fn keys(deck: &mut Deck, view: &HelmView, [dock, mine, nav, leave]: [Rect; 4]) {
    if view.docked_to.is_some() {
        deck.key(dock, ("UNDOCK", "Let go of the port", "F"), Key::Main);
    } else {
        match view.dock {
            Ok(()) => deck.key(dock, ("DOCK", "Port in range", "F"), Key::Main),
            Err(why) => deck.key(dock, ("DOCK", why, "F"), Key::Off),
        }
    }
    let (note, look) = match &view.mining {
        None => ("No mining module", Key::Off),
        Some(m) if m.on => ("Click rock to mark it", Key::On),
        Some(_) => ("Switched off", Key::Ready),
    };
    deck.key(mine, ("MINING MODE", note, "X"), look);
    let map = match view.under_way {
        true => "Turn round",
        false => "Pick a destination",
    };
    deck.key(nav, ("NAV MAP", map, "M"), Key::Ready);
    match &view.through {
        Some(who) => {
            let note = format!("{who} flies");
            deck.key(leave, ("HAND BACK", &note, "Esc"), Key::Ready);
        }
        None => deck.key(leave, ("STAND UP", "Leave the helm", "E"), Key::Ready),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::view::MiningView;

    fn view() -> HelmView {
        HelmView {
            through: None,
            ship: "Shuttle".to_string(),
            place: "Asteroid belt".to_string(),
            under_way: false,
            docked_to: None,
            dock: Err("No free port in range"),
            heading: 90,
            nose: 0,
            turning: 0,
            speed_permille: 500,
            push: Push {
                fitted: 4,
                working: 4,
                thrust: 480,
                weight: 460,
            },
            course: Some(10),
            fuel: (5, 20),
            power: (40, 120),
            stored: (0, 0),
            mining: None,
            contacts: vec![HelmContact {
                name: "Station".to_string(),
                bearing: 270,
                distance: 40,
                in_reach: false,
                blocks_jump: false,
            }],
        }
    }

    fn says(view: &HelmView, words: &str) -> bool {
        let drawn = elements(view, (1280, 720), None);
        drawn.iter().any(|e| e.text() == Some(words))
    }

    #[test]
    fn each_button_is_clicked_where_it_is_drawn() {
        for win in [(1280, 720), (2176, 1224)] {
            for mining in [false, true] {
                let parts = Parts::of(win, mining);
                for (r, key) in parts.keys.iter().zip(HelmKey::ALL) {
                    assert_eq!(key_at(win, mining, r.centre()), Some(key));
                    assert!(covers(win, mining, r.centre()));
                }
                let middle = parts.ring.centre();
                assert_eq!(key_at(win, mining, middle), None);
                assert!(!covers(win, mining, middle), "the world is seen there");
                assert!(parts.right.bottom() < parts.keys[0].y);
                assert!(parts.left.right() < parts.keys[0].x);
            }
            let auto = Parts::of(win, true).mining.unwrap().1.centre();
            assert_eq!(key_at(win, true, auto), Some(HelmKey::AutoMine));
            assert_eq!(key_at(win, false, auto), None);
        }
    }

    #[test]
    fn only_what_blocks_the_jump_wears_the_lock() {
        let locks = |view: &HelmView| {
            let drawn = elements(view, (1280, 720), None).into_iter();
            drawn
                .filter(|e| matches!(e, UiElement::Shape(s) if s.kind == Kind::Lock))
                .count()
        };
        let mut view = view();
        assert_eq!(locks(&view), 0);
        view.contacts[0].blocks_jump = true;
        assert_eq!(locks(&view), 2, "on the ring and in the list");
    }

    #[test]
    fn it_says_how_the_ship_stands_and_why_a_button_does_nothing() {
        let mut view = view();
        assert!(says(&view, "DOCK") && says(&view, "No free port in range"));
        assert!(says(&view, "FREE FLIGHT  /  ASTEROID BELT"));
        assert!(says(&view, "No mining module"));
        assert!(says(&view, "100°"), "its course in space");
        view.docked_to = Some("Station".to_string());
        view.mining = Some(MiningView {
            on: true,
            ..Default::default()
        });
        assert!(says(&view, "UNDOCK") && says(&view, "Click rock to mark it"));
        assert!(says(&view, "Marked rock only") && says(&view, "Nothing yet"));
        assert!(says(&view, "DOCKED TO STATION  /  ASTEROID BELT"));
    }
}
