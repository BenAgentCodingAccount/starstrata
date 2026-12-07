//! The simulation never depends on a viewport (`CLAUDE.md`, *Pure
//! Simulation Decoupling*): no file under `src/game/` names the render
//! layer, tests included. Viewports read the game through its own views
//! (`src/game/view.rs`) and decide how things look themselves.

use std::path::Path;

/// Every `.rs` file under `dir`, recursively.
fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("readable dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn the_simulation_never_names_the_render_layer() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/game");
    let mut files = Vec::new();
    rust_files(&game, &mut files);
    assert!(!files.is_empty(), "src/game holds the simulation");
    let offenders: Vec<String> = files
        .iter()
        .filter(|f| {
            let text = std::fs::read_to_string(f).expect("readable source");
            text.contains("crate::render") || text.contains("starstrata::render")
        })
        .map(|f| f.display().to_string())
        .collect();
    assert!(
        offenders.is_empty(),
        "src/game must not use the render layer: {offenders:?}"
    );
}
