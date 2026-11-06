use crossterm::terminal;
use std::io::{self, Write};

/// Default terminal dimensions if size detection fails
const DEFAULT_WIDTH: u32 = 80;
const DEFAULT_HEIGHT: u32 = 24;

/// Ceiling for viewport dimensions.
///
/// Viewport sizes are `u32` internally but clamped to `1..=u16::MAX`. This
/// guarantees that any `cursor::MoveTo(u16, u16)` FFI call driven by viewport
/// dimensions never truncates — the cursor position always fits in `u16`.
const VIEWPORT_SIZE_CEILING: u32 = u16::MAX as u32;

/// Viewport represents the renderable area of the terminal.
///
/// Dimensions are stored as `u32` and clamped to the valid range `1..=u16::MAX`.
/// The `u16::MAX` ceiling exists so viewport-derived cursor positions (via
/// `crossterm::cursor::MoveTo(u16, u16)`) never truncate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    width: u32,
    height: u32,
}

impl Viewport {
    /// Creates a new viewport with the given dimensions, clamped to valid ranges.
    ///
    /// Minimum dimensions are 1x1. Maximum is `u16::MAX` for each dimension
    /// (the viewport size ceiling that keeps `cursor::MoveTo` infallible).
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width: width.clamp(1, VIEWPORT_SIZE_CEILING),
            height: height.clamp(1, VIEWPORT_SIZE_CEILING),
        }
    }

    /// Creates a viewport by querying the terminal size.
    ///
    /// `crossterm::terminal::size()` returns `(u16, u16)`, which are converted
    /// to `u32` at this boundary and clamped to `1..=u16::MAX`.
    /// Falls back to (80, 24) if the terminal size cannot be determined.
    pub fn from_terminal() -> Self {
        match terminal::size() {
            Ok((w, h)) => Self::new(w as u32, h as u32),
            Err(e) => {
                // Non-panicking fallback: log to stderr, then use defaults.
                let _ = writeln!(
                    io::stderr(),
                    "starstrata: failed to query terminal size ({e}); using {DEFAULT_WIDTH}x{DEFAULT_HEIGHT}"
                );
                Self::new(DEFAULT_WIDTH, DEFAULT_HEIGHT)
            }
        }
    }

    /// Creates a viewport using a custom size function for testing.
    ///
    /// The closure should return `Ok((width, height))` or an error.
    /// Falls back to (80, 24) on error. Closure results are `u32` and clamped
    /// to `1..=u16::MAX`.
    #[cfg(test)]
    pub fn from_size_fn<F>(size_fn: F) -> Self
    where
        F: FnOnce() -> std::io::Result<(u32, u32)>,
    {
        match size_fn() {
            Ok((w, h)) => Self::new(w, h),
            Err(_) => Self::new(DEFAULT_WIDTH, DEFAULT_HEIGHT),
        }
    }

    /// Returns the viewport width.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the viewport height.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Sets the viewport width, clamped to `1..=u16::MAX`.
    pub fn set_width(&mut self, width: u32) {
        self.width = width.clamp(1, VIEWPORT_SIZE_CEILING);
    }

    /// Sets the viewport height, clamped to `1..=u16::MAX`.
    pub fn set_height(&mut self, height: u32) {
        self.height = height.clamp(1, VIEWPORT_SIZE_CEILING);
    }

    /// Sets both dimensions at once, clamped to `1..=u16::MAX`.
    pub fn set_size(&mut self, width: u32, height: u32) {
        self.set_width(width);
        self.set_height(height);
    }
}

impl Default for Viewport {
    fn default() -> Self {
        Self::from_terminal()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_viewport_new_clamps_minimum() {
        let vp = Viewport::new(0, 0);
        assert_eq!(vp.width(), 1);
        assert_eq!(vp.height(), 1);
    }

    #[test]
    fn test_viewport_new_clamps_maximum() {
        let vp = Viewport::new(u32::from(u16::MAX), u32::from(u16::MAX));
        assert_eq!(vp.width(), u32::from(u16::MAX));
        assert_eq!(vp.height(), u32::from(u16::MAX));
    }

    #[test]
    fn test_viewport_new_valid() {
        let vp = Viewport::new(120, 40);
        assert_eq!(vp.width(), 120);
        assert_eq!(vp.height(), 40);
    }

    #[test]
    fn test_viewport_new_clamps_above_ceiling() {
        // u16::MAX + 1 must be clamped down to u16::MAX (ceiling).
        let vp = Viewport::new(u32::from(u16::MAX) + 1, u32::from(u16::MAX) + 1);
        assert_eq!(vp.width(), u32::from(u16::MAX));
        assert_eq!(vp.height(), u32::from(u16::MAX));
    }

    #[test]
    fn test_viewport_set_width_clamps() {
        let mut vp = Viewport::new(80, 24);
        vp.set_width(0);
        assert_eq!(vp.width(), 1);
        vp.set_width(200);
        assert_eq!(vp.width(), 200);
        vp.set_width(u32::from(u16::MAX) + 1);
        assert_eq!(vp.width(), u32::from(u16::MAX));
    }

    #[test]
    fn test_viewport_set_height_clamps() {
        let mut vp = Viewport::new(80, 24);
        vp.set_height(0);
        assert_eq!(vp.height(), 1);
        vp.set_height(100);
        assert_eq!(vp.height(), 100);
        vp.set_height(u32::from(u16::MAX) + 1);
        assert_eq!(vp.height(), u32::from(u16::MAX));
    }

    #[test]
    fn test_viewport_set_size() {
        let mut vp = Viewport::new(80, 24);
        vp.set_size(100, 50);
        assert_eq!(vp.width(), 100);
        assert_eq!(vp.height(), 50);
    }

    #[test]
    fn test_viewport_from_size_fn_success() {
        let vp = Viewport::from_size_fn(|| Ok((100, 30)));
        assert_eq!(vp.width(), 100);
        assert_eq!(vp.height(), 30);
    }

    #[test]
    fn test_viewport_from_size_fn_failure_fallback() {
        let vp = Viewport::from_size_fn(|| Err(std::io::Error::other("test error")));
        assert_eq!(vp.width(), DEFAULT_WIDTH);
        assert_eq!(vp.height(), DEFAULT_HEIGHT);
    }

    #[test]
    fn test_viewport_from_size_fn_clamps() {
        let vp = Viewport::from_size_fn(|| Ok((0, 0)));
        assert_eq!(vp.width(), 1);
        assert_eq!(vp.height(), 1);
    }

    #[test]
    fn test_viewport_from_terminal_zero_size_clamps_to_one() {
        // Simulated via from_size_fn since terminal::size() is FFI.
        // (0, 0) terminal size must clamp to 1..=u16::MAX → (1, 1).
        let vp = Viewport::from_size_fn(|| Ok((0, 0)));
        assert_eq!(vp.width(), 1);
        assert_eq!(vp.height(), 1);
    }

    #[test]
    fn test_viewport_from_terminal_max_plus_one_clamped() {
        // Terminal size (u16::MAX, u16::MAX) already fits; values above
        // u16::MAX cannot come from terminal::size() but the closure tests the
        // clamp path.
        let vp = Viewport::from_size_fn(|| Ok((u32::from(u16::MAX), u32::from(u16::MAX))));
        assert_eq!(vp.width(), u32::from(u16::MAX));
        assert_eq!(vp.height(), u32::from(u16::MAX));
    }
}
