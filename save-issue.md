## Description
Implement the save/load system as specified in the Phase 1 decision log and architecture docs.

**Key decisions from decision log**:
- Format: **RON + zstd** (single versioned `SaveData` envelope, codec swappable)
- Identity: `PersistId` component (dedicated API only: `duplicate_si()`)
- Autosave: 5 min gameplay, 3 rotating slots + 1 manual + 1 quicksave
- No WAL in early phases
- Background thread for serialization

**Scope**:
1. `SaveData` envelope v1 with version field
2. `PersistId` component for stable entity identity across saves
3. `SaveSystem` running on background thread (spawn from `GameEngine` or launcher)
4. CLI flags: `--save <slot>`, `--load <slot>`, `--options <path>`
5. Autosave timer (5 min, 3 rotating slots) + manual + quicksave
6. Integration with `launcher::save_system.rs` stub

**Files to create/modify**:
- `src/launcher/save_system.rs` (implement)
- `src/game/world.rs` (add `PersistId` component)
- `src/main.rs` (integrate CLI flags)
- Add `ron`, `zstd` crates to Cargo.toml

**Acceptance criteria**:
- `cargo run -- --save myslot` creates save file
- `cargo run -- --load myslot` restores exact game state
- Autosave triggers every 5 minutes of gameplay
- Load from different slot works
- `cargo clippy -- -D warnings` passes

**Priority**: P0 (decision log commitment)
**Labels**: `persistence`, `phase2a`
