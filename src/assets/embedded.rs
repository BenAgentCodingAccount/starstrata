// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Embedded asset fallbacks.
//!
//! Compiled in via `include_bytes!` when the `embedded-assets` feature is
//! enabled (default on). Provides bytes for each manifest file so the loader
//! degrades gracefully when no usable disk asset root exists.

use std::path::Path;

/// Manifest of Starstrata-authored placeholder assets.
///
/// Paths are relative to the asset root. `bytes` returns the compiled-in
/// placeholder content.
const MANIFEST: &[(&str, &[u8])] = &[
    (
        "fonts/default.ttf",
        include_bytes!("../../assets/fonts/default.ttf"),
    ),
    (
        "fonts/JetBrainsMono-Regular.ttf",
        include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf"),
    ),
    (
        "fonts/StarstrataPlate-Bold.ttf",
        include_bytes!("../../assets/fonts/StarstrataPlate-Bold.ttf"),
    ),
    (
        "fonts/StarstrataNote-Oblique.ttf",
        include_bytes!("../../assets/fonts/StarstrataNote-Oblique.ttf"),
    ),
    (
        "sprites/tiles/wall.png",
        include_bytes!("../../assets/sprites/tiles/wall.png"),
    ),
    (
        "sprites/tiles/floor.png",
        include_bytes!("../../assets/sprites/tiles/floor.png"),
    ),
    (
        "sprites/entities/player_s.png",
        include_bytes!("../../assets/sprites/entities/player_s.png"),
    ),
    (
        "sprites/entities/crew_s.png",
        include_bytes!("../../assets/sprites/entities/crew_s.png"),
    ),
    (
        "sprites/entities/item.png",
        include_bytes!("../../assets/sprites/entities/item.png"),
    ),
    (
        "sprites/entities/reactor.png",
        include_bytes!("../../assets/sprites/entities/reactor.png"),
    ),
];

/// Return embedded bytes for `path`, if present in the manifest.
pub fn load(path: &Path) -> Option<Vec<u8>> {
    let key = path.to_string_lossy().replace('\\', "/");
    MANIFEST
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, bytes)| bytes.to_vec())
}

/// Return `true` if `path` is present in the embedded manifest.
pub fn contains(path: &Path) -> bool {
    load(path).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_each_manifest_file() {
        for (name, _) in MANIFEST {
            let path = std::path::Path::new(name);
            assert!(load(path).is_some(), "embedded asset missing: {name}");
        }
    }

    #[test]
    fn nonexistent_returns_none() {
        assert!(load(std::path::Path::new("assets/nope.png")).is_none());
    }

    #[test]
    fn contains_matches_load() {
        for (name, _) in MANIFEST {
            assert_eq!(
                contains(std::path::Path::new(name)),
                load(std::path::Path::new(name)).is_some()
            );
        }
    }
}
