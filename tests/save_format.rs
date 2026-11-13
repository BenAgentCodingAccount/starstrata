//! Save-format fingerprint test (Issue #128).
//!
//! Test-only: changes no game code. Asserts that the canonical save format
//! fingerprint stays pinned to `SAVE_VERSION`, so a format change without a
//! `SAVE_VERSION` bump fails.
//!
//! The fingerprint covers the *shape* of `SimState` (field names and value
//! kinds, never values) plus the structural encodings the struct shape can't
//! show (tile discriminants, `SiteAction` codes, `input_buffer` command
//! codes, and the `underlay` u8).

use starstrata::game::state::{EntityRecord, ItemRecord, RoutineRecord, SimState, TileStateRecord};
use starstrata::game::world::{tile_to_discriminant, TileKind};
use starstrata::launcher::save_system::SAVE_VERSION;

/// FNV-1a 64-bit parameters (same style as `GameEngine::canonical_hash`).
const FNV_OFFSET: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

/// Hash bytes into an FNV-1a running hash.
fn feed(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

/// Hash a single `ron::Value`'s shape: field names and value kinds, never
/// values. Numbers contribute only the kind `number`, so changing a number's
/// value (e.g. a tick count) does not change the fingerprint.
fn hash_value(hash: &mut u64, value: &ron::Value) {
    match value {
        ron::Value::Bool(_) => feed(hash, b"bool"),
        ron::Value::Char(_) => feed(hash, b"char"),
        ron::Value::Number(_) => feed(hash, b"number"),
        ron::Value::String(s) => {
            feed(hash, b"string");
            feed(hash, s.as_bytes());
        }
        ron::Value::Unit => feed(hash, b"unit"),
        ron::Value::Option(opt) => {
            feed(hash, b"option");
            match opt {
                Some(v) => {
                    feed(hash, b"some");
                    hash_value(hash, v);
                }
                None => feed(hash, b"none"),
            }
        }
        ron::Value::Seq(seq) => {
            feed(hash, b"seq");
            feed(hash, &(seq.len() as u64).to_ne_bytes());
            for v in seq {
                hash_value(hash, v);
            }
        }
        ron::Value::Map(map) => {
            feed(hash, b"map");
            feed(hash, &(map.len() as u64).to_ne_bytes());
            for (k, v) in map.iter() {
                if let ron::Value::String(name) = k {
                    feed(hash, b"key");
                    feed(hash, name.as_bytes());
                } else {
                    hash_value(hash, k);
                }
                hash_value(hash, v);
            }
        }
    }
}

/// Hash one structural encoding value explicitly (its bytes matter, unlike
/// generic numbers inside the struct shape).
fn feed_u8(hash: &mut u64, label: &[u8], value: u8) {
    feed(hash, label);
    feed(hash, &[value]);
}

/// Compute a `u64` fingerprint of a save format's shape, independent of game
/// values. Serializes `state` to RON, parses back as `ron::Value`, and walks
/// it hashing only field names and value kinds. Then hashes the structural
/// encodings the struct shape can't show.
fn save_format_fingerprint(state: &SimState) -> u64 {
    let mut hash: u64 = FNV_OFFSET;

    let ron_text = ron::ser::to_string(state).expect("ron serialize");
    let value: ron::Value = ron::de::from_str(&ron_text).expect("ron parse");
    hash_value(&mut hash, &value);

    // Encodings the struct shape can't show.
    // Constant locks: every tile discriminant, every `SiteAction` code, every
    // saved `PlayerCommand` command code, and both `underlay` meanings.
    for kind in [
        TileKind::Wall,
        TileKind::Floor,
        TileKind::Door,
        TileKind::Airlock,
        TileKind::Machine,
        TileKind::Storage,
        TileKind::Cable,
        TileKind::Ground,
        TileKind::Space,
        TileKind::Subfloor,
    ] {
        feed_u8(&mut hash, b"tile_discriminant:", tile_to_discriminant(kind));
    }
    for action in 0u8..=8u8 {
        feed_u8(&mut hash, b"site_action:", action);
    }
    // One of each `PlayerCommand` command code.
    for code in 0u8..=5u8 {
        feed_u8(&mut hash, b"command_code:", code);
    }
    feed_u8(&mut hash, b"underlay:", 0);
    feed_u8(&mut hash, b"underlay:", 1);

    // State-sensitive encodings: the actual tile discriminants and the actual
    // saved command codes present in this state. These make the fingerprint
    // change when a tile discriminant or a command code in the state differs.
    for &d in &state.tiles {
        feed_u8(&mut hash, b"tile:", d);
    }
    for &(code, _, _) in &state.input_buffer {
        feed_u8(&mut hash, b"command:", code);
    }

    hash
}

/// Build a sample `SimState` by hand with every `Option` set to `Some` and
/// every `Vec` holding at least one element, including all nested records.
fn sample_state() -> SimState {
    SimState {
        tick_count: 7,
        next_persist_id: 3,
        rng_state: 0xDEAD_BEEF,
        player: Some(1),
        map_width: 4,
        map_height: 4,
        tiles: vec![tile_to_discriminant(TileKind::Floor); 16],
        underlay: 1,
        subfloor: vec![true; 16],
        entities: vec![EntityRecord {
            id: 1,
            position: Some((5, 5)),
            player: true,
            crew: false,
            item: Some(ItemRecord {
                item_type_id: 1,
                stack_count: 2,
                max_stack: 10,
            }),
            inventory: Some(vec![
                Some(ItemRecord {
                    item_type_id: 2,
                    stack_count: 1,
                    max_stack: 5,
                }),
                None,
            ]),
            layer: 2,
            facing: Some((0, 1)),
            path: Some(vec![(6, 5)]),
            move_speed: Some(3),
            step_cooldown: Some(0),
            opened_door: Some(None),
            crew_role: Some(0),
            routine: Some(RoutineRecord {
                def_index: 0,
                phase: 0,
                phase_ticks_left: 5,
                idle_ticks_left: 2,
                replan_ticks_left: 1,
            }),
            decoration: Some(1),
            construction_site: Some(0),
            construction_progress: Some(5),
            working_on: Some((5, 6)),
        }],
        tile_states: vec![TileStateRecord {
            x: 0,
            y: 0,
            kind: 0,
            value: true,
        }],
        input_buffer: vec![
            (0, 1, 0), // Move
            (1, 0, 0), // Interact
            (2, 1, 3), // PickUp
            (3, 0, 5), // Drop
        ],
    }
}

/// One entry per save format: (SAVE_VERSION, fingerprint).
///
/// Changed the format? Bump `SAVE_VERSION` and append a new entry. Never
/// edit old entries.
const SAVE_FORMAT_HISTORY: &[(u32, u64)] = &[(5, 0x7f7c472dfda62841)];

/// Check the save-format history against the current version and fingerprint.
///
/// Returns `Err` with a message that includes the current fingerprint and the
/// exact fix when the last entry does not equal `(SAVE_VERSION, current
/// fingerprint)`. Also rejects non-strictly-increasing versions and duplicate
/// fingerprints.
fn check_save_format_history(
    history: &[(u32, u64)],
    save_version: u32,
    current_fingerprint: u64,
) -> Result<(), String> {
    // Versions must strictly increase.
    for window in history.windows(2) {
        if window[0].0 >= window[1].0 {
            return Err(format!(
                "save format versions must strictly increase: {:?} >= {:?}",
                window[0].0, window[1].0
            ));
        }
    }
    // Fingerprints must all be different.
    let mut seen = std::collections::HashSet::new();
    for &(_, fp) in history {
        if !seen.insert(fp) {
            return Err(format!(
                "save format fingerprints must be unique: duplicate 0x{:016x}",
                fp
            ));
        }
    }
    // The last entry must equal (SAVE_VERSION, current fingerprint).
    let Some(&(last_version, last_fingerprint)) = history.last() else {
        return Err("save format history is empty".to_string());
    };
    if last_version != save_version || last_fingerprint != current_fingerprint {
        return Err(format!(
            "save format changed without bumping SAVE_VERSION: \
             current fingerprint is 0x{:016x} but history last entry is \
             ({}, 0x{:016x}). \
             Fix: bump SAVE_VERSION in launcher/save_system.rs and append \
             (new_version, 0x{:016x}) to SAVE_FORMAT_HISTORY",
            current_fingerprint, last_version, last_fingerprint, current_fingerprint
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pinned fingerprint must match the current code and SAVE_VERSION.
    #[test]
    fn save_format_history_pins_current_version() {
        let fp = save_format_fingerprint(&sample_state());
        check_save_format_history(SAVE_FORMAT_HISTORY, SAVE_VERSION, fp)
            .expect("history must pin the current version and fingerprint");
    }

    /// Changing a sample *value* (tick count) doesn't change the fingerprint.
    #[test]
    fn fingerprint_ignores_value_changes() {
        let a = sample_state();
        let mut b = sample_state();
        b.tick_count = 999; // only a value differs
        assert_eq!(
            save_format_fingerprint(&a),
            save_format_fingerprint(&b),
            "changing a value must not change the fingerprint"
        );
    }

    /// An extra field changes the fingerprint.
    #[test]
    fn fingerprint_changes_with_extra_field() {
        let base = save_format_fingerprint(&sample_state());
        let ron_text = ron::ser::to_string(&sample_state()).unwrap();
        let mut value: ron::Value = ron::de::from_str(&ron_text).unwrap();
        if let ron::Value::Map(map) = &mut value {
            map.insert(
                ron::Value::String("extra_field".to_string()),
                ron::Value::Unit,
            );
        }
        let mut hash: u64 = FNV_OFFSET;
        hash_value(&mut hash, &value);
        assert_ne!(hash, base, "an extra field must change the fingerprint");
    }

    /// A renamed field changes the fingerprint.
    #[test]
    fn fingerprint_changes_with_renamed_field() {
        let base = save_format_fingerprint(&sample_state());
        let ron_text = ron::ser::to_string(&sample_state()).unwrap();
        let mut value: ron::Value = ron::de::from_str(&ron_text).unwrap();
        if let ron::Value::Map(map) = &mut value {
            let key_to_rename = ron::Value::String("tick_count".to_string());
            if let Some(v) = map.remove(&key_to_rename) {
                map.insert(ron::Value::String("tick_count_renamed".to_string()), v);
            }
        }
        let mut hash: u64 = FNV_OFFSET;
        hash_value(&mut hash, &value);
        assert_ne!(hash, base, "a renamed field must change the fingerprint");
    }

    /// A different tile discriminant changes the fingerprint.
    #[test]
    fn fingerprint_changes_with_tile_discriminant() {
        let base = save_format_fingerprint(&sample_state());
        let mut changed = sample_state();
        // Flip the first tile from Floor(1) to Wall(0): discriminant differs.
        changed.tiles[0] = tile_to_discriminant(TileKind::Wall);
        assert_ne!(
            save_format_fingerprint(&changed),
            base,
            "a different tile discriminant must change the fingerprint"
        );
    }

    /// A different command code changes the fingerprint.
    #[test]
    fn fingerprint_changes_with_command_code() {
        let base = save_format_fingerprint(&sample_state());
        let mut changed = sample_state();
        // Change the first command's code from Move(0) to PlaceSite(4).
        changed.input_buffer[0].0 = 4;
        assert_ne!(
            save_format_fingerprint(&changed),
            base,
            "a different command code must change the fingerprint"
        );
    }

    /// Repeating the version with a new fingerprint fails the history check.
    #[test]
    fn check_rejects_repeated_version() {
        let a = save_format_fingerprint(&sample_state());
        let mut b = sample_state();
        b.tiles[0] = tile_to_discriminant(TileKind::Wall);
        let b_fp = save_format_fingerprint(&b);
        let history = [(5u32, a), (5u32, b_fp)];
        let err = check_save_format_history(&history, SAVE_VERSION, a).unwrap_err();
        assert!(
            err.contains("strictly increase"),
            "expected strictly-increase error, got: {err}"
        );
    }

    /// Out-of-order versions are rejected.
    #[test]
    fn check_rejects_out_of_order_versions() {
        let a = save_format_fingerprint(&sample_state());
        let history = [(5u32, a), (3u32, a)];
        let err = check_save_format_history(&history, SAVE_VERSION, a).unwrap_err();
        assert!(
            err.contains("strictly increase"),
            "expected strictly-increase error, got: {err}"
        );
    }

    /// Duplicate fingerprints are rejected.
    #[test]
    fn check_rejects_duplicate_fingerprints() {
        let a = save_format_fingerprint(&sample_state());
        let history = [(3u32, a), (5u32, a)];
        let err = check_save_format_history(&history, SAVE_VERSION, a).unwrap_err();
        assert!(
            err.contains("unique"),
            "expected uniqueness error, got: {err}"
        );
    }

    /// The failure message includes the current fingerprint and fix
    /// instructions.
    #[test]
    fn check_failure_message_includes_fingerprint_and_fix() {
        let current = save_format_fingerprint(&sample_state());
        // History whose last entry doesn't match the current version/fp.
        let history = [(4u32, 0)];
        let err = check_save_format_history(&history, SAVE_VERSION, current).unwrap_err();
        assert!(
            err.contains(&format!("0x{:016x}", current)),
            "message must include current fingerprint: {err}"
        );
        assert!(
            err.contains("launcher/save_system.rs"),
            "message must name save_system.rs: {err}"
        );
        assert!(
            err.contains("SAVE_FORMAT_HISTORY"),
            "message must name SAVE_FORMAT_HISTORY: {err}"
        );
        assert!(
            err.contains("bump SAVE_VERSION"),
            "message must say to bump SAVE_VERSION: {err}"
        );
    }
}
