// Copyright (c) 2026 Starstrata Project
// Licensed under the MIT License or Apache License 2.0, at your option.
// See LICENSE-MIT and LICENSE-APACHE for details.
//! Asset-loading error types.
//!
//! Error messages deliberately avoid leaking raw attacker-supplied paths so
//! that error reporting cannot be used to enumerate the filesystem.

use std::fmt;
use std::io;

/// Error kind returned by the asset loader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetError {
    /// A `..` path component was detected in a caller-supplied path.
    PathTraversal,
    /// A resolved path lies outside the configured asset root.
    OutsideAssetRoot,
    /// An underlying I/O error occurred (message only, since `io::Error`
    /// is not `Clone`/`PartialEq`/`Eq`).
    Io(String),
    /// The `STARSTRATA_ASSETS_DIR` environment variable held an invalid value.
    EnvVarInvalid,
    /// The requested asset does not exist (or could not be confined to the root).
    NotFound,
    /// An embedded asset listed in the manifest was not found at build time.
    EmbeddedNotFound,
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssetError::PathTraversal => write!(f, "path traversal detected"),
            AssetError::OutsideAssetRoot => write!(f, "path resolves outside asset root"),
            AssetError::Io(err) => write!(f, "io error: {err}"),
            AssetError::EnvVarInvalid => write!(f, "invalid STARSTRATA_ASSETS_DIR"),
            AssetError::NotFound => write!(f, "asset not found"),
            AssetError::EmbeddedNotFound => write!(f, "embedded asset not found"),
        }
    }
}

impl std::error::Error for AssetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AssetError::Io(_) => None,
            _ => None,
        }
    }
}

impl From<io::Error> for AssetError {
    fn from(err: io::Error) -> Self {
        AssetError::Io(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    #[test]
    fn display_does_not_leak_paths() {
        // Each variant renders a safe, generic message regardless of context.
        assert_eq!(
            AssetError::PathTraversal.to_string(),
            "path traversal detected"
        );
        assert_eq!(
            AssetError::OutsideAssetRoot.to_string(),
            "path resolves outside asset root"
        );
        assert_eq!(
            AssetError::EnvVarInvalid.to_string(),
            "invalid STARSTRATA_ASSETS_DIR"
        );
        assert_eq!(AssetError::NotFound.to_string(), "asset not found");
        assert_eq!(
            AssetError::EmbeddedNotFound.to_string(),
            "embedded asset not found"
        );
    }

    #[test]
    fn io_error_source() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "boom");
        let err: AssetError = io_err.into();
        // `Io` carries a `String` message, so it has no underlying `source`.
        assert!(err.source().is_none());
    }
}
