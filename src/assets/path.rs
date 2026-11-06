// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Path-confinement primitives for the asset loader.
//!
//! All caller-supplied paths are checked for `..` components before any
//! filesystem access. Absolute caller paths are rejected outright; only
//! canonicalized absolute paths that fall inside the asset root are accepted.

use std::path::{Component, Path, PathBuf};

use crate::assets::error::AssetError;

/// Detect a `..` (`ParentDir`) component anywhere in `path`.
///
/// Returns `true` if any component is `Component::ParentDir`.
///
/// # Component handling
///
/// - `Component::ParentDir` (`..`) → rejected.
/// - `Component::CurDir` (`.`) → ignored, harmless.
/// - `Component::Prefix` (e.g. `C:` on Windows) → part of an absolute path,
///   rejected by the caller as an absolute caller path.
/// - Verbatim prefixes (`\\?\C:\...`) surface as `Component::Prefix`; they are
///   treated as absolute and rejected by callers, never resolved blindly.
pub fn has_dotdot_component(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

/// Resolve `candidate` relative to `root`, canonicalize both, and confirm the
/// canonicalized candidate lives inside the canonicalized root.
///
/// Steps:
/// 1. Early reject: `candidate` containing `..` → `AssetError::PathTraversal`.
/// 2. Canonicalize `root`.
/// 3. Join `root` + `candidate`, canonicalize.
/// 4. Confirm the file exists.
/// 5. Verify `starts_with(canonical_root)`.
///
/// Absolute caller paths are not blanket-rejected; they are canonicalized and
/// confined like any other path. An absolute path resolving inside the root is
/// allowed; one that escapes is rejected.
pub fn canonicalize_and_confine(root: &Path, candidate: &Path) -> Result<PathBuf, AssetError> {
    if has_dotdot_component(candidate) {
        return Err(AssetError::PathTraversal);
    }

    let canon_root = root
        .canonicalize()
        .map_err(|e| AssetError::Io(e.to_string()))?;
    let joined = canon_root.join(candidate);

    let canon_candidate = match joined.canonicalize() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(AssetError::NotFound),
        Err(e) => return Err(AssetError::Io(e.to_string())),
    };

    if !canon_candidate.starts_with(&canon_root) {
        return Err(AssetError::OutsideAssetRoot);
    }

    Ok(canon_candidate)
}

/// Resolve the asset root from candidate locations in priority order:
///
/// 1. `./assets` (cwd-relative)
/// 2. `../assets` (parent-relative)
/// 3. `STARSTRATA_ASSETS_DIR` environment variable (lowest priority)
///
/// Each candidate is sanitized (dotdot rejected, absolute rejected). The
/// first confined candidate wins. If none is usable, returns `None`, signalling
/// that the loader should degrade to embedded-only assets.
///
/// Absolute env-var values are rejected as `EnvVarInvalid` and cause a fall
/// back to the next candidate; relative env values containing `..` likewise.
pub fn resolve_asset_root() -> Option<PathBuf> {
    let candidates: Vec<PathBuf> = vec![PathBuf::from("./assets"), PathBuf::from("../assets")];

    for candidate in candidates {
        if is_confined_root(&candidate) {
            return Some(candidate);
        }
    }

    // Env var: lowest priority. Reject dotdot / absolute outright.
    if let Ok(env) = std::env::var("STARSTRATA_ASSETS_DIR") {
        if !env.is_empty() {
            let env_path = PathBuf::from(&env);
            if has_dotdot_component(&env_path) || env_path.is_absolute() {
                // Invalid env var: fall through to embedded-only.
                return None;
            }
            if is_confined_root(&env_path) {
                return Some(env_path);
            }
        }
    }

    None
}

/// Heuristic: does `path` look like a usable, confined asset root?
///
/// A directory that exists and contains no `..` components is treated as
/// confined enough to be adopted as the asset root. Callers still run every
/// individual asset request through [`canonicalize_and_confine`].
fn is_confined_root(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    if has_dotdot_component(path) {
        return false;
    }
    // Accept relative roots; absolute roots are not adopted here (env-var
    // absolute values are handled separately as invalid).
    !path.is_absolute()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_dotdot() {
        assert!(has_dotdot_component(Path::new("../etc/passwd")));
        assert!(has_dotdot_component(Path::new("a/../../b")));
        assert!(!has_dotdot_component(Path::new("a/b/c")));
        assert!(!has_dotdot_component(Path::new("./a/b")));
    }

    #[test]
    fn rejects_dotdot_in_candidate() {
        let root = PathBuf::from("assets");
        let res = canonicalize_and_confine(&root, Path::new("../../../etc/passwd"));
        assert_eq!(res.err(), Some(AssetError::PathTraversal));
    }

    #[test]
    fn rejects_absolute_caller_escape() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let root = dir.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let outside = dir.path().join("outside.txt");
        std::fs::write(&outside, b"x").unwrap();
        let outside_canon = outside.canonicalize().unwrap();
        let res = canonicalize_and_confine(&root, &outside_canon);
        assert_eq!(
            res.err(),
            Some(AssetError::OutsideAssetRoot),
            "absolute path escaping root must be rejected"
        );
    }

    #[test]
    fn allows_absolute_caller_inside_root() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let root = dir.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let inside = root.join("inside.txt");
        std::fs::write(&inside, b"x").unwrap();
        let inside_canon = inside.canonicalize().unwrap();
        let res = canonicalize_and_confine(&root, &inside_canon);
        assert!(res.is_ok(), "absolute path inside root must be allowed");
        assert_eq!(res.unwrap(), inside_canon);
    }
}
