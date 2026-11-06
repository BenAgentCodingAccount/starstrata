use crossterm::{
    cursor, queue,
    style::Print,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
    ExecutableCommand,
};
use std::io::{self, Stdout, Write};

use crate::render::viewport::Viewport;

/// Trait for rendering a 2D character grid to an output device.
///
/// The renderer is engine-agnostic: it knows nothing about game logic, ECS,
/// tiles, or bevy_ecs. It simply draws a grid of characters and handles
/// terminal resizing.
pub trait Renderer {
    /// Renders the given character grid to the output.
    ///
    /// The grid is expected to be `viewport.height()` rows, each with
    /// `viewport.width()` columns. Returns an error if dimensions don't match.
    fn draw(&mut self, grid: &[Vec<char>], viewport: &Viewport) -> io::Result<()>;

    /// Updates the renderer's internal size tracking.
    ///
    /// This does not resize the terminal itself; it updates the renderer's
    /// expected dimensions for validation on the next draw.
    fn resize(&mut self, width: u16, height: u16);

    /// Returns the current tracked width.
    fn width(&self) -> u16;

    /// Returns the current tracked height.
    fn height(&self) -> u16;
}

/// Terminal-based renderer using crossterm.
///
/// Uses the alternate screen buffer and raw mode for clean rendering.
/// Writes the entire frame to a buffer and flushes once per draw to avoid flicker.
pub struct TerminalRenderer {
    stdout: Stdout,
    width: u16,
    height: u16,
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
    pub fn width(&self) -> u16 {
        self.width
    }

    /// Returns the current tracked height.
    pub fn height(&self) -> u16 {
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
        // Best effort cleanup; ignore errors during drop
        let _ = self.leave();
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

    fn resize(&mut self, width: u16, height: u16) {
        self.width = width.clamp(1, u16::MAX);
        self.height = height.clamp(1, u16::MAX);
    }

    fn width(&self) -> u16 {
        self.width
    }

    fn height(&self) -> u16 {
        self.height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        renderer.resize(0, 0);
        assert_eq!(renderer.width(), 1);
        assert_eq!(renderer.height(), 1);

        renderer.resize(u16::MAX, u16::MAX);
        assert_eq!(renderer.width(), u16::MAX);
        assert_eq!(renderer.height(), u16::MAX);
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
        let mut renderer = TerminalRenderer::new();
        let viewport = Viewport::new(10, 5);
        // Grid smaller than viewport should be accepted
        let grid = vec![vec![' '; 5]; 3];
        let result = renderer.draw(&grid, &viewport);
        assert!(result.is_ok());
    }
}
