//! Graphics renderer integration test target.
//!
//! Pulls in the test modules that live under `tests/integration/render/`, gated
//! behind the `graphics` feature so `cargo test` (default) stays headless.

#[cfg(feature = "graphics")]
mod viewport_test;

#[cfg(feature = "graphics")]
mod snapshot_test;

#[cfg(feature = "graphics")]
mod tilemap_renderer_test;

#[cfg(feature = "graphics")]
mod sprite_renderer_test;

#[cfg(feature = "graphics")]
mod camera_test;

#[cfg(feature = "graphics")]
mod framebuffer_test;

#[cfg(feature = "graphics")]
mod ui_draw_test;
