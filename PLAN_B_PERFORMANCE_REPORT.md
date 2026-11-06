# Plan B Performance Analysis — CPU Softbuffer Renderer (Issue #17)

**Subject:** Performance characteristics of adopting Plan B (CPU softbuffer renderer) for Starstrata issue #17.  
**Repo:** C:\devel\starstrata  
**Files reviewed:** src/main.rs (L50-143), src/render/terminal.rs (L110-158), Cargo.toml, docs/ASSET_PIPELINE_PLAN.md, src/render/viewport.rs, src/launcher/options.rs  
**Constraint honored:** No code files were modified.  

---

## Context from the codebase

- **Tick rate:** `Options.tick_rate` defaults to **10 Hz** (options.rs L25-27). Fixed timestep in main.rs L65-66: `tick_duration = 1s / tick_rate`.
- **Game loop:** main.rs L70-139. `renderer.draw(grid, viewport)` is invoked **every loop iteration**, but the loop is gated by the fixed-tick sleep (L95-99). Effectively one render per tick ≈ **10 FPS render cadence** at default settings (bounded by tick rate, not uncapped).
- **Resolution default:** `(80, 24)` characters (options.rs L29-31), i.e. a text grid, not a pixel viewport.
- **Current renderer:** `TerminalRenderer` (crossterm) builds the whole frame in a buffer and flushes once per draw (terminal.rs L143-157). No GPU, no dirty rects.
- **Plan B (per ASSET_PIPELINE_PLAN.md):** `softbuffer` (presents `&mut [u32]` CPU pixel buffer to a window) + `fontdue` (CPU glyph rasterization) for MVP 2D engine; pure CPU, no GPU context, headless-capable. wgpu deferred to Phase 2D.

---

## (a) Per-frame CPU cost estimates

softbuffer hands the renderer a mutable `&mut [u32]` (RGBA8/BGRA8) pixel buffer. Rasterization (tiny-skia / vello_cpu) writes shapes directly into that buffer; `softbuffer` presents it (a memcpy/upload to the window compositor). There is **no GPU draw call** on the CPU path; cost is dominated by **fill rate (pixels touched)** and **full-buffer clear + present**, not draw-call count.

Assumptions: 32×32 px canonical tile/sprite size, RGBA8 (4 bytes/px), alpha-blended CPU rasterization at ~1–5 ns/px (scalar/vectorized blend), single render thread.

### MVP scale — 10×10 test room, ~100 tiles + 1 player sprite

Logical game area if rendered 1:1 at 32 px/tile ≈ 320×320 px (~100K px). But softbuffer presents to a **window**, so the buffer size = window resolution, not game area. The full buffer is cleared and re-presented every frame regardless of how much of it is occupied.

| Window resolution | Pixels | Buffer (RGBA8) | Clear + present traffic (≈2× buffer) | Rasterize ~100 tiles @32px (~100K px) | Est. per-frame CPU |
|---|---|---|---|---|---|
| 640×480 | 307K | 1.2 MB | ~2.4 MB | ~0.1–0.5 ms | **~0.2–1 ms** |
| 800×600 | 480K | 1.9 MB | ~3.8 MB | ~0.1–0.5 ms | **~0.3–1 ms** |
| 1280×720 | 922K | 3.7 MB | ~7.4 MB | ~0.1–0.5 ms | **~0.5–2 ms** |
| 1920×1080 | 2.07M | 8.3 MB | ~16.6 MB | ~0.1–0.5 ms | **~1–4 ms** |

**MVP verdict:** well under 1 ms at 720p, ~1–4 ms at 1080p. Against a 100 ms tick budget (10 Hz), that is **< 4% of a tick** even at 1080p. Not a concern.

### Production scale — 80×24 viewport (1,920 cells) rendered as pixels

If each cell maps to, say, a 16×16 px tile, the play area is 1280×384 px (~491K px), but again the **full window buffer** is cleared/presented. Cost is set by window resolution, not cell count:

- 1280×720 window: ~0.5–2 ms/frame (same as above).
- Tile fill: 1,920 cells × 256 px = ~491K px ≈ 0.5–2.5 ms rasterization (dominant if tiles cover the screen).

So at 80×24 cell density rendered to a 720p window, expect **~1–4 ms/frame** total. Still fine at 10 Hz; noticeable but acceptable at 60 FPS (uses ~6–24% of a 16.7 ms frame).

### Production scale — 1920×1080 (2M pixels)

- Buffer: 8.3 MB RGBA8. Clear + present ≈ 16 MB/frame.
- Rasterize full-screen tile layer (2M px): ~2–10 ms depending on AA/complexity.
- Total: **~3–12 ms/frame** on one CPU core.
- At 10 Hz: trivial (3–12% of 100 ms tick).
- At 60 FPS: 18–72% of a 16.7 ms frame — **a single core becomes the bottleneck**, leaving little headroom for game logic.

---

## (b) Rendering cadence analysis (10 TPS vs 60 FPS)

The loop draws once per iteration but is rate-limited by the 10 Hz tick sleep (main.rs L88-99). So the effective render cadence is **≈10 FPS**, not uncapped 60 FPS.

| Cadence | Frames/sec | CPU budget per frame (if 1 core devoted to render) | Plan B cost at 1080p | Headroom |
|---|---|---|---|---|
| 10 TPS (default) | 10 | 100 ms | ~3–12 ms | ~90 ms (vast) |
| 60 FPS render | 60 | 16.7 ms | ~3–12 ms | 4–14 ms (tight at 1080p) |

**Key point:** Because Starstrata ticks at 10 Hz and Rule #2 forbids delta-time in the simulation, rendering faster than 10 TPS produces identical frames (the world state only changes on ticks). Uncapped rendering at 60 FPS would redraw the same snapshot ~6 times per tick — wasted CPU. Plan B at 10 Hz is extremely cheap; uncapped 60 FPS at 1080p is where CPU cost becomes material.

**Recommendation:** Cap the render loop to the tick rate (or a small multiple) for the MVP; don't render 60 identical frames per second. This keeps Plan B's CPU cost at ~3–12 ms per 100 ms tick.

---

## (c) Sprite batching / memory bandwidth analysis

### CPU batching vs GPU instanced drawing

On the CPU path there is **no texture bind** (softbuffer has no GPU texture state). "Batching by texture" means grouping sprite draws so you rasterize from one atlas `&[u32]` in system memory at a time — the win is cache locality on the atlas bitmap, not bind avoidance.

Cost model (CPU):
- Per sprite: rasterize sprite pixels into destination buffer with alpha blend. ~2–5 ns/px blended.
- 100 sprites × 32×32 = 102,400 px → **~0.2–0.5 ms**.
- 1,000 sprites × 32×32 = 1,024,000 px → **~2–5 ms**.
- 10,000 sprites → **~20–50 ms** (too much at 60 FPS, OK at 10 Hz).

GPU instanced equivalent: one draw call, GPU parallel blend, ~0.01–0.05 ms regardless of instance count (until fill-rate bound). GPU wins on absolute time, but CPU cost is **sub-millisecond at MVP scale** and only becomes relevant at thousands of entities or full-screen particle-like counts.

Memory bandwidth (full-frame redraw, no dirty rect):
- Every frame: read old buffer + write new buffer + present upload ≈ 2–3× buffer size.
- 720p: ~7–11 MB/frame → at 10 Hz = **70–110 MB/s**; at 60 FPS = **0.4–0.7 GB/s**. Trivial.
- 1080p: ~16–25 MB/frame → at 10 Hz = **160–250 MB/s**; at 60 FPS = **1–1.5 GB/s**. Within DDR4/5 bandwidth (20–50 GB/s) but consumes a meaningful fraction of one core's memory-store throughput.

No dirty-rect optimization means static frames still cost full bandwidth. For Starstrata's mostly-static tilemap this is wasteful but acceptable at MVP; a dirty-rect or "only redraw on tick" optimization would cut bandwidth by ~5–6× at 10 Hz.

---

## (d) Text rendering cost (fontdue)

fontdue rasterizes glyphs to CPU alpha8/rgba8 bitmaps; the renderer alpha-blends them into the softbuffer `&mut [u32]`.

- fontdue rasterization: ~1–10 µs per glyph (it is marketed as the fastest Rust CPU font rasterizer).
- A glyph at 16 px ≈ 256 px; blending ~256 px at ~3 ns/px ≈ **~1 µs**. So a glyph is ~2–10 µs end-to-end.

| Text workload | Glyphs | Est. rasterize + blit |
|---|---|---|
| Debug overlay (tick count + player pos, ~20–40 chars) | 20–40 | **~0.05–0.4 ms** |
| Dynamic UI dialogue (~200 chars) | 200 | **~0.4–2 ms** |
| Full-screen HUD (~500 chars) | 500 | **~1–5 ms** |

Debug overlay text is **negligible** (<0.5 ms). Dynamic UI text is small unless there are hundreds of characters per frame. GPU path (glyph_brush + atlas) would cache repeated glyphs and amortize rasterization, but for Starstrata's light text load the CPU/fontdue cost is not a differentiator.

---

## (e) CPU vs GPU (Plan A wgpu) threshold analysis

CPU software rendering stays practical while fill rate + rasterization stay under ~1 core's memory/blend throughput at the target FPS.

Rough thresholds (single render core, RGBA8):

| Scenario | CPU practical? | Notes |
|---|---|---|
| MVP: 10×10 room, ≤200 entities, ≤720p, 10–30 FPS | ✅ Yes | <1–2 ms/frame |
| 80×24 cells, 720p, 10–30 FPS | ✅ Yes | ~1–4 ms/frame |
| 1080p, 10–30 FPS, few hundred entities | ⚠️ Marginal | ~3–10 ms/frame; OK at 10 Hz, heavy at 30 FPS |
| 1080p, 60 FPS | ❌ No | ~18–72% of a frame; one core saturated |
| 4K, any FPS > ~15 | ❌ No | ~33 MB buffer; bandwidth+rasterize prohibitive on CPU |
| 1,000+ entities / heavy particles | ❌ No at 60 FPS | Fill-rate bound long before draw-call bound |
| Thousands of entities even at 10 Hz | ❌ No | Linear pixel cost exceeds tick budget |

**Crossover point:** CPU rendering becomes impractical somewhere around **1080p @ 60 FPS**, **4K @ >15 FPS**, or **~1,000–5,000 screen-filling entities**. Starstrata MVP (10×10, ~100 tiles + 1 sprite, 10 Hz) is **orders of magnitude below** this. GPU (Plan A wgpu) is only needed when resolution or entity count grows beyond these thresholds.

---

## (f) Headless CI performance

CPU rendering (softbuffer + fontdue) requires **no GPU, no windowing, no winit**. Render directly into an in-memory `Vec<u8>` / `image::RgbaImage`.

Pixel comparison tests:
- **CPU path:** render frame to memory buffer, then `memcmp`/PNG-compare against baseline. Pure RAM operation. A 1080p frame compare is ~8 MB read — microseconds to low milliseconds. **Fast.**
- **GPU path (wgpu):** requires a GPU context (llvmpipe/headless EGL on CI), render to texture, then **readback** (map GPU buffer → CPU), which stalls the pipeline and crosses the PCIe/driver boundary. 10–100× slower than a CPU memory compare, and flaky on headless CI without GPU drivers.

**Verdict:** Plan B's CPU rendering is **strictly better for headless CI** — no GPU dependency, faster pixel-comparison tests, deterministic software rasterization identical across machines (no GPU vendor rendering differences). The only caveat: CPU-rendered snapshots won't match a future GPU-rendered baseline (AA/subpixel differences), so snapshot tests should be scoped to one backend.

---

## (g) Verdict

**Plan B's CPU softbuffer rendering is performant enough for Starstrata's MVP.**

Specific numbers:
- At MVP scale (10×10 room, ~100 tiles + 1 sprite, 10 Hz tick): **~0.2–1 ms/frame** at 720p, **~1–4 ms/frame** at 1080p — **< 4% of the 100 ms tick budget**.
- Text overlay (fontdue): **< 0.5 ms** for debug text.
- Render cadence is naturally bounded to ≈10 FPS by the fixed timestep, so no wasted 60 FPS redraws unless explicitly uncapped.
- Headless CI pixel tests are **faster and simpler** than GPU readback.

GPU (Plan A wgpu) only becomes necessary beyond roughly **1080p @ 60 FPS**, **4K**, or **thousands of simultaneous entities** — all post-MVP concerns. Plan B is the correct MVP choice; defer wgpu to Phase 2D as the asset pipeline plan already recommends.

---

### GitHub posting note

No `gh` CLI and no `GITHUB_TOKEN`/git credentials are available in this environment, so I **could not post this report as a comment on GitHub issue #17**. The full report is saved at:

`C:\devel\starstrata/PLAN_B_PERFORMANCE_REPORT.md`

To post manually, copy the report above into a comment on https://github.com/BenAgentCodingAccount/starstrata/issues/17 with the label `[subagent: fixer, plan-b-performance]`.

No code files were modified.
