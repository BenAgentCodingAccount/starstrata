//! The crosshair that takes the cursor's place with a gun in the active
//! hand: a cross at the exact aim, in a ring as wide as the gun's spread
//! reaches there.

use crate::game::view::StanceView;
use crate::render::ui::UiElement;

type Color = (u8, u8, u8, u8);

const READY: Color = (255, 255, 255, 230);
const WAITING: Color = (150, 150, 150, 200);
const EMPTY: Color = (255, 90, 80, 230);
const SHADE: Color = (0, 0, 0, 120);

/// The narrowest and widest the ring is drawn, in pixels.
const NARROWEST: f32 = 6.0;
const WIDEST: f32 = 600.0;

/// The ring's radius for a shot `spread` hundredths of a degree wide to
/// either side, `far` pixels from the shooter.
pub fn ring_radius(spread: u32, far: f32) -> f32 {
    let angle = (spread as f32 / 100.0).min(80.0).to_radians();
    (far * angle.tan()).clamp(NARROWEST, WIDEST)
}

/// The crosshair for the gun `held`, with the cursor at `aim` and the
/// shooter at `from`, in framebuffer pixels.
pub fn crosshair(held: &StanceView, aim: (f32, f32), from: (f32, f32)) -> Vec<UiElement> {
    let color = match (held.loaded, held.ready) {
        (false, _) => EMPTY,
        (true, false) => WAITING,
        (true, true) => READY,
    };
    let (x, y) = (aim.0 as i32, aim.1 as i32);
    let mut out = Vec::new();
    let mut spot = |x: i32, y: i32, w: u32, h: u32| {
        out.extend(block(x - 1, y - 1, w + 2, h + 2, SHADE));
        out.extend(block(x, y, w, h, color));
    };
    let radius = ring_radius(held.spread, (aim.0 - from.0).hypot(aim.1 - from.1));
    let dots = (radius * 0.7).clamp(12.0, 64.0) as u32;
    for n in 0..dots {
        let angle = n as f32 / dots as f32 * std::f32::consts::TAU;
        let (dx, dy) = (radius * angle.cos(), radius * angle.sin());
        spot(x + dx.round() as i32, y + dy.round() as i32, 2, 2);
    }
    spot(x, y, 1, 1);
    for (dx, dy, w, h) in [(-5, 0, 3, 1), (3, 0, 3, 1), (0, -5, 1, 3), (0, 3, 1, 3)] {
        spot(x + dx, y + dy, w, h);
    }
    out
}

/// A filled block, cut off at the top of the screen (a panel starts no
/// higher); `None` when it is wholly above it.
fn block(x: i32, y: i32, w: u32, h: u32, fill: Color) -> Option<UiElement> {
    let cut = y.min(0).unsigned_abs();
    (cut < h).then(|| UiElement::Panel {
        x,
        y: y.max(0) as u32,
        w,
        h: h - cut,
        fill,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELD: StanceView = StanceView {
        gun: 1,
        wielded: false,
        ready: true,
        loaded: true,
        cutter: false,
        spread: 1000,
    };

    /// Where the panels of `color` are.
    fn spots(held: &StanceView, aim: (f32, f32), color: Color) -> Vec<(i32, u32)> {
        crosshair(held, aim, (0.0, 100.0))
            .into_iter()
            .filter_map(|e| match e {
                UiElement::Panel { x, y, fill, .. } if fill == color => Some((x, y)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_ring_is_as_wide_as_the_spread_at_the_aim() {
        assert!((ring_radius(1000, 1000.0) - 176.3).abs() < 0.1);
        assert!(ring_radius(1000, 500.0) < ring_radius(1000, 1000.0));
        assert_eq!(ring_radius(0, 1000.0), NARROWEST);
        assert_eq!(ring_radius(9000, 1000.0), WIDEST);
        let spots = spots(&HELD, (1000.0, 100.0), READY);
        assert_eq!(spots.iter().map(|s| s.0).max(), Some(1176));
    }

    #[test]
    fn its_colour_tells_ready_from_waiting_from_empty() {
        let waiting = StanceView {
            ready: false,
            ..HELD
        };
        let empty = StanceView {
            loaded: false,
            ..waiting
        };
        let aim = (50.0, 100.0);
        for (held, color) in [(HELD, READY), (waiting, WAITING), (empty, EMPTY)] {
            assert!(spots(&held, aim, color).contains(&(50, 100)));
        }
    }

    #[test]
    fn it_is_cut_off_at_the_top_of_the_screen() {
        assert!(!spots(&HELD, (50.0, 0.0), READY).is_empty());
    }
}
