// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Coordinated graphics/terminal resource lifecycle.
//!
//! `GraphicsContext` is a single RAII guard that owns every terminal and
//! graphics resource acquired during startup. Resources are constructed in
//! a fixed order and dropped in true reverse order, so a clean shutdown
//! (Ctrl-C, `q`, or normal exit) always restores the terminal.
//!
//! Phase P0-1: `Window` and `Buffer` are `Box<dyn std::any::Any>` stubs
//! (real `winit::window::Window` / `softbuffer::Buffer` construction lands
//! in the graphics ticket). No new dependencies are introduced here.

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::render::input::RawGuard;
use crate::render::terminal::TerminalRenderer;

/// RAII guard owning all terminal + graphics resources.
///
/// Construction order: raw guard → window → buffer → terminal renderer.
/// Drop order (true reverse): terminal renderer → buffer → window → raw guard.
///
/// Fields are declared in construction order, so Rust's field-drop order
/// yields true reverse destruction. The shared `shutdown` flag lets the
/// signal handler (main.rs) request shutdown; the main loop observes it
/// and breaks, running this `Drop`.
pub struct GraphicsContext {
    shutdown: Arc<AtomicBool>,
    raw_guard: Option<RawGuard>,
    window: Option<Box<dyn std::any::Any>>,
    buffer: Option<Box<dyn std::any::Any>>,
    terminal_renderer: Option<TerminalRenderer>,
}

impl GraphicsContext {
    /// Acquire all resources in construction order, checking `shutdown`
    /// between blocking steps.
    ///
    /// Uses build-then-commit: each resource is built into a local and only
    /// committed to a struct field once all prior resources succeeded. On
    /// `Err`, already-acquired locals are dropped before returning, so no
    /// raw mode / alternate screen leaks.
    pub fn new(shutdown: Arc<AtomicBool>) -> io::Result<Self> {
        if shutdown.load(Ordering::SeqCst) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "shutdown requested before resource acquisition",
            ));
        }

        // 1. Raw guard (fallible: may fail if no terminal is available).
        let raw_guard = Some(RawGuard::new()?);
        if shutdown.load(Ordering::SeqCst) {
            drop(raw_guard);
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "shutdown requested during raw-mode acquisition",
            ));
        }

        // 2. Window stub (real `winit::window::Window` lands in graphics ticket).
        let window: Option<Box<dyn std::any::Any>> = None;
        if shutdown.load(Ordering::SeqCst) {
            drop(raw_guard);
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "shutdown requested during window acquisition",
            ));
        }

        // 3. Buffer stub (real `softbuffer::Buffer` lands in graphics ticket).
        let buffer: Option<Box<dyn std::any::Any>> = None;

        // 4. Terminal renderer (infallible construction).
        let terminal_renderer = Some(TerminalRenderer::new());

        Ok(Self {
            shutdown,
            raw_guard,
            window,
            buffer,
            terminal_renderer,
        })
    }

    /// Mutable access to the terminal renderer for frame presentation.
    pub fn renderer(&mut self) -> &mut TerminalRenderer {
        self.terminal_renderer
            .as_mut()
            .expect("terminal renderer is always present after successful construction")
    }

    /// Returns `true` if the shared shutdown flag is set.
    pub fn is_shutdown(&self) -> bool {
        self.shutdown.load(Ordering::SeqCst)
    }
}

impl Drop for GraphicsContext {
    fn drop(&mut self) {
        // True reverse construction order: terminal renderer → buffer → window → raw guard.
        // Each field is `take()`n so its own `Drop` (if any) runs exactly once here.
        if let Some(mut renderer) = self.terminal_renderer.take() {
            if let Err(e) = renderer.leave() {
                let _ = writeln!(
                    io::stderr(),
                    "starstrata: failed to leave alternate screen on cleanup: {e}"
                );
            }
        }
        if let Some(_buf) = self.buffer.take() {
            // stub: no resources to release yet
        }
        if let Some(_win) = self.window.take() {
            // stub: no resources to release yet
        }
        if let Some(_guard) = self.raw_guard.take() {
            // `RawGuard::Drop` runs as `_guard` goes out of scope, disabling raw mode.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn construction_and_drop_runs_cleanly() {
        if !std::io::IsTerminal::is_terminal(&std::io::stdout()) {
            eprintln!("skipped: needs a real terminal (stdout is not a TTY)");
            return;
        }
        let shutdown = Arc::new(AtomicBool::new(false));
        let ctx = GraphicsContext::new(shutdown).expect("context construction");
        assert!(!ctx.is_shutdown());
        // Drop runs here; reverse-order cleanup must not panic.
        drop(ctx);
    }

    #[test]
    fn is_shutdown_tracks_shared_flag() {
        if !std::io::IsTerminal::is_terminal(&std::io::stdout()) {
            eprintln!("skipped: needs a real terminal (stdout is not a TTY)");
            return;
        }
        let shutdown = Arc::new(AtomicBool::new(false));
        let ctx = GraphicsContext::new(Arc::clone(&shutdown)).expect("construction");
        assert!(!ctx.is_shutdown());
        shutdown.store(true, Ordering::SeqCst);
        assert!(ctx.is_shutdown());
    }

    #[test]
    fn construction_respects_pre_set_shutdown() {
        let shutdown = Arc::new(AtomicBool::new(true));
        let result = GraphicsContext::new(shutdown);
        assert!(
            result.is_err(),
            "new() must fail when shutdown is already set"
        );
    }
}
