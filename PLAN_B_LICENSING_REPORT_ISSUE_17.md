# Starstrata — Plan B Licensing & Legal Compliance Report (Issue #17)

**Role:** Explorer / Licensing-Legal (Plan B: CPU softbuffer renderer)  
**Repo:** https://github.com/BenAgentCodingAccount/starstrata  
**Local path:** C:\devel\starstrata  
**Date:** Fri Nov 06 2026  
**Status:** Research & design only — NO source files modified  
**GitHub posting:** No `gh` CLI / `GITHUB_TOKEN` available in this environment. Report committed to `PLAN_B_LICENSING_REPORT_ISSUE_17.md` for manual posting to issue #17 with label `[subagent: explorer, plan-b-licensing]`.

---

## Executive Summary

| Finding | Verdict |
|---------|---------|
| Current dependency license surface (Cargo.toml/Cargo.lock + crates.io) | All permissive (MIT / Apache-2.0 / Zlib dual) — no copyleft |
| Proposed Plan B dependency license surface (softbuffer, fontdue, tiny-skia, winit, image) | All permissive (MIT / Apache-2.0 / Zlib / BSD-3-Clause) — no copyleft |
| License compatibility with existing stack | **Fully compatible** — no conflicts |
| Copyleft (GPL/LGPL/AGPL) risk in proposed stack | **None detected** |
| Font licensing risk | Manageable — OFL 1.1 recommended; avoid GPL/proprietary |
| Biggest gap | No LICENSE file, no THIRD_PARTY_NOTICES.md, no attribution docs exist yet |

**Bottom line:** Adding the proposed Plan B dependencies (softbuffer, fontdue, tiny-skia, winit, image) carries **no copyleft risk** and **no license incompatibility** with the existing stack. The primary legal work is **attribution**: adding a LICENSE file for the project, a THIRD_PARTY_NOTICES file, and bundling font license files with any OFL fonts.

---

## (a) Current Dependency License Inventory

Source: `Cargo.toml` (direct deps) + `Cargo.lock` (resolved versions, confirmed line-by-line) + crates.io verification.  
Note: `Cargo.lock` does NOT embed license fields; licenses were verified per-crate from crates.io.

| Crate | Version (lock) | Role | License (verified) | Copyleft? | Notes |
|-------|---------------|------|-------------------|-----------|-------|
| bevy_ecs | 0.13.2 | ECS (simulation) | MIT OR Apache-2.0 | No | Bevy ecosystem standard dual license |
| clap | 4.6.7 | CLI argument parsing | MIT OR Apache-2.0 | No | `--features ["derive"]` |
| crossterm | 0.27.0 | Terminal I/O (current renderer) | MIT | No | Current Phase 1 renderer |
| ron | 0.8.1 | Data serialization | Apache-2.0 AND MIT (dual) | No | |
| serde | 1.0.229 | Serialization framework | MIT OR Apache-2.0 | No | `--features ["derive"]` |
| toml | 0.8.23 | TOML parser | MIT OR Apache-2.0 | No | |
| signal-hook | 0.3.18 | Unix signal handling | MIT OR Apache-2.0 | No | |
| tempfile | 3.27.0 | Temp files | MIT OR Apache-2.0 | No | Dev-dependency only (tests) |

**All current deps are permissive.** No GPL/LGPL/AGPL. Attribution required: copyright notice + permission notice included in copies/substantial portions (MIT), or license copy + change notices (Apache-2.0).

---

## (b) Proposed Plan B Dependency License Inventory

Source: crates.io JSON API (`https://crates.io/api/v1/crates/{name}/{version}`), verified live. Compatibility flag assumes the project adopts MIT or Apache-2.0 as its own license (most permissive choice, compatible with everything listed).

| Crate | Version | Role | License (verified crates.io) | Compatible w/ MIT/Apache-2.0? | Copyleft? | Compatibility Flag |
|-------|---------|------|-----------------------------|-------------------------------|-----------|-------------------|
| softbuffer | 0.4.8 | CPU window presentation (no GPU) | MIT OR Apache-2.0 | Yes | No | ✅ Green |
| fontdue | 0.9.5 | CPU TTF/OTF rasterizer (headless) | MIT OR Apache-2.0 OR Zlib | Yes | No | ✅ Green |
| tiny-skia | 0.12.0 | CPU 2D vector rendering | BSD-3-Clause | Yes | No | ✅ Green |
| winit | 0.30.13 | Cross-platform window creation | Apache-2.0 | Yes | No | ✅ Green |
| image | 0.25.10 | PNG/image decode for sprites | MIT OR Apache-2.0 | Yes | No | ✅ Green |

**All proposed Plan B deps are permissive.** No GPL/LGPL/AGPL. Fully compatible with the existing MIT/Apache-2.0 stack and mutually compatible with each other.

---

## (c) Font Licensing Recommendations

If bundling fonts with `fontdue` (or any text-rendering path), font files are creative works separate from the `fontdue` crate license. The crate being MIT/Apache/Zlib does NOT license the font files themselves.

### Recommended license: SIL Open Font License (OFL) 1.1
- Designed specifically for fonts; widely used and community-approved.
- Permits free use, modification, and redistribution; fonts can be bundled in apps/games.
- **Key conditions:**
  1. The font (or a modified version) cannot be sold *by itself* — must be distributed as part of a larger software product (a game qualifies).
  2. If you distribute the font, you must include the copyright notice and license file (`OFL.txt`) alongside it.

### OFL-compliant bundled font candidates (recommended)
- **Fira Sans** (OFL 1.1)
- **JetBrains Mono** (OFL 1.1) — good for debug/monospace overlay
- **Inconsolata** (OFL 1.1)
- **Source Sans Pro** (OFL 1.1)
- **DejaVu** (own permissive license, Bitstream Vera-derived — acceptable alternative)

### What to avoid
- **Proprietary/commercial desktop fonts** (e.g., Adobe Fonts, MyFonts, most licensed typefaces) — require a separate embedded-app embedding license before bundling.
- **GPL-licensed fonts** — copyleft could impose source-disclosure obligations on the game.

### Practical checklist for Starstrata (`assets/fonts/`)
1. Pick an OFL 1.1 font for `assets/fonts/default.ttf`.
2. Commit the font file **and** its `OFL.txt` license + copyright notice under `assets/fonts/`.
3. List the bundled font (author + license + OFL.txt reference) in `THIRD_PARTY_NOTICES.md`.
4. If a designer wants a specific non-OFL font, procure an embedding license before bundling.

---

## (d) Copyleft Risk Assessment

| Risk category | Finding | Risk level |
|---------------|---------|------------|
| GPL crates (current or proposed) | None | None |
| LGPL crates | None | None |
| AGPL crates | None | None |
| GPL fonts | None in stack; avoid if bundling | Low (avoidable) |
| Proprietary fonts | Avoid if bundling | Low (avoidable) |
| Project-owned assets (custom sprites/TTF authored in-house) | Starstrata owns copyright — choose license | None |
| WGSL/custom shaders (if authored) | Starstrata owns copyright | None (we control it) |

**Overall copyleft risk: None.** Every crate in both the current and proposed stacks is under a permissive license (MIT, Apache-2.0, Zlib, or BSD-3-Clause).

---

## (e) Attribution / Notice Requirements

### Current state of repo (verified)
- **No `LICENSE` file** at repo root.
- **No `THIRD_PARTY_NOTICES.md`** exists.
- **No `NOTICE` or `COPYING` files exist.**
- `README.md` has no attribution section.

### What each license requires
- **MIT:** Copyright notice and permission notice must be included in all copies or substantial portions of the software.
- **Apache-2.0:** Must include a copy of the license, state changes to modified files, and retain copyright/patent/trademark notices. Includes express patent grant.
- **Zlib:** Acknowledgment in product documentation appreciated but not required; altered source versions must be plainly marked.
- **BSD-3-Clause:** Copyright notice, conditions list, and disclaimer must be reproduced in distributions.
- **OFL 1.1 (bundled fonts):** Include `OFL.txt` license file + copyright notice alongside the font file(s); font cannot be sold standalone.

### Recommended actions
1. **Add `LICENSE`** at repo root (choose MIT or Apache-2.0 — both compatible with all deps). Consider `LICENSE-MIT` + `LICENSE-APACHE` dual licensing to match the dependency ecosystem convention.
2. **Add `THIRD_PARTY_NOTICES.md`** listing:
   - All crates (current + proposed) with licenses and copyright holders
   - All bundled fonts with `OFL.txt` references
   - SDL2/zlib notice (if SDL2 ever considered)
3. **Add attribution section to `README.md`** pointing to `THIRD_PARTY_NOTICES.md`.
4. **Bundle `OFL.txt`** with any OFL font in `assets/fonts/`.
5. Apply the chosen project license header to all new source files (including any new render/graphics layer under `src/graphics/` or `src/render/softbuffer/`, outside `starstrata_core` per AGENTS.md Rule #1).

---

## (f) Asset Licensing (PNG sprites, TTF fonts bundled in assets/)

### PNG sprites (`assets/sprites/`)
- The `image` crate (MIT OR Apache-2.0) only covers *decoding/encoding* library code — it does **not** license the image *content*.
- If PNG sprites are **authored in-house** by Starstrata contributors: Starstrata owns copyright; license under the project license (MIT/Apache-2.0).
- If PNG sprites are **third-party**: each sprite set needs its own license review. Common game-asset licenses (CC-BY, CC0, proprietary asset-store licenses) have different attribution/redistribution requirements. CC-BY requires attribution; CC0 is public-domain-equivalent; proprietary licenses may restrict redistribution or require an embedded-app license.
- Bundle a per-asset license/attribution file in `assets/sprites/` and list in `THIRD_PARTY_NOTICES.md` if third-party.

### TTF fonts (`assets/fonts/`)
- Fonts are separate creative works; the `fontdue` crate license does not cover font files.
- Use OFL 1.1 fonts (see section c) and bundle `OFL.txt` + copyright notice.
- Do NOT bundle proprietary desktop fonts or GPL fonts without a separate embedding license.

### General asset guidance
- Keep an `assets/LICENSES/` or per-directory `LICENSE.txt` for each third-party asset pack.
- Record source URL + license + author for every bundled asset in `THIRD_PARTY_NOTICES.md`.
- Avoid assets with "non-commercial" (CC-BY-NC) or "no-derivatives" (CC-BY-ND) terms if the game may be sold or assets modified/packed into atlases.

---

## (g) Actionable Checklist Before Adding Plan B Deps

### Pre-dependency legal steps (P0)
- [ ] Add `LICENSE` file at repo root (MIT or Apache-2.0; consider dual `LICENSE-MIT`/`LICENSE-APACHE`)
- [ ] Add `THIRD_PARTY_NOTICES.md` with all crate + font attributions
- [ ] Add attribution section to `README.md` pointing to `THIRD_PARTY_NOTICES.md`
- [ ] Choose OFL 1.1 font for `assets/fonts/default.ttf`
- [ ] Commit font file + `OFL.txt` + copyright notice under `assets/fonts/`
- [ ] Decide project license (MIT vs Apache-2.0) and apply to all new source files including any new render layer

### If bundling third-party sprites/assets
- [ ] Review each PNG sprite pack's license (CC-BY/CC0/proprietary)
- [ ] Bundle per-asset license files under `assets/sprites/`
- [ ] List third-party assets in `THIRD_PARTY_NOTICES.md`
- [ ] Avoid CC-BY-NC / CC-BY-ND if commercial distribution or atlas packing is planned

### Ongoing compliance
- [ ] Pin exact crate versions in `Cargo.toml`
- [ ] Run `cargo audit` in CI
- [ ] Re-verify licenses on any crate version bump

---

## (h) AGENTS.md / CLAUDE.md Compliance

Reviewed `AGENTS.md` and `CLAUDE.md` — neither file contains licensing restrictions or license mandates. They govern architecture (pure simulation decoupling, fixed ticks, ECS design) and coding standards, not licensing. Adding Plan B dependencies to a new render/graphics layer (outside `starstrata_core`/`game/`) is architecturally compliant with Rule #1 (Zero Graphics / Viewport Leakage).

No proposed dependency conflicts with existing MIT/Apache-2.0 deps. All are permissive and mutually compatible.

---

## Summary of Recommendations

| Priority | Action |
|----------|--------|
| P0 | Add `LICENSE` (MIT or Apache-2.0) at repo root |
| P0 | Add `THIRD_PARTY_NOTICES.md` for crates + fonts |
| P0 | Bundle OFL font + `OFL.txt` under `assets/fonts/` |
| P1 | Add README attribution section |
| P1 | Review + license any third-party sprite assets |
| P2 | Run `cargo audit` in CI; pin exact crate versions |

**No copyleft risk. No license conflicts. Proceed with Plan B dependency introduction subject to the attribution checklist above.**

---

**To post on GitHub:** Copy this report to a comment on issue #17, apply label `[subagent: explorer, plan-b-licensing]`. No GitHub credentials available in this environment (no `gh` CLI, no `GITHUB_TOKEN` env var); report is saved locally at `PLAN_B_LICENSING_REPORT_ISSUE_17.md`. No source files were modified.
