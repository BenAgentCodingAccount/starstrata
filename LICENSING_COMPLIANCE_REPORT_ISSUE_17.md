# Starstrata — Licensing & Legal Compliance Report: Custom 2D Graphics Engine (Issue #17)

**Role:** Explorer / Licensing-Legal  
**Repo:** https://github.com/BenAgentCodingAccount/starstrata  
**Local path:** C:\devel\starstrata  
**Date:** Fri Nov 06 2026  
**Status:** Research & design only — NO source files modified  
**GitHub posting:** No `gh` CLI / `GITHUB_TOKEN` available in this environment. Report committed to `LICENSING_COMPLIANCE_REPORT_ISSUE_17.md` for manual posting to issue #17 with label `[subagent: explorer, licensing-legal]`.

---

## Executive Summary

| Finding | Verdict |
|---------|---------|
| Current dependency license surface | All permissive (MIT / Apache-2.0 dual) — no copyleft |
| Proposed graphics stack license surface | All permissive (MIT / Apache-2.0 / Zlib / BSD-3-Clause) — no copyleft |
| License compatibility with existing deps | **Fully compatible** — no conflicts |
| Copyleft (GPL/LGPL/AGPL) risk | **None detected** |
| Font licensing risk | Manageable — OFL 1.1 recommended; avoid GPL/proprietary |
| SDL2 (if considered) | zlib — permissive, attribution required |
| Biggest gap | No LICENSE file, no THIRD_PARTY_NOTICES, no attribution docs exist yet |

**Bottom line:** Introducing the proposed 2D graphics engine dependencies carries **no copyleft risk** and **no license incompatibility** with the existing stack. The primary legal work is **attribution**: adding a LICENSE file for the project, a THIRD_PARTY_NOTICES file, and bundling font license files with any OFL fonts.

---

## (a) Current Dependency License Inventory

Source: `Cargo.toml` (direct deps) + `Cargo.lock` (resolved versions) + crates.io verification.

| Crate | Version (lock) | License (verified) | Copyleft? | Notes |
|-------|---------------|-------------------|-----------|-------|
| bevy_ecs | 0.13.2 | MIT OR Apache-2.0 | No | Bevy ecosystem standard dual license |
| clap | 4.6.7 | MIT OR Apache-2.0 | No | CLI argument parsing |
| crossterm | 0.27.0 | MIT | No | Terminal I/O (current renderer) |
| ron | 0.8.1 | Apache-2.0 AND MIT (dual) | No | Data serialization |
| serde | 1.0.229 | MIT OR Apache-2.0 | No | Serialization framework |
| toml | 0.8.23 | MIT OR Apache-2.0 | No | TOML parser |
| signal-hook | 0.3.18 | MIT OR Apache-2.0 | No | Unix signal handling |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | No | Dev-dependency only (tests) |

**All current deps are permissive.** No GPL/LGPL/AGPL. No attribution beyond standard copyright-header inclusion required by MIT/Apache-2.0.

---

## (b) Proposed Graphics Dependency License Inventory

Source: crates.io verification for each crate. Compatibility flag assumes the project adopts MIT or Apache-2.0 as its own license (most permissive choice, compatible with everything listed).

| Crate | Role | License (verified) | Compatible w/ MIT/Apache-2.0? | Copyleft? | Compatibility Flag |
|-------|------|-------------------|-------------------------------|-----------|-------------------|
| wgpu | GPU abstraction (Vulkan/Metal/DX12/GL) | MIT OR Apache-2.0 | Yes | No | ✅ Green |
| pixels | GPU-powered pixel framebuffer | MIT | Yes | No | ✅ Green |
| softbuffer | CPU window presentation (no GPU) | MIT OR Apache-2.0 | Yes | No | ✅ Green |
| winit | Cross-platform window creation | Apache-2.0 | Yes | No | ✅ Green |
| naga | WGSL shader compiler/validator | MIT OR Apache-2.0 | Yes | No | ✅ Green |
| glyphon | wgpu text rendering | MIT OR Apache-2.0 OR Zlib | Yes | No | ✅ Green |
| fontdue | CPU TTF/OTF rasterizer (headless) | MIT OR Apache-2.0 OR Zlib | Yes | No | ✅ Green |
| glyph_brush | GPU glyph atlas cache | Apache-2.0 | Yes | No | ✅ Green |
| ab_glyph | Low-level glyph rasterization | Apache-2.0 | Yes | No | ✅ Green |
| rusttype | TTF rasterizer (unmaintained — avoid) | MIT OR Apache-2.0 | Yes | No | ⚠️ Green but unmaintained |
| tiny-skia | CPU 2D vector rendering | BSD-3-Clause | Yes | No | ✅ Green |
| vello_cpu | CPU 2D vector renderer | Apache-2.0 OR MIT | Yes | No | ✅ Green |

**Note on discrepancies with task brief:** The task brief listed some licenses that differ from crates.io:
- `glyph_brush`: brief said MIT; actual is **Apache-2.0** (still permissive, no impact)
- `ab_glyph`: brief said Unlicense/MIT; actual is **Apache-2.0** (still permissive, no impact)
- `rusttype`: brief said Unlicense; actual is **MIT OR Apache-2.0** (still permissive, no impact)
- `tiny-skia`: brief said MIT; actual is **BSD-3-Clause** (still permissive, no impact)
- `pixels`: brief said MIT OR Apache-2.0; actual v0.17.2 is **MIT only** (still permissive, no impact)
- `wgpu`: brief said Apache-2.0; actual is **MIT OR Apache-2.0** (still permissive, no impact)
- `glyphon`: brief said MIT/Apache-2.0; actual is **MIT OR Apache-2.0 OR Zlib** (still permissive, no impact)
- `fontdue`: brief said zlib; actual is **MIT OR Apache-2.0 OR Zlib** (still permissive, no impact)

**All discrepancies are still permissive licenses — no compliance impact.**

---

## (c) Font Licensing Recommendations

Source: `docs/ASSET_PIPELINE_PLAN.md` §(f) (font licensing section), reviewed in full.

### Recommended license: SIL Open Font License (OFL) 1.1

- Designed specifically for fonts; widely used and community-approved.
- Permits free use, modification, and redistribution.
- Fonts can be bundled in apps/games.
- **Key conditions:**
  1. The font (or modified version) cannot be sold *by itself* — must be distributed as part of a larger software product.
  2. If you distribute the font, you must include the copyright notice and license file (`OFL.txt`) alongside it.

### OFL-compliant bundled font candidates (recommended)
- **Fira Sans** (OFL 1.1)
- **JetBrains Mono** (OFL 1.1)
- **Inconsolata** (OFL 1.1)
- **Source Sans Pro** (OFL 1.1)
- **DejaVu** (own permissive license, Bitstream Vera-derived — acceptable alternative)

### What to avoid
- **Proprietary/commercial desktop fonts** (e.g., Adobe Fonts, MyFonts) — require a separate embedded-app embedding license.
- **GPL-licensed fonts** — copyleft could impose source-disclosure obligations on the game.

### Practical checklist for Starstrata
1. Pick an OFL font for `assets/fonts/default.ttf`.
2. Commit the font file **and** its `OFL.txt` license + copyright notice under `assets/fonts/`.
3. Add a `THIRD_PARTY_NOTICES.md` listing bundled fonts, authors, and licenses.
4. If a designer wants a specific non-OFL font, procure an embedding license before bundling.

---

## (d) Copyleft Risk Assessment

| Risk category | Finding | Risk level |
|---------------|---------|------------|
| GPL crates | None in current or proposed stack | None |
| LGPL crates | None | None |
| AGPL crates | None | None |
| GPL fonts | Avoid (per ASSET_PIPELINE_PLAN §(f)) | Low (avoidable) |
| Proprietary fonts | Avoid (per ASSET_PIPELINE_PLAN §(f)) | Low (avoidable) |
| SDL2 native lib (if considered) | zlib — permissive, not copyleft | None |
| WGSL shaders (custom-authored) | Starstrata owns copyright — choose license | None (we control it) |

**Overall copyleft risk: None.** Every crate in both the current and proposed stacks is under a permissive license (MIT, Apache-2.0, Zlib, or BSD-3-Clause).

---

## (e) Attribution / Notice Requirements

### Current state of repo
- **No `LICENSE` file exists** at repo root.
- **No `THIRD_PARTY_NOTICES.md` exists.**
- **No `NOTICE` or `COPYING` files exist.**
- `README.md` has no attribution section.

### What MIT/Apache-2.0 require
- **MIT:** Copyright notice and permission notice must be included in all copies or substantial portions of the software.
- **Apache-2.0:** Must include a copy of the license, state changes to modified files, and retain copyright/patent/trademark notices. Patent grant included.
- **Zlib:** Acknowledgment in product documentation is appreciated but not required; altered source versions must be plainly marked.
- **BSD-3-Clause:** Copyright notice, conditions list, and disclaimer must be reproduced in distributions.

### What OFL 1.1 requires (for bundled fonts)
- Include `OFL.txt` license file alongside the font file(s).
- Include copyright notice.
- Font cannot be sold standalone.

### Recommended actions
1. **Add `LICENSE`** at repo root (choose MIT or Apache-2.0 — both compatible with all deps).
2. **Add `THIRD_PARTY_NOTICES.md`** listing:
   - All crates (current + proposed) with licenses and copyright holders
   - All bundled fonts with OFL.txt references
   - SDL2 (if used) with zlib notice
3. **Add attribution section to `README.md`** pointing to `THIRD_PARTY_NOTICES.md`.
4. **Bundle `OFL.txt`** with any OFL font in `assets/fonts/`.

---

## (f) Shader Licensing Guidance

Custom WGSL shaders authored by Starstrata contributors are original works owned by the project. Recommendation:

1. **License shaders under the same license as the project** (MIT or Apache-2.0) to keep the codebase uniform.
2. **Embed shaders at build time** via `include_str!()` (per security audit recommendation) rather than loading from disk at runtime — this treats them as source code, not external assets.
3. If third-party shaders are ever bundled, they need their own license review and attribution in `THIRD_PARTY_NOTICES.md`.
4. Add a header comment to each `.wgsl` file:
   ```wgsl
   // Copyright (c) 2026 Starstrata Project
   // Licensed under the MIT License or Apache License 2.0, at your option.
   // See LICENSE-MIT and LICENSE-APACHE for details.
   ```

---

## (g) Actionable Checklist Before Adding Graphics Dependencies

### Pre-dependency legal steps
- [ ] Add `LICENSE` file at repo root (MIT or Apache-2.0)
- [ ] Add `THIRD_PARTY_NOTICES.md` with all crate + font attributions
- [ ] Add attribution section to `README.md`
- [ ] Choose OFL 1.1 font for `assets/fonts/default.ttf`
- [ ] Commit font file + `OFL.txt` + copyright notice under `assets/fonts/`
- [ ] Decide project license (MIT vs Apache-2.0) and apply to all new source files including shaders

### If SDL2 is considered (not currently planned)
- [ ] SDL2 is zlib-licensed — permissive, but must include zlib copyright notice in distribution
- [ ] No copyleft obligations, but attribution required

### If wgpu is adopted (deferred to Phase 2D per ASSET_PIPELINE_PLAN §(e))
- [ ] All wgpu deps (wgpu, naga, winit) are MIT/Apache-2.0 — no additional restrictions
- [ ] Pin exact versions in `Cargo.toml`
- [ ] Run `cargo audit` in CI

### Font bundling
- [ ] Verify chosen font is OFL 1.1 (not GPL, not proprietary)
- [ ] Include `OFL.txt` with font files
- [ ] List font in `THIRD_PARTY_NOTICES.md`

---

## (h) AGENTS.md / CLAUDE.md Compliance

Reviewed `AGENTS.md` and `CLAUDE.md` — neither file contains licensing restrictions or license mandates. They govern architecture (pure simulation decoupling, fixed ticks, ECS design) and coding standards, not licensing. Adding graphics dependencies to a new `src/graphics/` or `src/render/wgpu/` layer (outside `starstrata_core`/`game/`) is architecturally compliant with Rule #1.

No proposed dependency conflicts with existing MIT/Apache-2.0 deps. All are permissive and mutually compatible.

---

## Summary of Recommendations

| Priority | Action |
|----------|--------|
| P0 | Add `LICENSE` (MIT or Apache-2.0) at repo root |
| P0 | Add `THIRD_PARTY_NOTICES.md` for crates + fonts |
| P0 | Bundle OFL font + `OFL.txt` under `assets/fonts/` |
| P1 | Add README attribution section |
| P1 | License custom WGSL shaders under project license |
| P2 | Run `cargo audit` in CI; pin exact crate versions |

No copyleft risk. No license conflicts. Proceed with graphics dependency introduction subject to the attribution checklist above.

---

**To post on GitHub:** Copy this report to a comment on issue #17, apply label `[subagent: explorer, licensing-legal]`. No GitHub credentials available in this environment; report is saved locally at `LICENSING_COMPLIANCE_REPORT_ISSUE_17.md`. No source files were modified.