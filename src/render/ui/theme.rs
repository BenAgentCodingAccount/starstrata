//! The one look every window shares: colours, text sizes and spacing: dark
//! glass with blue lines, orange for what is on or chosen. A
//! window names what a thing is ([`WINDOW`], [`ACCENT`], [`BODY`]), never a
//! colour or size of its own; the parts built from these are in
//! `widgets.rs`.

/// Red, green, blue, opacity.
pub type Rgba = (u8, u8, u8, u8);

/// Behind a window's contents.
pub const WINDOW: Rgba = (7, 15, 26, 240);
/// The strip along a window's top, with its title.
pub const TITLE_BAR: Rgba = (16, 42, 66, 170);
/// The line round a window.
pub const WINDOW_EDGE: Rgba = (58, 126, 176, 255);
/// Lines round and between what is in it.
pub const EDGE: Rgba = (36, 68, 96, 255);
/// Behind a group of things in a window.
pub const WELL: Rgba = (11, 25, 40, 225);
/// The system map's space, darker than any window.
pub const SPACE: Rgba = (4, 9, 16, 255);
/// A button, a tab or a row that can be clicked.
pub const SURFACE: Rgba = (16, 38, 58, 238);
/// The same under the mouse.
pub const SURFACE_HOVER: Rgba = (28, 68, 100, 248);
/// The same with nothing to do.
pub const SURFACE_OFF: Rgba = (10, 21, 33, 232);
/// What is on, chosen or open.
pub const ACCENT: Rgba = (112, 54, 14, 245);
/// The same under the mouse.
pub const ACCENT_HOVER: Rgba = (146, 74, 22, 250);
/// The line round it, and marks that should catch the eye.
pub const ACCENT_EDGE: Rgba = (255, 146, 54, 255);
/// Something wrong, or that destroys.
pub const DANGER: Rgba = (132, 30, 34, 255);
/// The same under the mouse.
pub const DANGER_HOVER: Rgba = (166, 44, 46, 255);
/// The line round it.
pub const DANGER_EDGE: Rgba = (244, 104, 96, 255);
/// The empty part of a bar.
pub const TRACK: Rgba = (22, 44, 64, 255);

/// Text to read.
pub const TEXT: Rgba = (222, 239, 251, 255);
/// Text beside it: notes, amounts, keys.
pub const TEXT_DIM: Rgba = (142, 178, 206, 255);
/// Text of what can't be used now.
pub const TEXT_OFF: Rgba = (92, 116, 138, 255);
/// A group's heading.
pub const TEXT_HEADING: Rgba = (92, 194, 255, 255);
/// All is well.
pub const GOOD: Rgba = (96, 204, 134, 255);
/// Take care.
pub const WARN: Rgba = (246, 206, 76, 255);
/// Something is wrong.
pub const BAD: Rgba = (238, 104, 90, 255);

// What words in a line of text are ([`super::widgets::Ink`]). Only key
// words have a colour; the rest of a line is [`TEXT`].

/// The name of one of the player's people.
pub const PERSON: Rgba = (140, 198, 255, 255);
/// The name of an enemy.
pub const FOE: Rgba = (240, 146, 198, 255);
/// How much something hurt.
pub const DAMAGE: Rgba = (250, 154, 92, 255);
/// A part of the body or an organ.
pub const BODY_PART: Rgba = (236, 200, 168, 255);
/// Weapons and what they shoot.
pub const WEAPON: Rgba = (198, 176, 252, 255);
/// What heals, and the skill of using it.
pub const MEDICINE: Rgba = (116, 226, 206, 255);
/// Ore, no use until it is refined.
pub const ORE: Rgba = (206, 156, 108, 255);
/// What things are built of.
pub const MATERIAL: Rgba = (166, 210, 226, 255);
/// Fuel and batteries.
pub const FUEL: Rgba = (222, 222, 104, 255);
/// Any other item.
pub const ITEM: Rgba = (214, 206, 232, 255);
/// A place on the system map, and one nobody knows the kind of.
pub const SITE: Rgba = (176, 236, 170, 255);
/// The skills' own colours; Medicine has [`MEDICINE`], Combat [`WEAPON`].
pub const ENGINEERING: Rgba = (244, 206, 116, 255);
pub const CONSTRUCTION: Rgba = (180, 200, 120, 255);
pub const FARMING: Rgba = (158, 226, 118, 255);
/// Air to breathe and what carries it.
pub const AIR: Rgba = (128, 220, 246, 255);
/// Hotter than is good for anyone, and colder.
pub const HOT: Rgba = (255, 132, 62, 255);
pub const COLD: Rgba = (152, 174, 255, 255);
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
pub const CAUTION: Rgba = (98, 82, 14, 255);
/// The same under the mouse.
pub const CAUTION_HOVER: Rgba = (124, 104, 24, 255);
/// The line round it.
pub const CAUTION_EDGE: Rgba = WARN;

// Consoles ([`super::console`]): light on dark glass.

/// The glass of a pane, and of a button.
pub const GLASS: Rgba = (6, 18, 32, 214);
pub const GLASS_LIT: Rgba = (14, 46, 74, 220);
/// Lines, bars and quiet words.
pub const HOLO: Rgba = (72, 182, 255, 255);
/// What is read: figures and titles.
pub const HOLO_BRIGHT: Rgba = (206, 238, 255, 255);
/// What a figure is of.
pub const HOLO_DIM: Rgba = (122, 172, 208, 255);
/// What can't be used now.
pub const HOLO_OFF: Rgba = (88, 116, 140, 255);
/// What is on, moves, or is the thing to do.
pub const HEAT: Rgba = (255, 138, 42, 255);
pub const HEAT_BRIGHT: Rgba = (255, 206, 150, 255);
pub const HEAT_GLASS: Rgba = (74, 34, 10, 224);
/// What holds the ship back.
pub const LOCK: Rgba = (255, 52, 78, 255);
pub const LOCK_BRIGHT: Rgba = (255, 176, 182, 255);
pub const LOCK_GLASS: Rgba = (24, 2, 10, 240);

/// Text sizes, in hundredths of a pixel. A window's title.
pub const TITLE: u32 = 1700;
/// Most text.
pub const BODY: u32 = 1600;
/// Notes under it.
pub const SMALL: u32 = 1400;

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
