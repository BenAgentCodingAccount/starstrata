//! The one look every window shares: colours, text sizes and spacing. A
//! window names what a thing is ([`WINDOW`], [`ACCENT`], [`BODY`]), never a
//! colour or size of its own; the parts built from these are in
//! `widgets.rs`.

/// Red, green, blue, opacity.
pub type Rgba = (u8, u8, u8, u8);

/// Behind a window's contents.
pub const WINDOW: Rgba = (17, 21, 31, 246);
/// The strip along a window's top, with its title.
pub const TITLE_BAR: Rgba = (28, 35, 52, 255);
/// The line round a window.
pub const WINDOW_EDGE: Rgba = (74, 90, 124, 255);
/// Lines round and between what is in it.
pub const EDGE: Rgba = (54, 66, 92, 255);
/// Behind a group of things in a window.
pub const WELL: Rgba = (23, 28, 41, 255);
/// A button, a tab or a row that can be clicked.
pub const SURFACE: Rgba = (35, 43, 62, 255);
/// The same under the mouse.
pub const SURFACE_HOVER: Rgba = (51, 63, 91, 255);
/// The same with nothing to do.
pub const SURFACE_OFF: Rgba = (25, 30, 42, 255);
/// What is on, chosen or open.
pub const ACCENT: Rgba = (45, 98, 184, 255);
/// The same under the mouse.
pub const ACCENT_HOVER: Rgba = (60, 118, 210, 255);
/// The line round it, and marks that should catch the eye.
pub const ACCENT_EDGE: Rgba = (112, 165, 245, 255);
/// Something wrong, or that destroys.
pub const DANGER: Rgba = (150, 46, 44, 255);
/// The same under the mouse.
pub const DANGER_HOVER: Rgba = (182, 62, 56, 255);
/// The line round it.
pub const DANGER_EDGE: Rgba = (235, 118, 104, 255);
/// The empty part of a bar.
pub const TRACK: Rgba = (43, 51, 70, 255);

/// Text to read.
pub const TEXT: Rgba = (236, 240, 250, 255);
/// Text beside it: notes, amounts, keys.
pub const TEXT_DIM: Rgba = (160, 172, 198, 255);
/// Text of what can't be used now.
pub const TEXT_OFF: Rgba = (108, 118, 142, 255);
/// A group's heading.
pub const TEXT_HEADING: Rgba = (134, 178, 244, 255);
/// All is well.
pub const GOOD: Rgba = (96, 204, 134, 255);
/// Take care.
pub const WARN: Rgba = (240, 182, 72, 255);
/// Something is wrong.
pub const BAD: Rgba = (238, 104, 90, 255);

/// Text sizes, in hundredths of a pixel. A window's title.
pub const TITLE: u32 = 1900;
/// Most text.
pub const BODY: u32 = 1600;
/// Notes under it.
pub const SMALL: u32 = 1400;

/// How round a window's corners are, in pixels.
pub const WINDOW_RADIUS: u32 = 8;
/// How round a button's are.
pub const RADIUS: u32 = 5;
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
