// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Asset loader: size-capped PNG and font loading.
//!
//! Gated behind `#[cfg(feature = "graphics")]` because it imports `image`
//! and `fontdue`. Every loader returns `Result<_, AssetSizeError>` and
//! degrades per-asset rather than aborting the process.

use std::fs;
use std::io::Cursor;
use std::panic;
use std::path::Path;

use image::{ImageFormat, ImageReader, Limits};

use crate::render::graphics::limits::*;

/// A decoded picture: its width, height and RGBA8 bytes.
pub type Decoded = (u32, u32, Vec<u8>);

/// Load and validate a PNG image. The file is read once.
///
/// Its header is checked before anything is decoded: neither side may pass
/// [`MAX_IMAGE_DIMENSION`], nor `w * h * 4` [`MAX_DECODED_BYTES`].
pub fn load_png(path: &Path) -> Result<Decoded, AssetSizeError> {
    let unreadable = AssetSizeError::ImageDecodedBytesExceeded {
        actual: 0,
        limit: MAX_DECODED_BYTES,
    };
    let bytes = fs::read(path).map_err(|_| unreadable.clone())?;
    let too_big = |actual: u32| AssetSizeError::ImageDimensionsExceeded {
        actual: actual as usize,
        limit: MAX_IMAGE_DIMENSION as usize,
    };
    let (w, h) = png(&bytes).into_dimensions().map_err(|_| too_big(0))?;
    if w > MAX_IMAGE_DIMENSION || h > MAX_IMAGE_DIMENSION {
        return Err(too_big(w.max(h)));
    }
    let size = w as usize * h as usize * 4;
    if size > MAX_DECODED_BYTES {
        return Err(AssetSizeError::ImageDecodedBytesExceeded {
            actual: size,
            limit: MAX_DECODED_BYTES,
        });
    }
    let image = png(&bytes).decode().map_err(|_| unreadable)?;
    Ok((w, h, image.into_rgba8().into_raw()))
}

/// A reader of the PNG in `bytes` that refuses one too large.
fn png(bytes: &[u8]) -> ImageReader<Cursor<&[u8]>> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    reader.limits(limits);
    reader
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
