// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Asset loading with path confinement.
//!
//! This module is a loader/resource module outside `game/`, so it complies
//! with Rule #1: `starstrata_core`/`game` never imports rendering/windowing/UI
//! or TUI dependencies, and `assets` never imports `game`.

mod error;
mod path;

#[cfg(feature = "embedded-assets")]
mod embedded;

pub use error::AssetError;
pub use path::{canonicalize_and_confine, has_dotdot_component, resolve_asset_root};

use std::path::{Path, PathBuf};

/// Root directory from which assets are served.
///
/// Constructed via [`AssetRoot::from_env_or_default`], which degrades to an
/// embedded-only root when no usable disk root exists.
#[derive(Debug, Clone)]
pub struct AssetRoot {
    root: PathBuf,
    /// When `true`, no disk root was available and all loads fall back to
    /// embedded assets.
    embedded_only: bool,
}

impl AssetRoot {
    /// Resolve the asset root from the environment or default candidates.
    ///
    /// Resolution order (highest to lowest priority):
    /// 1. `./assets`
    /// 2. `../assets`
    /// 3. `STARSTRATA_ASSETS_DIR` environment variable
    ///
    /// If no usable disk root exists, `embedded_only` is set and loads fall
    /// back to embedded assets.
    pub fn from_env_or_default() -> Self {
        let resolved = resolve_asset_root();
        Self {
            embedded_only: resolved.is_none(),
            root: resolved.unwrap_or_else(|| PathBuf::from("assets")),
        }
    }

    /// Return the configured root path.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Whether this root is embedded-only (no usable disk root).
    pub fn is_embedded_only(&self) -> bool {
        self.embedded_only
    }

    /// Load the raw bytes of `path`, confined under the asset root.
    ///
    /// Relative paths are joined to the root and canonicalized. Absolute
    /// caller paths are confined by [`canonicalize_and_confine`]: an absolute
    /// path that resolves inside the root is allowed; one that escapes is
    /// rejected. Returns [`AssetError::NotFound`] when the asset does not
    /// exist.
    pub fn load_bytes(&self, path: &Path) -> Result<Vec<u8>, AssetError> {
        if self.embedded_only {
            return load_embedded(path).map_err(|_| AssetError::NotFound);
        }
        let canon = canonicalize_and_confine(&self.root, path)?;
        match std::fs::read(&canon) {
            Ok(b) => Ok(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(AssetError::NotFound),
            Err(e) => Err(AssetError::Io(e.to_string())),
        }
    }

    /// Load `path` as a UTF-8 string, confined under the asset root.
    pub fn load_string(&self, path: &Path) -> Result<String, AssetError> {
        let bytes = self.load_bytes(path)?;
        String::from_utf8(bytes).map_err(|_| {
            AssetError::Io(
                std::io::Error::new(std::io::ErrorKind::InvalidData, "asset is not valid UTF-8")
                    .to_string(),
            )
        })
    }

    /// Predicate: does `path` resolve inside the asset root without
    /// traversal or escape?
    pub fn is_confined(&self, path: &Path) -> bool {
        if path.is_absolute() {
            return false;
        }
        if has_dotdot_component(path) {
            return false;
        }
        if self.embedded_only {
            return is_embedded_available(path);
        }
        canonicalize_and_confine(&self.root, path).is_ok()
    }
}

impl Default for AssetRoot {
    fn default() -> Self {
        Self::from_env_or_default()
    }
}

/// The compiled-in copy of `path` (relative to the asset root), if this
/// build embeds one: a fallback for a file the disk root lacks.
pub fn embedded_bytes(path: &Path) -> Option<Vec<u8>> {
    load_embedded(path).ok()
}

#[cfg(feature = "embedded-assets")]
fn load_embedded(path: &Path) -> Result<Vec<u8>, AssetError> {
    embedded::load(path).ok_or(AssetError::EmbeddedNotFound)
}

#[cfg(feature = "embedded-assets")]
fn is_embedded_available(path: &Path) -> bool {
    embedded::contains(path)
}

#[cfg(not(feature = "embedded-assets"))]
fn load_embedded(_path: &Path) -> Result<Vec<u8>, AssetError> {
    Err(AssetError::EmbeddedNotFound)
}

#[cfg(not(feature = "embedded-assets"))]
fn is_embedded_available(_path: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_constructs() {
        let _root = AssetRoot::from_env_or_default();
    }

    #[cfg(feature = "embedded-assets")]
    #[test]
    fn the_font_is_built_in() {
        let font = embedded_bytes(Path::new("fonts/default.ttf")).expect("embedded font");
        let on_disk = include_bytes!("../../assets/fonts/default.ttf");
        assert_eq!(font, on_disk);
        assert_eq!(embedded_bytes(Path::new("fonts/nope.ttf")), None);
    }
}
