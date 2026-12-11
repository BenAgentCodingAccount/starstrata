//! Named saves: the player names a save in game and loads any save from a
//! list. Every save is `<name>.ssave` in the saves directory, so the list
//! also shows the autosaves and the command line's `--save` slots.
//!
//! Names are short and file-safe ([`valid_save_name`]), so a name is its
//! file's stem with no escaping.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::save_system::SAVES_DIR;

/// The save file extension.
const EXTENSION: &str = "ssave";
/// The longest save name, in characters.
pub const MAX_SAVE_NAME: usize = 32;

/// The directory the game saves to (relative to the working directory).
pub fn saves_dir() -> PathBuf {
    PathBuf::from(SAVES_DIR)
}

/// Whether `c` may appear in a save name: ASCII letters and digits, space,
/// `-` and `_`.
pub fn save_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_')
}

/// Whether `name` can name a save: 1 to [`MAX_SAVE_NAME`] allowed
/// characters, not starting or ending with a space.
pub fn valid_save_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= MAX_SAVE_NAME
        && name.chars().all(save_name_char)
        && name.trim() == name
}

/// The file of the save named `name` in `dir`.
pub fn named_save_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.{EXTENSION}"))
}

/// The names of the saves in `dir`, newest first (by the file's time; ties
/// by name). A missing directory has none. Files whose stem is not a valid
/// name are left out.
pub fn list_saves(dir: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut saves: Vec<(SystemTime, String)> = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some(EXTENSION) {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if !valid_save_name(name) {
            continue;
        }
        let modified = fs::metadata(&path)
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        saves.push((modified, name.to_string()));
    }
    saves.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    Ok(saves.into_iter().map(|(_, name)| name).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn names_are_short_and_file_safe() {
        assert!(valid_save_name("My base 2"));
        assert!(valid_save_name("a-b_c"));
        assert!(!valid_save_name(""));
        assert!(!valid_save_name(" padded"));
        assert!(!valid_save_name("padded "));
        assert!(!valid_save_name("../escape"));
        assert!(!valid_save_name("a/b"));
        assert!(!valid_save_name("dot.dot"));
        assert!(!valid_save_name("é"));
        assert!(valid_save_name(&"x".repeat(MAX_SAVE_NAME)));
        assert!(!valid_save_name(&"x".repeat(MAX_SAVE_NAME + 1)));
    }

    #[test]
    fn the_list_is_newest_first_and_only_saves() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, age_s: u64| {
            let path = dir.path().join(name);
            fs::write(&path, b"x").unwrap();
            let when = SystemTime::now() - Duration::from_secs(age_s);
            fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(when)
                .unwrap();
        };
        write("old.ssave", 300);
        write("new.ssave", 10);
        write("middle.ssave", 100);
        write("notes.txt", 1);
        write("bad name!.ssave", 1);
        assert_eq!(
            list_saves(dir.path()).unwrap(),
            vec!["new", "middle", "old"]
        );
    }

    #[test]
    fn a_missing_directory_has_no_saves() {
        let dir = tempfile::tempdir().unwrap();
        assert!(list_saves(&dir.path().join("none")).unwrap().is_empty());
    }

    #[test]
    fn a_named_save_is_listed_and_loads_back() {
        use crate::game::engine::GameEngine;
        use crate::launcher::save_system::{load_game, save_game};
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let mut engine = GameEngine::new_with_test_room();
        engine.tick();
        save_game(&engine, &named_save_path(&saves, "My base")).unwrap();
        assert_eq!(list_saves(&saves).unwrap(), vec!["My base"]);
        let loaded = load_game(&named_save_path(&saves, "My base")).unwrap();
        assert_eq!(loaded.tick_count(), engine.tick_count());
    }

    #[test]
    fn a_name_is_its_files_stem() {
        let path = named_save_path(Path::new("saves"), "My base");
        assert_eq!(path, Path::new("saves").join("My base.ssave"));
    }
}
