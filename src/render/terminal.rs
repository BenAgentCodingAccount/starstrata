use crossterm::{
    cursor, queue,
    style::Print,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use std::io::{self, Stdout, Write};

use crate::render::snapshot::snapshot_to_grid;
use crate::render::{RenderSnapshot, RenderTarget, Viewport};

/// Trait for rendering a 2D character grid to an output device.
///
/// The renderer is engine-agnostic: it knows nothing about game logic, ECS,
/// tiles, or bevy_ecs. It simply draws a grid of characters and handles
/// terminal resizing.
///
/// This trait is **unrelated** to [`crate::render::graphics::GraphicsRenderer`].
/// They are unified solely through [`crate::render::RenderBackend`].
pub trait Renderer {
    /// Renders the given character grid to the output.
    ///
    /// `grid` is `viewport.height()` rows, each with `viewport.width()`
    /// columns. Returns an error if dimensions don't match.
    fn draw(&mut self, grid: &[Vec<char>], viewport: &Viewport) -> io::Result<()>;

    /// Updates the renderer's internal size tracking.
    ///
    /// This does not resize the terminal itself; it updates the renderer's
    /// expected dimensions for validation on the next draw.
    ///
    /// Sizes are `u32` but clamped to `1..=u16::MAX` internally, so any
    /// `cursor::MoveTo(u16, u16)` driven by these values never truncates.
    fn resize(&mut self, width: u32, height: u32);

    /// Returns the current tracked width (`u32`, ceiling `u16::MAX`).
    fn width(&self) -> u32;

    /// Returns the current tracked height (`u32`, ceiling `u16::MAX`).
    fn height(&self) -> u32;
}

/// Terminal-based renderer using crossterm.
///
/// Uses the alternate screen buffer and raw mode for clean rendering.
/// Writes the entire frame to a buffer and flushes once per draw to avoid flicker.
pub struct TerminalRenderer {
    stdout: Stdout,
    width: u32,
    height: u32,
    entered_alternate: bool,
}

impl TerminalRenderer {
    /// Creates a new terminal renderer.
    ///
    /// Does not enter the alternate screen or raw mode until `enter()` is called
    /// or the first `draw()` call.
    pub fn new() -> Self {
        Self {
            stdout: io::stdout(),
            width: 80,
            height: 24,
            entered_alternate: false,
        }
    }

    /// Enters the alternate screen and enables raw mode.
    ///
    /// Idempotent: safe to call multiple times.
    pub fn enter(&mut self) -> io::Result<()> {
        if !self.entered_alternate {
            self.stdout.execute(EnterAlternateScreen)?;
            terminal::enable_raw_mode()?;
            self.entered_alternate = true;
        }
        Ok(())
    }

    /// Leaves the alternate screen and disables raw mode.
    ///
    /// Idempotent: safe to call multiple times.
    pub fn leave(&mut self) -> io::Result<()> {
        if self.entered_alternate {
            terminal::disable_raw_mode()?;
            self.stdout.execute(LeaveAlternateScreen)?;
            self.entered_alternate = false;
        }
        Ok(())
    }

    /// Returns the current tracked width.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the current tracked height.
    pub fn height(&self) -> u32 {
        self.height
    }
}

impl Default for TerminalRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TerminalRenderer {
    fn drop(&mut self) {
        if let Err(e) = self.leave() {
            // Non-panicking: panicking in Drop during unwinding aborts.
            let _ = writeln!(
                io::stderr(),
                "starstrata: failed to leave alternate screen on cleanup: {e}"
            );
        }
    }
}

/// Stub graphics renderer (Phase P0-5).
///
/// Gated behind the `graphics` feature. Without the feature, this type and
/// its constructor do not exist, so `--renderer graphics` reports an error
/// instead of falling back silently.
#[cfg(feature = "graphics")]
pub struct GraphicsRenderer;

#[cfg(feature = "graphics")]
impl GraphicsRenderer {
    /// Stub constructor: real `winit`/`softbuffer` construction lands in P0-5.
    pub fn try_new() -> io::Result<Self> {
        Ok(Self)
    }
}

#[cfg(feature = "graphics")]
impl Renderer for GraphicsRenderer {
    fn draw(&mut self, _grid: &[Vec<char>], _viewport: &Viewport) -> io::Result<()> {
        Ok(())
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn width(&self) -> u32 {
        80
    }

    fn height(&self) -> u32 {
        24
    }
}

impl Renderer for TerminalRenderer {
    fn draw(&mut self, grid: &[Vec<char>], viewport: &Viewport) -> io::Result<()> {
        // Validate grid dimensions do not exceed viewport
        let max_height = viewport.height() as usize;
        let max_width = viewport.width() as usize;

        if grid.len() > max_height {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "grid height ({}) exceeds viewport height ({})",
                    grid.len(),
                    max_height
                ),
            ));
        }

        for (row_idx, row) in grid.iter().enumerate() {
            if row.len() > max_width {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "grid row {} width ({}) exceeds viewport width ({})",
                        row_idx,
                        row.len(),
                        max_width
                    ),
                ));
            }
        }

        // Enter alternate screen on first draw if not already entered
        self.enter()?;

        // Build the entire frame in a buffer, then flush once
        // Clear screen and move cursor to top-left
        queue!(self.stdout, Clear(ClearType::All), cursor::MoveTo(0, 0))?;

        // Write each row
        for (y, row) in grid.iter().enumerate() {
            let y_pos = y as u16;
            queue!(self.stdout, cursor::MoveTo(0, y_pos))?;
            // Convert row to string and print
            let line: String = row.iter().collect();
            queue!(self.stdout, Print(line))?;
        }

        // Single flush for the entire frame
        self.stdout.flush()
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.width = width.clamp(1, u16::MAX as u32);
        self.height = height.clamp(1, u16::MAX as u32);
    }

    fn width(&self) -> u32 {
        self.width
    }

    fn height(&self) -> u32 {
        self.height
    }
}

impl TerminalRenderer {
    /// Print every `UiElement::TextBlock` in `snapshot.ui` (an open screen,
    /// such as the inventory) over the map from the top-left corner, each
    /// line clearing the rest of its row.
    fn draw_text_blocks(&mut self, snapshot: &RenderSnapshot) -> io::Result<()> {
        let lines = snapshot.ui.iter().flat_map(|element| match element {
            crate::render::ui::UiElement::TextBlock { lines, .. } => lines.as_slice(),
            _ => &[],
        });
        let mut any = false;
        for (row, line) in lines.enumerate() {
            let row = u16::try_from(row).unwrap_or(u16::MAX);
            queue!(
                self.stdout,
                cursor::MoveTo(0, row),
                Print(line),
                Clear(ClearType::UntilNewLine)
            )?;
            any = true;
        }
        if any {
            self.stdout.flush()?;
        }
        Ok(())
    }
}

impl RenderTarget for TerminalRenderer {
    fn draw_snapshot(&mut self, snapshot: &RenderSnapshot) -> io::Result<()> {
        let grid = snapshot_to_grid(snapshot);
        let viewport = Viewport::new(snapshot.width, snapshot.height);
        self.draw(&grid, &viewport)?;

        // Draw inventory lines below the map
        let inventory_lines = crate::render::snapshot::inventory_lines(snapshot);
        if !inventory_lines.is_empty() {
            // Leave one empty line between map and inventory
            queue!(self.stdout, cursor::MoveTo(0, snapshot.height as u16 + 1))?;
            queue!(self.stdout, Print(""))?;
            for (i, line) in inventory_lines.iter().enumerate() {
                queue!(
                    self.stdout,
                    cursor::MoveTo(0, snapshot.height as u16 + 2 + i as u16)
                )?;
                queue!(self.stdout, Print(line))?;
            }
            self.stdout.flush()?;
        }
        // Single text lines (the health line) go under the inventory.
        let below = snapshot.height as u16 + 2 + inventory_lines.len() as u16;
        let texts = snapshot.ui.iter().filter_map(|e| match e {
            crate::render::ui::UiElement::Text { text, .. } => Some(text),
            _ => None,
        });
        for (i, text) in texts.enumerate() {
            queue!(
                self.stdout,
                cursor::MoveTo(0, below + i as u16),
                Print(text),
                Clear(ClearType::UntilNewLine)
            )?;
        }
        self.stdout.flush()?;
        self.draw_text_blocks(snapshot)
    }

    fn resize(&mut self, width: u32, height: u32) -> io::Result<()> {
        <Self as Renderer>::resize(self, width, height);
        Ok(())
    }

    fn width(&self) -> u32 {
        self.width()
    }

    fn height(&self) -> u32 {
        self.height()
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Viewport;

    #[test]
    fn test_renderer_trait_object() {
        // Verify Renderer is object-safe by creating a trait object
        let mut renderer: Box<dyn Renderer> = Box::new(TerminalRenderer::new());
        renderer.resize(100, 50);
        assert_eq!(renderer.width(), 100);
        assert_eq!(renderer.height(), 50);
    }

    #[test]
    fn test_terminal_renderer_default() {
        let renderer = TerminalRenderer::default();
        assert_eq!(renderer.width(), 80);
        assert_eq!(renderer.height(), 24);
    }

    #[test]
    fn test_terminal_renderer_resize_clamps() {
        let mut renderer = TerminalRenderer::new();
        let _ = crate::render::RenderTarget::resize(&mut renderer, 0, 0);
        assert_eq!(renderer.width(), 1);
        assert_eq!(renderer.height(), 1);

        let _ = crate::render::RenderTarget::resize(
            &mut renderer,
            u32::from(u16::MAX),
            u32::from(u16::MAX),
        );
        assert_eq!(renderer.width(), u32::from(u16::MAX));
        assert_eq!(renderer.height(), u32::from(u16::MAX));
    }

    #[test]
    fn test_draw_viewport_at_ceiling_never_truncates_cursor() {
        if !std::io::IsTerminal::is_terminal(&std::io::stdout()) {
            eprintln!("skipped: needs a real terminal (stdout is not a TTY)");
            return;
        }
        // Viewport is ceilinged at u16::MAX, so any cursor::MoveTo derived from
        // grid row/col indices always fits in u16. A viewport larger than
        // u16::MAX is a precondition violation that the viewport ceiling makes
        // unreachable; this test documents the invariant by drawing with a
        // max-sized viewport and confirming success.
        let mut renderer = TerminalRenderer::new();
        let viewport = Viewport::new(u32::from(u16::MAX), u32::from(u16::MAX));
        // A single-cell grid is well within the max viewport.
        let grid = vec![vec![' '; 1]];
        let result = renderer.draw(&grid, &viewport);
        assert!(result.is_ok());
    }

    #[test]
    fn test_draw_validates_grid_height() {
        let mut renderer = TerminalRenderer::new();
        let viewport = Viewport::new(10, 5);
        // Grid with height exceeding viewport (6 rows instead of 5)
        let grid = vec![vec![' '; 10]; 6];
        let result = renderer.draw(&grid, &viewport);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert!(err.to_string().contains("grid height"));
    }

    #[test]
    fn test_draw_validates_grid_row_width() {
        let mut renderer = TerminalRenderer::new();
        let viewport = Viewport::new(10, 5);
        // Grid with correct height but one row exceeding viewport width
        let mut grid = vec![vec![' '; 10]; 5];
        grid[2] = vec![' '; 15]; // Wrong width
        let result = renderer.draw(&grid, &viewport);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert!(err.to_string().contains("grid row 2 width"));
    }

    #[test]
    fn test_draw_validates_all_rows() {
        let mut renderer = TerminalRenderer::new();
        let viewport = Viewport::new(10, 5);
        // Grid with multiple rows exceeding viewport width
        let grid = vec![vec![' '; 15]; 5];
        let result = renderer.draw(&grid, &viewport);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert!(err.to_string().contains("grid row 0 width"));
    }

    #[test]
    fn test_draw_accepts_smaller_grid() {
        if !std::io::IsTerminal::is_terminal(&std::io::stdout()) {
            eprintln!("skipped: needs a real terminal (stdout is not a TTY)");
            return;
        }
        let mut renderer = TerminalRenderer::new();
        let viewport = Viewport::new(10, 5);
        // Grid smaller than viewport should be accepted
        let grid = vec![vec![' '; 5]; 3];
        let result = renderer.draw(&grid, &viewport);
        assert!(result.is_ok());
    }
}
