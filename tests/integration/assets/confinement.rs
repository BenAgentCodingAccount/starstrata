//! Integration tests for path-confinement primitives.
//!
//! These tests drive [`crate::assets::path::canonicalize_and_confine`] and
//! [`crate::assets::path::has_dotdot_component`] directly with explicit
//! `tempfile::TempDir` roots, so they do not depend on the process working
//! directory.

use std::path::{Path, PathBuf};

use starstrata::assets::AssetError;
use starstrata::assets::{canonicalize_and_confine, has_dotdot_component};
use tempfile::TempDir;

/// Create a temp dir and a `root` subdirectory inside it; return both.
/// The sibling of `root` lives outside the asset root.
fn make_root() -> (TempDir, PathBuf) {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("root");
    std::fs::create_dir_all(&root).unwrap();
    (dir, root)
}

#[test]
fn test_rejects_dotdot_component() {
    let (_dir, root) = make_root();
    let res = canonicalize_and_confine(&root, Path::new("../../../etc/passwd"));
    assert_eq!(res.err(), Some(AssetError::PathTraversal));
}

#[test]
fn test_rejects_dotdot_component_direct() {
    assert!(has_dotdot_component(Path::new("../../../etc/passwd")));
    assert!(has_dotdot_component(Path::new("a/../../b")));
    assert!(!has_dotdot_component(Path::new("a/b/c")));
    assert!(!has_dotdot_component(Path::new("./a/b")));
}

#[test]
fn test_rejects_absolute_path_escape() {
    let (dir, root) = make_root();
    // A file that exists outside the root (sibling of `root`), resolved to its
    // canonical absolute path, must be rejected as escaping the root.
    let outside = dir.path().join("outside.txt");
    std::fs::write(&outside, b"secret").unwrap();
    let outside_canon = outside.canonicalize().unwrap();
    assert!(!outside_canon.starts_with(&root));
    let res = canonicalize_and_confine(&root, &outside_canon);
    assert_eq!(res.err(), Some(AssetError::OutsideAssetRoot));
}

#[test]
fn test_rejects_absolute_nonexistent_path() {
    let (_dir, root) = make_root();
    // A nonexistent absolute path cannot be canonicalized; report it as
    // not-found rather than leaking the caller's input.
    let res = canonicalize_and_confine(&root, Path::new("/does/not/exist.bin"));
    assert_eq!(res.err(), Some(AssetError::NotFound));
    #[cfg(windows)]
    {
        let res = canonicalize_and_confine(&root, Path::new(r"C:\does\not\exist.bin"));
        assert_eq!(res.err(), Some(AssetError::NotFound));
    }
}

#[test]
fn test_rejects_dotdot_beneath_prefix() {
    let (_dir, root) = make_root();
    // A `..` anywhere is rejected before any filesystem access.
    let res = canonicalize_and_confine(&root, Path::new("assets/../../../etc/passwd"));
    assert_eq!(res.err(), Some(AssetError::PathTraversal));
    let res = canonicalize_and_confine(&root, Path::new("sub/../../../etc/passwd"));
    assert_eq!(res.err(), Some(AssetError::PathTraversal));
}

#[test]
fn test_rejects_nul_byte_invalid_path() {
    let (_dir, root) = make_root();
    // A NUL byte must produce an error, not a panic.
    let res = std::panic::catch_unwind(|| {
        canonicalize_and_confine(&root, Path::new("fonts\0/default.ttf"))
    });
    assert!(
        res.is_ok(),
        "canonicalize_and_confine must not panic on NUL input"
    );
    let err = res.unwrap().err();
    assert!(err.is_some(), "NUL path must be rejected");
    assert!(
        matches!(err, Some(AssetError::Io(_)) | Some(AssetError::NotFound)),
        "unexpected error: {:?}",
        err
    );
}

#[test]
fn test_allows_legitimate_asset() {
    let (_dir, root) = make_root();
    let asset = root.join("fonts").join("default.ttf");
    std::fs::create_dir_all(asset.parent().unwrap()).unwrap();
    std::fs::write(&asset, b"placeholder").unwrap();

    let rel = Path::new("fonts/default.ttf");
    let canon = canonicalize_and_confine(&root, rel).expect("legitimate asset must be confined");
    let canon_root = root.canonicalize().unwrap();
    assert!(canon.starts_with(&canon_root));
    assert_eq!(canon, asset.canonicalize().unwrap());
}

#[test]
fn test_allows_canonical_absolute_inside_root() {
    let (_dir, root) = make_root();
    let asset = root.join("fonts").join("default.ttf");
    std::fs::create_dir_all(asset.parent().unwrap()).unwrap();
    std::fs::write(&asset, b"placeholder").unwrap();

    let canon_asset = asset.canonicalize().unwrap();
    // An absolute path that resolves inside the root is allowed.
    let res = canonicalize_and_confine(&root, &canon_asset);
    assert!(
        res.is_ok(),
        "absolute in-root path must be allowed: {res:?}"
    );
    assert_eq!(res.unwrap(), canon_asset);
}

#[test]
fn test_symlink_static_canonicalization() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let (dir, root) = make_root();
        let inside = root.join("escape.symlink");
        let outside = dir.path().join("outside_target");
        std::fs::write(&outside, b"secret").unwrap();
        symlink(&outside, &inside).unwrap();

        let res = canonicalize_and_confine(&root, Path::new("escape.symlink"));
        assert_eq!(
            res.err(),
            Some(AssetError::OutsideAssetRoot),
            "symlink escape must be rejected"
        );
    }
    #[cfg(windows)]
    {
        // Symlink creation on Windows may require elevated privileges/dev
        // mode; when it cannot be created, verify a nonexistent path is
        // reported as NotFound rather than failing the build.
        let (_dir, root) = make_root();
        let res = canonicalize_and_confine(&root, Path::new("nonexistent.lnk"));
        assert_eq!(res.err(), Some(AssetError::NotFound));
        let _ = root;
    }
}
