use crossterm::terminal;

/// Default terminal dimensions if size detection fails
const DEFAULT_WIDTH: u16 = 80;
const DEFAULT_HEIGHT: u16 = 24;

/// Viewport represents the renderable area of the terminal.
///
/// Dimensions are clamped to valid ranges and default to the terminal's
/// reported size (or a fallback if detection fails).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    width: u16,
    height: u16,
}

impl Viewport {
    /// Creates a new viewport with the given dimensions, clamped to valid ranges.
    ///
    /// Minimum dimensions are 1x1. Maximum is u16::MAX for each dimension.
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width: width.clamp(1, u16::MAX),
            height: height.clamp(1, u16::MAX),
        }
    }

    /// Creates a viewport by querying the terminal size.
    ///
    /// Falls back to (80, 24) if the terminal size cannot be determined.
    pub fn from_terminal() -> Self {
        match terminal::size() {
            Ok((w, h)) => Self::new(w, h),
            Err(_) => Self::new(DEFAULT_WIDTH, DEFAULT_HEIGHT),
        }
    }

    /// Creates a viewport using a custom size function for testing.
    ///
    /// The closure should return `Ok((width, height))` or an error.
    /// Falls back to (80, 24) on error.
    #[cfg(test)]
    pub fn from_size_fn<F>(size_fn: F) -> Self
    where
        F: FnOnce() -> std::io::Result<(u16, u16)>,
    {
        match size_fn() {
            Ok((w, h)) => Self::new(w, h),
            Err(_) => Self::new(DEFAULT_WIDTH, DEFAULT_HEIGHT),
        }
    }

    /// Returns the viewport width.
    pub fn width(&self) -> u16 {
        self.width
    }

    /// Returns the viewport height.
    pub fn height(&self) -> u16 {
        self.height
    }

    /// Sets the viewport width, clamped to valid range.
    pub fn set_width(&mut self, width: u16) {
        self.width = width.clamp(1, u16::MAX);
    }

    /// Sets the viewport height, clamped to valid range.
    pub fn set_height(&mut self, height: u16) {
        self.height = height.clamp(1, u16::MAX);
    }

    /// Sets both dimensions at once, clamped to valid ranges.
    pub fn set_size(&mut self, width: u16, height: u16) {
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
        let vp = Viewport::new(u16::MAX, u16::MAX);
        assert_eq!(vp.width(), u16::MAX);
        assert_eq!(vp.height(), u16::MAX);
    }

    #[test]
    fn test_viewport_new_valid() {
        let vp = Viewport::new(120, 40);
        assert_eq!(vp.width(), 120);
        assert_eq!(vp.height(), 40);
    }

    #[test]
    fn test_viewport_set_width_clamps() {
        let mut vp = Viewport::new(80, 24);
        vp.set_width(0);
        assert_eq!(vp.width(), 1);
        vp.set_width(200);
        assert_eq!(vp.width(), 200);
    }

    #[test]
    fn test_viewport_set_height_clamps() {
        let mut vp = Viewport::new(80, 24);
        vp.set_height(0);
        assert_eq!(vp.height(), 1);
        vp.set_height(100);
        assert_eq!(vp.height(), 100);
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
}
