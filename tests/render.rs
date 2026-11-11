//! Graphics renderer integration test target.
//!
//! Pulls in the test modules that live under `tests/render/` so cargo
//! discovers and runs them as a single integration-test target, gated behind
//! the `graphics` feature so `cargo test` (default) stays headless.

#[cfg(feature = "graphics")]
#[path = "render/viewport_test.rs"]
mod viewport_test;

#[cfg(feature = "graphics")]
#[path = "render/snapshot_test.rs"]
mod snapshot_test;

#[cfg(feature = "graphics")]
#[path = "render/tilemap_renderer_test.rs"]
mod tilemap_renderer_test;

#[cfg(feature = "graphics")]
#[path = "render/sprite_renderer_test.rs"]
mod sprite_renderer_test;

#[cfg(feature = "graphics")]
#[path = "render/camera_test.rs"]
mod camera_test;

#[cfg(feature = "graphics")]
#[path = "render/framebuffer_test.rs"]
mod framebuffer_test;

#[cfg(feature = "graphics")]
#[path = "render/ui_draw_test.rs"]
mod ui_draw_test;
