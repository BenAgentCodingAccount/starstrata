# Security Audit Report — Custom 2D Graphics Engine (Issue #17)

**Project:** Starstrata (`https://github.com/BenAgentCodingAccount/starstrata`, local `C:\devel\starstrata`)
**Auditor role:** hunter / security-audit
**Label for GitHub comment:** `[subagent: hunter, security-audit]`
**Date:** Fri Nov 06 2026
**Status:** Research & design only — no code changes made. NO source files were modified.

---

## Scope & Methodology

Reviewed files:
- `src/main.rs` — signal handling (SIGINT/SIGTERM via `signal-hook` flag::register at lines 25-26), fixed-timestep game loop, raw terminal mode entry
- `src/render/terminal.rs` — crossterm raw mode, alternate screen buffer, `RawGuard`/`TerminalRenderer` RAII cleanup
- `src/render/input.rs` — input polling, raw-mode assumption
- `src/render/viewport.rs` — viewport dimension clamping
- `src/render/mod.rs` — render module re-exports
- `Cargo.toml` — current dependencies (bevy_ecs, clap, crossterm, ron, serde, toml, signal-hook; **zero GPU/windowing deps**)
- `Cargo.lock` — confirmed no wgpu/winit/naga/glyphon/pixels/softbuffer present
- `docs/ASSET_PIPELINE_PLAN.md` — Issue #17 design plan (wgpu/glyphon/winit/fontdue/softbuffer options, asset loading, headless strategy, font licensing)

Context from AGENTS.md: Rule #1 (pure simulation decoupling), Rule #2 (fixed ticks, no dt in core), Rule #3 (ECS data-driven). The 2D engine must live in a new render/graphics layer separate from `game/`.

Current dependency surface: **crossterm only** — terminal I/O, no GPU, no windowing, no shaders, no asset file loading beyond TOML options.

---

## (a) Threat Model

### Assets / Trust Boundaries

| Boundary | Trusted? | Notes |
|----------|----------|-------|
| Game simulation (`game/`) | Yes | Pure Rust, no GPU/windowing deps (Rule #1) |
| Terminal renderer (`render/terminal.rs`) | Yes | crossterm, local TTY only |
| New 2D graphics engine layer | **New trust boundary** | wgpu/winit/naga/glyphon — native code, GPU drivers, shader compiler, image/font decoders |
| Asset files (`assets/`) | **Untrusted** | PNG sprites, TTF fonts, WGSL shaders, RON tile defs — loaded from disk at runtime |
| GPU driver / kernel | **Partially trusted** | wgpu submits command buffers to vendor drivers (Vulkan/Metal/DX12/GL); driver bugs are exploitable |
| OS windowing / display server | **Partially trusted** | winit talks to X11/Wayland/Win32/Cocoa; fullscreen, cursor capture, input interception |

### Threat Actors

1. **Local malicious asset author** — supplies crafted PNG/font/shader to trigger decoder bugs, path traversal, or GPU memory corruption.
2. **Local malicious user** — runs starstrata with attacker-controlled `assets/` dir or `STARSTRATA_ASSETS_DIR` env var; attempts sandbox escape via GPU driver.
3. **Remote supply-chain attacker** — compromises wgpu/winit/naga/glyphon crates or their transitive deps on crates.io.
4. **Co-resident process** — GPU timing/side-channel attacks via shared VRAM (less relevant for single-player local game, but relevant if compute shaders are exposed).

### Security Goals

- **Confidentiality:** No leakage of GPU memory contents across process boundaries; no shader-based memory disclosure.
- **Integrity:** Simulation state not corrupted by renderer; terminal state restored on crash/signal.
- **Availability:** No unbounded GPU memory/framebuffer growth; no GPU DoS via compute shaders; no windowing resource exhaustion.
- **Sandbox containment:** Renderer compromise (e.g. via shader or image decoder) must not escape to host filesystem or other processes.

---

## (b) Detailed Findings Table

| # | File:line (equiv.) | Issue | Severity | Mitigation |
|---|--------------------|-------|----------|------------|
| 1 | `src/main.rs:25-26` + new GPU layer | **Signal handler vs GPU window init interference.** `signal_hook::flag::register(SIGINT/SIGTERM)` sets an atomic flag checked in the game loop (`main.rs:72`). winit's event loop is blocking; GPU device/window creation (wgpu `request_device`, `create_surface`) is synchronous and can block for seconds. If a signal arrives during window/device init, the handler sets the flag but the blocking GPU call may not check it, delaying shutdown. Worse, if the process is killed (SIGKILL) or crashes during GPU init, neither the `RawGuard` (main.rs:52) nor any wgpu device cleanup runs → terminal left in raw mode/alternate screen, orphaned GPU context. | **High** | Do not perform blocking GPU/window init inside `run_game_loop` after raw-mode entry without a signal-aware wrapper. Initialize the graphics context *before* entering raw mode, or run window creation on a dedicated thread that can be aborted. Ensure `wgpu::Device`/`Surface` and window are wrapped in RAII guards that clean up on drop, and call `terminal::disable_raw_mode()`/`leave()` in a signal handler or `Drop` (see PHASE1_ASSESSMENT P0 item). |
| 2 | New `render/wgpu/` (none yet) | **WGSL shader source injection via assets.** Per `ASSET_PIPELINE_PLAN.md`, shaders may be loaded from `assets/` and compiled by naga/wgpu at runtime. Malicious WGSL can attempt out-of-bounds buffer/texture reads, excessive register/threadgroup usage, or infinite loops. naga validates WGSL but validation bugs exist historically; wgpu trusts validated shaders to the driver. | **High** | Treat WGSL as untrusted input. Compile shaders at build time (embed via `include_str!`) rather than runtime loading where possible. If runtime shaders are required, sandbox compilation (separate process or seccomp), enforce shader complexity limits (max instructions, max workgroup size, no `storage` buffers unless needed), and validate with naga before passing to wgpu. Never allow user-supplied shaders to bind host-visible storage buffers. |
| 3 | New asset loader (none yet) | **Path / directory traversal in asset loading.** `ASSET_PIPELINE_PLAN.md` §(c) proposes resolving `assets/` via cwd, `../assets`, and `STARSTRATA_ASSETS_DIR` env var without sanitization. An attacker controlling the env var or a relative asset path could read arbitrary files (e.g. `../../../etc/passwd`, `~/.ssh/id_rsa`) via `..` components. | **High** | Canonicalize and confine all asset paths to the `assets/` directory: reject any resolved path outside the asset root, reject `..` components, ignore `STARSTRATA_ASSETS_DIR` unless it resolves inside an allowlist, and use `std::fs::canonicalize` with prefix check. Prefer embedded assets (`include_dir!` / `include_bytes!`) for MVP to eliminate disk-based traversal entirely. |
| 4 | New asset loader (none yet) | **Oversized / decompression-bomb assets.** PNG sprites and TTF fonts are decoded by the `image` crate and `fontdue`/`ab_glyph`. A crafted PNG (e.g. 100k×100k declared dimensions, highly compressed IDAT) or TTF can cause massive memory allocation → OOM kill. Sprite atlas growth (§(b)) and fixed 1024×1024/2048×2048 atlas assumptions have no documented cap. | **High** | Enforce hard limits at decode time: max image dimensions (e.g. 2048×2048), max decoded byte size, max atlas size, max sprites per atlas, max framebuffer dimensions. Reject assets exceeding limits with a clear error before allocation. Use `image::io::Reader::with_limits` or equivalent. Cap sprite atlas entries and total texture memory (e.g. 256 MB). |
| 5 | New wgpu/glyphon layer (none yet) | **Compute shader abuse / GPU DoS.** If compute shaders are exposed (wgpu `ComputePass`), a malicious shader can run long-running kernels, exhaust GPU threadgroup resources, or perform GPU-based password cracking / crypto mining. wgpu has no built-in timeout for command execution. | **Medium** | Do not expose compute shaders in MVP. If needed later, run compute in a separate, short-lived queue with explicit fence timeouts, cap dispatch sizes, and avoid exposing storage buffers to untrusted shaders. |
| 6 | New winit/wgpu layer (none yet) | **GPU driver attack surface.** wgpu submits command buffers to vendor GPU drivers (Vulkan/Metal/DX12/GL). Drivers have a history of memory-corruption vulnerabilities reachable via shader compilation and buffer/texture operations. This is entirely absent from the current crossterm-only surface. | **Medium** | Prefer the CPU/offscreen backend (softbuffer + fontdue) as MVP per `ASSET_PIPELINE_PLAN.md` §(e); defer wgpu to Phase 2D. When wgpu is added, use the debug device (`device.limits`, validation layers), keep wgpu/naga pinned to patched versions, and run GPU init in a dedicated context with minimal driver feature set. |
| 7 | New winit layer (none yet) | **Fullscreen exclusive mode & cursor capture.** winit supports `Fullscreen::Exclusive` and cursor grabbing/hiding. Malicious or buggy code could trap the cursor, prevent window switching, or interrupt other sessions. Input interception (keylogger-like capture) is possible if the renderer grabs all input events. | **Medium** | Avoid exclusive fullscreen in MVP; use windowed fullscreen/borderless. Never capture/hide the cursor without an explicit, revocable user action and an escape key (e.g. Esc). Forward all input to the simulation only via the existing `poll_input` mapping; do not log raw keys. |
| 8 | New offscreen/headless path (none yet) | **Headless / windowless wgpu sandbox escape.** `garasu::headless` / windowless wgpu creates GPU contexts without a display server. If the GPU driver runs in-process with the same privileges, a driver exploit via shader compilation could escape the renderer sandbox (there is none today — single process). No sandboxing (seccomp, container, separate process) is planned. | **Medium** | Run headless rendering in a separate process or container with no filesystem access beyond `assets/`. For CI, prefer the CPU offscreen path (`image` buffer + fontdue) which needs no GPU context at all. |
| 9 | New wgpu/glyphon layer (none yet) | **GPU memory / texture resource exhaustion.** Unbounded texture memory: each sprite atlas entry, glyph atlas (glyph_brush dynamic LRU), and framebuffer allocates GPU memory. No quota documented. At 4K resolution a single framebuffer is ~32 MB; multiple buffers + atlas can exhaust VRAM on integrated GPUs. | **Medium** | Set per-context GPU memory budgets; cap atlas dimensions; cap glyph cache size; evict LRU; reuse framebuffers on resize instead of reallocating; validate `SurfaceConfiguration` size against a max (e.g. 4096×4096). |
| 10 | New glyph/font path (none yet) | **Malicious font file.** TTF/OTF parsing (fontdue/ab_glyph/rustbuzz via glyphon/cosmic-text) has a history of parser bugs (out-of-bounds reads, integer overflows in glyph tables). A crafted font could achieve RCE in the font parser. | **Medium** | Parse fonts in a restricted context; prefer `fontdue` (no_std, minimal, auditable) over unmaintained `rusttype` (already flagged in plan). Validate font file size before parsing. Bundle only OFL fonts with license notices (§(f)). |
| 11 | `src/main.rs:25-26` (existing) | **Existing signal-handling debt (PHASE1_ASSESSMENT Rank 1, Critical).** `RawGuard`/`TerminalRenderer` Drop doesn't run on SIGINT/SIGTERM because `signal_hook::flag::register` only sets a flag; the loop checks it at `main.rs:72` but if blocked in terminal I/O or GPU calls, raw mode persists after Ctrl-C. Adding GPU context makes this worse (two cleanup systems to coordinate). | **High (existing, exacerbated)** | Implement proper signal handler (PHASE1ASSESSMENT P0) that calls `leave()`/`disable_raw_mode()` and drops GPU resources on signal. Coordinate terminal restore + GPU shutdown in one cleanup path. |
| 12 | New dependency set (none yet) | **Supply-chain risk: wgpu/naga/winit/glyphon transitive deps.** wgpu pulls `ash` (Vulkan bindings), `raw-window-handle`, `raw-window-handle` ecosystem, `parking_lot`, `futures`, etc. naga is a shader compiler with its own dep tree. glyphon pulls `cosmic-text`, `rustbuzz`, `etagere`, `fontdue`. Each is a supply-chain entry point. | **Medium** | Pin exact versions in Cargo.toml; run `cargo audit` periodically; vendor critical crates or use `cargo-crev`/crev reviews; minimize feature flags (e.g. only Vulkan backend if Linux-only); prefer actively maintained crates (wgpu, naga, winit, glyph_brush are active; rusttype is not — already flagged). |

---

## (c) Supply Chain Analysis

### Current dependency surface (baseline)
`Cargo.toml`: bevy_ecs 0.13, clap 4, crossterm 0.27, ron 0.8, serde 1, toml 0.8, signal-hook 0.3. All are mature, actively maintained, with small transitive trees. **No GPU, no windowing, no image/font/shader crates.**

### Proposed new dependencies (per issue #17 plan)
| Crate | Role | Maturity / maintenance | Risk notes |
|-------|------|------------------------|------------|
| **wgpu** | GPU abstraction (Vulkan/Metal/DX12/GL) | Actively maintained, large community | Huge transitive tree (`ash`, `raw-window-handle`, `parking_lot`, `futures`, `log`). Driver-facing; historically the largest new attack surface. Check `cargo audit` for advisories. |
| **naga** | WGSL → backend shader compiler | Actively maintained (wgpu org) | Shader compiler; validation bugs reachable via WGSL input. |
| **winit** | Cross-platform window creation | Actively maintained | Windowing IPC, native window handles, X11/Wayland/Win32/Cocoa surface creation. |
| **glyphon** | wgpu text rendering | Newer, actively developed | Pulls `cosmic-text`, `rustbuzz` (shaping), `etagere` (atlas packing). Shaping engine complexity. |
| **glyph_brush** | GPU glyph atlas (alternative) | Actively maintained | Builds on `ab_glyph`. |
| **fontdue** | CPU TTF rasterizer (headless) | Actively maintained, fast, no_std | Smallest attack surface for fonts; preferred for offscreen path. |
| **image** | PNG decode | Actively maintained | Decoder attack surface (decompression bombs). |
| **softbuffer** | CPU window presentation | Maintained | Zero-GPU; good for MVP/headless. |

### Known-vulnerability posture
No `cargo audit` was run (no network/audit tooling assumed). Historically, wgpu, winit, naga, and image have had CVEs (mostly driver/parser memory corruption). The current crossterm-only stack has a far smaller CVE surface. **Adding wgpu/winit/naga roughly multiplies the transitive dependency count and CVE exposure.**

### Recommendation for supply-chain hygiene
- Pin all crates to exact versions (no `*` or caret where avoidable).
- Run `cargo audit` in CI; fail build on advisories.
- Prefer the **softbuffer + fontdue** MVP path (zero GPU, minimal deps) and defer wgpu until Phase 2D, reducing initial supply-chain exposure.
- If wgpu is adopted, enable only needed backends/features (e.g. `wgpu { default-features = false, features = ["vulkan"] }` on Linux) to shrink the dep tree.

---

## (d) Recommendations

### 1. Do not add GPU/windowing deps to MVP
Per `docs/ASSET_PIPELINE_PLAN.md` §(e), start with **softbuffer + fontdue** (pure CPU, no GPU context, headless-viable). This avoids wgpu/naga/winit/glyphon entirely for the MVP and keeps the attack surface close to the existing crossterm renderer. Add wgpu only in Phase 2D when GPU acceleration is genuinely required.

### 2. Fix signal handling before adding GPU (P0)
The PHASE1_ASSESSMENT already flags the missing SIGINT handler as Critical. Implement it **before** introducing any graphics layer:
- `signal_hook` handler that invokes terminal `leave()`/`disable_raw_mode()` AND drops GPU/window resources.
- Coordinate cleanup so raw mode, alternate screen, wgpu device/surface, and winit window are all torn down on signal.
- Do not block on GPU init after entering raw mode.

### 3. Asset-loading hardening (if/when assets are loaded from disk)
- Confine all asset paths to `assets/` root; canonicalize + prefix-check; reject `..`; ignore or strictly validate `STARSTRATA_ASSETS_DIR`.
- Prefer embedded assets (`include_bytes!` / `include_dir!`) for MVP — eliminates traversal and tampering.
- Enforce decode limits: max dimensions, max decoded bytes, max atlas size, max sprite count, max framebuffer resolution.
- Validate fonts before parsing; bundle only OFL fonts with license notices.

### 4. Shader security (if wgpu + WGSL adopted)
- Embed shaders at build time (`include_str!`) rather than loading from disk at runtime.
- If runtime shaders are unavoidable: compile via naga in a sandboxed process; enforce instruction/workgroup limits; never expose host-visible storage buffers to untrusted shaders; disable compute shaders in MVP.

### 5. Resource-exhaustion guardrails
- Cap GPU texture memory (e.g. 256 MB total), atlas dimensions, sprite/atlas entry count, glyph cache size.
- Cap framebuffer size (e.g. 4096×4096); reuse on resize.
- Reject assets exceeding limits before allocation.

### 6. Window/input security (if winit adopted)
- Avoid exclusive fullscreen; use windowed/borderless fullscreen.
- Never grab/hide cursor without explicit, revocable user action + escape key.
- Route all input through the existing `poll_input`/`map_key` mapping; no raw key logging.

### 7. Headless/CI strategy
- Use the CPU offscreen path (`image::RgbaImage` buffer + fontdue) for CI snapshot tests — no window, no GPU, no winit.
- If windowless wgpu is used, run it in a separate process/container with no host filesystem access.

### 8. Dependency governance
- `cargo audit` in CI; pin versions; minimize feature flags.
- Avoid unmaintained crates (rusttype already flagged in plan — do not use).

### 9. Architectural compliance (AGENTS.md)
- Keep the new graphics layer entirely outside `starstrata_core`/`game/` (Rule #1).
- Renderer consumes read-only simulation snapshots (Rule #1).
- No frame delta-time into core (Rule #2).
- Fixed ticks only; deterministic render order (Rules #2, #3).

---

## Closing Note on GitHub Posting

This report is committed to `C:\devel\starstrata/SECURITY_AUDIT_ISSUE_17.md` because no GitHub credentials are available in this environment (the GitHub API returns 404 for `https://api.github.com/repos/BenAgentCodingAccount/starstrata/issues/17`; no `gh` CLI, no `GITHUB_TOKEN`, no stored git credentials were found). To post to issue #17:

1. Copy the contents of `SECURITY_AUDIT_ISSUE_17.md`.
2. Post as a comment on issue #17.
3. Apply the label `[subagent: hunter, security-audit]`.

No source files were modified during this audit.