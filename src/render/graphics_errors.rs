// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! GraphicsError: typed errors for render/init paths, never swallowed.
//!
//! This enum is the canonical error type for the graphics backend
//! (winit/softbuffer/fontdue/image) and for terminal/Drop-related
//! paths. Every variant carries a plain-language `user_message()`, an optional
//! `source()` chain, `is_fatal()` classification, and optional `asset_path()`
//! / `retry_count()` metadata.
//!
//! # Feature gating
//!
//! The graphics crates (winit, softbuffer, fontdue, image) are not
//! yet in Cargo.toml (that is P1-2). To keep `cargo build` passing without the
//! `graphics` feature, source types are represented by `#[cfg]`-gated type
//! aliases that resolve to a constructible placeholder when the feature is
//! off. The real `From` conversions are gated behind
//! `#[cfg(feature = "graphics")]` and land with the graphics dependencies.

use std::fmt;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Source-type aliases: real types when `graphics` is on, a constructible
// placeholder otherwise.
// ---------------------------------------------------------------------------

/// Placeholder error used when the `graphics` feature is off. It is
/// constructible (unlike `Infallible`) so enum variants and tests compile.
/// `pub` because it is exposed in the public `GraphicsError` interface when
/// the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaceholderError;

#[cfg(not(feature = "graphics"))]
impl fmt::Display for PlaceholderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("placeholder error")
    }
}

#[cfg(not(feature = "graphics"))]
impl std::error::Error for PlaceholderError {}

#[cfg(feature = "graphics")]
pub(crate) type WinitOsError = winit::error::OsError;
#[cfg(not(feature = "graphics"))]
pub(crate) type WinitOsError = PlaceholderError;

#[cfg(feature = "graphics")]
pub(crate) type SoftbufferError = softbuffer::SoftBufferError;
#[cfg(not(feature = "graphics"))]
pub(crate) type SoftbufferError = PlaceholderError;

#[cfg(feature = "graphics")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontError(pub &'static str);
#[cfg(feature = "graphics")]
impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
#[cfg(feature = "graphics")]
impl std::error::Error for FontError {}
#[cfg(not(feature = "graphics"))]
pub(crate) type FontError = PlaceholderError;

#[cfg(feature = "graphics")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TinySkiaError(pub &'static str);
#[cfg(feature = "graphics")]
impl fmt::Display for TinySkiaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
#[cfg(feature = "graphics")]
impl std::error::Error for TinySkiaError {}
#[cfg(not(feature = "graphics"))]
pub(crate) type TinySkiaError = PlaceholderError;

#[cfg(feature = "graphics")]
pub(crate) type ImageError = image::ImageError;
#[cfg(not(feature = "graphics"))]
pub(crate) type ImageError = PlaceholderError;

// crossterm errors in this codebase surface as `io::Error` (crossterm
// functions return `io::Result`), so there is no standalone `crossterm::
// ErrorKind` type to convert from. Terminal/Drop-related crossterm failures
// are already logged to stderr in the Drop implementations (P0-1).

// ---------------------------------------------------------------------------
// GraphicsError
// ---------------------------------------------------------------------------

/// Typed error for render/init paths.
///
/// Fatal variants (`NoDisplay`, `WindowCreation`, `BufferCreation`, `SizeZero`)
/// abort startup; non-fatal variants (`PresentFailed`, `FontLoad`,
/// `RasterizationFailed`, `AssetLoad`, `InvalidFormat`) may be retried or
/// degraded gracefully but must never be silently swallowed.
#[derive(Debug)]
pub enum GraphicsError {
    /// No display device is available. Fatal.
    NoDisplay,
    /// Failed to create the graphics window. Fatal.
    WindowCreation { source: WinitOsError },
    /// Failed to create the graphics buffer. Fatal.
    BufferCreation { source: SoftbufferError },
    /// Failed to present a frame. Non-fatal; caller may retry.
    PresentFailed {
        source: SoftbufferError,
        attempt: u32,
    },
    /// Failed to load a font file. Non-fatal.
    FontLoad { path: PathBuf, source: FontError },
    /// Failed to rasterize a glyph. Non-fatal.
    RasterizationFailed { source: TinySkiaError },
    /// Failed to load an image asset. Non-fatal.
    AssetLoad { path: PathBuf, source: ImageError },
    /// A viewport dimension was zero. Fatal.
    SizeZero { dimension: &'static str },
    /// A pixel/asset format was not recognized. Non-fatal.
    InvalidFormat { format: &'static str },
    /// The GPU renderer failed at `stage` (no adapter, device, surface or
    /// frame). The caller falls back to the CPU renderer or skips the frame.
    Gpu {
        stage: &'static str,
        message: String,
    },
}

impl GraphicsError {
    /// Plain-language, user-facing message for this error.
    pub fn user_message(&self) -> String {
        match self {
            GraphicsError::NoDisplay => {
                "No display device is available. Graphics rendering cannot start.".to_string()
            }
            GraphicsError::WindowCreation { source } => {
                format!("Failed to create graphics window: {source}")
            }
            GraphicsError::BufferCreation { source } => {
                format!("Failed to create graphics buffer: {source}")
            }
            GraphicsError::PresentFailed { source, attempt } => {
                format!("Failed to present frame (attempt {attempt}): {source}")
            }
            GraphicsError::FontLoad { path, source } => {
                format!("Failed to load font {:?}: {source}", path)
            }
            GraphicsError::RasterizationFailed { source } => {
                format!("Failed to rasterize glyph: {source}")
            }
            GraphicsError::AssetLoad { path, source } => {
                format!("Failed to load asset {:?}: {source}", path)
            }
            GraphicsError::SizeZero { dimension } => {
                format!("{dimension} is zero; cannot render")
            }
            GraphicsError::InvalidFormat { format } => {
                format!("Invalid format: {format}")
            }
            GraphicsError::Gpu { stage, message } => {
                format!("GPU renderer failed ({stage}): {message}")
            }
        }
    }

    /// `true` for fatal variants that abort startup; `false` otherwise.
    pub fn is_fatal(&self) -> bool {
        matches!(
            self,
            GraphicsError::NoDisplay
                | GraphicsError::WindowCreation { .. }
                | GraphicsError::BufferCreation { .. }
                | GraphicsError::SizeZero { .. }
        )
    }

    /// Returns the asset path for `FontLoad` and `AssetLoad`, `None` otherwise.
    pub fn asset_path(&self) -> Option<&Path> {
        match self {
            GraphicsError::FontLoad { path, .. } => Some(path),
            GraphicsError::AssetLoad { path, .. } => Some(path),
            _ => None,
        }
    }

    /// Returns the presentation attempt number for `PresentFailed`, `None` otherwise.
    pub fn retry_count(&self) -> Option<u32> {
        match self {
            GraphicsError::PresentFailed { attempt, .. } => Some(*attempt),
            _ => None,
        }
    }
}

impl fmt::Display for GraphicsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.user_message())
    }
}

impl std::error::Error for GraphicsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            GraphicsError::WindowCreation { source } => Some(source),
            GraphicsError::BufferCreation { source } => Some(source),
            GraphicsError::PresentFailed { source, .. } => Some(source),
            GraphicsError::FontLoad { source, .. } => Some(source),
            GraphicsError::RasterizationFailed { source } => Some(source),
            GraphicsError::AssetLoad { source, .. } => Some(source),
            GraphicsError::NoDisplay
            | GraphicsError::SizeZero { .. }
            | GraphicsError::InvalidFormat { .. }
            | GraphicsError::Gpu { .. } => None,
        }
    }
}

// ---------------------------------------------------------------------------
// From conversions (gated behind `graphics` where the source type only exists)
// ---------------------------------------------------------------------------

#[cfg(feature = "graphics")]
impl From<softbuffer::SoftBufferError> for GraphicsError {
    fn from(source: softbuffer::SoftBufferError) -> Self {
        GraphicsError::BufferCreation { source }
    }
}

#[cfg(feature = "graphics")]
impl From<winit::error::OsError> for GraphicsError {
    fn from(source: winit::error::OsError) -> Self {
        GraphicsError::WindowCreation { source }
    }
}

#[cfg(feature = "graphics")]
impl From<image::ImageError> for GraphicsError {
    fn from(source: image::ImageError) -> Self {
        GraphicsError::AssetLoad {
            path: PathBuf::new(),
            source,
        }
    }
}

#[cfg(feature = "graphics")]
impl From<&'static str> for GraphicsError {
    fn from(source: &'static str) -> Self {
        GraphicsError::FontLoad {
            path: PathBuf::new(),
            source: FontError(source),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    /// Construct a placeholder source value. Only available without the
    /// `graphics` feature, since real graphics error types are not
    /// generally constructible in unit tests.
    #[cfg(not(feature = "graphics"))]
    fn placeholder() -> PlaceholderError {
        PlaceholderError
    }

    // --- Tests that compile with or without the `graphics` feature ---

    #[test]
    fn user_message_non_empty_no_source_variants() {
        for err in [
            GraphicsError::NoDisplay,
            GraphicsError::SizeZero { dimension: "width" },
            GraphicsError::InvalidFormat { format: "bgr8" },
        ] {
            let msg = err.user_message();
            assert!(!msg.is_empty(), "user_message() must be non-empty");
        }
    }

    #[test]
    fn display_equals_user_message() {
        let err = GraphicsError::SizeZero {
            dimension: "height",
        };
        assert_eq!(err.to_string(), err.user_message());
        let err = GraphicsError::NoDisplay;
        assert_eq!(err.to_string(), err.user_message());
    }

    #[test]
    fn source_none_for_no_source_variants() {
        assert!(GraphicsError::NoDisplay.source().is_none());
        assert!(GraphicsError::SizeZero { dimension: "width" }
            .source()
            .is_none());
        assert!(GraphicsError::InvalidFormat { format: "rgb8" }
            .source()
            .is_none());
    }

    #[test]
    fn is_fatal_no_source_variants() {
        assert!(GraphicsError::NoDisplay.is_fatal());
        assert!(GraphicsError::SizeZero { dimension: "width" }.is_fatal());
        assert!(!GraphicsError::InvalidFormat { format: "rgb8" }.is_fatal());
    }

    #[test]
    fn asset_path_and_retry_count_none_variants() {
        assert_eq!(GraphicsError::NoDisplay.asset_path(), None);
        assert_eq!(GraphicsError::NoDisplay.retry_count(), None);
        assert_eq!(
            GraphicsError::SizeZero { dimension: "width" }.asset_path(),
            None
        );
        assert_eq!(
            GraphicsError::SizeZero { dimension: "width" }.retry_count(),
            None
        );
    }

    // --- Tests requiring constructible source types (graphics off only) ---

    #[cfg(not(feature = "graphics"))]
    #[test]
    fn user_message_non_empty_per_variant() {
        let cases: Vec<GraphicsError> = vec![
            GraphicsError::NoDisplay,
            GraphicsError::WindowCreation {
                source: placeholder(),
            },
            GraphicsError::BufferCreation {
                source: placeholder(),
            },
            GraphicsError::PresentFailed {
                source: placeholder(),
                attempt: 3,
            },
            GraphicsError::FontLoad {
                path: PathBuf::from("fonts/foo.ttf"),
                source: placeholder(),
            },
            GraphicsError::RasterizationFailed {
                source: placeholder(),
            },
            GraphicsError::AssetLoad {
                path: PathBuf::from("assets/foo.png"),
                source: placeholder(),
            },
            GraphicsError::SizeZero { dimension: "width" },
            GraphicsError::InvalidFormat { format: "bgr8" },
        ];
        for err in cases {
            let msg = err.user_message();
            assert!(
                !msg.is_empty(),
                "user_message() must be non-empty for {:?}",
                err
            );
        }
    }

    #[cfg(not(feature = "graphics"))]
    #[test]
    fn source_some_or_none_per_variant() {
        // Variants with a source field must return Some.
        let has_source = |err: &GraphicsError| err.source().is_some();
        assert!(has_source(&GraphicsError::WindowCreation {
            source: placeholder(),
        }));
        assert!(has_source(&GraphicsError::BufferCreation {
            source: placeholder(),
        }));
        assert!(has_source(&GraphicsError::PresentFailed {
            source: placeholder(),
            attempt: 1,
        }));
        assert!(has_source(&GraphicsError::FontLoad {
            path: PathBuf::new(),
            source: placeholder(),
        }));
        assert!(has_source(&GraphicsError::RasterizationFailed {
            source: placeholder(),
        }));
        assert!(has_source(&GraphicsError::AssetLoad {
            path: PathBuf::new(),
            source: placeholder(),
        }));
    }

    #[cfg(not(feature = "graphics"))]
    #[test]
    fn is_fatal_classification() {
        assert!(GraphicsError::NoDisplay.is_fatal());
        assert!(GraphicsError::WindowCreation {
            source: placeholder(),
        }
        .is_fatal());
        assert!(GraphicsError::BufferCreation {
            source: placeholder(),
        }
        .is_fatal());
        assert!(GraphicsError::SizeZero { dimension: "width" }.is_fatal());

        assert!(!GraphicsError::PresentFailed {
            source: placeholder(),
            attempt: 1,
        }
        .is_fatal());
        assert!(!GraphicsError::FontLoad {
            path: PathBuf::new(),
            source: placeholder(),
        }
        .is_fatal());
        assert!(!GraphicsError::RasterizationFailed {
            source: placeholder(),
        }
        .is_fatal());
        assert!(!GraphicsError::AssetLoad {
            path: PathBuf::new(),
            source: placeholder(),
        }
        .is_fatal());
        assert!(!GraphicsError::InvalidFormat { format: "rgb8" }.is_fatal());
    }

    #[cfg(not(feature = "graphics"))]
    #[test]
    fn asset_path_and_retry_count() {
        let font_path = PathBuf::from("fonts/foo.ttf");
        let err = GraphicsError::FontLoad {
            path: font_path.clone(),
            source: placeholder(),
        };
        assert_eq!(err.asset_path().unwrap(), font_path.as_path());
        assert_eq!(err.retry_count(), None);

        let asset_path = PathBuf::from("assets/foo.png");
        let err = GraphicsError::AssetLoad {
            path: asset_path.clone(),
            source: placeholder(),
        };
        assert_eq!(err.asset_path().unwrap(), asset_path.as_path());
        assert_eq!(err.retry_count(), None);

        let err = GraphicsError::PresentFailed {
            source: placeholder(),
            attempt: 7,
        };
        assert_eq!(err.asset_path(), None);
        assert_eq!(err.retry_count(), Some(7));
    }
}
