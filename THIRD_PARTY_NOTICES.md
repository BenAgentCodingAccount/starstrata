# Third-Party Notices

## 1. Project License Statement

Starstrata is dual-licensed under **MIT OR Apache-2.0**, at your option.

Copyright © 2026 Starstrata Project

See [`LICENSE`](LICENSE), [`LICENSE-MIT`](LICENSE-MIT), and [`LICENSE-APACHE`](LICENSE-APACHE) for full license texts.

---

## 2. Runtime Dependencies (always built)

Direct dependencies from `Cargo.toml`, at the versions recorded in `Cargo.lock`. Licenses and authors come from each crate's `Cargo.toml` (`cargo metadata`).

| Crate | Version | License | Copyright Holder |
|-------|---------|---------|------------------|
| `bevy_ecs` | 0.13.2 | MIT OR Apache-2.0 | Bevy Contributors |
| `clap` | 4.6.7 | MIT OR Apache-2.0 | Clap Contributors |
| `crossterm` | 0.27.0 | MIT | T. Post and Crossterm Contributors |
| `ron` | 0.8.1 | MIT OR Apache-2.0 | Ron Contributors |
| `serde` | 1.0.229 | MIT OR Apache-2.0 | Erick Tryzelaar, David Tolnay |
| `toml` | 0.8.23 | MIT OR Apache-2.0 | Toml Contributors |
| `zstd` | 0.13.4 | BSD-3-Clause | Alexandre Bury |
| `signal-hook` | 0.3.18 | MIT OR Apache-2.0 | Michal Vaner, Thomas Himmelstoss |

> **Note**: Transitive dependencies are not listed here; only direct dependencies from `Cargo.toml` are shown. `zstd` compiles in the C `zstd` library through `zstd-sys`. Generate the full graph with licenses via `cargo-license` or `cargo tree`. Dev-dependencies (`naga`, `tempfile`) are test-only and not distributed.

---

## 3. Graphics Dependencies (`graphics` feature)

Optional crates, built only with the `graphics` feature (the window renderer).

| Crate | Version | License | Copyright Holder |
|-------|---------|---------|------------------|
| `winit` | 0.30.5 | Apache-2.0 | The winit contributors |
| `softbuffer` | 0.4.8 | MIT OR Apache-2.0 | Softbuffer Contributors |
| `fontdue` | 0.6.1 (patched, see below) | MIT | Joe C (mooman219) |
| `image` | 0.25.10 | MIT OR Apache-2.0 | The image-rs Developers |
| `raw-window-handle` | 0.5.2 | MIT OR Apache-2.0 OR Zlib | Osspial |
| `wgpu` | 31.0.1 | MIT OR Apache-2.0 | The gfx-rs developers |
| `pollster` | 1.0.3 | MIT OR Apache-2.0 | Joshua Barretto |

> **fontdue**: built from the vendored copy in `patched-fontdue/fontdue-0.6.1` (`[patch.crates-io]` in `Cargo.toml`), with one fix: a zero glyph id no longer panics in `NonZeroU16::new_unchecked`. Version 0.6.1 is MIT only (later versions are dual-licensed). Its license text is `patched-fontdue/fontdue-0.6.1/LICENSE`; the bundled third-party licenses are in `patched-fontdue/fontdue-0.6.1/licenses/`.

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

None bundled; all PNGs under `assets/sprites/` are Starstrata-authored.

---

## 6. How to Update This File

**Whenever a crate is added, removed, or version-bumped in `Cargo.toml` / `Cargo.lock`:**

1. Update its row in **Section 2** (always built) or **Section 3** (`graphics` feature).
2. Re-check the license and authors: `cargo metadata --format-version 1 --features graphics` lists both for every package.
3. Update this file **in the same PR** as the `Cargo.lock` change.

---

*Last updated: 2026-12-07.*
