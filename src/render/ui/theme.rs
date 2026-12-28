//! The one look every window shares: colours, text sizes and spacing: flat
//! slate, the walls' own (`art/kit/palette.py`), in three clear steps
//! ([`WELL`], [`WINDOW`], [`SURFACE`]), blue for what is live and orange for
//! what is on or chosen. A window names what a thing is ([`WINDOW`], [`ACCENT`], [`BODY`]), never a
//! colour or size of its own; the parts built from these are in
//! `widgets.rs`.

/// Red, green, blue, opacity.
pub type Rgba = (u8, u8, u8, u8);

/// Behind a window's contents.
pub const WINDOW: Rgba = (34, 38, 52, 255);
/// The same where the map shows behind: a readout with no title.
pub const READOUT: Rgba = (34, 38, 52, 236);
/// The strip along a window's top, with its title.
pub const TITLE_BAR: Rgba = (45, 50, 68, 255);
/// The line round a window.
pub const WINDOW_EDGE: Rgba = (116, 127, 152, 255);
/// Lines round and between what is in it.
pub const EDGE: Rgba = (70, 78, 102, 255);
/// Behind a group of things in a window.
pub const WELL: Rgba = (13, 15, 23, 255);
/// The system map's space, darker than any window.
pub const SPACE: Rgba = (7, 8, 14, 255);
/// Every other line of a table.
/// A line of a table with something chosen in it.
pub const ACCENT_ROW: Rgba = (62, 46, 42, 255);
pub const ZEBRA: Rgba = (26, 29, 40, 255);
/// A button, a tab or a row that can be clicked.
pub const SURFACE: Rgba = (50, 56, 75, 255);
/// The same under the mouse.
pub const SURFACE_HOVER: Rgba = (72, 81, 106, 255);
/// The same with nothing to do.
pub const SURFACE_OFF: Rgba = (28, 31, 42, 255);
/// What is on, chosen or open.
pub const ACCENT: Rgba = (90, 54, 32, 255);
/// The same under the mouse.
pub const ACCENT_HOVER: Rgba = (120, 72, 40, 255);
/// The line round it.
pub const ACCENT_LINE: Rgba = (176, 96, 40, 255);
/// The bright bar at its edge, and marks that should catch the eye.
pub const ACCENT_EDGE: Rgba = (246, 165, 61, 255);
/// Something wrong, or that destroys.
pub const DANGER: Rgba = (150, 35, 54, 255);
/// The same under the mouse.
pub const DANGER_HOVER: Rgba = (178, 48, 60, 255);
/// The line round it.
pub const DANGER_EDGE: Rgba = (248, 130, 110, 255);
/// The empty part of a bar.
pub const TRACK: Rgba = (20, 22, 32, 255);

/// Text to read.
pub const TEXT: Rgba = (234, 240, 244, 255);
/// Text beside it: notes, amounts, keys.
pub const TEXT_DIM: Rgba = (184, 193, 209, 255);
/// Text of what can't be used now.
pub const TEXT_OFF: Rgba = (134, 143, 164, 255);
/// A group's heading.
/// Mood on a crew card: a colour that health never has.
pub const MOOD: Rgba = (168, 132, 232, 255);
pub const TEXT_HEADING: Rgba = (156, 168, 200, 255);
/// All is well.
pub const GOOD: Rgba = (96, 204, 134, 255);
/// Take care.
pub const WARN: Rgba = (246, 206, 76, 255);
/// Something is wrong.
pub const BAD: Rgba = (238, 104, 90, 255);

// What words in a line of text are ([`super::widgets::Ink`]). Only key
// words have a colour; the rest of a line is [`TEXT`].

/// The name of one of the player's people.
pub const PERSON: Rgba = (158, 190, 228, 255);
/// The name of an enemy.
pub const FOE: Rgba = (240, 146, 198, 255);
/// How much something hurt.
pub const DAMAGE: Rgba = (250, 154, 92, 255);
/// A part of the body or an organ.
pub const BODY_PART: Rgba = (222, 198, 174, 255);
/// Weapons and what they shoot.
pub const WEAPON: Rgba = (192, 178, 228, 255);
/// What heals, and the skill of using it.
pub const MEDICINE: Rgba = (134, 206, 194, 255);
/// Ore, no use until it is refined.
pub const ORE: Rgba = (196, 160, 124, 255);
/// What things are built of.
pub const MATERIAL: Rgba = (172, 200, 212, 255);
/// Fuel and batteries.
pub const FUEL: Rgba = (208, 206, 132, 255);
/// Any other item.
pub const ITEM: Rgba = (208, 206, 220, 255);
/// A place on the system map, and one nobody knows the kind of.
pub const SITE: Rgba = (178, 216, 172, 255);
/// The skills' own colours; Medicine has [`MEDICINE`], Combat [`WEAPON`].
pub const ENGINEERING: Rgba = (222, 196, 136, 255);
pub const CONSTRUCTION: Rgba = (180, 192, 142, 255);
pub const FARMING: Rgba = (160, 206, 132, 255);
/// Air to breathe and what carries it.
pub const AIR: Rgba = (146, 206, 226, 255);
/// Hotter than is good for anyone, and colder.
pub const HOT: Rgba = (255, 132, 62, 255);
pub const COLD: Rgba = (162, 174, 238, 255);
/// `color` where a meter in it is empty.
pub const fn faint_off(color: Rgba) -> Rgba {
    (color.0, color.1, color.2, 38)
}
/// `color` as it is on the way to being so: half of it over an empty bar.
pub const fn faint(color: Rgba) -> Rgba {
    (
        color.0 / 2 + TRACK.0 / 2,
        color.1 / 2 + TRACK.1 / 2,
        color.2 / 2 + TRACK.2 / 2,
        color.3,
    )
}

/// A warning that is not yet a danger, as [`DANGER`] is for one.
pub const CAUTION: Rgba = (108, 84, 22, 255);
/// The same under the mouse.
pub const CAUTION_HOVER: Rgba = (134, 106, 32, 255);
/// The line round it.
pub const CAUTION_EDGE: Rgba = WARN;

// Consoles ([`super::console`]): light on dark glass.

/// The glass of a pane, and of a button.
pub const GLASS: Rgba = (13, 15, 23, 236);
pub const GLASS_LIT: Rgba = (50, 56, 75, 255);
/// Lines, bars and quiet words.
pub const HOLO: Rgba = (82, 168, 238, 255);
/// What is read: figures and titles.
pub const HOLO_BRIGHT: Rgba = (234, 240, 244, 255);
/// What a figure is of.
pub const HOLO_DIM: Rgba = (184, 193, 209, 255);
/// What can't be used now.
pub const HOLO_OFF: Rgba = (134, 143, 164, 255);
/// What is on, moves, or is the thing to do.
pub const HEAT: Rgba = (246, 165, 61, 255);
pub const HEAT_BRIGHT: Rgba = (255, 218, 160, 255);
pub const HEAT_GLASS: Rgba = (90, 54, 32, 255);
/// What holds the ship back.
pub const LOCK: Rgba = (255, 52, 78, 255);
pub const LOCK_BRIGHT: Rgba = (255, 176, 182, 255);
pub const LOCK_GLASS: Rgba = (24, 2, 10, 240);

/// Text sizes, in hundredths of a pixel, all of whole pixels so that
/// letters stay sharp. The one figure a window is about.
pub const DISPLAY: u32 = 2800;
/// A window's title.
pub const TITLE: u32 = 1900;
/// Most text.
pub const BODY: u32 = 1600;
/// A group's heading, in capitals.
pub const HEADING: u32 = 1300;
/// Notes, tags and keys.
pub const SMALL: u32 = 1300;

/// How much of a window's corners is cut off, in pixels.
pub const WINDOW_CUT: u32 = 14;
/// Of a button's.
pub const CUT: u32 = 6;
/// Space between a window's edge and what is in it.
pub const PAD: i32 = 14;
/// Space between two things beside or under one another.
pub const GAP: i32 = 6;
/// The height of a window's title bar.
pub const TITLE_H: i32 = 44;
/// The height of a button.
pub const BUTTON_H: i32 = 36;
/// The space kept between a window and the edge of the screen.
pub const SCREEN_MARGIN: i32 = 12;

#[cfg(test)]
mod tests {
    use super::*;

    /// How much lighter one colour is than another, as WCAG has it.
    fn contrast(a: Rgba, b: Rgba) -> f64 {
        let part = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let light = |c: Rgba| 0.2126 * part(c.0) + 0.7152 * part(c.1) + 0.0722 * part(c.2);
        let (a, b) = (light(a) + 0.05, light(b) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn the_steps_of_depth_are_told_apart() {
        for (low, high) in [(WELL, WINDOW), (WINDOW, SURFACE), (SURFACE, SURFACE_HOVER)] {
            assert!(contrast(low, high) >= 1.25, "{low:?} {high:?}");
        }
    }

    #[test]
    fn words_can_be_read_on_what_they_are_on() {
        for back in [WELL, WINDOW, SURFACE, ACCENT, DANGER, CAUTION] {
            assert!(contrast(TEXT, back) >= 4.5, "{back:?}");
        }
        for back in [SPACE, WELL, WINDOW, SURFACE, ACCENT, ACCENT_ROW] {
            assert!(contrast(TEXT_DIM, back) >= 4.5, "{back:?}");
        }
        for back in [SPACE, WELL, WINDOW, SURFACE_OFF] {
            assert!(contrast(TEXT_OFF, back) >= 4.5, "{back:?}");
        }
        assert!(contrast(TEXT_HEADING, WINDOW) >= 4.5);
    }
}
