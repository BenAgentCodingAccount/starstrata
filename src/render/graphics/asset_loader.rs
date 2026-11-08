// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Asset loader: size-capped PNG and font loading.
//!
//! Gated behind `#[cfg(feature = "graphics")]` because it imports `image`
//! and `fontdue`. Every loader returns `Result<_, AssetSizeError>` and
//! degrades per-asset rather than aborting the process.

use std::fs;
use std::panic;
use std::path::Path;

use image::{ImageReader, Limits};

use crate::render::graphics::limits::*;

/// Load and validate a PNG image, returning decoded RGBA8 bytes.
///
/// Validation steps:
/// 1. `ImageReader::open` the file.
/// 2. `limits(...)` caps the header dimensions the decoder will accept.
/// 3. `into_dimensions` reads the header; oversized dimensions are rejected.
/// 4. The decoded-bytes estimate (`w * h * 4`) is rejected if it exceeds
///    [`MAX_DECODED_BYTES`].
/// 5. `decode` produces the image.
/// 6. The actual decoded `Vec` length is re-validated against
///    [`MAX_DECODED_BYTES`].
pub fn load_png(path: &Path) -> Result<Vec<u8>, AssetSizeError> {
    // Step 1-2: Open the file and set dimension limits on the reader.
    let mut reader =
        ImageReader::open(path).map_err(|_| AssetSizeError::ImageDecodedBytesExceeded {
            actual: 0,
            limit: MAX_DECODED_BYTES,
        })?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    reader.limits(limits);

    // Step 3: Read header dimensions (consumes the reader).
    let (w, h) = reader
        .into_dimensions()
        .map_err(|_| AssetSizeError::ImageDimensionsExceeded {
            actual: 0,
            limit: MAX_IMAGE_DIMENSION as usize,
        })?;

    // Step 4: Explicit dimension rejection (belt and suspenders beyond `limits`).
    if w > MAX_IMAGE_DIMENSION || h > MAX_IMAGE_DIMENSION {
        return Err(AssetSizeError::ImageDimensionsExceeded {
            actual: w.max(h) as usize,
            limit: MAX_IMAGE_DIMENSION as usize,
        });
    }

    // Step 5: Reject decoded-bytes estimate before allocating.
    let estimated = (w as usize) * (h as usize) * 4;
    if estimated > MAX_DECODED_BYTES {
        return Err(AssetSizeError::ImageDecodedBytesExceeded {
            actual: estimated,
            limit: MAX_DECODED_BYTES,
        });
    }

    // Step 6: Re-open the file and decode (into_dimensions consumed the first reader).
    let mut reader =
        ImageReader::open(path).map_err(|_| AssetSizeError::ImageDecodedBytesExceeded {
            actual: 0,
            limit: MAX_DECODED_BYTES,
        })?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    reader.limits(limits);

    let img = reader
        .decode()
        .map_err(|_| AssetSizeError::ImageDecodedBytesExceeded {
            actual: 0,
            limit: MAX_DECODED_BYTES,
        })?;
    let bytes = img.into_rgba8().into_raw();

    // Step 7: Re-validate the actual decoded length after allocation.
    if bytes.len() > MAX_DECODED_BYTES {
        return Err(AssetSizeError::ImageDecodedBytesExceeded {
            actual: bytes.len(),
            limit: MAX_DECODED_BYTES,
        });
    }
    Ok(bytes)
}

/// Load and validate a font file, returning the raw owned font bytes.
///
/// The font is validated by `fontdue::Font::from_bytes` (wrapped in
/// `panic::catch_unwind`) so malformed fonts map to
/// [`AssetSizeError::FontMalformed`]. The returned `Vec<u8>` is owned by the
/// caller since `fontdue::Font` borrows its source data.
pub fn load_font(path: &Path) -> Result<Vec<u8>, AssetSizeError> {
    let metadata = fs::metadata(path).map_err(|_| AssetSizeError::FontFileTooLarge {
        actual: 0,
        limit: MAX_FONT_FILE_BYTES,
    })?;
    if metadata.len() > MAX_FONT_FILE_BYTES as u64 {
        return Err(AssetSizeError::FontFileTooLarge {
            actual: metadata.len() as usize,
            limit: MAX_FONT_FILE_BYTES,
        });
    }
    let data = fs::read(path).map_err(|_| AssetSizeError::FontFileTooLarge {
        actual: 0,
        limit: MAX_FONT_FILE_BYTES,
    })?;

    // Wrap fontdue parsing in catch_unwind so a malformed font that panics
    // inside fontdue is converted to FontMalformed rather than aborting.
    // `data.clone()` because `Font::from_bytes` takes ownership of the data.
    let font_result = panic::catch_unwind(|| {
        fontdue::Font::from_bytes(data.clone(), fontdue::FontSettings::default())
    });
    match font_result {
        Err(_panic) => Err(AssetSizeError::FontMalformed),
        Ok(Err(_font_err)) => Err(AssetSizeError::FontMalformed),
        Ok(Ok(_font)) => Ok(data),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_used_by_loader() {
        // Ensures the limits constants are referenced and meaningful.
        const { assert!(MAX_DECODED_BYTES > 0) };
        const { assert!(MAX_FONT_FILE_BYTES > 0) };
        const { assert!(MAX_IMAGE_DIMENSION > 0) };
    }
}
