//! Integration tests for the public loader API and asset-root resolution.
//!
//! [`AssetRoot::from_env_or_default`] and [`crate::assets::path::resolve_asset_root`]
//! depend on the process working directory and environment, so these tests
//! serialize access to `std::env::set_current_dir` / `set_var` behind a single
//! mutex (held for the whole test body to avoid re-entrancy deadlocks).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use starstrata::assets::resolve_asset_root;
use starstrata::assets::AssetError;
use starstrata::assets::AssetRoot;
use tempfile::TempDir;

static CWD_MUTEX: Mutex<()> = Mutex::new(());

/// Run `f` with cwd set to `dir` and `STARSTRATA_ASSETS_DIR` set/removed per
/// `value`. Serialized; cwd and env are restored afterward.
fn with_context<F>(dir: &TempDir, value: Option<&str>, f: F)
where
    F: FnOnce() + std::panic::UnwindSafe,
{
    let _guard = CWD_MUTEX.lock().unwrap();
    let orig_cwd = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(dir).expect("set cwd");
    match value {
        Some(v) => std::env::set_var("STARSTRATA_ASSETS_DIR", v),
        None => std::env::remove_var("STARSTRATA_ASSETS_DIR"),
    }
    let result = std::panic::catch_unwind(f);
    std::env::remove_var("STARSTRATA_ASSETS_DIR");
    let _ = std::env::set_current_dir(&orig_cwd);
    drop(_guard);
    result.expect("test closure panicked");
}

#[test]
fn test_env_var_empty_skip_defaults() {
    let dir = TempDir::new().expect("tempdir"); // no assets/ on disk
    with_context(&dir, Some(""), || {
        let root = AssetRoot::from_env_or_default();
        assert!(
            root.is_embedded_only(),
            "empty env var must degrade to embedded-only"
        );
    });
}

#[test]
fn test_rejects_env_var_dotdot() {
    let dir = TempDir::new().expect("tempdir");
    with_context(&dir, Some("assets/../../etc"), || {
        let root = AssetRoot::from_env_or_default();
        assert!(
            root.is_embedded_only(),
            "dotdot env var must fall back to embedded-only"
        );
    });
}

#[test]
fn test_env_var_outside_assets_rejected() {
    let dir = TempDir::new().expect("tempdir");
    with_context(&dir, Some("/etc"), || {
        let root = AssetRoot::from_env_or_default();
        assert!(
            root.is_embedded_only(),
            "absolute env var must fall back to embedded-only"
        );
    });
}

#[test]
fn test_env_var_inside_assets_allowed() {
    let dir = TempDir::new().expect("tempdir");
    std::fs::create_dir_all(dir.path().join("fonts")).unwrap();
    std::fs::write(dir.path().join("fonts/default.ttf"), b"font").unwrap();
    with_context(&dir, Some("fonts"), || {
        let root = AssetRoot::from_env_or_default();
        assert!(!root.is_embedded_only());
        assert_eq!(
            root.root(),
            Path::new("fonts"),
            "env var root must be adopted"
        );
        let bytes = root.load_bytes(Path::new("default.ttf")).unwrap();
        assert_eq!(bytes, b"font");
    });
}

#[test]
fn test_missing_assets_degrades_embedded() {
    let dir = TempDir::new().expect("tempdir"); // no assets/ on disk
    with_context(&dir, None, || {
        let root = AssetRoot::from_env_or_default();
        assert!(
            root.is_embedded_only(),
            "missing disk root must degrade to embedded-only"
        );
        // Embedded fallback must not panic and must serve manifest files.
        let bytes = root.load_bytes(Path::new("fonts/default.ttf")).unwrap();
        assert!(!bytes.is_empty());
        // Non-existent embedded asset → NotFound, no panic.
        assert_eq!(
            root.load_bytes(Path::new("nope.png")).err(),
            Some(AssetError::NotFound)
        );
    });
}

#[test]
fn test_search_order_precedence() {
    let dir = TempDir::new().expect("tempdir");
    std::fs::create_dir_all(dir.path().join("assets")).unwrap();
    std::fs::create_dir_all(dir.path().join("..").join("assets")).unwrap();
    std::fs::write(dir.path().join("assets/mark.txt"), b"./assets").unwrap();
    std::fs::write(dir.path().join("..").join("assets/mark.txt"), b"../assets").unwrap();
    with_context(&dir, Some("fonts"), || {
        // ./assets wins over ../assets; env var is lowest priority.
        let root = resolve_asset_root().expect("some root must resolve");
        assert_eq!(root, PathBuf::from("./assets"));
    });
}

#[test]
fn test_env_var_consulted_when_defaults_absent() {
    let dir = TempDir::new().expect("tempdir"); // no assets anywhere nearby
    std::fs::create_dir_all(dir.path().join("custom")).unwrap();
    std::fs::write(dir.path().join("custom/asset.bin"), b"custom").unwrap();
    with_context(&dir, Some("custom"), || {
        let root = resolve_asset_root().expect("env root must resolve");
        assert_eq!(root, PathBuf::from("custom"));
        let loaded = AssetRoot::from_env_or_default();
        assert!(!loaded.is_embedded_only());
        assert_eq!(
            loaded.load_bytes(Path::new("asset.bin")).unwrap(),
            b"custom"
        );
    });
}

#[test]
fn test_allows_legitimate_asset_via_loader() {
    let dir = TempDir::new().expect("tempdir");
    std::fs::create_dir_all(dir.path().join("assets/fonts")).unwrap();
    std::fs::write(dir.path().join("assets/fonts/default.ttf"), b"ttf").unwrap();
    with_context(&dir, None, || {
        let root = AssetRoot::from_env_or_default();
        assert!(!root.is_embedded_only());
        assert_eq!(
            root.load_bytes(Path::new("fonts/default.ttf")).unwrap(),
            b"ttf"
        );
        // Confinement still applies: `..` escapes are rejected.
        assert_eq!(
            root.load_bytes(Path::new("../../../etc/passwd")).err(),
            Some(AssetError::PathTraversal)
        );
    });
}

#[test]
fn test_nonexistent_asset_returns_notfound() {
    let dir = TempDir::new().expect("tempdir");
    std::fs::create_dir_all(dir.path().join("assets")).unwrap();
    with_context(&dir, None, || {
        let root = AssetRoot::from_env_or_default();
        assert_eq!(
            root.load_bytes(Path::new("does_not_exist.bin")).err(),
            Some(AssetError::NotFound)
        );
    });
}

#[test]
fn test_embedded_loads_each_manifest_file() {
    let dir = TempDir::new().expect("tempdir"); // no assets/ on disk -> embedded-only
    with_context(&dir, None, || {
        let root = AssetRoot::from_env_or_default();
        assert!(root.is_embedded_only());
        for path in [
            "fonts/default.ttf",
            "sprites/tiles/wall.png",
            "sprites/tiles/floor.png",
            "sprites/entities/player_s.png",
            "sprites/entities/crew_s.png",
            "sprites/entities/item.png",
        ] {
            let bytes = root
                .load_bytes(Path::new(path))
                .unwrap_or_else(|e| panic!("embedded asset {path} must load: {e:?}"));
            assert!(!bytes.is_empty(), "embedded asset {path} must be non-empty");
        }
    });
}
