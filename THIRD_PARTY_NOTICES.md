# Third-Party Notices

## 1. Project License Statement

Starstrata is dual-licensed under **MIT OR Apache-2.0**, at your option.

Copyright © 2026 Starstrata Project

See [`LICENSE`](../LICENSE), [`LICENSE-MIT`](../LICENSE-MIT), and [`LICENSE-APACHE`](../LICENSE-APACHE) for full license texts.

---

## 2. Runtime Dependencies (Current)

The following crates are direct dependencies in `Cargo.toml` and pulled into the build at the versions recorded in `Cargo.lock`. License and copyright holder information is sourced from each crate's `Cargo.toml` / crates.io metadata.

| Crate | Version | License | Copyright Holder |
|-------|---------|---------|------------------|
| `bevy_ecs` | 0.13.2 | MIT OR Apache-2.0 | Bevy Contributors |
| `clap` | 4.6.7 | MIT OR Apache-2.0 | Clap Contributors |
| `crossterm` | 0.27.0 | MIT | Crossterm Contributors |
| `ron` | 0.8.1 | MIT OR Apache-2.0 | Ron Contributors |
| `serde` | 1.0.229 | MIT OR Apache-2.0 | Serde Contributors |
| `toml` | 0.8.23 | MIT OR Apache-2.0 | Toml Contributors |
| `signal-hook` | 0.3.18 | MIT OR Apache-2.0 | Signal-hook Contributors |

> **Note**: Transitive dependencies are not listed here; only direct dependencies from `Cargo.toml` are shown. Full dependency graph with licenses can be generated via `cargo-license` or `cargo-tree`.

---

## 3. Proposed Graphics Dependencies

These crates are gated behind the `graphics` feature flag in `Cargo.toml` and are not built by default. They are listed here with their pinned versions, licenses, and copyright holders for transparency. When the `graphics` feature is enabled, these become runtime dependencies.

| Crate | Version | License | Copyright Holder |
|-------|---------|---------|------------------|
| `winit` | 0.30.5 | Apache-2.0 | Winit Contributors |
| `softbuffer` | 0.4.8 | MIT OR Apache-2.0 | Softbuffer Contributors |
| `fontdue` | 0.6.1 | Apache-2.0 OR MIT | Fontdue Contributors |
| `image` | 0.25.10 | MIT | Image Contributors |
| `tiny-skia` | 0.12.0 | MIT OR Apache-2.0 | Tiny-skia Contributors |

> **Verification**: License and copyright holder data taken from each crate's `Cargo.toml` on crates.io at the time of pinning. Update this table whenever a crate version is bumped.

---

## 4. Bundled Fonts

### `assets/fonts/default.ttf` — JetBrains Mono

- **Author / Foundry**: The JetBrains Mono Project Authors (JetBrains s.r.o.)
- **License**: SIL Open Font License 1.1 (OFL-1.1)
- **Source**: Official release from [JetBrains Mono GitHub releases](https://github.com/JetBrains/JetBrainsMono)
- **OFL License Text**: See [`assets/fonts/OFL.txt`](assets/fonts/OFL.txt)
- **Copyright Notice**: Included in [`assets/fonts/OFL.txt`](assets/fonts/OFL.txt) per OFL §1.2

> **OFL Restriction (Section 2)**: The font software is not distributed standalone. It is bundled solely as part of the Starstrata application.

---

## 5. Third-Party Sprites

None bundled at MVP; all placeholder PNGs under `assets/sprites/` are Starstrata-authored.

---

## 6. How to Update This File

**Whenever a crate is added, removed, or version-bumped in `Cargo.toml` / `Cargo.lock`:**

1. Update the version in **Section 2** (Runtime Dependencies) or **Section 3** (Proposed Graphics Dependencies) as appropriate.
2. Re-verify license and copyright holder from the crate's `Cargo.toml` on crates.io.
3. Update this file **in the same PR** as the `Cargo.lock` change.
4. Run `cargo build` and `cargo test` to confirm the build passes.

---

*Generated for Starstrata MVP. Last updated: 2026-11-06.*