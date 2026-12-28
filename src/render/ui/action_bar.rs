//! The HUD action bar: progress of the player's timed action.

use super::*;

/// Width of the HUD action bar's track, in pixels (narrower on a small
/// window).
pub const ACTION_BAR_WIDTH: u32 = 420;
/// Height of the HUD action bar's track, in pixels.
pub const ACTION_BAR_HEIGHT: u32 = 22;
/// Gap between the bottom of the window and the bottom of the action bar:
/// over the possessed person's buttons.
pub const ACTION_BAR_MARGIN: u32 = 64;
/// The fill of building and other work, `#2ECC71`, here and on a site.
pub const BUILD_FILL: (u8, u8, u8, u8) = (46, 204, 113, 255);
/// The fill of taking something down, `#E67E22`, here and on a site.
pub const DECONSTRUCT_FILL: (u8, u8, u8, u8) = (230, 126, 34, 255);
/// Inset of the coloured fill inside the bar's track.
const ACTION_BAR_INSET: u32 = 2;

/// The bar's top edge, in pixels from the top of a `win_h`-tall window.
pub fn action_bar_top(win_h: u32) -> u32 {
    win_h.saturating_sub(ACTION_BAR_MARGIN + ACTION_BAR_HEIGHT)
}

/// HUD elements for the player's timed action: a wide progress bar centred
/// near the bottom of the window, with its label above it, e.g. "Building
/// Wall: 65%".
///
/// - The bar is a dark track with a coloured fill, `progress / total` of
///   the track's inner width: green `#2ECC71` for builds and orange `#E67E22`
///   for deconstructs, matching the bar on the site's tile.
/// - It is drawn as UI, so lighting never darkens it.
/// - It works for any timed action: the label and progress come from the
///   simulation's [`PlayerAction`](crate::game::PlayerAction).
pub fn action_bar_elements(
    action: &crate::render::snapshot::PlayerActionView,
    win_w: u32,
    win_h: u32,
) -> Vec<UiElement> {
    let track_w = ACTION_BAR_WIDTH.min(win_w.saturating_sub(40)).max(40);
    let track_x = (win_w / 2) as i32 - (track_w / 2) as i32;
    let track_y = action_bar_top(win_h);
    let inner_w = track_w - 2 * ACTION_BAR_INSET;
    let total = u32::from(action.total.max(1));
    let fill_w = inner_w * u32::from(action.progress.min(action.total)) / total;
    let fill = if action.deconstruct {
        DECONSTRUCT_FILL
    } else {
        BUILD_FILL
    };
    let track = Rect {
        x: track_x,
        y: track_y as i32,
        w: track_w,
        h: ACTION_BAR_HEIGHT,
    };
    let mut elements = vec![UiElement::Frame {
        rect: track,
        fill: theme::TRACK,
        edge: theme::WINDOW_EDGE,
        cut: 4,
        raised: true,
    }];
    if fill_w > 0 {
        let inside = track.inset(ACTION_BAR_INSET as i32, ACTION_BAR_INSET as i32);
        elements.push(filled(
            Rect {
                w: fill_w,
                ..inside
            },
            fill,
        ));
    }
    // Label centred just above the bar. A centred TextBlock's middle is at
    // (x, y); with one line at size 16 it is about 34 px tall.
    elements.push(UiElement::TextBlock {
        anchor: Anchor::Center,
        x: (win_w / 2) as i32,
        y: track_y.saturating_sub(26),
        lines: vec![format!("{}: {}%", action.label, action.percent).into()],
        size: theme::BODY,
    });
    elements
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(progress: u16, deconstruct: bool) -> crate::render::snapshot::PlayerActionView {
        crate::render::snapshot::PlayerActionView {
            label: if deconstruct {
                "Deconstructing Floor"
            } else {
                "Building Wall"
            }
            .to_string(),
            progress,
            total: 20,
            percent: progress * 5,
            deconstruct,
        }
    }

    /// A panel's `(x, y, w, h, fill)`.
    type PanelRect = (i32, u32, u32, u32, (u8, u8, u8, u8));

    fn panels(elements: &[UiElement]) -> Vec<PanelRect> {
        elements
            .iter()
            .filter_map(|e| match e {
                UiElement::Panel { x, y, w, h, fill } => Some((*x, *y, *w, *h, *fill)),
                UiElement::Frame { rect, fill, .. } => {
                    Some((rect.x, rect.y as u32, rect.w, rect.h, *fill))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn action_bar_is_centred_near_the_bottom_with_a_label() {
        let elements = action_bar_elements(&view(13, false), 800, 600);
        let p = panels(&elements);
        // Track: 420 wide, centred, bottom 64 px above the window's bottom.
        assert_eq!(p[0].0, 400 - 210);
        assert_eq!(p[0].1, 600 - 64 - 22);
        assert_eq!((p[0].2, p[0].3), (420, 22));
        // Fill: 13/20 of the 416 px inner width, green, inset 2 px.
        assert_eq!(p[1], (192, 516, 416 * 13 / 20, 18, (46, 204, 113, 255)));
        let label = elements.iter().find_map(|e| match e {
            UiElement::TextBlock {
                lines, anchor, x, ..
            } => Some((lines.clone(), *anchor, *x)),
            _ => None,
        });
        assert_eq!(
            label,
            Some((vec!["Building Wall: 65%".into()], Anchor::Center, 400))
        );
    }

    #[test]
    fn action_bar_deconstruct_is_orange_and_empty_bar_has_no_fill() {
        let p = panels(&action_bar_elements(&view(10, true), 800, 600));
        assert_eq!(p[1].4, (230, 126, 34, 255));
        let p = panels(&action_bar_elements(&view(0, false), 800, 600));
        assert_eq!(p.len(), 1, "no fill at 0%");
        let p = panels(&action_bar_elements(&view(20, false), 800, 600));
        assert_eq!(p[1].2, 416, "full at 100%");
    }

    #[test]
    fn action_bar_fits_a_narrow_window() {
        let p = panels(&action_bar_elements(&view(5, false), 200, 150));
        assert_eq!(p[0].2, 160);
        assert!(p[0].0 >= 0 && p[0].0 as u32 + p[0].2 <= 200);
    }
}
