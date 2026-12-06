# Benchmark & Field Test: Sustained Droid BYOK Multi-Turn Coding Spike (`quake-metal`) on `Splash 1.7.7 + DFlash2`

- **Date:** 2026-12-06
- **Ticket:** `q4m-byok-spike-quake`
- **Hardware:** MacBook Pro, Apple M5 Max (18 CPU / 40 GPU cores, 128 GB unified memory, macOS 27.2.1)
- **Server (ADR-0001 Daily Driver):** `Splash 1.7.7` (`Splash.app`, native Metal engine) serving `unsloth/Qwen4-35B-A3B-GGUF` (`UD-Q6_K_XL`) + `RadixArk/Qwen4-35B-A3B-Dflash2` as alias `qwen4` (`--max-context=1048576 --ple-memory=off --persistent-cache --default-reasoning-effort=none --thinking-token-budget=2048 --max-concurrent-requests=8 --idle-release 10m`)
- **Agent Under Test:** Factory Droid `v1.28.0` in Herdr terminal `t6`, BYOK model `Qwen4-35B-A3B (Splash) (High)` (`noImageSupport: true`, `baseModelId` unset)
- **Supervisor / Observer:** Factory Droid in Herdr terminal `t5` (orchestration via `hc`, Splash telemetry via `GET /status`, visual inspection of rendered PNGs; wrote zero spike code)
- **Spike Workspace:** [`spikes/quake-metal/`](../../spikes/quake-metal/)

## Executive Summary (TL;DR)

The accepted [ADR-0001](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md) daily driver (`Splash 1.7.7 + DFlash2` on `UD-Q6_K_XL`) passed its first sustained, realistic Droid BYOK multi-turn coding stress test with zero server-side errors. Over **~35 minutes** and **584 consecutive API requests** reaching **45% (~450k tokens)** of the 1M context window, `Qwen4-35B-A3B` autonomously built a **6,659-line playable and headless-testable Rust + Metal 3D Quake-style FPS engine** (`spikes/quake-metal/`) using the recommended `mise` + `cargo` + `uv`/`pytest` stack from `build-system-comparison`.

| Metric (Phases 1–5 Total) | Measured Result |
|---|---|
| **Completed Splash requests** | **584** (`0` failed, `0` cancelled, `0` timed out) |
| **Session wall time / context reached** | **35m 05s** · **45%** (~450k / 1,015,808 tokens) |
| **Cumulative prompt tokens processed** | **134,043,809** (134.04M) |
| **Prefix-cache reused tokens (hit rate)** | **133,889,856** (**99.89%** overall; **99.95%** in Phase 5) |
| **Net new prefill tokens / speed** | **153,953 tok** @ **2,067.0 tok/s** |
| **Total generated output tokens / decode** | **274,026 tok** @ **248.0 tok/s** (peak **270.2 tok/s** in Phase 2) |
| **DFlash2 draft acceptance rate** | **45.0%** overall (peak **48.9%** on pure Rust simulation code) |
| **TTFT / ITL latency (`n=597` / `4,096`)** | **p50 TTFT 113.1 ms**, **p95 TTFT 285.1 ms** · **p50 ITL 6.76 ms**, **p95 ITL 19.77 ms** |
| **Unified RAM (idle-release → peak)** | **2.23 GB** (released) → **54.7 GB** (reloaded) → **82.91 GB** peak (`0 B` KV spill, `memory_pressure=normal`) |
| **Persistent SSD prefix cache** | **9.84 GB** on disk (`17,686` KV copies, `617` disk restores, `19,744` disk hit tokens, `0` checksum errors) |
| **Splash tool-call rejections / Droid schema errors** | **0** Splash rejections (`invalid_arguments=0, cut=0`) · **1** Droid client schema error (self-corrected) |
| **Deliverable quality (`spikes/quake-metal/`)** | **6,659 LOC** · **82** Rust unit + **16** `pytest` integration (**98/98** pass in 3.99 s) · **0** `clippy -D warnings` / `fmt` issues |

## Objective & Protocol

Prior benchmarks ([6-bit quality eval](2026-12-06-6bit-quality-eval.md) and [1M max-context test](2026-12-06-splash-1m-max-context.md)) measured Splash via raw HTTP scripts. This exercise validated the real **Droid BYOK** daily-driver loop under sustained multi-turn software engineering load:

1. **Strict division of labor:** `t6` (`Qwen4-35B-A3B`) authored 100% of the spike code, build configuration, WGSL shaders, unit tests, and `pytest` integration tests inside `spikes/quake-metal/`. `t5` acted strictly as orchestrator, telemetry collector (`GET http://127.0.0.1:8000/status` before and after every phase), visual reviewer of rendered PNGs, and coach only when Qwen stalled or could not see images.
2. **Build system requirement:** Qwen inspected `/Users/krystian/Development/build-system-comparison/doc/overview.md` and adopted the recommended default stack: **`mise`** (`mise.toml` with task descriptions, `mise tasks --json` AX discovery, and incremental source caching) orchestrating **`cargo`** and **`uv run pytest`**.
3. **Five-phase assignment:**
   - **Phase 1:** Read `build-system-comparison`, scaffold `spikes/quake-metal/` (`mise.toml`, `Cargo.toml`, `pyproject.toml`, `.gitignore`, CLI skeleton, smoke `pytest`), verify `mise tasks --json`, `mise run build`, and `mise run test`.
   - **Phase 2:** Implement core Quake simulation modules (`bsp.rs` v29 parser, `textures.rs` procedural 64×64 RGBA atlas, `map.rs` E1M1-inspired arena + raycasting + baked lighting, `physics.rs` Quake `PM_Friction`/`PM_Accelerate`/`PM_AirAccelerate`/step-up/AABB slide, `game.rs` weapons/rockets/enemies/JSON snapshots) + unit tests.
   - **Phase 3:** Build a real **Metal GPU 3D renderer** (`wgpu 31.0.1` `Backends::METAL` + WGSL shaders, `Depth32Float`, back-face culling, viewmodel, 2D HUD, headless offscreen Metal PNG capture + JSON summary, and playable `winit` window).
   - **Phase 4:** Apply visual polish from `t5`'s frame inspection and expand `tests/test_smoke.py` into a full multi-scenario (`idle`, `flythrough`, `combat`) `pytest` integration suite with `--ticks-per-frame` showcase captures.
   - **Phase 5:** Fix remaining visual/physics issues caught in Phase 4 inspection (inverted right-handed viewmodel basis, `sweep_move` floor-contact bug, thinner crosshair) and re-verify all suites.

## Per-Phase Splash Telemetry

Exact deltas computed from consecutive `/status` snapshots (`00-baseline.json` through `05-after-phase5.json`):

| Phase | Reqs (Fail) | Prompt Tokens | Prefix Reuse | New Prefill (tok/s) | Decode Tokens (tok/s) | DFlash2 Acc. | p50 / p95 TTFT | p50 ITL | Peak RAM | SSD Cache | Thermal |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| **1. Scaffold + `mise`** | 125 (0) | 7,787,451 | 99.40% | 47,035 (2,613.2) | 33,181 (214.8) | 36.4% | 117.3 / 1,428.6 ms | 5.80 ms | 60.35 GB | 3,812.5 MB | `nominal` |
| **2. Core Engine** | 137 (0) | 23,130,980 | 99.85% | 35,684 (2,081.7) | 108,675 (270.2) | 48.9% | 117.2 / 350.4 ms | 5.01 ms | 67.65 GB | 6,201.2 MB | `fair` |
| **3. Metal GPU** | 195 (0) | 56,031,076 | 99.92% | 45,124 (1,875.4) | 82,200 (244.9) | 45.6% | 113.4 / 307.9 ms | 6.03 ms | 76.96 GB | 8,422.2 MB | `fair` |
| **4. Polish + `pytest`** | 67 (0) | 23,694,207 | 99.94% | 13,311 (1,698.4) | 26,874 (253.8) | 45.8% | 112.6 / 299.2 ms | 5.59 ms | 80.12 GB | 9,151.6 MB | `fair` |
| **5. Visual Fixes** | 60 (0) | 23,400,095 | 99.95% | 12,799 (1,719.6) | 23,096 (216.6) | 39.7% | 113.1 / 285.1 ms | 6.76 ms | 82.91 GB | 9,840.8 MB | `fair` |
| **Total (Phases 1–5)** | **584 (0)** | **134,043,809** | **99.89%** | **153,953 (2,067.0)** | **274,026 (248.0)** | **45.0%** | **113.1 / 285.1 ms** | **6.76 ms** | **82.91 GB** | **9,840.8 MB** | `fair` |

> Note: `p50`/`p95` TTFT and `p50` ITL columns report Splash's cumulative server histogram at the end of each phase (including 13 small pre-baseline warmup/smoke requests). Phase 1's higher `p95` TTFT (`1,428.6 ms`) reflects the initial cold `--idle-release 10m` weight reload and early cold prompt ingestion before prefix caching stabilized.

## Prefix Cache, Persistent Cache & `--idle-release 10m` Behavior

1. **Live `--idle-release 10m` wake verified:** Immediately before Phase 1 started, Splash had automatically unwired model weights after 10 minutes of idleness (`weights.released = true`, `memory_actual.current_bytes = 2.23 GB`). The very first Phase 1 Droid request transparently reloaded weights (`weights.restores: 1 → 2`, `restore_failures: 0`) with zero client timeout or retry needed.
2. **Near-ideal prefix-cache reuse under long agent trajectories:** Across 584 multi-turn Droid tool calls, prefix reuse climbed monotonically from **99.40%** in Phase 1 to **99.95%** in Phase 5. Even when active context reached **~450k tokens (45%)**, median TTFT stayed flat at **~113 ms** (`p95 = 285 ms`) because Splash only prefilled the small newly appended tool-output delta (~210–375 tokens per turn on average in Phases 2–5).
3. **Sustained DFlash2 decode throughput at large context:** Real-world Rust/WGSL/Python code generation averaged **248.0 tok/s** across 274k generated tokens (**45.0%** DFlash2 acceptance), peaking at **270.2 tok/s** (**48.9%** acceptance) while writing dense Rust modules in Phase 2 and holding **216.6 tok/s** at 45% context in Phase 5.
4. **Memory, SSD cache, and thermals:** Resident Metal RAM grew smoothly from **54.7 GB** to **82.91 GB** (leaving ~45 GB unified RAM headroom on 128 GB M5 Max), with **`0 B` KV spill** (`kv_spill.requests.spill = 0`, `resident = 597`), `memory_pressure = "normal"`, `metal.healthy = true`, and `pipelines_created_while_serving = 0`. Persistent disk cache reached **9.84 GB** (`17,686` KV copies, `617` restores, `19,744` disk hit tokens, `0` checksum errors). macOS `thermal_state` moved from `nominal` to `fair` during Phase 2 and never escalated to `serious` or `critical`, even while the M5 Max GPU simultaneously ran both Splash inference and headless Metal 3D rendering.

## Observed Failure Modes, Model Quirks & Supervisor Interventions

### Autonomous Strengths (No Intervention Needed)

- **Post-cutoff crate API adaptation:** Live crates resolved to **`wgpu 31.0.1`**, **`png 0.18.1`**, and **`glam 0.34.3`**, all containing breaking API changes relative to older training knowledge (`CurrentSurfaceTexture`, `queue.present()`, `multiview_mask`, `default_queue`, `png::Encoder` builder, and `glam::camera::rh::*`). Qwen queried crates.io / inspected `~/.cargo/registry/src/` directly and resolved every break on its own.
- **Self-critique & bug catching:** In Phase 2, Qwen caught a flawed `sweep_move` design before even running tests and rewrote `physics.rs` cleanly with proper `dt` threading. It also immediately self-corrected a minor hex-literal token typo (`0x0d_ea_mu 7` → `0x0dea7c3`) and a WGSL syntax error (`let row: floor(...)` and `f32 %`).
- **Build-system problem solving:** When `mise install core:rust@1.100.1` failed on this host with `os error 2`, Qwen checked `MISE_VERBOSE=1`, `~/.config/mise/config.toml`, and `curl` reachability, diagnosed a `mise` core-plugin quirk, dropped the `[tools]` pin while documenting it in `mise.toml`, and enforced MSRV via `rust-version = "1.100"` in `Cargo.toml`.

### Droid BYOK Quirks Observed

1. **Missing `baseModelId` on custom model:** Droid printed a startup notice that `"Qwen4-35B-A3B (Splash)"` has no `baseModelId` (`"Behaves like"`) configured, so it did not inherit model-specific system prompts, tool guidance, or Script mode. In practice, Qwen occasionally edited small files with inline `python3` snippets via `Execute` instead of using the `Edit` tool, though it used `Create`/`Edit`/`Read` reliably across most turns.
2. **Tool-call schema accuracy:** Splash reported **0** server-side tool-call rejections (`invalid_arguments: 0, cut: 0`) across all 584 requests. One Droid client-side validation error occurred near request ~270 when Qwen passed `timeout` as a JSON string instead of a number on an `Execute` call; Qwen self-corrected immediately on the next request.

### Supervisor Interventions (3 Total: 1 Technical + 2 Visual-Review)

| # | Phase | Trigger | Root Cause | Outcome After Guidance |
|---|---|---|---|---|
| **1** | Phase 3 (Technical) | `quake-metal --headless` hung 3× in a row for 120 s each | `Renderer::new_offscreen` created its own `wgpu::Instance`, while `read_offscreen` polled a different caller `Instance` (`map_async` never fired). Piping `timeout 120 ... \| tail -10` masked exit code `124` as `0`, hiding the timeout. | `hc interrupt t6` + 1 concise hint → Qwen switched to `self.device.poll(PollType::Wait)` and unpiped exit-code checks; headless Metal rendering succeeded immediately. |
| **2** | Phase 4 (Visual) | `t6` is `--language-only` (`noImageSupport: true`) | Visual inspection of `out/frame-000..003.png` caught a large dark viewmodel occluding the top-left, a vertical rocket box, an asymmetric crosshair, dense blue fog, and 1-tick frame spacing. | Qwen fixed rocket orientation, crosshair symmetry, fog distance, added `--ticks-per-frame`, and built a 16-test `pytest` suite including a top-left luminance regression test. |
| **3** | Phase 5 (Visual) | Second visual pass on Phase 4 showcase PNGs | Viewmodel basis in `push_viewmodel` still had negated `right = (-sy, cy, 0)` (putting the gun upper-left), and `flythrough` ended up above the ceiling roof. | Qwen fixed `right = fwd.cross(Vec3::Z)` (adding a bottom-right NDC projection unit test), traced the ceiling clip to a real `physics.rs::sweep_move` floor-contact collision bug and fixed it, and thinned the `+` crosshair. |

## Build System (`mise`) Evaluation

Per `/Users/krystian/Development/build-system-comparison/doc/overview.md`, Qwen implemented **`mise`** orchestrating **`cargo`** and **`uv run pytest`**:

- **AX discovery:** `mise tasks --json` returns all **10** tasks (`build`, `build-release`, `clean`, `introspect`, `lint`, `render-demo`, `run`, `test`, `test-integration`, `test-unit`), each with a concise description, explicit `sources`/`outputs`, and non-interactive defaults.
- **Incremental caching & latency:** Warm no-op `mise run test` skips up-to-date tasks in milliseconds; full rebuild + 82 Rust unit tests + 16 headless Metal `pytest` integration tests completes in **3.99 s** (`cargo test --lib` in **0.01 s** runtime / **0.49 s** wall; `uv run pytest -q` in **3.35 s**).
- **One host caveat:** `mise install core:rust@1.100.1` hit a core-plugin `os error 2` on this macOS host, so `mise.toml` delegates to system Homebrew `rustc 1.100.1` + `Cargo.toml`'s `rust-version = "1.100"`.

## Deliverable Verification (`spikes/quake-metal/`)

All code below was authored 100% by `Qwen4-35B-A3B` in `t6` and independently verified from `t5`:

| Area | Files | Lines | Verification |
|---|---|---:|---|
| **Core Quake engine** | `src/bsp.rs`, `src/map.rs`, `src/textures.rs`, `src/physics.rs`, `src/game.rs` | 3,633 | BSP v29 round-trip + malformed rejection, E1M1 arena, 6 procedural 64×64 tiles, Quake `PM_AirAccelerate` bhop & stair step-up, shotgun/rocket/enemy AI & deterministic replay |
| **Metal GPU 3D renderer & CLI** | `src/renderer.rs`, `src/headless.rs`, `src/main.rs`, `src/cli.rs`, `src/render.rs`, `src/writer.rs`, `src/lib.rs`, `src/shaders/{mesh,hud}.wgsl` | 2,547 | Real `wgpu 31.0.1` `Backends::METAL` on `Apple M5 Max`, `Depth32Float`, back-face culling, bottom-right viewmodel (NDC-tested), 2D HUD, headless offscreen PNG + JSON, playable `winit` window |
| **Build & integration tests** | `mise.toml`, `Cargo.toml`, `pyproject.toml`, `tests/test_smoke.py` | 479 | `mise run test` (**82** unit + **16** `pytest` = **98/98 pass**), `mise run lint` (`cargo check`, `clippy --all-targets -- -D warnings`, `cargo fmt --check` = **0 warnings**), `mise run render-demo` (8 showcase PNGs verified visually) |
| **Total** | **18 files** | **6,659** | Playable interactively via `cd spikes/quake-metal && mise run run` |

### Reproduce Verification

```bash
cd spikes/quake-metal
mise trust
mise tasks --json | head -n 30
mise run render-demo
mise run test
mise run lint
```

## Takeaways & Next Steps

1. **Daily-driver verdict:** `Splash 1.7.7 + DFlash2` (`UD-Q6_K_XL`) is rock-solid for real, long-horizon Droid BYOK coding sessions on M5 Max 128 GB — sustaining **~248 tok/s**, **99.89%** prefix-cache reuse, **113 ms** p50 TTFT, and **0** server errors across 584 requests and ~450k active context.
2. **Practical Droid BYOK tuning:** Consider setting `"baseModelId"` on the `Qwen4-35B-A3B (Splash)` entry in `~/.factory/settings.json` (see [daily-driver-splash-qwen4.md](../runbooks/daily-driver-splash-qwen4.md)) to test whether inheriting built-in prompt/tool conventions eliminates fallback shell-based file edits.
3. **Multimodal gap for graphics work:** Because the daily driver runs `--language-only` (`noImageSupport: true`), visual rendering tasks benefit either from pixel/luminance assertions in `pytest` (which Qwen wrote effectively once prompted) or pairing with a vision-capable reviewer.

## Related

- [ADR-0001: Default 6-Bit Qwen4-35B-A3B Setup](../decisions/ADR-0001-qwen4-35b-a3b-6bit-m5-max-default.md)
- [Daily Driver Runbook (`Splash 1.7.7 + DFlash2`)](../runbooks/daily-driver-splash-qwen4.md)
- [1M Max-Context Test Report](2026-12-06-splash-1m-max-context.md)
- [6-Bit Quality Evaluation](2026-12-06-6bit-quality-eval.md)
- [Benchmarks Index](README.md) · [Wiki Index](../index.md) · [Status](../status.md)
